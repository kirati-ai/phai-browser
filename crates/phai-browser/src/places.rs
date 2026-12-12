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
/// this page with `?key=value`, which the browser takes instead of loading (page.rs). Its look is
/// `pages/shell.html` and `pages/pages.css`; this gives only the words and the choices.
pub fn settings_page(en: bool, get: &dyn Fn(&str) -> String, version: &str) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let choice = |key: &str, now: &str, opts: &[(&str, &str, &str)]| -> Vec<Values> {
        opts.iter().map(|(v, th, e)| link(&format!("page-settings.html?{key}={v}"), &w(th, e), *v == now)).collect()
    };
    let row = |label: String, choices: Vec<Values>| Values::new().text("label", label).list("choices", choices);
    let field = |label: String, key: &str, now: &str| Values::new().text("label", label).text("field", key).text("value", now).list("choices", vec![]);
    let act = |label: String, href: &str, words: String| row(label, vec![link(href, &words, false)]);
    let theme = choice("theme", &get("theme"), &[("light", "สว่าง", "Light"), ("dark", "มืด", "Dark"), ("phai", "มรกต", "Phai"), ("system", "ตามระบบ", "System")]);
    let lang = choice("lang", &get("lang"), &[("th", "ไทย", "ไทย"), ("en", "English", "English")]);
    let start = choice("start", &get("start"), &[("blank", "หน้าว่าง", "A blank page"), ("restore", "หน้าที่เปิดค้างไว้", "Where I left off"), ("home", "หน้าที่ตั้งไว้", "A page I choose")]);
    let search = choice("search", &get("search"), &[("none", "ไม่ใช้", "None"), ("duckduckgo", "DuckDuckGo", "DuckDuckGo"), ("google", "Google", "Google"), ("bing", "Bing", "Bing")]);
    let zoom = choice("zoom", &get("zoom"), &[("0.9", "90%", "90%"), ("1", "100%", "100%"), ("1.1", "110%", "110%"), ("1.25", "125%", "125%")]);
    let picker = choice("picker", &global_setting("picker").unwrap_or_else(|| "1".into()), &[("1", "แสดง", "Show"), ("0", "ไม่แสดง", "Don't show")]);
    // each kind of file: offered in Windows (Default apps, "Open with") or not
    let offered = offered_kinds();
    let mut kinds: Vec<Values> = crate::kinds::KINDS
        .iter()
        .map(|(ext, th, e, _)| {
            let on = offered.iter().any(|o| o == ext);
            row(format!(".{ext}  {}", w(th, e)), vec![link(&format!("page-settings.html?kind={ext}:1"), &w("เปิดได้", "Offered"), on), link(&format!("page-settings.html?kind={ext}:0"), &w("ไม่", "No"), !on)])
        })
        .collect();
    kinds.push(act(w("แต่ละชนิดเปิดด้วยโปรแกรมใด เลือกเองได้ใน Windows", "Windows lets you choose what opens each kind"), "page-settings.html?do=default_apps", w("ตั้งเป็นโปรแกรมหลัก…", "Make it the default…")));
    // the sections, each a card, with their names in the column on the left (Chrome's settings)
    let sections: Vec<(&str, String, Vec<Values>)> = vec![
        ("appearance", w("หน้าตา", "Appearance"), vec![row(w("ธีม", "Theme"), theme), row(w("ภาษา", "Language"), lang), row(w("ซูมหน้าเว็บ", "Page zoom"), zoom)]),
        ("startup", w("เมื่อเปิดโปรแกรม", "On start-up"), vec![row(w("เปิด", "Open"), start), field(w("หน้าที่ตั้งไว้", "The page I choose"), "home", &get("home"))]),
        ("search", w("ค้นหาและดาวน์โหลด", "Search and downloads"), vec![
            row(w("เครื่องมือค้นหาในช่องที่อยู่", "Search engine in the address box"), search),
            field(w("เก็บไฟล์ที่ดาวน์โหลดไว้ที่", "Save downloads in"), "download_dir", &crate::download::folder().to_string_lossy()),
        ]),
        ("you", w("คุณและโปรไฟล์", "You and profiles"), vec![
            row(w("แถบที่คั่นหน้า", "Bookmarks bar"), choice("bookmarks_bar", &get("bookmarks_bar"), &[("1", "แสดง", "Show"), ("focus", "เมื่อชี้หรือคลิกช่อง url", "With the address box"), ("0", "ไม่แสดง", "Don't show")])),
            act(w("ที่คั่นหน้าจาก Chrome", "Bookmarks from Chrome"), "page-settings.html?do=import_chrome", w("นำเข้า", "Import")),
            act(format!("{} ({})", w("รหัสผ่านที่บันทึกไว้", "Saved passwords"), crate::passwords::load(&folder()).len()), "page-settings.html?do=forget_passwords", w("ลบทั้งหมด", "Delete all")),
            act(w("โปรไฟล์นี้", "This profile"), "page-settings.html?do=profiles", w("โปรไฟล์ทั้งหมด", "All profiles")).text("plain", profile_name(&profile())),
            row(w("หน้าเลือกโปรไฟล์ตอนเปิด", "Profile picker on start-up"), picker),
        ]),
        ("files", w("ชนิดไฟล์", "Kinds of file"), kinds),
        ("sites", w("การอนุญาตของเว็บไซต์", "Site permissions"), site_rows(en)),
        ("safety", w("เว็บไซต์อันตราย", "Dangerous sites"), safety_rows(en)),
        ("privacy", w("ความเป็นส่วนตัว", "Privacy"), vec![act(w("ประวัติ, cookie และข้อมูลเว็บ", "History, cookies and site data"), "page-settings.html?do=clear", w("ล้างข้อมูลการท่องเว็บ…", "Delete browsing data…"))]),
        ("developers", w("สำหรับนักพัฒนา", "For developers"), vec![row(w("เซิร์ฟเวอร์ devtools (127.0.0.1:7000; มีผลเมื่อเปิดโปรแกรมใหม่)", "Devtools server (127.0.0.1:7000; from the next start)"), choice("devtools", &get("devtools"), &[("1", "เปิด", "On"), ("0", "ปิด", "Off")]))]),
        ("about", w("เกี่ยวกับเบราว์เซอร์ไผ่", "About Phai Browser"), vec![act(format!("เบราว์เซอร์ไผ่ · Phai Browser {version}"), "page-settings.html?do=update", w("ตรวจหารุ่นใหม่", "Check for updates"))]),
    ];
    let nav = sections.iter().map(|(id, name, _)| nav_item(&format!("#{id}"), name, section_icon(id), false)).collect();
    let cards = sections.into_iter().map(|(id, name, rows)| Values::new().text("id", id).text("heading", name).list("rows", rows)).collect();
    shell(en, &w("การตั้งค่า", "Settings"), Some(&w("ค้นหาการตั้งค่า", "Search settings")), nav, cards)
}

/// A choice or an act of a settings row: where it goes, its words, whether it is the one chosen.
fn link(href: &str, words: &str, on: bool) -> Values {
    Values::new().text("href", href).text("words", words).text("on", if on { "on" } else { "" })
}

/// A row of words only.
fn words_row(label: String) -> Values {
    Values::new().text("label", label).list("choices", vec![])
}

/// The lists of sites known to harm (safelist.rs): how many, from which files, where to put more.
fn safety_rows(en: bool) -> Vec<Values> {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let (count, files) = crate::safelist::counts();
    let lists = files.iter().filter(|f| f.1 > 0).count();
    let mut rows = vec![words_row(if en { format!("{count} sites from {lists} lists, checked on this computer") } else { format!("{count} เว็บ จาก {lists} รายชื่อ ตรวจในเครื่องนี้ ไม่ส่งไปถามที่ใด") })
        .list("choices", vec![link("page-settings.html?do=safelist", &w("อ่านรายชื่อใหม่", "Read the lists again"), false)])];
    // the lists the browser fetches itself: whose, when last fetched, fetched again daily
    for feed in crate::safelist::FEEDS {
        let (file, when) = crate::safelist::fetched(feed);
        let n = files.iter().find(|f| f.0 == file).map(|f| f.1).unwrap_or(0);
        let date = when.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| thai_time(d.as_secs() + THAI_HOURS * 3600)).unwrap_or_else(|| w("ยังไม่ได้ดาวน์โหลด", "not downloaded yet"));
        let words = if en { format!("{} - {n} sites, {date}, fetched again each day", feed.source) } else { format!("{} - {n} เว็บ, {date}, ดาวน์โหลดใหม่ทุกวัน", feed.source) };
        rows.push(words_row(words).list("choices", vec![link("page-settings.html?do=safelist_fetch", &w("ดาวน์โหลดตอนนี้", "Download now"), false)]));
    }
    let left = crate::safelist::left_out_count();
    if left > 0 {
        rows.push(words_row(if en { format!("{left} names of big services and shared platforms (such as docs.google.com) left out of the downloaded lists, so they are never blocked whole") } else { format!("ไม่นับ {left} ชื่อที่เป็นบริการใหญ่หรือแพลตฟอร์มที่หลายคนใช้ร่วมกัน (เช่น docs.google.com) จากรายชื่อที่ดาวน์โหลด จึงไม่ถูกบล็อกทั้งบริการ") }));
    }
    let fetched: Vec<PathBuf> = crate::safelist::FEEDS.iter().map(|f| crate::safelist::fetched(f).0).collect();
    for (file, n) in files.iter().filter(|f| f.1 > 0 && !fetched.contains(&f.0)) {
        rows.push(words_row(file.display().to_string()).text("count", format!("{n} {}", w("เว็บ", "sites"))));
    }
    let folder = folder().join("blocked");
    rows.push(words_row(if en { format!("Add a list: a .txt file, one site a line, in {}", folder.display()) } else { format!("เพิ่มรายชื่อ: ไฟล์ .txt หนึ่งเว็บต่อบรรทัด วางไว้ที่ {}", folder.display()) }));
    rows
}

