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
    let row = |label: String, body: String| format!("<div class=\"row item\"><span>{}</span><div class=\"seg\">{body}</div></div>", escape(&label));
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
    // the sections, each a card, with their names in the column on the left (Chrome's settings)
    let sections: Vec<(&str, String, Vec<String>)> = vec![
        ("appearance", w("หน้าตา", "Appearance"), vec![row(w("ธีม", "Theme"), theme), row(w("ภาษา", "Language"), lang), row(w("ซูมหน้าเว็บ", "Page zoom"), zoom)]),
        ("startup", w("เมื่อเปิดโปรแกรม", "On start-up"), vec![row(w("เปิด", "Open"), start), row(w("หน้าที่ตั้งไว้", "The page I choose"), field("home", &get("home"), &save))]),
        ("search", w("ค้นหาและดาวน์โหลด", "Search and downloads"), vec![
            row(w("เครื่องมือค้นหาในช่องที่อยู่", "Search engine in the address box"), search),
            row(w("เก็บไฟล์ที่ดาวน์โหลดไว้ที่", "Save downloads in"), field("download_dir", &crate::download::folder().to_string_lossy(), &save)),
        ]),
        ("you", w("คุณและโปรไฟล์", "You and profiles"), vec![
            row(w("แถบที่คั่นหน้า", "Bookmarks bar"), choice("bookmarks_bar", &get("bookmarks_bar"), &[("1", "แสดง", "Show"), ("0", "ไม่แสดง", "Don't show")])),
            row(w("ที่คั่นหน้าจาก Chrome", "Bookmarks from Chrome"), format!("<a href=\"page-settings.html?do=import_chrome\">{}</a>", escape(&w("นำเข้า", "Import")))),
            row(
                format!("{} ({})", w("รหัสผ่านที่บันทึกไว้", "Saved passwords"), crate::passwords::load(&folder()).len()),
                format!("<a href=\"page-settings.html?do=forget_passwords\">{}</a>", escape(&w("ลบทั้งหมด", "Delete all"))),
            ),
            row(w("โปรไฟล์นี้", "This profile"), format!("<span class=\"plain\">{}</span><a href=\"page-settings.html?do=profiles\">{}</a>", escape(&profile_name(&profile())), escape(&w("โปรไฟล์ทั้งหมด", "All profiles")))),
            row(w("หน้าเลือกโปรไฟล์ตอนเปิด", "Profile picker on start-up"), picker),
        ]),
        ("files", w("ชนิดไฟล์", "Kinds of file"), {
            let mut v = vec![kinds];
            v.push(row(
                w("แต่ละชนิดเปิดด้วยโปรแกรมใด เลือกเองได้ใน Windows", "Windows lets you choose what opens each kind"),
                format!("<a href=\"page-settings.html?do=default_apps\">{}</a>", escape(&w("ตั้งเป็นโปรแกรมหลัก…", "Make it the default…"))),
            ));
            v
        }),
        ("sites", w("การอนุญาตของเว็บไซต์", "Site permissions"), site_rows(en)),
        ("safety", w("เว็บไซต์อันตราย", "Dangerous sites"), safety_rows(en)),
        ("privacy", w("ความเป็นส่วนตัว", "Privacy"), vec![row(w("ประวัติ, cookie และข้อมูลเว็บ", "History, cookies and site data"), format!("<a href=\"page-settings.html?do=clear\">{}</a>", escape(&w("ล้างข้อมูลการท่องเว็บ…", "Delete browsing data…"))))]),
        ("developers", w("สำหรับนักพัฒนา", "For developers"), vec![row(w("เซิร์ฟเวอร์ devtools (127.0.0.1:7000; มีผลเมื่อเปิดโปรแกรมใหม่)", "Devtools server (127.0.0.1:7000; from the next start)"), choice("devtools", &get("devtools"), &[("1", "เปิด", "On"), ("0", "ปิด", "Off")]))]),
        ("about", w("เกี่ยวกับ Phai Browser", "About Phai Browser"), vec![row(format!("Phai Browser {version}"), format!("<a href=\"page-settings.html?do=update\">{}</a>", escape(&w("ตรวจหารุ่นใหม่", "Check for updates"))))]),
    ];
    let nav: Vec<(String, String, &str, bool)> = sections
        .iter()
        .map(|(id, name, _)| (format!("#{id}"), name.clone(), section_icon(id), false))
        .collect();
    let main: String = sections
        .iter()
        .map(|(id, name, rows)| format!("<section class=\"card\" id=\"{id}\"><h2>{}</h2>{}</section>", escape(name), rows.join("")))
        .collect();
    shell(en, &w("การตั้งค่า", "Settings"), Some(&w("ค้นหาการตั้งค่า", "Search settings")), &nav, &main)
}

