//! Sites known to harm (phishing, malware, scams), kept on this machine (docs/security.md ส7):
//! no service is asked about the sites a person visits, as the owner's offline rule says. The
//! lists are plain text, one site a line, read from the profile's `blocked-sites.txt` and every
//! `*.txt` in its `blocked` folder and in the program's own `blocked` folder (lists that come with
//! Phai Browser, or that Phai Server hands out). A line is a host (`bad.example`), a hosts-file
//! line (`0.0.0.0 bad.example`) or `*.bad.example`; `#` starts a comment. A site is listed when
//! its host or any domain above it is (as Safe Browsing looks at a host's suffixes).
//!
//! What if: a list is huge (at most 2,000,000 sites and 256 MB a file are read; a site takes a
//! hash lookup per label, never a walk over the list); a line is broken (skipped); a list is
//! changed while the browser runs (read again from the settings page); the person goes on anyway
//! (that site is let through until the window closes, never kept); the lists are still being
//! read as the first page opens (every tab's address is looked at again once they are read).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

/// At most this many sites are kept, whatever the lists hold.
const MOST_SITES: usize = 2_000_000;
/// A list bigger than this is not read.
const MOST_BYTES: u64 = 256 << 20;
/// Labels looked at above a host (a.b.c.example: five lookups at most).
const MOST_LABELS: usize = 12;

#[derive(Default)]
struct Lists {
    sites: HashSet<String>,
    /// Each list read: its file and how many sites it gave.
    files: Vec<(PathBuf, usize)>,
}

/// Counts each reading of the lists: a window looks at its tabs again when it changes.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Which reading of the lists is in use (0: none yet).
pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::SeqCst)
}

fn lists() -> &'static RwLock<Lists> {
    static L: OnceLock<RwLock<Lists>> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// Sites the person said to go on to, until the window closes.
fn passed() -> &'static Mutex<HashSet<String>> {
    static P: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// The sites of one line of a list: `None` for a comment, a blank or a broken line.
pub fn site_of_line(line: &str) -> Option<String> {
    let line = line.split('#').next()?.trim();
    let mut words = line.split_whitespace();
    let first = words.next()?;
    // a hosts file's line: the address it is sent to, then the name
    let name = if first.parse::<std::net::IpAddr>().is_ok() { words.next()? } else { first };
    let name = name.trim_start_matches("*.").trim_end_matches('.').to_ascii_lowercase();
    let good = name.len() <= 253 &&
        name.contains('.') &&
        !name.starts_with('.') &&
        !name.contains("..") &&
        name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_');
    (good && name != "localhost" && !name.ends_with(".localhost")).then_some(name)
}

/// Every list's file: the profile's, then the program's own.
fn list_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let profile = crate::places::folder();
    files.push(profile.join("blocked-sites.txt"));
    let mut folders = vec![profile.join("blocked")];
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        folders.push(dir.join("blocked"));
    }
    for dir in folders {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let mut found: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt"))).collect();
        found.sort();
        files.extend(found);
    }
    files
}

