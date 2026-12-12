//! Web apps (docs/webapps.md): a site's manifest found and fetched as its page is shown, whether it
//! can be installed (the chip in the address box), and the apps installed, kept in the profile.
//!
//! The manifest is processed by `crates/phai-webapp` (W3C's steps); here it is found, fetched and
//! kept. The page is asked only for its `<link rel="manifest">` address: the manifest and icon are
//! fetched by the browser itself (without the person's cookies, CORS for a manifest of another
//! origin), so a page cannot hand the browser a manifest of its own making through a changed `fetch`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};

use phai_webapp::{Manifest, Purpose, Size, Why};
use url::Url;

/// The largest icon file read (a 512 px PNG is 20-200 KB).
const ICON_BYTES: usize = 4 << 20;
/// The largest icon decoded, a side.
const ICON_SIDE: u32 = 4096;
/// How many pages' answers are kept (tabs switched back to are not asked again).
const KEPT: usize = 64;
/// How many manifests are fetched at once (pages changed fast: the others wait their turn).
const AT_ONCE: usize = 4;
static IN_FLIGHT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// An icon decoded: `w` x `h`, R G B A each, and the file as fetched (kept with the app, made
/// into the system's icon on install).
#[derive(Clone)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub png: Vec<u8>,
}

impl Image {
    /// The image at `side` x `side` (an average of the pixels each covers when smaller, the nearest
    /// when larger), on a clear ground, centred when not square.
    pub fn square(&self, side: u32) -> Vec<u8> {
        let mut out = vec![0u8; (side * side * 4) as usize];
        if self.w == 0 || self.h == 0 || side == 0 {
            return out;
        }
        let scale = side as f64 / self.w.max(self.h) as f64;
        let (dw, dh) = (((self.w as f64 * scale).round() as u32).max(1), ((self.h as f64 * scale).round() as u32).max(1));
        let (ox, oy) = ((side - dw.min(side)) / 2, (side - dh.min(side)) / 2);
        for y in 0..dh.min(side) {
            for x in 0..dw.min(side) {
                let (sx0, sy0) = ((x as f64 / scale) as u32, (y as f64 / scale) as u32);
                let (sx1, sy1) = ((((x + 1) as f64 / scale).ceil() as u32).clamp(sx0 + 1, self.w), (((y + 1) as f64 / scale).ceil() as u32).clamp(sy0 + 1, self.h));
                let mut acc = [0u64; 4];
                let mut n = 0u64;
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let i = ((sy * self.w + sx) * 4) as usize;
                        let a = self.rgba[i + 3] as u64;
                        // weighted by alpha, so clear pixels do not darken the edges
                        acc[0] += self.rgba[i] as u64 * a;
                        acc[1] += self.rgba[i + 1] as u64 * a;
                        acc[2] += self.rgba[i + 2] as u64 * a;
                        acc[3] += a;
                        n += 1;
                    }
                }
                let o = (((y + oy) * side + x + ox) * 4) as usize;
                if acc[3] > 0 {
                    out[o] = (acc[0] / acc[3]) as u8;
                    out[o + 1] = (acc[1] / acc[3]) as u8;
                    out[o + 2] = (acc[2] / acc[3]) as u8;
                }
                out[o + 3] = (acc[3] / n.max(1)) as u8;
            }
        }
        out
    }
}

/// A PNG's pixels as R G B A (8 bits each), when it is one and not too large.
pub fn decode_png(bytes: &[u8]) -> Option<Image> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().ok()?;
    let (w, h) = (r.info().width, r.info().height);
    if w == 0 || h == 0 || w > ICON_SIDE || h > ICON_SIDE {
        return None;
    }
    let mut buf = vec![0; r.output_buffer_size()?];
    let f = r.next_frame(&mut buf).ok()?;
    let px = &buf[..f.buffer_size()];
    let n = (w * h) as usize;
    let rgba: Vec<u8> = match f.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    (rgba.len() == n * 4).then(|| Image { w, h, rgba, png: bytes.to_vec() })
}