/// The settings' rows of what sites may use (permissions.rs): each site's decisions, each to
/// turn or take back, and one to take back all.
/// The lists of sites known to harm (safelist.rs): how many, from which files, where to put more.
fn safety_rows(en: bool) -> Vec<String> {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let (count, files) = crate::safelist::counts();
    let read_again = format!("<a href=\"page-settings.html?do=safelist\">{}</a>", escape(&w("อ่านรายชื่อใหม่", "Read the lists again")));
    let mut rows = vec![format!(
        "<div class=\"row item\"><span>{}</span><div class=\"seg\">{read_again}</div></div>",
        escape(&if en { format!("{count} sites from {} lists, checked on this computer", files.iter().filter(|f| f.1 > 0).count()) } else { format!("{count} เว็บ จาก {} รายชื่อ ตรวจในเครื่องนี้ ไม่ส่งไปถามที่ใด", files.iter().filter(|f| f.1 > 0).count()) })
    )];
    // the lists the browser fetches itself: whose, when last fetched, fetched again daily
    let fetch_now = format!("<a href=\"page-settings.html?do=safelist_fetch\">{}</a>", escape(&w("ดาวน์โหลดตอนนี้", "Download now")));
    for feed in crate::safelist::FEEDS {
        let (file, when) = crate::safelist::fetched(feed);
        let n = files.iter().find(|f| f.0 == file).map(|f| f.1).unwrap_or(0);
        let date = when.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| thai_time(d.as_secs() + THAI_HOURS * 3600)).unwrap_or_else(|| w("ยังไม่ได้ดาวน์โหลด", "not downloaded yet"));
        let words = if en { format!("{} - {n} sites, {date}, fetched again each day", feed.source) } else { format!("{} - {n} เว็บ, {date}, ดาวน์โหลดใหม่ทุกวัน", feed.source) };
        rows.push(format!("<div class=\"row item\"><span>{}</span><div class=\"seg\">{fetch_now}</div></div>", escape(&words)));
    }
    let left = crate::safelist::left_out_count();
    if left > 0 {
        rows.push(format!(
            "<div class=\"row item\"><span>{}</span></div>",
            escape(&if en { format!("{left} names of big services and shared platforms (such as docs.google.com) left out of the downloaded lists, so they are never blocked whole") } else { format!("ไม่นับ {left} ชื่อที่เป็นบริการใหญ่หรือแพลตฟอร์มที่หลายคนใช้ร่วมกัน (เช่น docs.google.com) จากรายชื่อที่ดาวน์โหลด จึงไม่ถูกบล็อกทั้งบริการ") })
        ));
    }
    let fetched: Vec<PathBuf> = crate::safelist::FEEDS.iter().map(|f| crate::safelist::fetched(f).0).collect();
    for (file, n) in files.iter().filter(|f| f.1 > 0 && !fetched.contains(&f.0)) {
        rows.push(format!("<div class=\"row item\"><span>{}</span><span>{}</span></div>", escape(&file.display().to_string()), escape(&format!("{n} {}", w("เว็บ", "sites")))));
    }
    let folder = folder().join("blocked");
    rows.push(format!(
        "<div class=\"row item\"><span>{}</span></div>",
        escape(&if en { format!("Add a list: a .txt file, one site a line, in {}", folder.display()) } else { format!("เพิ่มรายชื่อ: ไฟล์ .txt หนึ่งเว็บต่อบรรทัด วางไว้ที่ {}", folder.display()) })
    ));
    rows
}

fn site_rows(en: bool) -> Vec<String> {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let all = crate::permissions::all();
    if all.is_empty() {
        return vec![format!("<div class=\"row item\"><span>{}</span></div>", escape(&w("ยังไม่มีเว็บไซต์ใดขอใช้กล้อง ไมโครโฟน ตำแหน่ง หรือการแจ้งเตือน", "No site has asked for the camera, microphone, location or notifications yet")))];
    }
    let mut rows: Vec<String> = all
        .iter()
        .map(|k| {
            let link = |act: &str, words: String, on: bool| format!("<a{} href=\"page-settings.html?perm={}\">{}</a>", if on { " class=\"on\"" } else { "" }, url_escape(&format!("{} {} {act}", k.origin, k.feature)), escape(&words));
            let label = format!("{} · {}", crate::permissions::host(&k.origin), crate::permissions::name(&k.feature, en));
            format!(
                "<div class=\"row item\"><span>{}</span><div class=\"seg\">{}{}{}</div></div>",
                escape(&label),
                link("allow", w("อนุญาต", "Allow"), k.allow),
                link("block", w("ไม่อนุญาต", "Block"), !k.allow),
                link("forget", w("ลบ", "Remove"), false)
            )
        })
        .collect();
    rows.push(format!("<div class=\"row item\"><span>{}</span><div class=\"seg\"><a href=\"page-settings.html?perm={}\">{}</a></div></div>", escape(&w("ทุกเว็บไซต์", "Every site")), url_escape(" * forget"), escape(&w("ลบทั้งหมด", "Remove all"))));
    rows
}

/// The icon of a section of the settings, from the shell's set.
fn section_icon(id: &str) -> &'static str {
    match id {
        "appearance" => ICON_PALETTE,
        "startup" => ICON_POWER,
        "search" => ICON_SEARCH,
        "you" => ICON_PERSON,
        "files" => ICON_FILE,
        "privacy" | "sites" | "safety" => ICON_SHIELD,
        "developers" => ICON_CODE,
        _ => ICON_INFO,
    }
}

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

/// Which of the browser's own lists a page shows.
#[derive(Clone, Copy, PartialEq)]
pub enum List {
    History,
    Bookmarks,
    Downloads,
}

