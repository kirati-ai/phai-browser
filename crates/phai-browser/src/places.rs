//! Where the person has been and what they kept: history and bookmarks, each a plain text file in
//! their home (`~/.local/share/phai-browser/history.txt`, `bookmarks.txt`), one place a line:
//! `seconds<TAB>address<TAB>title`. Phai Browser's own pages (ประวัติ, ที่คั่นหน้า) are Thai HTML
//! made from them and drawn by Servo, so their links open as any link does.

use std::path::{Path, PathBuf};

/// One place: when (seconds since 1970), its address, its title.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub when: u64,
    pub url: String,
    pub title: String,
}

/// Phai Browser's own folder: `$HOME/.local/share/phai-browser` (USERPROFILE on Windows); the
/// first profile's files are here, the others' in `profiles/<name>`.
pub fn base() -> PathBuf {
    // a test's own folder, so a test never touches the person's history, logins or settings
    if let Some(d) = std::env::var_os("PHAI_BROWSER_HOME") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    home.join(".local/share/phai-browser")
}

/// The profile this window is in ("" the first one), as Chrome's profiles: each its own
/// history, bookmarks, settings, logins (set once, as the program starts).
static PROFILE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Uses profile `name` ("" the first) from now on.
pub fn use_profile(name: &str) {
    let _ = PROFILE.set(name.trim().to_string());
}

/// The profile this window is in ("" the first).
pub fn profile() -> String {
    PROFILE.get().cloned().unwrap_or_default()
}

/// The folder the files are in: the profile's.
pub fn folder() -> PathBuf {
    match profile().as_str() {
        "" => base(),
        name => base().join("profiles").join(name),
    }
}

/// Every profile: the first ("") and those made since, by name.
pub fn profiles() -> Vec<String> {
    let mut v = vec![String::new()];
    let mut more: Vec<String> = std::fs::read_dir(base().join("profiles")).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    more.sort();
    v.extend(more);
    v
}

/// A profile's name for people: its own, or (the first) the person's name on this computer.
pub fn profile_name(name: &str) -> String {
    if name.is_empty() {
        std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "หลัก".into())
    } else {
        name.to_string()
    }
}

/// A name for a new profile: letters, digits, spaces, `-` and `_` (Thai too), no more than 40.
pub fn clean_profile_name(s: &str) -> Option<String> {
    let t: String = s.trim().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') || ('\u{0E00}'..='\u{0E7F}').contains(c)).take(40).collect();
    let t = t.trim().to_string();
    (!t.is_empty() && t != "." && t != "..").then_some(t)
}

/// A setting kept for every profile (`base/settings.txt`): the profile picker's.
pub fn global_setting(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(base().join("settings.txt")).ok()?;
    text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == name).map(|(_, v)| v.trim().to_string()))
}