/// What a page's manifest gave.
#[derive(Clone)]
pub struct Found {
    pub document: Url,
    pub manifest_url: Url,
    pub text: String,
    pub manifest: Manifest,
    /// Why it cannot be installed (None: it can).
    pub why: Option<Why>,
    /// Its icon, decoded (fetched only when it can be installed).
    pub icon: Option<Image>,
}

/// The script asked of the page: its first `<link rel="manifest">` (in tree order, as HTML says)
/// and how its `crossorigin` asks to be fetched; "" when it has none.
const ASK: &str = r#"(() => { for (const l of document.querySelectorAll("link[rel]")) { if (String(l.getAttribute("rel")).toLowerCase().split(/[\t\n\f\r ]+/).includes("manifest") && l.href) return String(l.href); } return ""; })()"#;

enum State {
    /// Nothing asked for this address.
    Idle,
    /// The page asked for its manifest's address; the answer comes here.
    Asked(std::rc::Rc<std::cell::RefCell<Option<String>>>),
    /// The manifest (and icon) being fetched.
    Fetching(mpsc::Receiver<Option<Found>>),
    Done(Option<Arc<Found>>),
}

/// The shown page's manifest, looked for as the page is shown, and what recent pages gave.
pub struct Looker {
    url: String,
    state: State,
    kept: VecDeque<(String, Option<Arc<Found>>)>,
}

impl Default for Looker {
    fn default() -> Self {
        Looker { url: String::new(), state: State::Idle, kept: VecDeque::new() }
    }
}

impl Looker {
    /// What the shown page at `url` gave, if it is known yet. `ask` runs a script in the page and
    /// hands its answer back (called once per address, when the page has loaded). True when the
    /// answer changed (the chip is to be shown or hidden).
    pub fn step(&mut self, url: &str, loading: bool, ask: impl FnOnce(&str, Box<dyn FnOnce(String)>)) -> bool {
        if url != self.url {
            self.url = url.to_string();
            let kept = self.kept.iter().find(|(u, _)| u == url).map(|(_, f)| f.clone());
            self.state = match kept {
                Some(f) => State::Done(f),
                None => State::Idle,
            };
            return true;
        }
        match &self.state {
            State::Idle if !loading => {
                let doc = Url::parse(url).ok().filter(|u| matches!(u.scheme(), "http" | "https"));
                if doc.is_none() {
                    self.finish(None);
                    return false;
                }
                let answer = std::rc::Rc::new(std::cell::RefCell::new(None));
                let to = answer.clone();
                ask(ASK, Box::new(move |words| *to.borrow_mut() = Some(words)));
                self.state = State::Asked(answer);
                false
            }
            State::Asked(answer) => {
                if answer.borrow().is_none() || IN_FLIGHT.load(std::sync::atomic::Ordering::Relaxed) >= AT_ONCE {
                    return false;
                }
                let Some(href) = answer.borrow_mut().take() else { return false };
                if href.trim().is_empty() {
                    // no <link rel=manifest>: not an app
                    self.finish(None);
                    return true;
                }
                let (Ok(doc), Ok(manifest_url)) = (Url::parse(url), Url::parse(href.trim())) else {
                    self.finish(None);
                    return true;
                };
                let (tx, rx) = mpsc::channel();
                IN_FLIGHT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                std::thread::spawn(move || {
                    let found = look(doc, manifest_url);
                    IN_FLIGHT.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                    let _ = tx.send(found);
                });
                self.state = State::Fetching(rx);
                false
            }
            State::Fetching(rx) => match rx.try_recv() {
                Ok(found) => {
                    self.finish(found.map(Arc::new));
                    true
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.finish(None);
                    true
                }
                Err(mpsc::TryRecvError::Empty) => false,
            },
            _ => false,
        }
    }

    fn finish(&mut self, found: Option<Arc<Found>>) {
        self.kept.retain(|(u, _)| *u != self.url);
        self.kept.push_back((self.url.clone(), found.clone()));
        while self.kept.len() > KEPT {
            self.kept.pop_front();
        }
        self.state = State::Done(found);
    }