/// The browser's own lists (Chrome's chrome://history, bookmarks, downloads): the shell with its
/// search box and the column of pages on the left; the history in cards by day, newest first,
/// each address once a day; each row with its site's icon, title, address and time.
pub fn list_page(en: bool, which: List, places: &[Place], most: usize) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let (title, search, empty) = match which {
        List::History => (w("ประวัติ", "History"), w("ค้นหาประวัติ", "Search history"), w("ยังไม่มีประวัติ", "No history yet")),
        List::Bookmarks => (w("ที่คั่นหน้า", "Bookmarks"), w("ค้นหาที่คั่นหน้า", "Search bookmarks"), w("ยังไม่มีที่คั่นหน้า: กด ☆ บนหน้าที่อยากเก็บไว้", "No bookmarks yet: press ☆ on a page to keep it")),
        List::Downloads => (w("ดาวน์โหลด", "Downloads"), w("ค้นหาไฟล์ที่ดาวน์โหลด", "Search downloads"), w("ยังไม่มีไฟล์ที่ดาวน์โหลด", "No downloads yet")),
    };
    let today = (now() + THAI_HOURS * 3600) / 86400;
    let mut cards: Vec<(String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut count = 0;
    for p in places.iter().rev() {
        if count >= most {
            break;
        }
        let local = p.when + THAI_HOURS * 3600;
        let day = local / 86400;
        // the history: each address once a day; the others: each once
        let key = if which == List::History { format!("{day}\t{}", p.url) } else { p.url.clone() };
        if !seen.insert(key) {
            continue;
        }
        count += 1;
        let heading = match which {
            List::History if day == today => format!("{} · {}", w("วันนี้", "Today"), thai_date(local)),
            List::History if day + 1 == today => format!("{} · {}", w("เมื่อวาน", "Yesterday"), thai_date(local)),
            List::History => thai_date(local),
            _ => String::new(),
        };
        let name = if p.title.trim().is_empty() { crate::page::readable(&p.url) } else { p.title.clone() };
        let when = match which {
            List::History => format!("{:02}.{:02}", local % 86400 / 3600, local % 3600 / 60),
            _ => thai_date(local),
        };
        let row = format!(
            "<a class=\"item\" href=\"{}\">{}<span class=\"t\"><b>{}</b><small>{}</small></span><span class=\"time\">{}</span></a>",
            escape(&p.url),
            icon_html(&p.url),
            escape(&name),
            escape(&short_address(&p.url)),
            when
        );
        match cards.last_mut() {
            Some((h, rows)) if *h == heading => rows.push_str(&row),
            _ => cards.push((heading, row)),
        }
    }
    let main = if cards.is_empty() {
        format!("<section class=\"card\"><p class=\"none\">{}</p></section>", escape(&empty))
    } else {
        cards
            .iter()
            .map(|(h, rows)| {
                let h = if h.is_empty() { String::new() } else { format!("<h2>{}</h2>", escape(h)) };
                format!("<section class=\"card\">{h}{rows}</section>")
            })
            .collect()
    };
    let here = match which {
        List::History => "history",
        List::Bookmarks => "bookmarks",
        List::Downloads => "downloads",
    };
    let nav: Vec<(String, String, &str, bool)> = [
        ("history", w("ประวัติ", "History"), ICON_HISTORY),
        ("bookmarks", w("ที่คั่นหน้า", "Bookmarks"), ICON_BOOKMARK),
        ("downloads", w("ดาวน์โหลด", "Downloads"), ICON_DOWNLOAD),
        ("settings", w("การตั้งค่า", "Settings"), ICON_SETTINGS),
    ]
    .into_iter()
    .map(|(id, name, icon)| (format!("page-nav.html?open={id}"), name, icon, id == here))
    .collect();
    shell(en, &title, Some(&search), &nav, &main)
}

/// A date as Thai people write it: day, month, Buddhist year.
fn thai_date(local_secs: u64) -> String {
    let t = thai_time(local_secs);
    t.rsplit_once(' ').map(|(d, _)| d.to_string()).unwrap_or(t)
}

/// An address as a row shows it: the host and path, without the scheme and `www.`.
fn short_address(url: &str) -> String {
    let r = crate::page::readable(url);
    let r = r.strip_prefix("https://").or_else(|| r.strip_prefix("http://")).unwrap_or(&r).to_string();
    r.strip_prefix("www.").map(str::to_string).unwrap_or(r)
}

/// The frame of Phai Browser's own pages, as Chrome's own pages are in 2026: a bar with the
/// logo, the page's name and a round search box that filters the rows as one types; a column of
/// pages (or sections) on the left, the one shown lit; the contents in rounded cards. In the
/// theme chosen (light, dark, Phai's emerald).
fn shell(en: bool, title: &str, search: Option<&str>, nav: &[(String, String, &str, bool)], main: &str) -> String {
    ensure_logo();
    let theme = setting("theme").unwrap_or_default();
    let search = search
        .map(|hint| format!("<label class=\"search\">{}<input placeholder=\"{}\" oninput=\"filter(this.value)\" autofocus></label>", svg(ICON_SEARCH), escape(hint)))
        .unwrap_or_default();
    let nav: String = nav
        .iter()
        .map(|(href, name, icon, on)| format!("<a{} href=\"{}\">{}<span>{}</span></a>", if *on { " class=\"on\"" } else { "" }, escape(href), svg(icon), escape(name)))
        .collect();
    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{t}</title><link rel=\"icon\" href=\"icons/phai.png\"><style>{STYLE}</style></head>\
<body class=\"{theme}\"><header><img class=\"logo\" src=\"icons/phai.png\" alt=\"\"><h1>{t}</h1>{search}</header>\
<div class=\"wrap\"><nav>{nav}</nav><main>{main}</main></div>{FILTER}</body></html>\n",
        lang = if en { "en" } else { "th" },
        t = escape(title),
        theme = escape(&theme),
    )
}

/// An icon of the shell's set (Material-style paths on a 24-unit box) as inline SVG.
fn svg(path: &str) -> String {
    format!("<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path fill-rule=\"evenodd\" d=\"{path}\"/></svg>")
}