/// The settings page (Chrome's chrome://settings): each choice a link or a small form back to
/// this page with `?key=value`, which the browser takes instead of loading (page.rs).
pub fn settings_page(en: bool, get: &dyn Fn(&str) -> String, version: &str) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let choice = |key: &str, now: &str, opts: &[(&str, &str, &str)]| -> String {
        opts.iter()
            .map(|(v, th, e)| {
                let on = if *v == now { " class=\"on\"" } else { "" };
                format!("<a{on} href=\"page-settings.html?{key}={v}\">{}</a>", escape(&w(th, e)))
            })
            .collect::<Vec<_>>()
            .join("")
    };
    let row = |label: String, body: String| format!("<div class=\"row\"><span>{}</span><div>{body}</div></div>", escape(&label));
    let theme = choice("theme", &get("theme"), &[("light", "สว่าง", "Light"), ("dark", "มืด", "Dark"), ("phai", "มรกต", "Phai")]);
    let lang = choice("lang", &get("lang"), &[("th", "ไทย", "ไทย"), ("en", "English", "English")]);
    let start = choice("start", &get("start"), &[("blank", "หน้าว่าง", "A blank page"), ("restore", "หน้าที่เปิดค้างไว้", "Where I left off"), ("home", "หน้าที่ตั้งไว้", "A page I choose")]);
    let search = choice("search", &get("search"), &[("none", "ไม่ใช้", "None"), ("duckduckgo", "DuckDuckGo", "DuckDuckGo"), ("google", "Google", "Google"), ("bing", "Bing", "Bing")]);
    let zoom = choice("zoom", &get("zoom"), &[("0.9", "90%", "90%"), ("1", "100%", "100%"), ("1.1", "110%", "110%"), ("1.25", "125%", "125%")]);
    let picker = choice("picker", &global_setting("picker").unwrap_or_else(|| "1".into()), &[("1", "แสดง", "Show"), ("0", "ไม่แสดง", "Don't show")]);
    let field = |key: &str, now: &str, ok: &str| format!("<form action=\"page-settings.html\" onsubmit=\"location.href=this.getAttribute('action')+'?'+Array.prototype.map.call(this.querySelectorAll('input[name]'),function(i){{return encodeURIComponent(i.name)+'='+encodeURIComponent(i.value)}}).join('&');return false\"><input name=\"{key}\" value=\"{}\"><button>{}</button></form>", escape(now), escape(ok));
    let save = w("บันทึก", "Save");
    // each kind of file: offered in Windows (Default apps, "Open with") or not
    let offered = offered_kinds();
    let kinds = crate::kinds::KINDS
        .iter()
        .map(|(ext, th, e, _)| {
            let on = offered.iter().any(|o| o == ext);
            let link = |v: u8, label: String| format!("<a{} href=\"page-settings.html?kind={ext}:{v}\">{}</a>", if on == (v == 1) { " class=\"on\"" } else { "" }, escape(&label));
            row(format!(".{ext}  {}", w(th, e)), link(1, w("เปิดได้", "Offered")) + &link(0, w("ไม่", "No")))
        })
        .collect::<Vec<_>>()
        .join("
");
    let body = [
        format!("<h2>{}</h2>", escape(&w("หน้าตา", "Appearance"))),
        row(w("ธีม", "Theme"), theme),
        row(w("ภาษา", "Language"), lang),
        row(w("ซูมหน้าเว็บ", "Page zoom"), zoom),
        format!("<h2>{}</h2>", escape(&w("เมื่อเปิดโปรแกรม", "On start-up"))),
        row(w("เปิด", "Open"), start),
        row(w("หน้าที่ตั้งไว้", "The page I choose"), field("home", &get("home"), &save)),
        format!("<h2>{}</h2>", escape(&w("ค้นหาและดาวน์โหลด", "Search and downloads"))),
        row(w("เครื่องมือค้นหาในช่องที่อยู่", "Search engine in the address box"), search),
        row(w("เก็บไฟล์ที่ดาวน์โหลดไว้ที่", "Save downloads in"), field("download_dir", &crate::download::folder().to_string_lossy(), &save)),
        format!("<h2>{}</h2>", escape(&w("คุณและโปรไฟล์", "You and profiles"))),
        row(w("แถบที่คั่นหน้า", "Bookmarks bar"), choice("bookmarks_bar", &get("bookmarks_bar"), &[("1", "แสดง", "Show"), ("0", "ไม่แสดง", "Don't show")])),
        row(w("ที่คั่นหน้าจาก Chrome", "Bookmarks from Chrome"), format!("<a href=\"page-settings.html?do=import_chrome\">{}</a>", escape(&w("นำเข้า", "Import")))),
        row(
            format!("{} ({})", w("รหัสผ่านที่บันทึกไว้", "Saved passwords"), crate::passwords::load(&folder()).len()),
            format!("<a href=\"page-settings.html?do=forget_passwords\">{}</a>", escape(&w("ลบทั้งหมด", "Delete all"))),
        ),
        row(w("โปรไฟล์นี้", "This profile"), format!("<b>{}</b> <a href=\"page-settings.html?do=profiles\">{}</a>", escape(&profile_name(&profile())), escape(&w("โปรไฟล์ทั้งหมด", "All profiles")))),
        row(w("หน้าเลือกโปรไฟล์ตอนเปิด", "Profile picker on start-up"), picker),
        format!("<h2>{}</h2>", escape(&w("ชนิดไฟล์ที่เปิดด้วย Phai Browser", "Files opened with Phai Browser"))),
        kinds,
        row(
            w("แต่ละชนิดเปิดด้วยโปรแกรมใด เลือกเองได้ใน Windows", "Windows lets you choose what opens each kind"),
            format!("<a href=\"page-settings.html?do=default_apps\">{}</a>", escape(&w("ตั้งเป็นโปรแกรมหลัก…", "Make it the default…"))),
        ),
        format!("<h2>{}</h2>", escape(&w("สำหรับนักพัฒนา", "For developers"))),
        row(w("เซิร์ฟเวอร์ devtools (127.0.0.1:7000, ใช้กับ DevTools ของ Firefox; มีผลเมื่อเปิดโปรแกรมใหม่)", "Devtools server (127.0.0.1:7000, for Firefox's DevTools; from the next start)"), choice("devtools", &get("devtools"), &[("1", "เปิด", "On"), ("0", "ปิด", "Off")])),
        format!("<h2>{}</h2>", escape(&w("ความเป็นส่วนตัว", "Privacy"))),
        row(w("ประวัติ, cookie และข้อมูลเว็บ", "History, cookies and site data"), format!("<a href=\"page-settings.html?do=clear\">{}</a>", escape(&w("ล้างข้อมูลการท่องเว็บ…", "Delete browsing data…")))),
        format!("<h2>{}</h2>", escape(&w("เกี่ยวกับ Phai Browser", "About Phai Browser"))),
        row(format!("Phai Browser {version}"), format!("<a href=\"page-settings.html?do=update\">{}</a>", escape(&w("ตรวจหารุ่นใหม่", "Check for updates")))),
    ]
    .join("\n");
    format!(
        "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{STYLE}{SETTINGS_STYLE}</style></head><body><h1>{t}</h1><div class=\"card\">{body}</div></body></html>\n",
        t = escape(&w("การตั้งค่า", "Settings"))
    )
}