/// The settings' rows of what sites may use (permissions.rs): each site's decisions, each to
/// turn or take back, and one to take back all.
fn site_rows(en: bool) -> Vec<Values> {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let all = crate::permissions::all();
    if all.is_empty() {
        return vec![words_row(w("ยังไม่มีเว็บไซต์ใดขอใช้กล้อง ไมโครโฟน ตำแหน่ง หรือการแจ้งเตือน", "No site has asked for the camera, microphone, location or notifications yet"))];
    }
    let mut rows: Vec<Values> = all
        .iter()
        .map(|k| {
            let href = |act: &str| format!("page-settings.html?perm={}", url_escape(&format!("{} {} {act}", k.origin, k.feature)));
            let label = format!("{} · {}", crate::permissions::host(&k.origin), crate::permissions::name(&k.feature, en));
            words_row(label).list("choices", vec![link(&href("allow"), &w("อนุญาต", "Allow"), k.allow), link(&href("block"), &w("ไม่อนุญาต", "Block"), !k.allow), link(&href("forget"), &w("ลบ", "Remove"), false)])
        })
        .collect();
    rows.push(words_row(w("ทุกเว็บไซต์", "Every site")).list("choices", vec![link(&format!("page-settings.html?perm={}", url_escape(" * forget")), &w("ลบทั้งหมด", "Remove all"), false)]));
    rows
}

/// The icon of a section of the settings, from Phai's icon set.
fn section_icon(id: &str) -> Icon {
    match id {
        "appearance" => ICON_BRIGHTNESS,
        "startup" => ICON_POWER,
        "search" => ICON_SEARCH,
        "you" => ICON_USER,
        "files" => ICON_FILE,
        "sites" => ICON_WEB,
        "safety" => ICON_WARNING,
        "privacy" => ICON_EYE_OFF,
        "developers" => ICON_GRID,
        _ => ICON_HELP,
    }
}

/// The profile picker (Chrome's "Who's using Chrome?"): a card for each profile, one to add, a
/// guest window, and whether it shows as the program starts (`pages/profiles.html`).
pub fn profiles_page(en: bool) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let cards = profiles()
        .iter()
        .map(|p| {
            let name = profile_name(p);
            let first: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            let href = if p.is_empty() { "page-profiles.html?use=.".to_string() } else { format!("page-profiles.html?use={}", url_escape(p)) };
            Values::new().text("href", href).text("first", first).text("name", name)
        })
        .collect();
    let picker_on = global_setting("picker").as_deref() != Some("0");
    let v = page_values(en, &w("ใครกำลังใช้เบราว์เซอร์ไผ่", "Who's using Phai Browser?"))
        .list("profiles", cards)
        .text("sub", w("แต่ละโปรไฟล์มีบุ๊กมาร์ก ประวัติ การล็อกอิน และการตั้งค่าแยกกัน แยกงานกับเรื่องส่วนตัว หรือแบ่งให้คนในบ้าน", "Each profile keeps its own bookmarks, history, sign-ins and settings: for work and home, or for each person."))
        .text("add_hint", w("ชื่อโปรไฟล์ใหม่", "New profile's name"))
        .text("add", w("เพิ่ม", "Add"))
        .text("guest", w("โหมดผู้เยี่ยมชม", "Guest mode"))
        .text("picker", if picker_on { "0" } else { "1" })
        .text("picker_words", if picker_on { w("แสดงหน้านี้ตอนเปิด: เปิดอยู่ (กดเพื่อปิด)", "Show on start-up: on (click to turn off)") } else { w("แสดงหน้านี้ตอนเปิด: ปิดอยู่ (กดเพื่อเปิด)", "Show on start-up: off (click to turn on)") });
    page::fill(PAGE_PROFILES, &v).into_string()
}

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
            // bookmarks.txt has two more fields (its folder, its id: marks.rs) and folders' lines
            let mut f = l.split('\t');
            let when = f.next()?.parse().ok()?;
            let url = f.next()?.to_string();
            (!url.is_empty() && url != "folder:").then(|| Place { when, url, title: f.next().unwrap_or("").to_string() })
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

/// Whether an address is worth remembering: web pages and files, not Phai Browser's own pages.
pub fn worth_keeping(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:")) && !url.contains("/phai-browser/page-")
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
    Downloads,
}

/// The browser's own lists (Chrome's chrome://history, bookmarks, downloads): the shell with its
/// search box and the column of pages on the left; the history in cards by day, newest first,
/// each address once a day; each row with its site's icon, title, address and time.
pub fn list_page(en: bool, which: List, places: &[Place], most: usize) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let (title, search, empty) = match which {
        List::History => (w("ประวัติ", "History"), w("ค้นหาประวัติ", "Search history"), w("ยังไม่มีประวัติ", "No history yet")),
        List::Downloads => (w("ดาวน์โหลด", "Downloads"), w("ค้นหาไฟล์ที่ดาวน์โหลด", "Search downloads"), w("ยังไม่มีไฟล์ที่ดาวน์โหลด", "No downloads yet")),
    };
    let today = (now() + THAI_HOURS * 3600) / 86400;
    let mut cards: Vec<(String, Vec<Values>)> = Vec::new();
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
        let row = icon_values(&p.url).text("url", p.url.clone()).text("name", name).text("address", short_address(&p.url)).text("when", when);
        match cards.last_mut() {
            Some((h, rows)) if *h == heading => rows.push(row),
            _ => cards.push((heading, vec![row])),
        }
    }
    let cards: Vec<Values> = if cards.is_empty() {
        vec![Values::new().text("id", "").text("none", empty)]
    } else {
        cards.into_iter().map(|(h, rows)| Values::new().text("id", "").text("heading", h).list("places", rows)).collect()
    };
    let here = match which {
        List::History => "history",
        List::Downloads => "downloads",
    };
    let nav = [
        ("history", w("ประวัติ", "History"), ICON_CLOCK),
        ("bookmarks", w("ที่คั่นหน้า", "Bookmarks"), ICON_BOOKMARK),
        ("downloads", w("ดาวน์โหลด", "Downloads"), ICON_INSTALL),
        ("settings", w("การตั้งค่า", "Settings"), ICON_SETTINGS),
    ]
    .into_iter()
    .map(|(id, name, icon)| nav_item(&format!("page-nav.html?open={id}"), &name, icon, id == here))
    .collect();
    shell(en, &title, Some(&search), nav, cards)
}

/// "แอปของฉัน" (Chrome's chrome://apps): the web apps installed, each opened or uninstalled from
/// its row (docs/webapps.md).
pub fn apps_page(en: bool, apps: &[crate::webapps::App]) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let rows: Vec<Values> = if apps.is_empty() {
        vec![words_row(w("ยังไม่มีแอป: เปิดเว็บที่ติดตั้งได้ แล้วกดปุ่มติดตั้งท้ายช่องที่อยู่", "No apps yet: open a site that can be installed and press the install button at the end of the address box"))]
    } else {
        apps.iter()
            .map(|a| {
                let host = a.manifest.start_url.host_str().unwrap_or_default();
                Values::new().text("label", format!("{}  ·  {host}", a.manifest.title())).list("choices", vec![link(&format!("page-nav.html?app_open={}", a.key), &w("เปิด", "Open"), false), link(&format!("page-nav.html?app_remove={}", a.key), &w("ถอนการติดตั้ง", "Uninstall"), false)])
            })
            .collect()
    };
    let nav = [
        ("history", w("ประวัติ", "History"), ICON_CLOCK),
        ("bookmarks", w("ที่คั่นหน้า", "Bookmarks"), ICON_BOOKMARK),
        ("downloads", w("ดาวน์โหลด", "Downloads"), ICON_INSTALL),
        ("apps", w("แอปของฉัน", "My apps"), ICON_GRID),
        ("settings", w("การตั้งค่า", "Settings"), ICON_SETTINGS),
    ]
    .into_iter()
    .map(|(id, name, icon)| nav_item(&format!("page-nav.html?open={id}"), &name, icon, id == "apps"))
    .collect();
    let cards = vec![Values::new().text("id", "apps").text("heading", w("แอปที่ติดตั้งไว้", "Installed apps")).list("rows", rows)];
    shell(en, &w("แอปของฉัน", "My apps"), None, nav, cards)
}