const ICON_SEARCH: &str = "M9.5 3a6.5 6.5 0 0 1 5.2 10.4l5.5 5.5-1.4 1.4-5.5-5.5A6.5 6.5 0 1 1 9.5 3zm0 2a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z";
const ICON_HISTORY: &str = "M13 3a9 9 0 0 0-9 9H1l4 4 4-4H6a7 7 0 1 1 2.1 5l-1.4 1.4A9 9 0 1 0 13 3zm-1 5v5l4.3 2.5.7-1.2-3.5-2.1V8z";
const ICON_BOOKMARK: &str = "M17 3H7a2 2 0 0 0-2 2v16l7-3 7 3V5a2 2 0 0 0-2-2zm0 15-5-2.2L7 18V5h10z";
const ICON_DOWNLOAD: &str = "M5 20h14v-2H5zm7-3 5-5h-3V4h-4v8H7z";
const ICON_SETTINGS: &str = "M19.1 12.9a7 7 0 0 0 0-1.9l2.1-1.6-2-3.4-2.4 1a7 7 0 0 0-1.6-1L14.9 3h-3.8l-.4 2.1a7 7 0 0 0-1.6 1l-2.4-1-2 3.4 2.1 1.6a7 7 0 0 0 0 1.9l-2.1 1.6 2 3.4 2.4-1a7 7 0 0 0 1.6 1l.4 2.1h3.8l.4-2.1a7 7 0 0 0 1.6-1l2.4 1 2-3.4zM12 15.5a3.5 3.5 0 1 1 0-7 3.5 3.5 0 0 1 0 7z";
const ICON_PALETTE: &str = "M12 3a9 9 0 0 0 0 18c.8 0 1.5-.7 1.5-1.5 0-.4-.2-.7-.4-1a1.5 1.5 0 0 1 1.1-2.5H16a5 5 0 0 0 5-5c0-4.4-4-8-9-8zm-5.5 9a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm3-4a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm5 0a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm3 4a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3z";
const ICON_POWER: &str = "M13 3h-2v10h2zm4.8 2.2-1.4 1.4A7 7 0 1 1 7.6 6.6L6.2 5.2A9 9 0 1 0 17.8 5.2z";
const ICON_PERSON: &str = "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm0 2c-2.7 0-8 1.3-8 4v2h16v-2c0-2.7-5.3-4-8-4z";
const ICON_FILE: &str = "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zm4 18H6V4h7v5h5z";
const ICON_SHIELD: &str = "M12 2 4 5v6c0 5 3.4 9.7 8 11 4.6-1.3 8-6 8-11V5zm0 18c-3.5-1.2-6-4.9-6-9V6.3l6-2.2 6 2.2V11c0 4.1-2.5 7.8-6 9z";
const ICON_CODE: &str = "M9.4 16.6 4.8 12l4.6-4.6L8 6l-6 6 6 6zm5.2 0 4.6-4.6-4.6-4.6L16 6l6 6-6 6z";
const ICON_INFO: &str = "M11 7h2v2h-2zm0 4h2v6h-2zm1-9a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16z";
const ICON_MORE: &str = "M12 8a2 2 0 1 0 0-4 2 2 0 0 0 0 4zm0 2a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm0 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z";
const ICON_ADD: &str = "M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6z";

/// The search box's filter: rows whose words do not hold what is typed are hidden, and cards left
/// with none.
const FILTER: &str = "<script>function filter(q){q=q.toLowerCase();var cards=document.querySelectorAll('.card');for(var i=0;i<cards.length;i++){var rows=cards[i].querySelectorAll('.item'),left=0;for(var j=0;j<rows.length;j++){var on=rows[j].textContent.toLowerCase().indexOf(q)>=0;rows[j].style.display=on?'':'none';if(on)left++}cards[i].style.display=(rows.length&&!left)?'none':''}}</script>";

/// The look of Phai Browser's own pages: Chrome's of 2026 (Material 3: round search box,
/// pill-shaped lit row in the column, cards with soft shadows, 14 px words), in Phai's emerald,
/// with dark and emerald themes.
const STYLE: &str = ":root{--bg:#f7f9f8;--surface:#fff;--text:#1d2320;--muted:#5d6a64;--line:#e5ebe8;--accent:#08775a;--soft:#d6f2e5;--hover:#edf2ef;--field:#eaf0ed;--shadow:0 1px 2px rgba(0,0,0,.06),0 1px 3px 1px rgba(0,0,0,.05)}\
body.dark{--bg:#1c1f1e;--surface:#262a28;--text:#e5e9e7;--muted:#a2ada8;--line:#353a38;--accent:#6fdcae;--soft:#1f4537;--hover:#2f3432;--field:#2f3432;--shadow:none}\
body.phai{--bg:#0e271f;--surface:#133126;--text:#e8f5ef;--muted:#9cc5b4;--line:#204638;--accent:#71e6b6;--soft:#1c5342;--hover:#1a3e31;--field:#1a3e31;--shadow:none}\
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:14px 'Noto Sans Thai','Segoe UI',sans-serif}a{color:inherit;text-decoration:none}\
header{display:flex;align-items:center;gap:14px;height:64px;padding:0 20px}.logo{width:28px;height:28px}header h1{font-size:20px;font-weight:400;margin:0;width:222px}\
.search{flex:1;max-width:720px;display:flex;align-items:center;gap:12px;height:46px;padding:0 18px;border-radius:23px;background:var(--field);color:var(--muted)}\
.search svg{width:20px;height:20px;fill:currentColor;flex-shrink:0}.search input{flex:1;min-width:0;border:0;background:transparent;font:inherit;font-size:15px;color:var(--text);outline:0}\
.wrap{display:flex;align-items:flex-start}nav{width:276px;flex-shrink:0;padding:4px 12px 24px;position:sticky;top:0}\
nav a{display:flex;align-items:center;gap:16px;height:44px;padding:0 18px;border-radius:22px;margin-bottom:2px}nav a:hover{background:var(--hover)}\
nav a.on{background:var(--soft);color:var(--accent);font-weight:500}nav svg{width:20px;height:20px;fill:currentColor;flex-shrink:0}\
main{flex:1;min-width:0;max-width:880px;padding:4px 24px 48px}.card{background:var(--surface);border-radius:16px;box-shadow:var(--shadow);margin:0 0 16px;padding:6px 0;overflow:hidden}\
.card h2{font-size:15px;font-weight:500;margin:0;padding:14px 24px 8px}.item{display:flex;align-items:center;gap:16px;min-height:52px;padding:8px 24px}a.item:hover{background:var(--hover)}\
.fav{width:16px;height:16px;flex-shrink:0;border-radius:3px}.letter{display:inline-flex;align-items:center;justify-content:center;background:var(--soft);color:var(--accent);font-size:10px;font-weight:600}\
.t{flex:1;min-width:0}.t b{display:block;font-weight:400;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}\
.t small{display:block;color:var(--muted);font-size:12px;margin-top:1px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.time{color:var(--muted);font-size:12px;flex-shrink:0}\
.none{color:var(--muted);text-align:center;padding:36px 16px}.row{justify-content:space-between;border-top:1px solid var(--line)}.card h2+.row{border-top:0}\
.seg{display:flex;align-items:center;gap:8px;flex-wrap:wrap;justify-content:flex-end}.seg a,.seg button{padding:7px 16px;border-radius:18px;border:1px solid var(--line);font:inherit;font-size:13px;color:var(--text);background:transparent}\
.seg a:hover{background:var(--hover)}.seg a.on{background:var(--soft);border-color:var(--soft);color:var(--accent);font-weight:500}.seg .plain{color:var(--muted)}\
.seg form{display:flex;gap:8px}.seg input{font:inherit;font-size:13px;padding:7px 14px;border:1px solid var(--line);border-radius:18px;width:320px;background:var(--surface);color:var(--text)}\
.seg button{background:var(--accent);border-color:var(--accent);color:var(--surface)}p{line-height:1.7}";