const SETTINGS_STYLE: &str = ".card{background:#fff;border-radius:10px;box-shadow:0 1px 3px rgba(0,0,0,.12);padding:4px 20px 14px}\
h2{font-size:14px;font-weight:600;color:#056e4d;margin:18px 0 6px}.row{display:flex;align-items:center;justify-content:space-between;padding:9px 0;border-bottom:1px solid #eef1ef;font-size:13px}\
.row:last-child{border-bottom:0}.row a{display:inline-block;margin-left:6px;padding:4px 12px;border:1px solid #d5ddd9;border-radius:14px;color:#1f2924;font-size:13px}\
.row a.on{background:#059669;border-color:#059669;color:#fff}input{font:13px sans-serif;padding:4px 8px;border:1px solid #d5ddd9;border-radius:6px;width:300px}\
button{font:13px sans-serif;margin-left:6px;padding:4px 12px;border:0;border-radius:14px;background:#059669;color:#fff}";

/// The profile picker (Chrome's "Who's using Chrome?"): a card for each profile, one to add, a
/// guest window, and whether it shows as the program starts.
pub fn profiles_page(en: bool) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let cards: String = profiles()
        .iter()
        .map(|p| {
            let name = profile_name(p);
            let first: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            let href = if p.is_empty() { "page-profiles.html?use=.".to_string() } else { format!("page-profiles.html?use={}", url_escape(p)) };
            format!("<a class=\"p\" href=\"{href}\"><span class=\"av\">{}</span><span>{}</span></a>", escape(&first), escape(&name))
        })
        .collect();
    let picker_on = global_setting("picker").as_deref() != Some("0");
    format!(
        "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{STYLE}{PROFILES_STYLE}</style></head><body>\
<h1 class=\"big\">{t}</h1><p class=\"sub\">{sub}</p><div class=\"ps\">{cards}\
<form class=\"p add\" action=\"page-profiles.html\" onsubmit=\"location.href=this.getAttribute('action')+'?'+Array.prototype.map.call(this.querySelectorAll('input[name]'),function(i){{return encodeURIComponent(i.name)+'='+encodeURIComponent(i.value)}}).join('&');return false\"><span class=\"av\">+</span><input name=\"add\" placeholder=\"{addh}\"><button>{add}</button></form></div>\
<p class=\"foot\"><a href=\"page-profiles.html?guest=1\">{guest}</a> · <a href=\"page-profiles.html?picker={pk}\">{pkw}</a></p></body></html>\n",
        t = escape(&w("ใครกำลังใช้ Phai Browser", "Who's using Phai Browser?")),
        sub = escape(&w("แต่ละโปรไฟล์มีบุ๊กมาร์ก ประวัติ การล็อกอิน และการตั้งค่าแยกกัน แยกงานกับเรื่องส่วนตัว หรือแบ่งให้คนในบ้าน", "Each profile keeps its own bookmarks, history, sign-ins and settings: for work and home, or for each person.")),
        addh = escape(&w("ชื่อโปรไฟล์ใหม่", "New profile's name")),
        add = escape(&w("เพิ่ม", "Add")),
        guest = escape(&w("โหมดผู้เยี่ยมชม", "Guest mode")),
        pk = if picker_on { "0" } else { "1" },
        pkw = escape(&if picker_on { w("แสดงหน้านี้ตอนเปิด: เปิดอยู่ (กดเพื่อปิด)", "Show on start-up: on (click to turn off)") } else { w("แสดงหน้านี้ตอนเปิด: ปิดอยู่ (กดเพื่อเปิด)", "Show on start-up: off (click to turn on)") }),
    )
}