/// Reads the lists again (as the browser starts, on a thread of its own, and when the settings
/// page asks). The sites are swapped in whole, so a look meanwhile sees the old lists or the new.
pub fn load() {
    let mut fresh = Lists::default();
    for file in list_files() {
        let Ok(meta) = std::fs::metadata(&file) else { continue };
        if meta.len() > MOST_BYTES {
            fresh.files.push((file, 0));
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        let before = fresh.sites.len();
        for line in text.lines() {
            if fresh.sites.len() >= MOST_SITES {
                break;
            }
            if let Some(site) = site_of_line(line) {
                fresh.sites.insert(site);
            }
        }
        let gave = fresh.sites.len() - before;
        fresh.files.push((file, gave));
    }
    *lists().write().unwrap_or_else(|e| e.into_inner()) = fresh;
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// How many sites are listed, and the lists read (each with how many sites it gave).
pub fn counts() -> (usize, Vec<(PathBuf, usize)>) {
    let l = lists().read().unwrap_or_else(|e| e.into_inner());
    (l.sites.len(), l.files.clone())
}

/// The listed site `url` belongs to (its host or a domain above it), unless the person said to
/// go on to it: only for web addresses.
pub fn listed(url: &url::Url) -> Option<String> {
    if !matches!(url.scheme(), "http" | "https" | "ws" | "wss") {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let l = lists().read().unwrap_or_else(|e| e.into_inner());
    let found = listed_in(&l.sites, &host)?;
    drop(l);
    (!passed().lock().unwrap_or_else(|e| e.into_inner()).contains(&found)).then_some(found)
}

fn listed_in(sites: &HashSet<String>, host: &str) -> Option<String> {
    if sites.is_empty() {
        return None;
    }
    let mut at = host;
    for _ in 0..MOST_LABELS {
        if sites.contains(at) {
            return Some(at.to_string());
        }
        // the domain above: "a.b.example" -> "b.example"; never the last label alone
        match at.split_once('.') {
            Some((_, rest)) if rest.contains('.') => at = rest,
            _ => break,
        }
    }
    None
}

/// The person said to go on to `site` (as `listed` gave it): until the window closes.
pub fn go_on(site: &str) {
    let mut p = passed().lock().unwrap_or_else(|e| e.into_inner());
    if p.len() < 1000 {
        p.insert(site.to_ascii_lowercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_a_list() {
        assert_eq!(site_of_line("bad.example"), Some("bad.example".into()));
        assert_eq!(site_of_line("  0.0.0.0   Ads.Bad.Example.  # tracker"), Some("ads.bad.example".into()));
        assert_eq!(site_of_line("127.0.0.1 localhost"), None);
        assert_eq!(site_of_line("*.scam.example"), Some("scam.example".into()));
        assert_eq!(site_of_line("# a comment"), None);
        assert_eq!(site_of_line(""), None);
        assert_eq!(site_of_line("0.0.0.0"), None);
        assert_eq!(site_of_line("com"), None, "a top-level domain alone would list the world");
        assert_eq!(site_of_line("bad..example"), None);
        assert_eq!(site_of_line("<script>.example"), None);
        assert_eq!(site_of_line("ไทย.example"), None, "names are listed as the address has them (punycode)");
        assert_eq!(site_of_line("xn--o3cw4h.example"), Some("xn--o3cw4h.example".into()));
    }

    #[test]
    fn a_site_is_listed_by_its_host_or_a_domain_above() {
        let sites: HashSet<String> = ["bad.example", "phish.co.th"].iter().map(|s| s.to_string()).collect();
        assert_eq!(listed_in(&sites, "bad.example").as_deref(), Some("bad.example"));
        assert_eq!(listed_in(&sites, "login.www.bad.example").as_deref(), Some("bad.example"));
        assert_eq!(listed_in(&sites, "phish.co.th").as_deref(), Some("phish.co.th"));
        assert_eq!(listed_in(&sites, "good.co.th"), None, "a sibling is not listed");
        assert_eq!(listed_in(&sites, "notbad.example"), None, "a name that only ends the same is not");
        assert_eq!(listed_in(&sites, "example"), None);
        // a host of many labels: a few lookups, not one per site of the list
        let long = format!("{}bad.example", "a.".repeat(100));
        assert_eq!(listed_in(&sites, &long), None, "past the labels looked at");
        assert_eq!(listed_in(&sites, &format!("{}bad.example", "a.".repeat(5))).as_deref(), Some("bad.example"));
    }

    #[test]
    fn many_sites_are_found_at_once() {
        let sites: HashSet<String> = (0..200_000).map(|i| format!("s{i}.example")).collect();
        let t = std::time::Instant::now();
        for i in 0..10_000 {
            assert!(listed_in(&sites, &format!("www.s{i}.example")).is_some());
        }
        assert!(t.elapsed().as_millis() < 2000, "{:?}", t.elapsed());
    }
}