/// The site icon of an address in a row: its icon as kept (`icons/<host>.png`), or the host's
/// first letter in a small square.
fn icon_html(url: &str) -> String {
    match host_of(url) {
        Some(h) if icon_dir().join(format!("{h}.png")).is_file() => format!("<img class=\"fav\" src=\"icons/{}.png\" alt=\"\">", escape(&h)),
        Some(h) => format!("<span class=\"fav letter\">{}</span>", escape(&h.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default())),
        None => format!("<span class=\"fav letter\">{}</span>", if url.starts_with("file:") { "F" } else { "·" }),
    }
}

/// The folder of the site icons kept (`icons/` beside the history).
pub fn icon_dir() -> PathBuf {
    folder().join("icons")
}

/// An address's host, without `www.`, as icons are kept by.
fn host_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    let h = u.host_str()?;
    Some(h.strip_prefix("www.").unwrap_or(h).to_string())
}

/// Keeps a site's icon (16 x 16 R G B A, as the tabs have it) for its host: as R G B A for the
/// bookmarks bar and the tabs, and as PNG for the browser's own pages.
pub fn keep_icon(url: &str, rgba16: &[u8]) {
    if rgba16.len() != 16 * 16 * 4 {
        return;
    }
    let Some(h) = host_of(url) else { return };
    let dir = icon_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{h}.rgba")), rgba16);
    let img = phai_icon::draw::Image { width: 16, height: 16, rgba: rgba16.to_vec() };
    let _ = std::fs::write(dir.join(format!("{h}.png")), phai_icon::png::encode(&img));
}

/// A site's icon as kept (16 x 16 R G B A), empty when none.
pub fn icon_of(url: &str) -> Vec<u8> {
    host_of(url)
        .and_then(|h| std::fs::read(icon_dir().join(format!("{h}.rgba"))).ok())
        .filter(|v| v.len() == 16 * 16 * 4)
        .unwrap_or_default()
}

/// Phai Browser's own icon for its own pages (`icons/phai.png`, 32 pixels), drawn once from the
/// logo by Phai Studio's phai-icon.
fn ensure_logo() {
    let file = icon_dir().join("phai.png");
    if file.is_file() {
        return;
    }
    let svg = include_str!("../../../assets/phai-browser-logo.svg");
    if let Ok(logo) = phai_icon::read(svg, phai_icon::Kind::Logo) {
        let _ = std::fs::create_dir_all(icon_dir());
        let _ = std::fs::write(file, phai_icon::png::encode(&phai_icon::draw::draw(&logo, 32, 32, (0, 0, 0))));
    }
}

/// The shortcuts of the new tab page (`shortcuts.txt`); until the person changes them, the sites
/// most visited (as Chrome's "most visited sites"), at most 10.
pub fn shortcuts() -> Vec<Place> {
    let file = folder().join("shortcuts.txt");
    if file.is_file() {
        return read(&file);
    }
    let mut counts: std::collections::HashMap<String, (usize, Place)> = std::collections::HashMap::new();
    for p in read(&folder().join("history.txt")) {
        if !p.url.starts_with("http") {
            continue;
        }
        let Some(h) = host_of(&p.url) else { continue };
        let e = counts.entry(h).or_insert((0, p.clone()));
        e.0 += 1;
        e.1 = p;
    }
    let mut v: Vec<(usize, Place)> = counts.into_values().collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.when.cmp(&a.1.when)));
    v.into_iter().take(8).map(|(_, mut p)| {
        // a site's shortcut goes to its front page
        if let Ok(mut u) = url::Url::parse(&p.url) {
            u.set_path("/");
            u.set_query(None);
            u.set_fragment(None);
            p.url = u.to_string();
        }
        p
    }).collect()
}

/// Changes the shortcuts: added, edited (from one address to a name and address) or removed;
/// from then on they are the person's own list.
pub fn change_shortcuts(add: Option<(&str, &str)>, edit: Option<(&str, &str, &str)>, remove: Option<&str>) {
    let mut list = shortcuts();
    let fix = |u: &str| {
        let u = u.trim();
        if u.contains("://") { u.to_string() } else { format!("https://{u}") }
    };
    if let Some((name, url)) = add {
        if !url.trim().is_empty() && list.len() < 10 {
            let url = fix(url);
            list.retain(|p| p.url != url);
            list.push(Place { when: now(), url, title: name.trim().to_string() });
        }
    }
    if let Some((from, name, url)) = edit {
        if let Some(p) = list.iter_mut().find(|p| p.url == from) {
            p.title = name.trim().to_string();
            if !url.trim().is_empty() {
                p.url = fix(url);
            }
        }
    }
    if let Some(url) = remove {
        list.retain(|p| p.url != url);
    }
    let _ = std::fs::create_dir_all(folder());
    let _ = std::fs::write(folder().join("shortcuts.txt"), list.iter().map(line).collect::<String>());
}