/// The bookmark manager (Chrome's chrome://bookmarks, pages/bookmarks.html): the folders as a tree,
/// the one shown `folder`'s bookmarks in order, dragged to move; `edit`: a row opened to be
/// changed; `adding`: "mark" or "folder", its form open. The page does the showing itself from
/// the list given it as JSON (thousands of bookmarks: one list, drawn by the folder).
pub fn manager_page(en: bool, marks: &[crate::marks::Mark], folder: &str, edit: Option<&str>, adding: Option<&str>, undo: &str) -> String {
    ensure_logo();
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let list: Vec<serde_json::Value> = marks
        .iter()
        .map(|m| {
            let (fav, letter) = if m.is_folder() {
                (String::new(), String::new())
            } else {
                match host_of(&m.url) {
                    Some(h) if icon_dir().join(format!("{h}.png")).is_file() => (format!("icons/{h}.png"), String::new()),
                    Some(h) => (String::new(), h.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
                    None => (String::new(), "·".into()),
                }
            };
            serde_json::json!({"id": m.id, "parent": m.parent, "url": m.url, "title": m.title, "addr": if m.is_folder() { String::new() } else { short_address(&m.url) }, "fav": fav, "letter": letter})
        })
        .collect();
    let words = serde_json::json!({
        "bar": crate::marks::root_name(crate::marks::BAR, en), "other": crate::marks::root_name(crate::marks::OTHER, en),
        "name": w("ชื่อ", "Name"), "address": w("ที่อยู่ (URL)", "URL"), "foldername": w("ชื่อโฟลเดอร์", "Folder name"),
        "save": w("บันทึก", "Save"), "cancel": w("ยกเลิก", "Cancel"), "items": w("รายการ", "items"), "more": w("เพิ่มเติม", "More"),
        "add": w("+ เพิ่มที่คั่นหน้า", "+ Add bookmark"), "newfolder": w("+ โฟลเดอร์ใหม่", "+ New folder"),
        "openall": w("เปิดทั้งหมด", "Open all"), "openallwindow": w("เปิดทั้งหมดในหน้าต่างใหม่", "Open all in new window"),
        "import": w("นำเข้าจาก Chrome", "Import from Chrome"), "found": w("ที่พบ", "Search results"),
        "nofound": w("ไม่พบที่คั่นหน้าที่ตรงกัน", "No matching bookmarks"), "empty": w("โฟลเดอร์นี้ว่าง: ลากที่คั่นหน้ามาวาง หรือกด + เพิ่มที่คั่นหน้า", "This folder is empty: drag bookmarks here or press + Add bookmark"),
        "newtab": w("เปิดในแท็บใหม่", "Open in new tab"), "newwindow": w("เปิดในหน้าต่างใหม่", "Open in new window"), "private": w("เปิดในหน้าต่างส่วนตัว", "Open in private window"),
        "openfolder": w("เปิดโฟลเดอร์", "Open folder"), "edit": w("แก้ไข", "Edit"), "rename": w("เปลี่ยนชื่อ", "Rename"), "del": w("ลบ", "Delete"), "moveto": w("ย้ายไปที่", "Move to"), "undo": w("เลิกทำ", "Undo"),
    });
    let data = serde_json::json!({"marks": list, "folder": folder, "words": words, "edit": edit.unwrap_or(""), "adding": adding.unwrap_or(""), "undo": undo});
    // inside a script: "</" never closes it early (a name may hold anything)
    let data = data.to_string().replace("</", "<\\/");
    let nav = [
        ("history", w("ประวัติ", "History"), ICON_CLOCK),
        ("bookmarks", w("ที่คั่นหน้า", "Bookmarks"), ICON_BOOKMARK),
        ("downloads", w("ดาวน์โหลด", "Downloads"), ICON_INSTALL),
        ("settings", w("การตั้งค่า", "Settings"), ICON_SETTINGS),
    ]
    .into_iter()
    .map(|(id, name, icon)| nav_item(&format!("page-nav.html?open={id}"), &name, icon, id == "bookmarks"))
    .collect();
    let v = page_values(en, &w("ที่คั่นหน้า", "Bookmarks")).list("nav", nav).html("search_icon", glyph(ICON_SEARCH, chosen_theme().dim)).text("search", w("ค้นหาที่คั่นหน้า", "Search bookmarks")).html("data", Html::trusted(data));
    page::fill(PAGE_BOOKMARKS, &v).into_string()
}

/// The search engines a person may choose (the settings page's list, less "none").
pub const ENGINES: [(&str, &str); 3] = [("duckduckgo", "DuckDuckGo"), ("google", "Google"), ("bing", "Bing")];

/// Words typed with no search engine chosen (the owner: none at first, nothing asked of anyone):
/// what to ask them of, one click each (once, or kept from now on), and what of this computer's
/// history and bookmarks has them, found here without asking anyone (at most `most`).
pub fn search_page(en: bool, words: &str, history: &[Place], bookmarks: &[Place], most: usize) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let q: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
    let once = ENGINES.iter().map(|(id, name)| link(&format!("page-nav.html?search_with={id}&q={q}"), name, false)).collect();
    let keep = ENGINES.iter().map(|(id, name)| link(&format!("page-nav.html?search_with={id}&keep=1&q={q}"), name, false)).collect();
    let rows = vec![
        words_row(w("ยังไม่ได้เลือกเครื่องมือค้นหา: คำที่พิมพ์ยังไม่ได้ส่งไปที่ใด", "No search engine is chosen: the words have not been sent anywhere")),
        Values::new().text("label", w("ค้นหาครั้งนี้ด้วย", "Search this once with")).list("choices", once),
        Values::new().text("label", w("ค้นหาและใช้ทุกครั้งต่อไป", "Search and use it from now on")).list("choices", keep),
    ];
    let mut cards = vec![Values::new().text("id", "engines").text("heading", format!("{} \u{201c}{words}\u{201d}", w("ค้นหา", "Search for"))).list("rows", rows)];
    let found = found_here(words, history, bookmarks, most);
    let here = if found.is_empty() {
        Values::new().text("id", "here").text("heading", w("ในเครื่องนี้", "On this computer")).text("none", w("ไม่พบในประวัติและที่คั่นหน้า", "Not in the history or bookmarks"))
    } else {
        let rows = found.iter().map(|p| {
            let name = if p.title.trim().is_empty() { crate::page::readable(&p.url) } else { p.title.clone() };
            icon_values(&p.url).text("url", p.url.clone()).text("name", name).text("address", short_address(&p.url)).text("when", String::new())
        });
        Values::new().text("id", "here").text("heading", w("ในเครื่องนี้", "On this computer")).list("places", rows.collect())
    };
    cards.push(here);
    let nav = [
        ("history", w("ประวัติ", "History"), ICON_CLOCK),
        ("bookmarks", w("ที่คั่นหน้า", "Bookmarks"), ICON_BOOKMARK),
        ("settings", w("การตั้งค่า", "Settings"), ICON_SETTINGS),
    ]
    .into_iter()
    .map(|(id, name, icon)| nav_item(&format!("page-nav.html?open={id}"), &name, icon, false))
    .collect();
    shell(en, &w("ค้นหา", "Search"), None, nav, cards)
}