    /// The shown page's answer: Some once known.
    pub fn found(&self) -> Option<&Arc<Found>> {
        match &self.state {
            State::Done(Some(f)) => Some(f),
            _ => None,
        }
    }

    /// Asks again for the shown page (an app installed or removed meanwhile, the page changed its
    /// manifest): the next step looks afresh.
    pub fn forget(&mut self) {
        self.kept.clear();
        self.url.clear();
        self.state = State::Idle;
    }
}

/// Fetches the manifest at `manifest_url` for the page `doc`, processes it, and when it can be
/// installed, fetches and decodes its icon. None when there is no manifest to be had.
pub fn look(doc: Url, manifest_url: Url) -> Option<Found> {
    let (at, bytes) = crate::download::get(&manifest_url, phai_webapp::MAX_BYTES, "application/manifest+json, application/json;q=0.9, */*;q=0.1", Some(&doc.origin())).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let manifest = phai_webapp::process(&text, &at, &doc);
    let mut found = Found { document: doc.clone(), manifest_url: at, text, why: manifest.installable(&doc).err(), manifest, icon: None };
    if found.why.is_none() {
        found.icon = icon_of(&found.manifest);
        if found.icon.is_none() {
            found.why = Some(Why::NoIcon);
        }
    }
    Some(found)
}

/// The app's icon: the best for 192 px first, then any other large one, until one decodes (PNG).
pub fn icon_of(m: &Manifest) -> Option<Image> {
    let mut tries: Vec<&phai_webapp::Icon> = Vec::new();
    if let Some(i) = m.icon_for(192, Purpose::Any) {
        tries.push(i);
    }
    let mut rest: Vec<&phai_webapp::Icon> = m.icons.iter().filter(|i| i.purpose.contains(&Purpose::Any) && !tries.iter().any(|t| t.src == i.src)).collect();
    // the largest first, files that say they are not PNG last
    let side = |i: &phai_webapp::Icon| i.sizes.iter().map(|s| if let Size::Px(w, _) = s { *w } else { 0 }).max().unwrap_or(0);
    rest.sort_by_key(|i| (i.kind.contains("svg") || (!i.kind.is_empty() && !i.kind.contains("png")), std::cmp::Reverse(side(i))));
    tries.extend(rest);
    tries.into_iter().take(4).find_map(|i| {
        let (_, bytes) = crate::download::get(&i.src, ICON_BYTES, "image/png,image/*;q=0.8", None).ok()?;
        decode_png(&bytes)
    })
}

// ---- the apps installed ----

/// An app installed: its manifest as kept, read again (so a newer Phai Browser reads it its way).
#[derive(Clone)]
pub struct App {
    /// Its folder's name under `apps/`: a hash of its id.
    pub key: String,
    pub manifest: Manifest,
    pub manifest_url: Url,
    pub document: Url,
    pub icon: Option<Image>,
    /// The name its Start menu entry was made under (unique among the apps when installed: two
    /// apps of one name each keep their own shortcut).
    pub entry_name: String,
    /// The program file its entry starts (Phai Browser moved or updated: made again).
    pub exe: String,
}

/// Where the apps are kept: `apps/<key>/` in the profile.
pub fn folder() -> PathBuf {
    crate::places::folder().join("apps")
}

/// The key of the app known by `id` (FNV-1a, 64 bits, in hex): the same app installed again
/// lands in the same folder.
pub fn key_of(id: &Url) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.as_str().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Every app installed, read from the profile (a folder that does not read is passed over).
pub fn installed() -> Vec<App> {
    installed_in(&folder())
}

fn installed_in(root: &std::path::Path) -> Vec<App> {
    let Ok(dir) = std::fs::read_dir(root) else { return Vec::new() };
    let mut apps: Vec<App> = dir.flatten().filter_map(|e| read_in(root, &e.file_name().to_string_lossy())).collect();
    apps.sort_by_key(|a| a.manifest.title().to_lowercase());
    apps
}

/// The app kept under `key`.
pub fn read_app(key: &str) -> Option<App> {
    read_in(&folder(), key)
}