/// The new tab page (Chrome's): the logo, a round box to search or type an address, and the
/// shortcuts, each a tile with its site's icon; one to add more; each with ⋮ to edit or remove it.
pub fn newtab_page(en: bool) -> String {
    ensure_logo();
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let theme = setting("theme").unwrap_or_default();
    let list = shortcuts();
    let mut tiles: String = list
        .iter()
        .map(|p| {
            let name = if p.title.trim().is_empty() { host_of(&p.url).unwrap_or_else(|| p.url.clone()) } else { p.title.clone() };
            let icon = match host_of(&p.url) {
                Some(h) if icon_dir().join(format!("{h}.png")).is_file() => format!("<img src=\"icons/{}.png\" alt=\"\">", escape(&h)),
                Some(h) => format!("<span class=\"letter\">{}</span>", escape(&h.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default())),
                None => "<span class=\"letter\">·</span>".into(),
            };
            format!(
                "<div class=\"tile\"><a class=\"go\" href=\"{u}\"><span class=\"ic\">{icon}</span><span class=\"nm\">{n}</span></a>\
<button class=\"more\" title=\"{more}\" onclick=\"edit(this,'{ju}','{jn}')\">{dots}</button></div>",
                u = escape(&p.url),
                n = escape(&name),
                ju = escape(&js(&p.url)),
                jn = escape(&js(&name)),
                more = escape(&w("แก้ไขหรือนำออก", "Edit or remove")),
                dots = svg(ICON_MORE),
            )
        })
        .collect();
    if list.len() < 10 {
        tiles.push_str(&format!(
            "<div class=\"tile\"><a class=\"go\" href=\"#\" onclick=\"edit(null,'','');return false\"><span class=\"ic add\">{}</span><span class=\"nm\">{}</span></a></div>",
            svg(ICON_ADD),
            escape(&w("เพิ่มทางลัด", "Add shortcut"))
        ));
    }
    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{t}</title><link rel=\"icon\" href=\"icons/phai.png\"><style>{STYLE}{NEWTAB_STYLE}</style></head>\
<body class=\"{theme}\"><div class=\"nt\"><img class=\"big\" src=\"icons/phai.png\" alt=\"\"><h1>Phai</h1>\
<form class=\"search\" onsubmit=\"location.href='page-nav.html?go='+encodeURIComponent(this.q.value);return false\">{sicon}<input name=\"q\" placeholder=\"{hint}\" autofocus></form>\
<div class=\"tiles\">{tiles}</div></div>\
<div class=\"dlg\" id=\"dlg\"><form onsubmit=\"save();return false\"><h2 id=\"dt\">{addt}</h2><label>{namew}<input id=\"dn\"></label><label>{urlw}<input id=\"du\"></label>\
<div class=\"acts\"><button type=\"button\" class=\"ghost\" id=\"drm\" onclick=\"rm()\">{rmw}</button><span></span><button type=\"button\" class=\"ghost\" onclick=\"closeDlg()\">{cancel}</button><button>{done}</button></div></form></div>\
<script>var from='';function edit(b,u,n){{from=u;document.getElementById('dt').textContent=u?'{editt}':'{addt}';document.getElementById('dn').value=n;document.getElementById('du').value=u;\
document.getElementById('drm').style.visibility=u?'visible':'hidden';document.getElementById('dlg').className='dlg open';document.getElementById('dn').focus()}}\
function closeDlg(){{document.getElementById('dlg').className='dlg'}}function q(s){{return encodeURIComponent(s)}}\
function save(){{var n=document.getElementById('dn').value,u=document.getElementById('du').value;location.href=from?'page-nav.html?edit='+q(from)+'&name='+q(n)+'&url='+q(u):'page-nav.html?add='+q(u)+'&name='+q(n)}}\
function rm(){{location.href='page-nav.html?remove='+q(from)}}</script></body></html>\n",
        lang = if en { "en" } else { "th" },
        t = escape(&w("แท็บใหม่", "New tab")),
        theme = escape(&theme),
        sicon = svg(ICON_SEARCH),
        hint = escape(&w("ค้นหาหรือพิมพ์ที่อยู่เว็บ", "Search or type a web address")),
        addt = escape(&js(&w("เพิ่มทางลัด", "Add shortcut"))),
        editt = escape(&js(&w("แก้ไขทางลัด", "Edit shortcut"))),
        namew = escape(&w("ชื่อ", "Name")),
        urlw = escape(&w("URL", "URL")),
        rmw = escape(&w("นำออก", "Remove")),
        cancel = escape(&w("ยกเลิก", "Cancel")),
        done = escape(&w("เสร็จ", "Done")),
    )
}