/// The bookmarks then the history (newest first) whose name or address has every word typed (case
/// ignored), each address once, at most `most`: one pass over each list, however long.
fn found_here(words: &str, history: &[Place], bookmarks: &[Place], most: usize) -> Vec<Place> {
    let parts: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for p in bookmarks.iter().rev().chain(history.iter().rev()) {
        if out.len() >= most {
            break;
        }
        let hay = format!("{} {}", p.title, p.url).to_lowercase();
        if parts.iter().all(|w| hay.contains(w.as_str())) && seen.insert(p.url.clone()) {
            out.push(p.clone());
        }
    }
    out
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

// Phai Browser's own pages: files of this project (`pages/`, opened and edited in Phai Studio), filled
// here with words and rows by Studio's phai_surface::page; their colours are the window's theme
// (phai_surface::Theme::page_css), their icons Phai's own set (phai-os assets/icons).
use phai_surface::page::{self, Html, Values};
const PAGE_STYLE: &str = include_str!("../pages/pages.css");
const PAGE_SHELL: &str = include_str!("../pages/shell.html");
const PAGE_BOOKMARKS: &str = include_str!("../pages/bookmarks.html");
const PAGE_NEWTAB: &str = include_str!("../pages/newtab.html");
const PAGE_PROFILES: &str = include_str!("../pages/profiles.html");
const PAGE_CRASHED: &str = include_str!("../pages/crashed.html");
const PAGE_BLOCKED: &str = include_str!("../pages/blocked.html");
const PAGE_ABOUT: &str = include_str!("../pages/about.html");
pub const PAGE_CONSOLE: &str = include_str!("../pages/console.html");

/// Every page file, by name, for the test that checks them.
#[cfg(test)]
pub const PAGES: &[(&str, &str)] = &[("shell", PAGE_SHELL), ("newtab", PAGE_NEWTAB), ("profiles", PAGE_PROFILES), ("crashed", PAGE_CRASHED), ("blocked", PAGE_BLOCKED), ("console", PAGE_CONSOLE), ("about", PAGE_ABOUT), ("bookmarks", PAGE_BOOKMARKS)];

/// The clock's script (pages/clock.js), put inside the pages that show the clock: as a file of its
/// own the page's reading stopped until it came, and it came after every picture of the page,
/// a second and more before the page was whole (the owner, 2026-12-10: "ต้องคอยสักระยะนึง").
const CLOCK_JS: &str = include_str!("../pages/clock.js");

/// What every page of the browser's is given: its language, its name, the theme chosen, the look
/// and the clock's script.
pub fn page_values(en: bool, title: &str) -> Values {
    let theme = chosen_theme();
    Values::new().text("lang", if en { "en" } else { "th" }).text("title", title).html("theme", Html::trusted(theme.page_css())).html("style", Html::trusted(PAGE_STYLE)).html("clock", Html::trusted(CLOCK_JS))
}

/// The program's name for a page's big heading, Thai first (the owner: "ให้ขึ้นชื่อไทยก่อน"):
/// เบราว์เซอร์**ไผ่** over "Phai Browser", in English too (the owner, 2026-12-10, seeing the
/// English new tab: "แสดงชื่อภาษาไทย"): the name is the name, whatever the words around it.
fn hero_name(v: Values, _en: bool) -> Values {
    v.text("name_main", "เบราว์เซอร์").text("name_accent", "ไผ่").text("name_sub", "Phai Browser")
}

/// An entry of the column on the left.
fn nav_item(href: &str, name: &str, icon: Icon, on: bool) -> Values {
    let t = chosen_theme();
    Values::new().text("href", href).text("name", name).html("glyph", glyph(icon, if on { t.accent } else { t.dim })).text("on", if on { "on" } else { "" })
}

/// The frame of Phai Browser's own pages (`pages/shell.html`), as Chrome's own pages are in 2026: a
/// bar with the logo, the page's name and a round search box that filters the rows as one types; a
/// column of pages (or sections) on the left, the one shown lit; the contents in rounded cards.
fn shell(en: bool, title: &str, search: Option<&str>, nav: Vec<Values>, cards: Vec<Values>) -> String {
    ensure_logo();
    let mut v = page_values(en, title).list("nav", nav).list("cards", cards).html("search_icon", glyph(ICON_SEARCH, chosen_theme().dim)).text("save", if en { "Save" } else { "บันทึก" });
    if let Some(s) = search {
        v = v.text("search", s);
    }
    page::fill(PAGE_SHELL, &v).into_string()
}

// Phai's icon set (phai-os assets/icons, the one Studio's menus draw): each drawn by Studio's phai-icon as
// a picture in the colour it is wanted in (Servo does not give an inline SVG the page's size and colour).
type Icon = (&'static str, &'static str);

/// The theme chosen (light when none).
fn chosen_theme() -> phai_surface::Theme {
    theme_named(&setting("theme").unwrap_or_default(), system_dark())
}

/// Windows' light or dark as the window was last told it (0: not told yet, 1 light, 2 dark): the
/// pages written take the same as the window, never a newer reading of their own.
static SYSTEM_DARK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The system's dark as last told ([`tell_system_dark`]), else as Windows says now.
pub fn system_dark() -> bool {
    match SYSTEM_DARK.load(std::sync::atomic::Ordering::Relaxed) {
        0 => phai_ui::drawn::system_dark(),
        v => v == 2,
    }
}

/// The window was told the system turned light or dark.
pub fn tell_system_dark(dark: bool) {
    SYSTEM_DARK.store(if dark { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
}

/// The theme a setting names: `system` is the system's light or dark (`dark`, Windows' setting for
/// apps, as Chrome's "Device"), an unknown name light.
pub fn theme_named(name: &str, dark: bool) -> phai_surface::Theme {
    use phai_surface::Theme;
    match name {
        "system" => if dark { Theme::DARK } else { Theme::LIGHT },
        n => Theme::named(n).unwrap_or(Theme::LIGHT),
    }
}

/// Phai's icon drawn in `colour` at 48 pixels (sharp at 200 %), kept in `icons/` under a name of its
/// own (the icon, a hash of its drawing, the colour: a changed icon is drawn again), as an `<img>`.
fn glyph(icon: Icon, colour: (u8, u8, u8)) -> Html {
    let (name, svg) = icon;
    let hash = svg.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let file = format!("ui-{name}-{:08x}-{:02x}{:02x}{:02x}.png", hash as u32, colour.0, colour.1, colour.2);
    let path = icon_dir().join(&file);
    if !path.is_file() {
        if let Ok(i) = phai_icon::read(svg, phai_icon::Kind::Icon) {
            let _ = std::fs::create_dir_all(icon_dir());
            let _ = std::fs::write(&path, phai_icon::png::encode(&phai_icon::draw::draw(&i, 48, 48, colour)));
        }
    }
    Html::trusted(format!("<img class=\"glyph\" src=\"icons/{}\" alt=\"\">", page::escape(&file)))
}

const WHITE: (u8, u8, u8) = (255, 255, 255);
const ICON_SEARCH: Icon = ("search", include_str!("../../../../phai-os/assets/icons/search.svg"));
const ICON_CLOCK: Icon = ("clock", include_str!("../../../../phai-os/assets/icons/clock.svg"));
const ICON_BOOKMARK: Icon = ("bookmark", include_str!("../../../../phai-os/assets/icons/bookmark.svg"));
const ICON_INSTALL: Icon = ("install", include_str!("../../../../phai-os/assets/icons/install.svg"));
const ICON_SETTINGS: Icon = ("settings", include_str!("../../../../phai-os/assets/icons/settings.svg"));
const ICON_BRIGHTNESS: Icon = ("brightness", include_str!("../../../../phai-os/assets/icons/brightness.svg"));
const ICON_POWER: Icon = ("power", include_str!("../../../../phai-os/assets/icons/power.svg"));
const ICON_USER: Icon = ("user", include_str!("../../../../phai-os/assets/icons/user.svg"));
const ICON_FILE: Icon = ("file", include_str!("../../../../phai-os/assets/icons/file.svg"));
const ICON_WEB: Icon = ("web", include_str!("../../../../phai-os/assets/icons/web.svg"));
const ICON_WARNING: Icon = ("warning", include_str!("../../../../phai-os/assets/icons/warning.svg"));
const ICON_EYE_OFF: Icon = ("eye-off", include_str!("../../../../phai-os/assets/icons/eye-off.svg"));
const ICON_GRID: Icon = ("grid", include_str!("../../../../phai-os/assets/icons/grid.svg"));
const ICON_HELP: Icon = ("help", include_str!("../../../../phai-os/assets/icons/help.svg"));
const ICON_MORE: Icon = ("more", include_str!("../../../../phai-os/assets/icons/more.svg"));
const ICON_ADD: Icon = ("add", include_str!("../../../../phai-os/assets/icons/add.svg"));
const ICON_WINDOW: Icon = ("window", include_str!("../../../../phai-os/assets/icons/window.svg"));
const ICON_KEY: Icon = ("key", include_str!("../../../../phai-os/assets/icons/key.svg"));
const ICON_DISK: Icon = ("disk", include_str!("../../../../phai-os/assets/icons/disk.svg"));
const ICON_UPDATE: Icon = ("update", include_str!("../../../../phai-os/assets/icons/update.svg"));
const ICON_LIST: Icon = ("list", include_str!("../../../../phai-os/assets/icons/list.svg"));
const ICON_LANG_TH: Icon = ("lang-th", include_str!("../../../../phai-os/assets/icons/lang-th.svg"));
const ICON_VIEW: Icon = ("view", include_str!("../../../../phai-os/assets/icons/view.svg"));

/// A row's site icon: its icon as kept (`icons/<host>.png`, as `favicon`), or the host's first
/// letter (as `letter`).
fn icon_values(url: &str) -> Values {
    match host_of(url) {
        Some(h) if icon_dir().join(format!("{h}.png")).is_file() => Values::new().text("favicon", format!("icons/{h}.png")),
        Some(h) => Values::new().text("letter", h.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
        None => Values::new().text("letter", if url.starts_with("file:") { "F" } else { "·" }),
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

/// Phai Browser's own icon for its own pages, drawn once from the logo by Phai Studio's phai-icon:
/// `icons/phai.png` (32 pixels, the lists' bar and the tab); and the logo as a clock for the new
/// tab and About (clock.js turns its leaves to this computer's time): the globe without its hands
/// (`icons/phai-globe-<theme>.svg`), each hand's leaf in a picture of its own at the hand's own
/// proportions (`icons/phai-hand-h.svg`, `-m`, `-s`; never stretched, sharp at any zoom), and the
/// script. All of them come from the one logo file, so the
/// clock is never other than the logo. Written again when the logo or the script changes (their
/// lengths kept beside them, `phai.logo`).
fn ensure_logo() {
    let svg = include_str!("../../../assets/phai-browser-logo.svg");
    let mark = icon_dir().join("phai.logo");
    let stamp = format!("{} {}", svg.len(), CLOCK_JS.len());
    let all_there = ["phai.png", "phai-hand-h.svg", "phai-hand-m.svg", "phai-hand-s.svg"].iter().all(|f| icon_dir().join(f).is_file()) && phai_surface::Theme::ALL.iter().all(|t| icon_dir().join(globe_file(t)).is_file());
    if std::fs::read_to_string(&mark).ok().as_deref() == Some(stamp.as_str()) && all_there {
        return;
    }
    let _ = std::fs::create_dir_all(icon_dir());
    if let Ok(logo) = phai_icon::read(svg, phai_icon::Kind::Logo) {
        let _ = std::fs::write(icon_dir().join("phai.png"), phai_icon::png::encode(&phai_icon::draw::draw(&logo, 32, 32, (0, 0, 0))));
    }
    let (globe, hands) = clock_parts(svg);
    for t in phai_surface::Theme::ALL {
        let _ = std::fs::write(icon_dir().join(globe_file(&t)), themed_globe(&globe, &t));
    }
    let _ = std::fs::remove_file(icon_dir().join("phai-globe.svg"));
    for (name, hand) in hands {
        let _ = std::fs::write(icon_dir().join(format!("phai-hand-{name}.svg")), hand);
    }
    // the stretched leaves of the first clock
    let _ = std::fs::remove_file(icon_dir().join("phai-leaf.svg"));
    let _ = std::fs::remove_file(icon_dir().join("phai-leaf-plain.svg"));
    // the clock's script of versions before it was put inside the pages
    let _ = std::fs::remove_file(icon_dir().join("phai-clock.js"));
    // the old logo's big picture, which versions before the clock wrote
    let _ = std::fs::remove_file(icon_dir().join("phai-big.png"));
    let _ = std::fs::write(mark, stamp);
}

/// The globe's file for a theme (`phai-globe-light.svg`...).
fn globe_file(t: &phai_surface::Theme) -> String {
    format!("phai-globe-{}.svg", t.name)
}

/// The globe in a theme's colours (the owner, 2026-12-10: "เปลี่ยนตาม theme"): its lines and ring
/// go from light to dark in the theme's own green; on a dark window (dark, emerald) lighter, so
/// the globe stands out of it rather than sinking in. The red leaves stay as they are: they are
/// the mark.
fn themed_globe(globe: &str, t: &phai_surface::Theme) -> String {
    let (a, w) = (t.accent, t.window);
    let dark = (w.0 as u32 * 299 + w.1 as u32 * 587 + w.2 as u32 * 114) / 1000 < 128;
    let mix = |c: (u8, u8, u8), to: u8, k: f32| {
        let m = |v: u8| (v as f32 + (to as f32 - v as f32) * k).round() as u8;
        format!("#{:02X}{:02X}{:02X}", m(c.0), m(c.1), m(c.2))
    };
    let (light, mid, deep) = if dark { (mix(a, 255, 0.55), mix(a, 255, 0.15), mix(a, 0, 0.2)) } else { (mix(a, 255, 0.25), mix(a, 0, 0.0), mix(a, 0, 0.45)) };
    globe.replace("#3DD68C", &light).replace("#139A5E", &mid).replace("#086B3F", &deep)
}

/// The logo taken apart for the clock: the globe (the logo without `<g id="hands">`) and each
/// hand's leaf, named h, m and s in the order the logo gives them, in a picture of its own: the
/// logo's `defs` with the leaf's white midrib but not its side veins (the owner, 2026-12-10: "ถ้ามี
/// ขีดสีขาว กลางใบไผ่จะ perfect"; the side veins crowd a slender hand), `#bamboo-leaf` scaled as the logo scales it, the box
/// just around it (152 along and 34 across, scaled), so the picture is never stretched. A logo
/// without hands is the globe as it is, with none.
fn clock_parts(svg: &str) -> (String, Vec<(&'static str, String)>) {
    let hands_at = svg.find("<g id=\"hands\">").and_then(|a| svg[a..].find("</g>").map(|e| (a, a + e + 4)));
    let Some((a, e)) = hands_at else { return (svg.to_string(), Vec::new()) };
    let globe = format!("{}{}", &svg[..a], &svg[e..]);
    let defs: String = match (svg.find("<defs>"), svg.find("</defs>")) {
        (Some(a), Some(e)) if a < e => svg[a..e + 7].lines().filter(|l| !(l.contains("stroke=\"#FFE1DA\"") && l.contains("M20 -7.5"))).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    let hands = ["h", "m", "s"].into_iter().zip(hand_scales(&svg[a..e])).map(|(name, (along, across))| {
        let (w, h) = (152.0 * along, 34.0 * across);
        let n = |v: f32| format!("{}", (v * 1000.0).round() / 1000.0);
        let picture = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 {top} {w} {h}\">{defs}<use href=\"#bamboo-leaf\" transform=\"scale({along} {across})\"/></svg>\n",
            w = n(w), h = n(h), top = n(-h / 2.0), along = n(along), across = n(across),
        );
        (name, picture)
    }).collect();
    (globe, hands)
}

/// The scales (along, across) of the hands' leaves, as the logo's `hands` group gives them.
fn hand_scales(hands: &str) -> Vec<(f32, f32)> {
    hands.split("scale(").skip(1).filter_map(|rest| {
        let inside = rest.split(')').next()?;
        let mut v = inside.split([' ', ',']).filter(|t| !t.is_empty()).map(|t| t.parse::<f32>().ok());
        match (v.next()??, v.next()) {
            (a, Some(Some(b))) if a > 0.0 && b > 0.0 => Some((a, b)),
            (a, None) if a > 0.0 => Some((a, a)),
            _ => None,
        }
    }).collect()
}

/// Each hand's place on the clock, as pages.css gives it (in hundredths of the clock's side; its
/// left is the middle, and it turns round the middle of its left end): its top, width and height,
/// worked out from the logo (256 across, the pin at 128, 136), so pages.css can be checked to
/// match it.
#[cfg(test)]
fn hand_boxes(svg: &str) -> Vec<(f32, f32, f32)> {
    let Some(a) = svg.find("<g id=\"hands\">") else { return Vec::new() };
    hand_scales(&svg[a..svg[a..].find("</g>").map_or(svg.len(), |e| a + e)])
        .into_iter()
        .map(|(along, across)| ((136.0 - 17.0 * across) / 2.56, 152.0 * along / 2.56, 34.0 * across / 2.56))
        .collect()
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

/// The new tab page (`pages/newtab.html`): the logo in 3D, "Phai Browser" and what it is, a round
/// box to search or type an address, the shortcuts (each a tile with its site's icon, ⋮ to edit or
/// remove it, one to add more), and what keeps the person safe, with this computer's own numbers.
pub fn newtab_page(en: bool) -> String {
    ensure_logo();
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let list = shortcuts();
    let tiles: Vec<Values> = list
        .iter()
        .map(|p| {
            let name = if p.title.trim().is_empty() { host_of(&p.url).unwrap_or_else(|| p.url.clone()) } else { p.title.clone() };
            icon_values(&p.url).text("url", p.url.clone()).text("name", name)
        })
        .collect();
    let (sites, _) = crate::safelist::counts();
    let sites = thousands(sites);
    let shields = vec![
        // both languages, Thai first (the owner, 2026-12-10: "หน้า start ให้มีภาษาไทยและอังกฤษ")
        shield("", ICON_WINDOW, "แต่ละเว็บแยกกล่อง", "Each site in its own box", "ทุกเว็บไซต์ทำงานในโปรเซสของตัวเอง แยกกันอย่างเข้มงวด เว็บหนึ่งล้มไม่ลามไปเว็บอื่น".into(), "Every site runs in a process of its own: one falling never takes another".into()),
        shield("red", ICON_WARNING, "กันเว็บอันตราย", "Dangerous sites stopped", format!("{sites} เว็บในรายชื่อ ตรวจในเครื่องนี้ อัปเดตทุกวัน"), format!("{sites} sites on the lists, checked here, updated daily")),
        shield("gold", ICON_KEY, "อัปเดตที่มีลายเซ็น", "Signed updates", "รับเฉพาะรุ่นใหม่ที่ผู้สร้างลงลายเซ็นไว้ ของปลอมติดตั้งไม่ได้".into(), "Only versions signed by their maker install".into()),
        shield("blue", ICON_DISK, "ข้อมูลอยู่ในเครื่องคุณ", "Your data stays here", "ประวัติ ที่คั่นหน้า และรหัสผ่าน เก็บในเครื่องนี้ ไม่ส่งไปที่ใด".into(), "History, bookmarks and passwords never leave this computer".into()),
    ];
    let v = hero_name(page_values(en, &w("แท็บใหม่", "New tab")), en)
        // the English name with the version (the owner, 2026-12-10: "ภาษาอังกฤษ มีเวอร์ชั่นด้วย")
        .text("name_sub", format!("Phai Browser {}", env!("CARGO_PKG_VERSION")))
        .text("tagline", "เบราว์เซอร์ของไผ่ · ปลอดภัย เป็นส่วนตัว ภาษาไทยมาก่อน")
        .text("tagline_en", "Phai's browser · safe, private, Thai first")
        .text("globe", globe_file(&chosen_theme()))
        .html("search_icon", glyph(ICON_SEARCH, chosen_theme().dim))
        .text("hint", "ค้นหาหรือพิมพ์ที่อยู่เว็บ · Search or type a web address")
        .list("tiles", tiles)
        .flag("can_add", list.len() < 10)
        .html("more_icon", glyph(ICON_MORE, chosen_theme().dim))
        .html("add_icon", glyph(ICON_ADD, chosen_theme().text))
        .text("more", w("แก้ไขหรือนำออก", "Edit or remove"))
        .text("add_title", w("เพิ่มทางลัด", "Add shortcut"))
        .text("edit_title", w("แก้ไขทางลัด", "Edit shortcut"))
        .list("shields", shields)
        .text("foot", format!("เบราว์เซอร์ไผ่ · Phai Browser {} · เครื่องยนต์ Servo เขียนด้วย Rust · วิทยาทาน ใช้ เรียน และต่อยอดได้ฟรี", env!("CARGO_PKG_VERSION")))
        .text("foot_en", "The Servo engine, written in Rust · free to use, learn from and build on")
        .text("name_word", w("ชื่อ", "Name"))
        .text("remove", w("นำออก", "Remove"))
        .text("cancel", w("ยกเลิก", "Cancel"))
        .text("done", w("เสร็จ", "Done"));
    page::fill(PAGE_NEWTAB, &v).into_string()
}

/// One of the new tab's guards: its sphere's colour ("" the theme's accent), icon, name and words.
fn shield(colour: &str, icon: Icon, name: &str, name_en: &str, words: String, words_en: String) -> Values {
    Values::new().text("colour", colour).html("glyph", glyph(icon, WHITE)).text("name", name).text("name_en", name_en).text("words", words).text("words_en", words_en)
}

/// 387654 as 387,654.
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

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

/// The page "เกี่ยวกับ Phai Browser" (`pages/about.html`, the owner, 2026-12-10: "ให้มีอะไรเยอะๆ"): the logo
/// in 3D, the version and `newer` (a newer version found, if one was), buttons to look for one, read
/// this version's notes and see the source; the numbers true on this computer now (the sites on the
/// lists of harm, the changes Phai made to the engine, the pages in the history, the bookmarks);
/// what is inside; the keys to know; Phai's family with their logos; the licences.
pub fn about(en: bool, version: &str, newer: Option<&str>) -> String {
    ensure_logo();
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let t = chosen_theme();
    let (sites, _) = crate::safelist::counts();
    let patches = |n: &str| n.parse::<usize>().unwrap_or(0);
    let (servo, stylo, webrender) = (patches(env!("PHAI_PATCHES_SERVO")), patches(env!("PHAI_PATCHES_STYLO")), patches(env!("PHAI_PATCHES_WEBRENDER")));
    let history = read(&folder().join("history.txt")).len();
    let bookmarks = read(&folder().join("bookmarks.txt")).len();
    let stat = |n: usize, words: String| Values::new().text("number", thousands(n)).text("words", words);
    let stats = vec![
        stat(sites, w("เว็บอันตรายในรายชื่อ ตรวจในเครื่องนี้", "harmful sites on the lists, checked here")),
        stat(servo + stylo + webrender, if en { format!("changes Phai made to the engine (Servo {servo}, Stylo {stylo}, WebRender {webrender})") } else { format!("เรื่องที่ไผ่แก้เครื่องยนต์ (Servo {servo}, Stylo {stylo}, WebRender {webrender})") }),
        stat(history, w("หน้าในประวัติ เก็บในเครื่องนี้", "pages in your history, kept here")),
        stat(bookmarks, w("ที่คั่นหน้าของคุณ", "your bookmarks")),
    ];
    let inside = vec![
        shield("teal", ICON_WEB, &w("เครื่องยนต์ Servo", "The Servo engine"), "", w("HTML, CSS, layout และ WebRender เขียนด้วย Rust ปลอดภัย เรื่องหน่วยความจำ", "HTML, CSS, layout and WebRender in Rust, memory-safe"), String::new()),
        shield("", ICON_GRID, &w("ออกแบบใน Phai Studio", "Designed in Phai Studio"), "", w("หน้าต่าง เมนู และหน้าของเบราว์เซอร์ มาจากฟอร์มและธีมของ Studio", "The window, menus and own pages come from Studio's forms and themes"), String::new()),
        shield("purple", ICON_LANG_TH, &w("ภาษาไทยมาก่อน", "Thai first"), "", w("ตัดคำไทยถูกต้อง ตัวเลขไทย และ @counter-style เมนูภาษาไทยทั้งหมด", "Thai line breaks, Thai digits and @counter-style; every menu in Thai"), String::new()),
        shield("", ICON_WINDOW, &w("แต่ละเว็บแยกกล่อง", "Each site in its own box"), "", w("ทุกเว็บไซต์ทำงานในโปรเซสของตัวเอง เว็บหนึ่งล้มไม่ลามไปเว็บอื่น", "Every site runs in a process of its own: one falling never takes another"), String::new()),
        shield("red", ICON_WARNING, &w("กันเว็บอันตราย", "Dangerous sites stopped"), "", w("รายชื่อเว็บหลอกลวงและมัลแวร์ ตรวจในเครื่อง ไม่ส่งที่อยู่เว็บออกไป อัปเดตทุกวัน", "Lists of scams and malware, checked here without sending the address out, updated daily"), String::new()),
        shield("gold", ICON_KEY, &w("อัปเดตที่มีลายเซ็น", "Signed updates"), "", w("รับเฉพาะรุ่นใหม่ที่ผู้สร้างลงลายเซ็นไว้ ของปลอมติดตั้งไม่ได้", "Only new versions signed by their maker install: a fake cannot"), String::new()),
        shield("blue", ICON_DISK, &w("ข้อมูลอยู่ในเครื่องคุณ", "Your data stays here"), "", w("ประวัติ ที่คั่นหน้า และรหัสผ่าน เก็บในเครื่องนี้ แยกตามโปรไฟล์", "History, bookmarks and passwords stay on this computer, apart for each profile"), String::new()),
        shield("slate", ICON_VIEW, &w("เครื่องมือนักพัฒนา", "Developer tools"), "", w("กด F12 ดู Console ของหน้า และรัน JavaScript ได้", "F12: the page's console, and JavaScript to run"), String::new()),
    ];
    let key = |caps: &[&str], words: String| Values::new().list("caps", caps.iter().map(|c| Values::new().text("cap", *c)).collect()).text("words", words);
    let keys = vec![
        key(&["Ctrl", "T"], w("แท็บใหม่", "New tab")),
        key(&["Ctrl", "W"], w("ปิดแท็บ", "Close tab")),
        key(&["Ctrl", "Shift", "N"], w("หน้าต่างส่วนตัวใหม่", "New private window")),
        key(&["Ctrl", "H"], w("ประวัติ", "History")),
        key(&["Ctrl", "J"], w("ดาวน์โหลด", "Downloads")),
        key(&["Ctrl", "Shift", "B"], w("แถบที่คั่นหน้า", "Bookmarks bar")),
        key(&["Ctrl", "F"], w("ค้นหาในหน้า", "Find in page")),
        key(&["Ctrl", "P"], w("พิมพ์", "Print")),
        key(&["Ctrl", "S"], w("บันทึกหน้านี้", "Save page")),
        key(&["F11"], w("เต็มจอ", "Full screen")),
        key(&["F12"], w("เครื่องมือนักพัฒนา", "Developer tools")),
        key(&["Ctrl", "+"], w("ซูมเข้า (Ctrl − ซูมออก)", "Zoom in (Ctrl − out)")),
    ];
    let family: Vec<Values> = FAMILY
        .iter()
        .map(|(file, th_name, en_name, th, e, url)| {
            let name = if en { *en_name } else { *th_name };
            Values::new().text("logo", family_logo(file)).text("letter", name.chars().next().map(String::from).unwrap_or_default()).text("name", name).text("name_en", if en { "" } else { *en_name }).text("words", w(th, e)).text("url", *url)
        })
        .collect();
    let legal = vec![
        Values::new().text("line", w("เบราว์เซอร์ไผ่ (Phai Browser): สัญญาอนุญาต MIT © 2026 Phai Family by Monrak Net (กีรติ กิตติคุณ)", "Phai Browser: MIT License © 2026 Monrak Net (Kirati Kittikhun)")),
        Values::new().text("line", w("เครื่องยนต์ Servo, Stylo และ WebRender: Mozilla Public License 2.0 โดยผู้ร่วมพัฒนา Servo", "The Servo, Stylo and WebRender engine: Mozilla Public License 2.0, by the Servo contributors")),
        Values::new().text("line", w("ไอคอนจาก Phai OS · หน้าต่างและหน้าของเบราว์เซอร์จาก Phai Studio", "Icons from Phai OS · the window and its own pages from Phai Studio")),
    ];
    let v = hero_name(page_values(en, &w("เกี่ยวกับเบราว์เซอร์ไผ่", "About Phai Browser")), en)
        .text("globe", globe_file(&chosen_theme()))
        .text("tagline", w("เบราว์เซอร์ของไผ่ · ปลอดภัย เป็นส่วนตัว ภาษาไทยมาก่อน", "Phai's browser · safe, private, Thai first"))
        .text("version_words", if en { format!("Version {version} · Windows x64") } else { format!("รุ่น {version} · Windows x64") })
        .text("newer", newer.map(|n| if en { format!("Version {n} is out: in the ⋮ menu") } else { format!("มีรุ่น {n} แล้ว: อยู่ในเมนู ⋮") }).unwrap_or_default())
        .text("latest", w("ยังไม่พบรุ่นใหม่", "No newer version found"))
        .html("update_icon", glyph(ICON_UPDATE, if t.menu.0 as u32 + t.menu.1 as u32 + t.menu.2 as u32 > 384 { WHITE } else { t.menu }))
        .text("check", w("ตรวจหารุ่นใหม่", "Check for updates"))
        .html("notes_icon", glyph(ICON_LIST, t.text))
        .text("notes", w("มีอะไรใหม่ในรุ่นนี้", "What's new"))
        .text("notes_url", format!("https://github.com/kirati-ai/phai-browser/releases/tag/v{version}"))
        .html("source_icon", glyph(ICON_FILE, t.text))
        .text("source", w("ซอร์สโค้ดบน GitHub", "Source on GitHub"))
        .list("stats", stats)
        .text("inside_title", w("ข้างในมีอะไร", "What is inside"))
        .list("inside", inside)
        .text("keys_title", w("ปุ่มลัดที่ควรรู้", "Keys to know"))
        .list("keys", keys)
        .text("family_title", w("ตระกูลไผ่", "Phai's family"))
        .text("family_words", w("โปรแกรมพี่น้องของเบราว์เซอร์ไผ่ ทำงานในเครื่อง ไม่ผูกกับบริการของใคร", "Phai Browser's brothers and sisters: they run on your computer, tied to no one's service"))
        .list("family", family)
        .list("legal", legal)
        .text("foot", w("วิทยาทาน ใช้ เรียน และต่อยอดได้ฟรี · monrak.net", "Given freely: to use, learn from and build on · monrak.net"));
    page::fill(PAGE_ABOUT, &v).into_string()
}

/// Phai's family on the About page: the logo's file in `assets/family`, the Thai and English names
/// (Thai first, D:\Project.Rust's list of 2026-12-10), what it is in Thai and English, and where to
/// read of it.
const FAMILY: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("phai-studio.svg", "สตูดิโอไผ่", "Phai Studio", "ออกแบบโปรแกรมด้วย Rust", "Design programs in Rust", "https://phai-studio.monrak.net/"),
    ("phai-os.svg", "ระบบปฏิบัติการไผ่", "Phai OS", "ระบบปฏิบัติการ ภาษาไทย มาก่อน", "Phai's operating system", "https://www.monrak.net/#products"),
    ("phai-sql.svg", "ฐานข้อมูลไผ่", "Phai SQL", "เก็บข้อมูล ไฟล์ SQLite เข้ารหัส ได้", "Phai's database engine", "https://phai-sql.monrak.net/"),
    ("phai-desk.svg", "รีโมทไผ่", "Phai Desk", "รีโมท และดูแลคอมทุกเครื่อง", "Remote support and IT assets", "https://phai-desk.monrak.net/"),
    ("phai-dbstudio.png", "สตูดิโอฐานข้อมูลไผ่", "Phai DB Studio", "ออกแบบและดูฐานข้อมูล", "Design and look into databases", "https://phai-dbstudio.monrak.net/"),
    ("ko-phai.svg", "สำนักงานไผ่", "Phai Office", "เอกสาร ตาราง แสดง PDF จดหมาย", "Documents, sheets, slides, PDF, mail", "https://www.monrak.net/#products"),
    ("saphan.svg", "สะพานไผ่", "Saphan Phai", "เปิดโปรแกรม Windows บนไผ่", "Windows programs on Phai OS", "https://www.monrak.net/#products"),
    ("phai-erp.svg", "บัญชีไผ่", "Phai ERP", "บัญชีและภาษีไทย บนเว็บ", "Thai accounting and tax, on the web", "https://phai-erp.monrak.net/"),
    ("phai-suite.svg", "ชุดรวมไผ่", "Phai Suite", "เซิร์ฟเวอร์และโปรแกรมไผ่ ติดตั้งทีเดียว", "A server and Phai's programs in one go", "https://phai-suite.monrak.net/"),
    ("phai-ai.svg", "ผู้ช่วยไผ่", "Phai AI", "AI ในเครื่องของคุณเอง", "AI on your own computer", "https://www.monrak.net/#products"),
];

/// A logo of Phai's family drawn once into the icons folder (an SVG as a 112 px picture, a PNG as it
/// is), its address for a page ("" when it could not be drawn: the page shows its first letter);
/// again only when the logo's file changes.
fn family_logo(file: &str) -> String {
    let bytes: &[u8] = match file {
        "phai-studio.svg" => include_bytes!("../../../assets/family/phai-studio.svg"),
        "phai-os.svg" => include_bytes!("../../../assets/family/phai-os.svg"),
        "phai-sql.svg" => include_bytes!("../../../assets/family/phai-sql.svg"),
        "phai-desk.svg" => include_bytes!("../../../assets/family/phai-desk.svg"),
        "phai-dbstudio.png" => include_bytes!("../../../assets/family/phai-dbstudio.png"),
        "ko-phai.svg" => include_bytes!("../../../assets/family/ko-phai.svg"),
        "saphan.svg" => include_bytes!("../../../assets/family/saphan.svg"),
        "phai-erp.svg" => include_bytes!("../../../assets/family/phai-erp.svg"),
        "phai-suite.svg" => include_bytes!("../../../assets/family/phai-suite.svg"),
        "phai-ai.svg" => include_bytes!("../../../assets/family/phai-ai.svg"),
        _ => return String::new(),
    };
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let name = format!("family-{stem}-{:08x}.png", hash as u32);
    let path = icon_dir().join(&name);
    if !path.is_file() {
        let _ = std::fs::create_dir_all(icon_dir());
        if file.ends_with(".png") {
            let _ = std::fs::write(&path, bytes);
        } else if let Ok(logo) = phai_icon::read(&String::from_utf8_lossy(bytes), phai_icon::Kind::Logo) {
            let _ = std::fs::write(&path, phai_icon::png::encode(&phai_icon::draw::draw(&logo, 112, 112, (0, 0, 0))));
        }
    }
    if path.is_file() { format!("icons/{name}") } else { String::new() }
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
/// Snap!", `pages/crashed.html`): what happened, that the other tabs go on, a button to load it
/// again, and what Servo said under "details". One page for every tab: the address and the reason
/// are in its query (`?u=...&r=...`), put in by its script as text, never as HTML; the button goes
/// only to a web page or a file.
pub fn crashed_page(en: bool) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let v = page_values(en, &w("หน้านี้หยุดทำงาน", "This page stopped working"))
        .text("sub", w("เกิดปัญหาระหว่างแสดงหน้าเว็บนี้ แท็บอื่นยังทำงานตามปกติ ลองโหลดใหม่อีกครั้ง", "Something went wrong while showing this page. Your other tabs are fine. Try loading it again."))
        .text("again", w("โหลดใหม่", "Reload"))
        .text("more", w("รายละเอียด", "Details"));
    page::fill(PAGE_CRASHED, &v).into_string()
}

/// The page a tab shows instead of a site known to harm (safelist.rs; Chrome's red "Dangerous
/// site", `pages/blocked.html`): what it is, a button back to safety, and under "details" a way on
/// for one who knows. One page for every tab: the address and the site are in its query
/// (`?u=...&s=...`), put in as text; going on goes only to a web address, through the browser
/// (`?go_on=`), which lets that site through until the window closes.
pub fn blocked_page(en: bool) -> String {
    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
    let v = page_values(en, &w("เว็บไซต์นี้อันตราย", "Dangerous site"))
        .text("sub", w("เว็บไซต์นี้อยู่ในรายชื่อเว็บที่หลอกลวง แพร่ไวรัส หรือขโมยข้อมูล เบราว์เซอร์ไผ่จึงไม่เปิดให้", "This site is on a list of sites that deceive, spread malware or steal information, so Phai Browser did not open it."))
        .text("back", w("กลับไปที่ปลอดภัย", "Back to safety"))
        .text("more", w("รายละเอียด", "Details"))
        .text("why", w("รายชื่อนี้เก็บไว้ในเครื่องนี้ (ดูได้ในการตั้งค่า) ไม่มีการส่งเว็บที่คุณเปิดไปถามที่ใด", "The list is kept on this computer (see Settings); the sites you visit are not sent anywhere to be checked."))
        .text("on", w("ไปที่เว็บนี้ต่อ (ไม่แนะนำ)", "Visit this site anyway (not recommended)"))
        // a public body's own site broken into (safelist::soft): a warning to pass at once
        .text("soft_title", w("เว็บไซต์นี้อาจถูกเจาะ", "This site may have been broken into"))
        .text("soft_sub", w("เว็บนี้เป็นของหน่วยงานจริง แต่มีรายงานว่ามีหน้าหลอกลวงฝากอยู่ ถ้าเข้าต่อ อย่ากรอกรหัสผ่าน เลขบัตร หรือข้อมูลส่วนตัว", "This is a real organisation's site, but pages that deceive were reported on it. If you go on, do not type passwords, card numbers or personal details."))
        .text("soft_on", w("ไปต่ออย่างระวัง", "Go on carefully"));
    page::fill(PAGE_BLOCKED, &v).into_string()
}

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
    #[test]
    fn words_with_no_engine_get_a_page_of_their_own() {
        let pl = |url: &str, title: &str| super::Place { when: 1, url: url.into(), title: title.into() };
        let history = vec![pl("https://github.com/kirati-ai/phai-browser", "Phai Browser on GitHub"), pl("https://example.com/", "Example")];
        let bookmarks = vec![pl("https://phai-erp.monrak.net/", "Phai ERP")];
        let html = super::search_page(false, "phai browser", &history, &bookmarks, 50);
        // each engine once and kept, the words carried whole
        for id in ["duckduckgo", "google", "bing"] {
            assert!(html.contains(&format!("search_with={id}&amp;q=phai+browser")) || html.contains(&format!("search_with={id}&q=phai+browser")), "{id}");
        }
        assert!(html.contains("keep=1"));
        // found here: every word, in the name or the address; not the page without them
        assert!(html.contains("github.com/kirati-ai/phai-browser"));
        assert!(!html.contains("https://example.com/"));
        // odd words: Thai, & and markup are carried as words, never as markup
        let odd = super::search_page(false, "ไผ่ & <script>alert(1)</script>", &history, &bookmarks, 50);
        assert!(!odd.contains("<script>alert"), "markup stays words");
        assert!(odd.contains("q=%E0%B9%84%E0%B8%9C%E0%B9%88+%26+%3Cscript%3E"), "the link carries them encoded");
        // thousands in the history: at most `most` shown, one pass
        let many: Vec<super::Place> = (0..20000).map(|i| pl(&format!("https://a.test/phai/{i}"), "phai")).collect();
        assert_eq!(super::found_here("phai", &many, &[], 50).len(), 50);
        assert!(super::found_here("   ", &many, &[], 50).is_empty());
    }

    #[test]
    fn the_system_theme_follows_windows() {
        use phai_surface::Theme;
        assert_eq!(super::theme_named("system", true).name, Theme::DARK.name);
        assert_eq!(super::theme_named("system", false).name, Theme::LIGHT.name);
        assert_eq!(super::theme_named("phai", true).name, Theme::PHAI.name, "a theme chosen stays, whatever Windows is");
        assert_eq!(super::theme_named("", true).name, Theme::LIGHT.name, "none chosen: light, as before");
        assert_eq!(super::theme_named("nonsense", true).name, Theme::LIGHT.name);
    }

    use super::*;

    #[test]
    fn the_logo_comes_apart_into_a_clock() {
        let svg = include_str!("../../../assets/phai-browser-logo.svg");
        let (globe, hands) = clock_parts(svg);
        // the globe: no hands, the rest whole, still a logo phai-icon reads
        assert!(!globe.contains("id=\"hands\"") && !globe.contains("rotate(118)") && globe.contains("<circle cx=\"128\" cy=\"136\" r=\"100\""));
        let whole = phai_icon::read(svg, phai_icon::Kind::Logo).expect("the logo");
        let bare = phai_icon::read(&globe, phai_icon::Kind::Logo).expect("the globe");
        assert_eq!(whole.shapes.len() - bare.shapes.len(), 3 * 3 + 1, "three leaves of three shapes, and the pin");
        // three hands, each its own picture at its own proportions: never stretched, the white
        // midrib kept, the side veins not
        assert_eq!(hands.iter().map(|h| h.0).collect::<Vec<_>>(), ["h", "m", "s"]);
        for (_, hand) in &hands {
            assert!(hand.contains("<g id=\"bamboo-leaf\">") && hand.contains("<use href=\"#bamboo-leaf\" transform=\"scale("));
            assert!(!hand.contains("preserveAspectRatio") && hand.contains("M9 0 L148 0\" stroke=\"#FFE1DA\"") && !hand.contains("M20 -7.5"), "{hand}");
        }
        assert!(hands[0].1.contains("width=\"66.88\" height=\"25.16\" viewBox=\"0 -12.58 66.88 25.16\""), "{}", hands[0].1);
        // phai-icon reads each: red in its middle, clear at its corners
        for (_, hand) in &hands {
            let leaf = phai_icon::read(hand, phai_icon::Kind::Logo).expect("a hand phai-icon reads");
            let (w, h) = ((leaf.view[2] * 4.0).round() as usize, (leaf.view[3] * 4.0).round() as usize);
            let img = phai_icon::draw::draw(&leaf, w, h, (0, 0, 0));
            let at = |x: usize, y: usize| { let i = (y * w + x) * 4; (img.rgba[i], img.rgba[i + 1], img.rgba[i + 3]) };
            // a quarter across, off the white midrib
            let (r, g, a) = at(w / 3, h / 2 + h / 6);
            assert!(a > 200 && r > 100 && g < 80, "red in its middle: {r} {g} {a}");
            assert_eq!(at(0, 0).2, 0, "clear at its corner");
        }
        // the hour leaf the broadest, the minute broader than the second, the second the longest
        let s = hand_scales(&svg[svg.find("<g id=\"hands\">").unwrap()..]);
        assert_eq!(s.len(), 3);
        assert!(s[0].1 > s[1].1 && s[1].1 > s[2].1 && s[2].0 > s[1].0 && s[1].0 > s[0].0, "{s:?}");
        // pages.css places each hand as the logo does
        let css = include_str!("../pages/pages.css");
        for ((top, w, h), name) in hand_boxes(svg).into_iter().zip(["hour", "minute", "second"]) {
            let rule = format!(".clock .{name}{{top:{top:.3}%;width:{w:.3}%;height:{h:.3}%;");
            assert!(css.contains(&rule), "pages.css wants {rule}");
        }
        assert_eq!(hand_scales("scale(2) scale(0.5, 0.25) scale(x) scale(-1 1)"), [(2.0, 2.0), (0.5, 0.25)]);
        // no other rule of the pages reaches the clock's parts: a rule for a bare class the clock
        // also has (the console's .m was the minute hand's, a white line and a stub at 250 %)
        let clock_classes = ["clock", "globe", "hand", "hour", "minute", "second", "pin"];
        let html = include_str!("../pages/newtab.html");
        for c in clock_classes {
            assert!(html.contains(&format!("{c}\"")) || html.contains(&format!("{c} ")), "the clock has {c}");
        }
        // the rules without their comments
        let mut rules = String::new();
        let mut rest = css;
        while let Some(a) = rest.find("/*") {
            rules.push_str(&rest[..a]);
            rest = rest[a..].find("*/").map_or("", |e| &rest[a + e + 2..]);
        }
        rules.push_str(rest);
        for rule in rules.split('}') {
            let Some((selectors, _)) = rule.split_once('{') else { continue };
            for sel in selectors.split(',') {
                let sel = sel.trim();
                // the last compound of the selector, the element it styles
                let last = sel.rsplit([' ', '>', '+', '~']).next().unwrap_or("");
                let classes: Vec<&str> = last.split('.').skip(1).map(|c| c.split([':', '[']).next().unwrap_or("")).collect();
                if classes.iter().any(|c| clock_classes.contains(c)) {
                    assert!(sel.starts_with(".clock") || sel.starts_with(".mark"), "a rule reaches the clock from outside it: {sel}");
                }
            }
        }
        // a logo without hands is the globe as it is
        assert_eq!(clock_parts("<svg></svg>"), ("<svg></svg>".to_string(), Vec::new()));
        // the globe in each theme's greens: lighter on a dark window, never the light theme's deep green there
        let light = themed_globe(&globe, &phai_surface::Theme::LIGHT);
        let dark = themed_globe(&globe, &phai_surface::Theme::DARK);
        let phai = themed_globe(&globe, &phai_surface::Theme::PHAI);
        assert!(light != dark && light != phai && !dark.contains("#086B3F") && !phai.contains("#086B3F"));
        assert!(phai_icon::read(&dark, phai_icon::Kind::Logo).is_ok(), "still a logo");
        assert_eq!(globe_file(&phai_surface::Theme::DARK), "phai-globe-dark.svg");
    }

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
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(parse("not a place\n12\thttps://a/\t\n"), vec![Place { when: 12, url: "https://a/".into(), title: String::new() }]);
    }

    #[test]
    fn the_page_lists_newest_first_each_once() {
        let p = |when, url: &str, title: &str| Place { when, url: url.into(), title: title.into() };
        let places = [p(1, "https://a/", "A"), p(2, "https://b/?x=1&y=<2>", "B"), p(3, "https://a/", "A again")];
        let html = list_page(false, List::History, &places, 100);
        let a = html.find("A again").unwrap();
        let b = html.find("<b>B</b>").unwrap();
        assert!(a < b, "newest first");
        assert_eq!(html.matches("href=\"https://a/\"").count(), 1, "each address once");
        assert!(html.contains("https://b/?x=1&amp;y=&lt;2&gt;"), "escaped");
        assert!(list_page(false, List::History, &[], 100).contains("ยังไม่มีประวัติ"));
        assert!(!worth_keeping("file:///home/x/.local/share/phai-browser/page-history.html") && worth_keeping("https://a/"));
    }

    #[test]
    fn own_pages_are_files_filled_whole() {
        // the pages draw their icons into the profile: a test's own folder, never the person's
        if std::env::var_os("PHAI_BROWSER_HOME").is_none() {
            std::env::set_var("PHAI_BROWSER_HOME", std::env::temp_dir().join("phai-browser-test-pages"));
        }
        // every page file well formed, and every {name} it asks for given (none left on the page)
        for (name, t) in PAGES {
            assert!(page::problems(t).is_empty(), "{name}: {:?}", page::problems(t));
        }
        let get = |_: &str| String::new();
        let p = |when, url: &str, title: &str| Place { when, url: url.into(), title: title.into() };
        let filled = [
            ("settings", settings_page(false, &get, "9.9")),
            ("history", list_page(true, List::History, &[p(1, "https://a/", "A")], 10)),
            ("empty", list_page(false, List::Downloads, &[], 10)),
            ("about", about(false, "9.9", Some("10.0"))),
            ("newtab", newtab_page(false)),
            ("profiles", profiles_page(true)),
            ("crashed", crashed_page(false)),
            ("blocked", blocked_page(true)),
            ("bookmarks", manager_page(false, &bm_sample(), "", None, None, "")),
        ];
        for (name, html) in &filled {
            let left: Vec<String> = page::wanted(html).into_iter().filter(|n| html.contains(&format!("{{{n}}}"))).collect();
            // what scripts write with braces is not a name: only names the page files ask for count
            let asked: Vec<String> = PAGES.iter().flat_map(|(_, t)| page::wanted(t)).collect();
            let left: Vec<&String> = left.iter().filter(|n| asked.contains(n)).collect();
            assert!(left.is_empty(), "{name} left {left:?}");
            assert!(!html.contains("<template data-"), "{name}");
            assert!(html.contains("--accent:"), "{name} wears the theme");
        }
        let nt = &filled[4].1;
        assert!(nt.contains("เบราว์เซอร์<b>ไผ่</b>") && nt.contains("Phai Browser") && nt.contains("แต่ละเว็บแยกกล่อง") && nt.contains("icons/phai-globe-") && nt.contains("function turn(el, deg)") && !nt.contains("phai-clock.js"));
        // the script is put in as it is: nothing in it may end the <script> early
        assert!(!CLOCK_JS.to_ascii_lowercase().contains("</script") && !CLOCK_JS.contains("<!--"));
        // each icon drawn once as a picture in its colour, and there
        assert!(nt.contains("ui-window-") && nt.contains("-ffffff.png"));
        let shown: Vec<&str> = nt.split("src=\"icons/ui-").skip(1).filter_map(|r| r.split('"').next()).collect();
        assert!(!shown.is_empty() && shown.iter().all(|f| icon_dir().join(format!("ui-{f}")).is_file()), "{shown:?}");
        assert!(filled[0].1.contains("class=\"on\" href=\"page-settings.html?theme=light\"") || filled[0].1.contains("href=\"page-settings.html?theme=light\""));
        assert_eq!(thousands(387654), "387,654");
        assert_eq!(thousands(12), "12");
    }

    fn bm_sample() -> Vec<crate::marks::Mark> {
        let mut m = Vec::new();
        let f = crate::marks::add_folder(&mut m, crate::marks::BAR, "งาน</script><b>");
        crate::marks::add(&mut m, &f, "https://a.th/?x=1&y=2", "A \"quoted\" </script>");
        crate::marks::add(&mut m, crate::marks::OTHER, "https://b.th/", "");
        m
    }

    #[test]
    fn the_manager_page_carries_every_bookmark_safely() {
        let html = manager_page(true, &bm_sample(), "", Some("x"), None, "ลบ \"A\"");
        // names that look like markup stay words: nothing ends the page's script early
        assert_eq!(html.matches("</script>").count(), 1, "only the page's own");
        assert!(html.contains("A \\\"quoted\\\" <\\/script>"), "kept, escaped for the script");
        assert!(html.contains("\"parent\":\"other\"") && html.contains("Bookmarks bar") && html.contains("Other bookmarks"));
        assert!(html.contains("\"edit\":\"x\""));
        assert!(html.contains("\"undo\":\"ลบ \\\"A\\\"\""), "what can be undone, said");
    }

    /// Writes the browser's own pages into `PHAI_BROWSER_HOME` from its history and bookmarks,
    /// to look at them (`cargo test --release -p phai-browser own_pages_to_look_at -- --ignored`).
    #[test]
    #[ignore]
    fn own_pages_to_look_at() {
        let dir = folder();
        let _ = write_page("history", &list_page(false, List::History, &read(&dir.join("history.txt")), 1000));
        let _ = write_page("bookmarks", &manager_page(false, &crate::marks::load(), "", None, None, ""));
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
/// The name Windows shows (Default apps, Open with), Thai first; the keys keep "Phai Browser".
const SHOWN: &str = "เบราว์เซอร์ไผ่ · Phai Browser";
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
                (CLIENT.to_string(), "", SHOWN),
                (caps.clone(), "ApplicationName", SHOWN),
                (caps.clone(), "ApplicationDescription", SHOWN),
                (caps.clone(), "ApplicationIcon", icon.as_str()),
                (r"HKCU\Software\RegisteredApplications".to_string(), "Phai Browser", caps.as_str()),
                (kind.clone(), "", "เอกสาร HTML · เบราว์เซอร์ไผ่"),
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