fn read_in(root: &std::path::Path, key: &str) -> Option<App> {
    if key.len() != 16 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let dir = root.join(key);
    let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("app.json")).ok()?).ok()?;
    let manifest_url = Url::parse(kept.get("manifest_url")?.as_str()?).ok()?;
    let document = Url::parse(kept.get("document_url")?.as_str()?).ok()?;
    let text = std::fs::read_to_string(dir.join("manifest.json")).unwrap_or_default();
    let mut manifest = phai_webapp::process(&text, &manifest_url, &document);
    // the name the person gave it when installing
    if let Some(name) = kept.get("name").and_then(|v| v.as_str()).map(str::trim).filter(|n| !n.is_empty()) {
        manifest.name = Some(name.chars().take(phai_webapp::MAX_NAME).collect());
    }
    let icon = std::fs::read(dir.join("icon.png")).ok().and_then(|b| decode_png(&b));
    let entry_name = kept.get("entry").and_then(|v| v.as_str()).filter(|n| !n.trim().is_empty()).map(String::from).unwrap_or_else(|| manifest.title());
    let exe = kept.get("exe").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    Some(App { key: key.to_string(), manifest, manifest_url, document, icon, entry_name, exe })
}

/// Keeps `found` as an app named `name`: its manifest, where it came from, its icon. Installing it
/// again (the same id) writes over it. The app's folder key.
pub fn install(found: &Found, name: &str) -> std::io::Result<App> {
    // installed before under another name: its entry (named by that name) goes first
    if let Some(old) = read_app(&key_of(&found.manifest.id)) {
        if let Some(e) = entry(&old) {
            let _ = phai_ui::programs::remove(&e);
        }
    }
    install_in(&folder(), found, name)
}

fn install_in(root: &std::path::Path, found: &Found, name: &str) -> std::io::Result<App> {
    let key = key_of(&found.manifest.id);
    // the entry's name: the name given, unless another app's entry has it (then with the site,
    // then numbered), compared as the system compares file names
    let others: Vec<String> = installed_in(root).into_iter().filter(|a| a.key != key).map(|a| phai_ui::programs::file_name(&a.entry_name).to_lowercase()).collect();
    let name = name.trim();
    let host = found.manifest.start_url.host_str().unwrap_or_default();
    let mut entry = name.to_string();
    if others.contains(&phai_ui::programs::file_name(&entry).to_lowercase()) {
        entry = format!("{name} ({host})");
    }
    let mut n = 2;
    while others.contains(&phai_ui::programs::file_name(&entry).to_lowercase()) && n < 1000 {
        entry = format!("{name} ({host}) {n}");
        n += 1;
    }
    let dir = root.join(&key);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("manifest.json"), &found.text)?;
    if let Some(i) = &found.icon {
        std::fs::write(dir.join("icon.png"), &i.png)?;
    }
    let kept = serde_json::json!({
        "id": found.manifest.id.as_str(),
        "manifest_url": found.manifest_url.as_str(),
        "document_url": found.document.as_str(),
        "name": name,
        "entry": entry,
        "exe": std::env::current_exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default(),
    });
    // written whole, then put in place: a reader never sees half of it
    let part = dir.join("app.json.part");
    std::fs::write(&part, serde_json::to_string_pretty(&kept).unwrap_or_default())?;
    std::fs::rename(&part, dir.join("app.json"))?;
    read_in(root, &key).ok_or_else(|| std::io::Error::other("the app kept does not read back"))
}

/// Takes the app `key` away: its folder (what the system was given for it is taken away by the
/// caller first).
pub fn remove(key: &str) -> std::io::Result<()> {
    remove_in(&folder(), key)
}

fn remove_in(root: &std::path::Path, key: &str) -> std::io::Result<()> {
    if read_in(root, key).is_none() {
        return Ok(());
    }
    std::fs::remove_dir_all(root.join(key))
}