const PROFILES_STYLE: &str = "body{max-width:none;text-align:center;padding-top:70px}.big{font-size:26px;font-weight:500}.sub{color:#5c6c64;max-width:560px;margin:8px auto 30px;font-size:14px}\
.ps{display:flex;gap:18px;justify-content:center;flex-wrap:wrap}.p{display:flex;flex-direction:column;align-items:center;gap:12px;width:190px;padding:22px 10px;background:#fff;border-radius:12px;box-shadow:0 1px 3px rgba(0,0,0,.12);color:#1f2924;font-size:14px}\
.av{width:84px;height:84px;border-radius:50%;background:#d1fae5;color:#056e4d;font-size:36px;line-height:84px}.add{border:1px dashed #b9c6bf;box-shadow:none;background:none}\
.add .av{background:#eef1ef;color:#5c6c64}.add input{width:150px;font:13px sans-serif;padding:4px;border:1px solid #d5ddd9;border-radius:6px}.add button{font:13px sans-serif;padding:4px 14px;border:0;border-radius:14px;background:#059669;color:#fff}\
.foot{margin-top:40px;font-size:13px}";

/// Words for a URL's query (Thai and spaces escaped).
fn url_escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A line of the file: tabs and line ends in a title become spaces.
pub fn line(p: &Place) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!("{}\t{}\t{}\n", p.when, clean(&p.url), clean(&p.title))
}

/// The places in a file's text, oldest first; lines that are not places are passed over.
pub fn parse(text: &str) -> Vec<Place> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let when = f.next()?.parse().ok()?;
            let url = f.next()?.to_string();
            (!url.is_empty()).then(|| Place { when, url, title: f.next().unwrap_or("").to_string() })
        })
        .collect()
}

/// The places of `file`, read now (none when it is not there).
pub fn read(file: &Path) -> Vec<Place> {
    parse(&std::fs::read_to_string(file).unwrap_or_default())
}

/// Adds a place to `file` (the folder made when it is not there).
pub fn add(file: &Path, url: &str, title: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    f.write_all(line(&Place { when: now(), url: url.to_string(), title: title.to_string() }).as_bytes())
}

/// Takes every line of `url` out of `file` (a bookmark taken away); the others stay.
pub fn remove(file: &Path, url: &str) -> std::io::Result<()> {
    let kept: String = read(file).iter().filter(|p| p.url != url).map(line).collect();
    std::fs::write(file, kept)
}

/// Every bookmark in Chrome's profiles on this computer (`Bookmarks` of each profile under
/// `%LOCALAPPDATA%\Google\Chrome\User Data`): the bookmarks bar's first, in their order, then the
/// others'; each address once. Folders are walked; their names are not kept.
pub fn chrome_bookmarks() -> Vec<(String, String)> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return Vec::new() };
    let data = PathBuf::from(local).join("Google").join("Chrome").join("User Data");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&data).into_iter().flatten().flatten().map(|e| e.path().join("Bookmarks")).filter(|p| p.is_file()).collect();
    files.sort();
    let mut out: Vec<(String, String)> = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        out.extend(chrome_bookmarks_of(&text));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|(u, _)| seen.insert(u.clone()));
    out
}