/// Words put in a JavaScript string between single quotes.
fn js(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

const NEWTAB_STYLE: &str = ".nt{display:flex;flex-direction:column;align-items:center;padding-top:14vh}.nt .big{width:72px;height:72px}.nt h1{font-size:30px;font-weight:400;margin:10px 0 26px;letter-spacing:.5px}\
.nt .search{width:584px;max-width:90vw;flex:none;height:48px;border-radius:24px;background:var(--surface);box-shadow:0 1px 6px rgba(32,33,36,.18);color:var(--muted)}body.dark .nt .search,body.phai .nt .search{background:var(--field);box-shadow:none}\
.tiles{display:flex;flex-wrap:wrap;justify-content:center;width:600px;max-width:94vw;margin-top:34px}.tile{position:relative;width:112px;height:112px;border-radius:8px}.tile:hover{background:var(--hover)}\
.go{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:10px;width:100%;height:100%;padding:0 8px}\
.ic{display:flex;align-items:center;justify-content:center;width:48px;height:48px;border-radius:24px;background:var(--field)}.ic img{width:24px;height:24px}\
.ic .letter{width:24px;height:24px;border-radius:12px;font-size:13px}.ic.add svg{width:24px;height:24px;fill:var(--text)}\
.nm{font-size:13px;max-width:100%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}\
.more{position:absolute;top:2px;right:2px;width:28px;height:28px;border:0;border-radius:14px;background:transparent;display:none;padding:4px}.tile:hover .more{display:block}.more:hover{background:var(--line)}\
.more svg{width:20px;height:20px;fill:var(--muted)}\
.dlg{display:none;position:fixed;left:0;top:0;right:0;bottom:0;background:rgba(0,0,0,.32);align-items:center;justify-content:center}.dlg.open{display:flex}\
.dlg form{width:340px;background:var(--surface);border-radius:12px;padding:20px 24px;box-shadow:0 4px 18px rgba(0,0,0,.25)}.dlg h2{font-size:18px;font-weight:400;margin:0 0 16px}\
.dlg label{display:block;font-size:12px;color:var(--muted);margin-bottom:14px}.dlg input{display:block;width:100%;margin-top:6px;font:inherit;font-size:14px;padding:9px 12px;border:1px solid var(--line);border-radius:8px;background:var(--surface);color:var(--text)}\
.acts{display:flex;align-items:center;gap:8px}.acts span{flex:1}.acts button{font:inherit;font-size:13px;padding:8px 18px;border-radius:18px;border:0;background:var(--accent);color:var(--surface)}\
.acts .ghost{background:transparent;color:var(--accent);border:1px solid var(--line)}";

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
    let main = format!(
        "<section class=\"card\"><div class=\"item\"><img class=\"fav\" style=\"width:40px;height:40px\" src=\"icons/phai.png\" alt=\"\"><span class=\"t\"><b>Phai Browser {v}</b>\
<small>เปลือกของไผ่ (Rust ออกแบบด้วย Phai Studio) บนเครื่องยนต์ Servo (Rust, MPL 2.0)</small><small>Monrak Net · วิทยาทาน ใช้ เรียน และต่อยอดได้ฟรี</small></span></div></section>",
        v = escape(version)
    );
    shell(false, "เกี่ยวกับ Phai Browser", None, &[], &main)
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

/// The page a tab shows when its page failed (its process ended or it broke; Chrome's "Aw,
/// Snap!"): what happened, that the other tabs go on, a button to load it again, and what Servo
/// said under "details". One page for every tab: the address and the reason are in its query
/// (`?u=...&r=...`), put in by its script as text, never as HTML; the button goes only to a web
/// page or a file.
pub fn crashed_page(en: bool) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{STYLE}{CRASHED_STYLE}</style></head><body><div class=\"cr\"><div class=\"face\">:(</div><h1>{t}</h1><p class=\"sub\">{sub}</p><p class=\"at\" id=\"at\"></p><p><a class=\"btn\" id=\"again\" hidden>{again}</a></p><details><summary>{more}</summary><pre id=\"why\"></pre></details></div><script>(function(){{var q=new URLSearchParams(location.search),u=q.get('u')||'',r=q.get('r')||'';document.getElementById('at').textContent=u;document.getElementById('why').textContent=r;if(/^(https?|file):/i.test(u)){{var a=document.getElementById('again');a.href=u;a.hidden=false}}}})()</script></body></html>
",
        lang = if en { "en" } else { "th" },
        t = escape(&w("หน้านี้หยุดทำงาน", "This page stopped working")),
        sub = escape(&w("เกิดปัญหาระหว่างแสดงหน้าเว็บนี้ แท็บอื่นยังทำงานตามปกติ ลองโหลดใหม่อีกครั้ง", "Something went wrong while showing this page. Your other tabs are fine. Try loading it again.")),
        again = escape(&w("โหลดใหม่", "Reload")),
        more = escape(&w("รายละเอียด", "Details")),
    )
}

const CRASHED_STYLE: &str = ".cr{max-width:560px;margin:14vh auto 0;padding:0 20px}.face{font-size:40px;color:#08775a;margin-bottom:14px}.cr h1{font-size:22px;font-weight:500;margin:0 0 8px}.sub{color:#5d6a64;font-size:14px;margin:0 0 6px}.at{color:#5d6a64;font-size:12px;word-break:break-all;margin:0 0 20px}.btn{display:inline-block;background:#08775a;color:#fff;border-radius:16px;padding:7px 18px;font-size:13px;text-decoration:none}.btn:hover{background:#06604a}details{margin-top:26px;font-size:12px;color:#5d6a64}pre{white-space:pre-wrap;word-break:break-all;background:#eaf0ed;border-radius:6px;padding:8px}";

/// The page a tab shows instead of a site known to harm (safelist.rs; Chrome's red "Dangerous
/// site"): what it is, a button back to safety, and under "details" a way on for one who knows.
/// One page for every tab: the address and the site are in its query (`?u=...&s=...`), put in as
/// text; going on goes only to a web address, through the browser (`?go_on=`), which lets that
/// site through until the window closes.
pub fn blocked_page(en: bool) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{STYLE}{CRASHED_STYLE}{BLOCKED_STYLE}</style></head><body class=\"danger\"><div class=\"cr\"><div class=\"face\">⚠</div><h1 id=\"t\">{t}</h1><p class=\"sub\" id=\"sub\">{sub}</p><template id=\"soft\"><b>{t2}</b><i>{sub2}</i></template><p class=\"at\" id=\"at\"></p><p><a class=\"btn\" href=\"?back=1\">{back}</a></p><details><summary>{more}</summary><p>{why}</p><p><a id=\"on\" class=\"on\" data-soft=\"{on2}\" hidden>{on}</a></p></details></div><script>(function(){{var q=new URLSearchParams(location.search),u=q.get('u')||'',s=q.get('s')||'';document.getElementById('at').textContent=u;if(/^(https?|wss?):/i.test(u)){{var a=document.getElementById('on');a.href='?go_on='+encodeURIComponent(u)+'&s='+encodeURIComponent(s);a.hidden=false;if(q.get('k')==='soft'){{var f=document.getElementById('soft').content;document.getElementById('t').textContent=document.title=f.querySelector('b').textContent;document.getElementById('sub').textContent=f.querySelector('i').textContent;document.body.className='caution';a.textContent=a.dataset.soft;document.querySelector('.cr').insertBefore(a,document.querySelector('details'))}}}}}})()</script></body></html>
",
        lang = if en { "en" } else { "th" },
        t = escape(&w("เว็บไซต์นี้อันตราย", "Dangerous site")),
        sub = escape(&w("เว็บไซต์นี้อยู่ในรายชื่อเว็บที่หลอกลวง แพร่ไวรัส หรือขโมยข้อมูล Phai Browser จึงไม่เปิดให้", "This site is on a list of sites that deceive, spread malware or steal information, so Phai Browser did not open it.")),
        back = escape(&w("กลับไปที่ปลอดภัย", "Back to safety")),
        more = escape(&w("รายละเอียด", "Details")),
        why = escape(&w("รายชื่อนี้เก็บไว้ในเครื่องนี้ (ดูได้ในการตั้งค่า) ไม่มีการส่งเว็บที่คุณเปิดไปถามที่ใด", "The list is kept on this computer (see Settings); the sites you visit are not sent anywhere to be checked.")),
        on = escape(&w("ไปที่เว็บนี้ต่อ (ไม่แนะนำ)", "Visit this site anyway (not recommended)")),
        // a public body's own site broken into (safelist::soft): a warning to pass at once
        t2 = escape(&w("เว็บไซต์นี้อาจถูกเจาะ", "This site may have been broken into")),
        sub2 = escape(&w("เว็บนี้เป็นของหน่วยงานจริง แต่มีรายงานว่ามีหน้าหลอกลวงฝากอยู่ ถ้าเข้าต่อ อย่ากรอกรหัสผ่าน เลขบัตร หรือข้อมูลส่วนตัว", "This is a real organisation's site, but pages that deceive were reported on it. If you go on, do not type passwords, card numbers or personal details.")),
        on2 = escape(&w("ไปต่ออย่างระวัง", "Go on carefully")),
    )
}

