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

/// The folder the files are in: `$HOME/.local/share/phai-browser` (USERPROFILE on Windows).
pub fn folder() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    home.join(".local/share/phai-browser")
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
        "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><title>{t}</title><style>\
body{{font-family:'Noto Sans Thai','IBM Plex Sans Thai',sans-serif;background:#0d1f17;color:#e6f5ec;margin:0;padding:28px 40px}}\
h1{{font-weight:600;font-size:26px;margin:0 0 18px}}ul{{list-style:none;padding:0;margin:0}}\
li{{padding:10px 14px;margin:0 0 8px;border-radius:12px;background:rgba(150,255,200,.07)}}\
a{{color:#7ee2b0;text-decoration:none;font-size:17px}}small{{display:block;color:#8fb3a1;font-size:13px;margin-top:3px;word-break:break-all}}\
.none{{color:#8fb3a1}}</style></head><body><h1>{t}</h1><ul>\n{rows}</ul></body></html>\n",
        t = escape(title)
    )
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
    fn times_are_written_the_thai_way() {
        assert_eq!(thai_time(0), "1 ม.ค. 2513 00.00");
        // 2026-12-04 07:30:00 UTC
        assert_eq!(thai_time(1_796_369_400), "4 ธ.ค. 2569 07.30");
        assert_eq!(thai_time(951_782_400), "29 ก.พ. 2543 00.00", "a leap day");
    }
}