/// What the system is told of app `a`: its Start menu entry (Windows) or desktop entry (Linux,
/// Phai OS), starting Phai Browser with `--app KEY` in this profile, removed from Settings > Apps
/// by `--uninstall-app KEY` (phai-ui's programs, the lowest layer).
pub fn entry(a: &App) -> Option<phai_ui::programs::Entry> {
    let exe = std::env::current_exe().ok()?;
    let mut lead = Vec::new();
    let profile = crate::places::profile();
    if !profile.is_empty() {
        lead = vec!["--profile".to_string(), profile];
    }
    let with = |what: &str| lead.iter().cloned().chain([what.to_string(), a.key.clone()]).collect::<Vec<_>>();
    let host = a.manifest.start_url.host_str().unwrap_or_default().to_string();
    let icon = folder().join(&a.key).join(if cfg!(windows) { "icon.ico" } else { "icon.png" });
    Some(phai_ui::programs::Entry {
        id: format!("Phai.WebApp.{}", a.key),
        name: a.entry_name.clone(),
        about: format!("{} ({host})", a.manifest.description.clone().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| a.manifest.title())),
        exe,
        args: with("--app"),
        icon,
        uninstall: Some(with("--uninstall-app")),
        publisher: host,
    })
}

/// App `a` given to the system: its icon as the system takes it (an .ico of 16 to 256 on
/// Windows), then its entry.
pub fn to_system(a: &App) -> Result<(), String> {
    let e = entry(a).ok_or("this program's own file is not known")?;
    if cfg!(windows) {
        let Some(i) = &a.icon else { return Err("no icon".into()) };
        let pics: Vec<phai_icon::draw::Image> = [16usize, 24, 32, 48, 64, 128, 256].iter().map(|&n| phai_icon::draw::Image { width: n, height: n, rgba: i.square(n as u32) }).collect();
        std::fs::write(&e.icon, phai_icon::ico::encode(&pics)).map_err(|err| format!("{}: {err}", e.icon.display()))?;
    }
    phai_ui::programs::add(&e).map(|_| ())
}

/// The apps whose entries start another program file than this one (Phai Browser moved or
/// installed again elsewhere): their entries made again, pointing here. Cheap when none changed (a
/// read of each app.json), so done as the browser starts.
pub fn follow_exe() {
    let Ok(me) = std::env::current_exe() else { return };
    let me = me.to_string_lossy().into_owned();
    for a in installed() {
        if a.exe.is_empty() || a.exe.eq_ignore_ascii_case(&me) {
            continue;
        }
        if to_system(&a).is_ok() {
            let file = folder().join(&a.key).join("app.json");
            if let Some(mut kept) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
                kept["exe"] = serde_json::Value::String(me.clone());
                let part = file.with_extension("json.part");
                if std::fs::write(&part, serde_json::to_string_pretty(&kept).unwrap_or_default()).is_ok() {
                    let _ = std::fs::rename(&part, &file);
                }
            }
        }
    }
}

/// App `a` taken away: from the system first (its entry is named by the name it was given),
/// then from the profile.
pub fn uninstall(a: &App) -> Result<(), String> {
    if let Some(e) = entry(a) {
        phai_ui::programs::remove(&e)?;
    }
    remove(&a.key).map_err(|e| e.to_string())
}

/// CSS's display-mode for app `a`'s window (Servo's `dom_manifest_display_mode`): 1 minimal-ui,
/// 2 standalone, 3 fullscreen; `browser` is never installed, so it is shown standalone.
pub fn display_mode(a: &App) -> u8 {
    match a.manifest.shown_as() {
        phai_webapp::Display::MinimalUi => 1,
        phai_webapp::Display::Fullscreen => 3,
        _ => 2,
    }
}