const BLOCKED_STYLE: &str = "body.caution{background:#fdf6e3}.caution .face{color:#a15c00}.caution .on{display:inline-block;margin:0 0 12px;font-size:13px;color:#a15c00}body.danger{background:#fbeeee}.danger .face{color:#b3261e}.danger .btn{background:#b3261e}.danger .btn:hover{background:#8c1d18}.on{color:#b3261e;font-size:12px}";

/// The warning page's address for a tab sent to `url`, listed as `site`.
pub fn blocked_address(en: bool, url: &str, site: &str) -> Option<url::Url> {
    let page = write_page("blocked", &blocked_page(en)).ok()?;
    Some(blocked_words(page, url, site))
}

/// The warning page's address with what it shows: where the tab was going, the listed site, and
/// `k=soft` for a public body's site.
fn blocked_words(mut u: url::Url, url: &str, site: &str) -> url::Url {
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    u.query_pairs_mut().append_pair("u", &cut(url, 2000)).append_pair("s", &cut(site, 300));
    if crate::safelist::soft(site) {
        u.query_pairs_mut().append_pair("k", "soft");
    }
    u
}

/// The crash page's address for a tab that was at `url`, Servo having said `why`.
pub fn crashed_address(en: bool, url: &str, why: &str) -> Option<url::Url> {
    let mut u = write_page("crashed", &crashed_page(en)).ok()?;
    // a long address or reason cut, so the query stays small
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    u.query_pairs_mut().append_pair("u", &cut(url, 2000)).append_pair("r", &cut(why, 300));
    Some(u)
}

/// Whether `url` is the crash page (so a tab already there is not sent to it again).
pub fn is_crashed_page(url: &str) -> bool {
    url.contains("/page-crashed.html")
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
    fn the_crash_page_is_thai_and_takes_its_words_as_text() {
        let th = crashed_page(false);
        assert!(th.contains("หน้านี้หยุดทำงาน") && th.contains("โหลดใหม่") && th.contains("lang=\"th\""));
        let en = crashed_page(true);
        assert!(en.contains("This page stopped working") && en.contains("lang=\"en\""));
        // what came from the page is put in as text, and the button goes only to the web or a file
        assert!(th.contains("textContent=u") && th.contains("textContent=r") && !th.contains("innerHTML"));
        assert!(th.contains("/^(https?|file):/i"));
        assert!(is_crashed_page("file:///C:/x/page-crashed.html?u=a"));
        assert!(!is_crashed_page("https://example.com/"));
    }

    #[test]
    fn the_warning_page_is_thai_and_takes_its_words_as_text() {
        let th = blocked_page(false);
        assert!(th.contains("เว็บไซต์นี้อันตราย") && th.contains("กลับไปที่ปลอดภัย") && th.contains("lang=\"th\""));
        assert!(blocked_page(true).contains("Dangerous site"));
        assert!(th.contains("textContent=u") && !th.contains("innerHTML"));
        // the way on only to a web address, and only through the browser
        assert!(th.contains("/^(https?|wss?):/i") && th.contains("'?go_on='+encodeURIComponent(u)"));
        // a public body's site broken into: its own words, set as text
        assert!(th.contains("เว็บไซต์นี้อาจถูกเจาะ") && th.contains("ไปต่ออย่างระวัง") && th.contains("q.get('k')==='soft'"));
        let page = url::Url::parse("file:///C:/p/page-blocked.html").unwrap();
        assert!(blocked_words(page.clone(), "https://banann.go.th/x", "banann.go.th").query().is_some_and(|q| q.ends_with("k=soft")));
        assert!(!blocked_words(page, "https://bad.example/", "bad.example").as_str().contains("k=soft"));
    }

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
        let html = list_page(false, List::Bookmarks, &places, 100);
        let a = html.find("A again").unwrap();
        let b = html.find("<b>B</b>").unwrap();
        assert!(a < b, "newest first");
        assert_eq!(html.matches("href=\"https://a/\"").count(), 1, "each address once");
        assert!(html.contains("https://b/?x=1&amp;y=&lt;2&gt;"), "escaped");
        assert!(list_page(false, List::Bookmarks, &[], 100).contains("ยังไม่มีที่คั่นหน้า"));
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

    /// Writes the browser's own pages into `PHAI_BROWSER_HOME` from its history and bookmarks,
    /// to look at them (`cargo test --release -p phai-browser own_pages_to_look_at -- --ignored`).
    #[test]
    #[ignore]
    fn own_pages_to_look_at() {
        let dir = folder();
        let _ = write_page("history", &list_page(false, List::History, &read(&dir.join("history.txt")), 1000));
        let _ = write_page("bookmarks", &list_page(false, List::Bookmarks, &read(&dir.join("bookmarks.txt")), 1000));
        let _ = write_page("newtab", &newtab_page(false));
        let get = |k: &str| setting(k).unwrap_or_default();
        let _ = write_page("settings", &settings_page(false, &get, "0.0"));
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