/// The bookmarks in one of Chrome's `Bookmarks` files (JSON): (address, name), the bar's first.
pub fn chrome_bookmarks_of(json: &str) -> Vec<(String, String)> {
    fn walk(v: &serde_json::Value, out: &mut Vec<(String, String)>) {
        match v["type"].as_str() {
            Some("url") => {
                if let Some(u) = v["url"].as_str().filter(|u| u.starts_with("http")) {
                    out.push((u.to_string(), v["name"].as_str().unwrap_or("").to_string()));
                }
            }
            _ => {
                for c in v["children"].as_array().into_iter().flatten() {
                    walk(c, out);
                }
            }
        }
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let mut out = Vec::new();
    for root in ["bookmark_bar", "other", "synced"] {
        walk(&v["roots"][root], &mut out);
    }
    out
}

/// Whether an address is worth remembering: web pages and files, not Phai Browser's own pages.
pub fn worth_keeping(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:")) && !url.contains("/phai-browser/page-")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Thailand's hours ahead of UTC: the times on the pages are Thai time.
pub const THAI_HOURS: u64 = 7;

/// A date and time as Thai people write it: day month(Thai) Buddhist year, hours.minutes (UTC).
pub fn thai_time(secs: u64) -> String {
    const MONTHS: [&str; 12] = ["ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค."];
    // days since 1970 to a civil date (Howard Hinnant's days_from_civil, inverted)
    let days = (secs / 86400) as i64;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let t = secs % 86400;
    format!("{d} {} {} {:02}.{:02}", MONTHS[(m - 1) as usize], y + 543, t / 3600, t % 3600 / 60)
}

/// A page listing `places`, newest first, each address once, at most `most`.
pub fn page(title: &str, places: &[Place], most: usize, empty: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut rows = String::new();
    for p in places.iter().rev() {
        if rows.len() > 0 && seen.len() >= most {
            break;
        }
        if !seen.insert(p.url.clone()) {
            continue;
        }
        let name = if p.title.trim().is_empty() { &p.url } else { &p.title };
        rows.push_str(&format!(
            "<li><a href=\"{}\">{}</a><small>{} · {}</small></li>\n",
            escape(&p.url),
            escape(name),
            escape(&crate::page::readable(&p.url)),
            thai_time(p.when + THAI_HOURS * 3600)
        ));
    }
    if rows.is_empty() {
        rows = format!("<p class=\"none\">{}</p>", escape(empty));
    }
    format!(
        "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{STYLE}</style></head><body><h1>{t}</h1><ul>\n{rows}</ul></body></html>\n",
        t = escape(title)
    )
}

/// The look of Phai Browser's own pages: light and plain, as Chrome's own are.
const STYLE: &str = "body{font-family:'Noto Sans Thai','IBM Plex Sans Thai',sans-serif;background:#f6f8f7;color:#1f2924;margin:0;padding:28px 48px;max-width:860px}\
h1{font-weight:500;font-size:22px;margin:0 0 18px}ul{list-style:none;padding:0;margin:0;background:#fff;border-radius:10px;box-shadow:0 1px 3px rgba(0,0,0,.12)}\
li{padding:10px 16px;border-bottom:1px solid #eef1ef}li:last-child{border-bottom:0}\
a{color:#056e4d;text-decoration:none;font-size:15px}small{display:block;color:#5c6c64;font-size:12px;margin-top:2px;word-break:break-all}\
.none{color:#5c6c64;padding:16px}p{line-height:1.7}";

/// The files in `dir` (downloads), as places: newest last, each its file's address and name.
pub fn files(dir: &Path) -> Vec<Place> {
    let mut v: Vec<Place> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let when = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            let url = url::Url::from_file_path(e.path()).ok()?.to_string();
            Some(Place { when, url, title: e.file_name().to_string_lossy().into_owned() })
        })
        .collect();
    v.sort_by_key(|p| p.when);
    v
}