/// The app installed whose scope holds `url` (the longest scope when several do).
pub fn owner_of<'a>(apps: &'a [App], url: &str) -> Option<&'a App> {
    let u = Url::parse(url).ok()?;
    apps.iter().filter(|a| a.manifest.owns(&u)).max_by_key(|a| a.manifest.scope.path().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(w: u32, h: u32, colour: png::ColorType, px: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(colour);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(px).unwrap();
        }
        out
    }

    #[test]
    fn icons_decode_and_shrink() {
        let rgb = png_of(2, 2, png::ColorType::Rgb, &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
        let i = decode_png(&rgb).unwrap();
        assert_eq!((i.w, i.h, i.rgba.len()), (2, 2, 16));
        assert_eq!(&i.rgba[..4], &[255, 0, 0, 255]);
        let grey = decode_png(&png_of(1, 1, png::ColorType::GrayscaleAlpha, &[100, 50])).unwrap();
        assert_eq!(grey.rgba, vec![100, 100, 100, 50]);
        assert!(decode_png(b"not a png").is_none());
        assert!(decode_png(&rgb[..rgb.len() / 2]).is_none(), "cut short");
        // 4 x 2 red over clear, shrunk to 2: centred, the clear half below
        let mut px = vec![0u8; 4 * 2 * 4];
        for p in px.chunks_exact_mut(4).take(4) {
            p.copy_from_slice(&[255, 0, 0, 255]);
        }
        let img = decode_png(&png_of(4, 2, png::ColorType::Rgba, &px)).unwrap();
        let s = img.square(2);
        assert_eq!(s.len(), 16);
        assert_eq!(&s[..4], &[255, 0, 0, 127], "a red row and a clear row averaged (255 / 2, down), red kept red");
        let big = img.square(40);
        assert_eq!(big.len(), 40 * 40 * 4);
        assert_eq!(big[3], 0, "the top row above the picture is clear");
        assert_eq!(&big[(10 * 40 * 4)..(10 * 40 * 4 + 4)], &[255, 0, 0, 255]);
    }

    #[test]
    fn apps_are_kept_found_and_taken_away() {
        let dir = std::env::temp_dir().join(format!("phai-webapps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let doc = Url::parse("https://shop.example/app/index.html").unwrap();
        let man = Url::parse("https://shop.example/app/m.json").unwrap();
        let text = r#"{"name":"ร้าน","display":"standalone","icons":[{"src":"i.png","sizes":"192x192"}]}"#;
        let manifest = phai_webapp::process(text, &man, &doc);
        let icon = decode_png(&png_of(1, 1, png::ColorType::Rgba, &[1, 2, 3, 4]));
        let found = Found { document: doc.clone(), manifest_url: man, text: text.into(), manifest, why: None, icon };
        assert!(installed_in(&dir).is_empty());
        let app = install_in(&dir, &found, "  ร้านของฉัน ").unwrap();
        assert_eq!(app.key, key_of(&Url::parse("https://shop.example/app/index.html").unwrap()));
        assert_eq!(app.manifest.title(), "ร้านของฉัน", "the name given");
        assert_eq!(app.icon.as_ref().map(|i| i.rgba.clone()), Some(vec![1, 2, 3, 4]));
        let again = install_in(&dir, &found, "ร้าน").unwrap();
        assert_eq!(again.key, app.key, "the same id: the same app");
        assert_eq!(again.entry_name, "ร้าน", "its own old name is no clash");
        // another app of the same name: its own entry name
        let doc2 = Url::parse("https://other.example/").unwrap();
        let m2 = phai_webapp::process(text, &Url::parse("https://other.example/m.json").unwrap(), &doc2);
        let other = Found { document: doc2, manifest_url: Url::parse("https://other.example/m.json").unwrap(), text: text.into(), manifest: m2, why: None, icon: None };
        let b = install_in(&dir, &other, "ร้าน").unwrap();
        assert_eq!(b.entry_name, "ร้าน (other.example)");
        remove_in(&dir, &b.key).unwrap();
        let all = installed_in(&dir);
        assert_eq!(all.len(), 1);
        assert!(owner_of(&all, "https://shop.example/app/cart").is_some());
        assert!(owner_of(&all, "https://shop.example/other").is_none());
        assert!(owner_of(&all, "not a url").is_none());
        assert!(read_in(&dir, "../../etc").is_none() && read_in(&dir, "zzzzzzzzzzzzzzzz").is_none(), "only keys");
        remove_in(&dir, &app.key).unwrap();
        remove_in(&dir, &app.key).unwrap();
        assert!(installed_in(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