/// The page "เกี่ยวกับ Phai Browser".
pub fn about(version: &str) -> String {
    format!(
        "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><title>เกี่ยวกับ Phai Browser</title><style>{STYLE}</style></head><body>\
<h1>Phai Browser {v}</h1><p>เบราว์เซอร์ของไผ่: เปลือกของไผ่ (Rust ออกแบบด้วย Phai Studio) บนเครื่องยนต์ Servo (Rust, MPL 2.0)<br>\
Monrak Net · วิทยาทาน ใช้ เรียน และต่อยอดได้ฟรี</p></body></html>\n",
        v = escape(version)
    )
}

/// A setting kept in `settings.txt` beside the history (`name=value` a line), if set.
pub fn setting(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(folder().join("settings.txt")).ok()?;
    text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == name).map(|(_, v)| v.trim().to_string()))
}

/// Keeps a setting (the others in the file stay).
pub fn set_setting(name: &str, value: &str) -> std::io::Result<()> {
    let file = folder().join("settings.txt");
    std::fs::create_dir_all(folder())?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != name)).map(str::to_string).collect();
    lines.push(format!("{name}={value}"));
    std::fs::write(file, lines.join("\n") + "\n")
}

/// Writes a page of Phai Browser's own to the folder (`page-NAME.html`) and gives its address.
pub fn write_page(name: &str, html: &str) -> std::io::Result<url::Url> {
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("page-{name}.html"));
    std::fs::write(&file, html)?;
    url::Url::from_file_path(&file).map_err(|_| std::io::Error::other("no file address"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_go_to_a_file_and_come_back() {
        let dir = std::env::temp_dir().join(format!("phai-browser-places-{}", std::process::id()));
        let file = dir.join("history.txt");
        add(&file, "https://phai-erp.monrak.net/", "Phai ERP").unwrap();
        add(&file, "https://th.wikipedia.org/", "วิกิพีเดีย\tสารานุกรมเสรี").unwrap();
        let got = read(&file);
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].title, "วิกิพีเดีย สารานุกรมเสรี", "a tab in a title becomes a space");
        assert!(got[0].when > 1_700_000_000);
        remove(&file, "https://phai-erp.monrak.net/").unwrap();
        assert_eq!(read(&file).iter().map(|p| p.url.as_str()).collect::<Vec<_>>(), vec!["https://th.wikipedia.org/"], "a bookmark taken away, the other kept");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(parse("not a place\n12\thttps://a/\t\n"), vec![Place { when: 12, url: "https://a/".into(), title: String::new() }]);
    }

    #[test]
    fn the_page_lists_newest_first_each_once() {
        let p = |when, url: &str, title: &str| Place { when, url: url.into(), title: title.into() };
        let places = [p(1, "https://a/", "A"), p(2, "https://b/?x=1&y=<2>", "B"), p(3, "https://a/", "A again")];
        let html = page("ประวัติ", &places, 100, "ยังไม่มี");
        let a = html.find("A again").unwrap();
        let b = html.find(">B<").unwrap();
        assert!(a < b, "newest first");
        assert_eq!(html.matches("href=\"https://a/\"").count(), 1, "each address once");
        assert!(html.contains("https://b/?x=1&amp;y=&lt;2&gt;"), "escaped");
        assert!(page("ที่คั่นหน้า", &[], 100, "ยังไม่มีที่คั่นหน้า").contains("ยังไม่มีที่คั่นหน้า"));
        assert!(!worth_keeping("file:///home/x/.local/share/phai-browser/page-history.html") && worth_keeping("https://a/"));
    }

    #[test]
    fn chrome_s_bookmarks_are_read() {
        let json = r#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","name":"Phai ERP","url":"https://phai-erp.monrak.net/"},{"type":"folder","name":"Thai","children":[{"type":"url","name":"วิกิพีเดีย","url":"https://th.wikipedia.org/"}]}]},"other":{"type":"folder","children":[{"type":"url","name":"x","url":"chrome://settings"},{"type":"url","name":"Monrak","url":"https://monrak.net/"}]}}}"#;
        let got = chrome_bookmarks_of(json);
        assert_eq!(got.iter().map(|(u, _)| u.as_str()).collect::<Vec<_>>(), vec!["https://phai-erp.monrak.net/", "https://th.wikipedia.org/", "https://monrak.net/"], "the bar's first, folders walked, chrome:// left");
        assert_eq!(got[1].1, "วิกิพีเดีย");
        assert!(chrome_bookmarks_of("not json").is_empty());
    }

    #[test]
    fn times_are_written_the_thai_way() {
        assert_eq!(thai_time(0), "1 ม.ค. 2513 00.00");
        // 2026-12-04 07:30:00 UTC
        assert_eq!(thai_time(1_796_369_400), "4 ธ.ค. 2569 07.30");
        assert_eq!(thai_time(951_782_400), "29 ก.พ. 2543 00.00", "a leap day");
    }
}

/// Windows' key for Phai Browser as a browser (the setup writes it; the settings add to it).
#[cfg(windows)]
const CLIENT: &str = r"HKCU\Software\Clients\StartMenuInternet\Phai Browser";
#[cfg(windows)]
const PROG_ID: &str = "PhaiBrowserHTML";

/// Windows' own `reg.exe`, without a window: whether it did it, and what it said.
#[cfg(windows)]
fn reg(args: &[&str]) -> (bool, String) {
    use std::os::windows::process::CommandExt;
    match std::process::Command::new("reg.exe").args(args).creation_flags(0x0800_0000).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()),
        Err(_) => (false, String::new()),
    }
}

/// The kinds of file (endings, no dot) Phai Browser is offered for in Windows (Default apps,
/// "Open with"): chosen in the setup or the settings.
#[cfg(windows)]
pub fn offered_kinds() -> Vec<String> {
    let (_, out) = reg(&["query", &format!(r"{CLIENT}\Capabilities\FileAssociations")]);
    out.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let ext = w.next()?.strip_prefix('.')?.to_ascii_lowercase();
            (w.next() == Some("REG_SZ") && w.next() == Some(PROG_ID)).then_some(ext)
        })
        .filter(|e| e != "htm" && e != "html")
        .collect()
}

/// Phai Browser offered for files ending `.ext` in Windows, or no longer. When the setup has not
/// registered it (a build run from its folder), it is registered first, as this program.
#[cfg(windows)]
pub fn offer_kind(ext: &str, on: bool) -> bool {
    let caps = format!(r"{CLIENT}\Capabilities");
    let with = format!(r"HKCU\Software\Classes\.{ext}\OpenWithProgids");
    let ok = if on {
        if !reg(&["query", &caps]).0 {
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            let icon = format!("{exe},0");
            let open = format!("\"{exe}\" \"%1\"");
            let kind = format!(r"HKCU\Software\Classes\{PROG_ID}");
            for (key, name, value) in [
                (CLIENT.to_string(), "", "Phai Browser"),
                (caps.clone(), "ApplicationName", "Phai Browser"),
                (caps.clone(), "ApplicationDescription", "Phai Browser"),
                (caps.clone(), "ApplicationIcon", icon.as_str()),
                (r"HKCU\Software\RegisteredApplications".to_string(), "Phai Browser", caps.as_str()),
                (kind.clone(), "", "Phai Browser HTML Document"),
                (format!(r"{kind}\DefaultIcon"), "", icon.as_str()),
                (format!(r"{kind}\shell\open\command"), "", open.as_str()),
            ] {
                if name.is_empty() {
                    reg(&["add", &key, "/ve", "/d", value, "/f"]);
                } else {
                    reg(&["add", &key, "/v", name, "/d", value, "/f"]);
                }
            }
        }
        reg(&["add", &format!(r"{caps}\FileAssociations"), "/v", &format!(".{ext}"), "/d", PROG_ID, "/f"]).0 && reg(&["add", &with, "/v", PROG_ID, "/d", "", "/f"]).0
    } else {
        reg(&["delete", &format!(r"{caps}\FileAssociations"), "/v", &format!(".{ext}"), "/f"]);
        reg(&["delete", &with, "/v", PROG_ID, "/f"]);
        true
    };
    #[link(name = "shell32")]
    extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, a: *const std::ffi::c_void, b: *const std::ffi::c_void);
    }
    // SHCNE_ASSOCCHANGED: Explorer reads the kinds again
    unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) };
    ok
}

#[cfg(not(windows))]
pub fn offered_kinds() -> Vec<String> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn offer_kind(_ext: &str, _on: bool) -> bool {
    false
}
