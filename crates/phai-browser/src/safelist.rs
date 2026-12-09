//! Sites known to harm (phishing, malware, scams), kept on this machine (docs/security.md ส7):
//! no service is asked about the sites a person visits, as the owner's offline rule says. The
//! lists are plain text, one site a line, read from the profile's `blocked-sites.txt` and every
//! `*.txt` in its `blocked` folder and in the program's own `blocked` folder (lists that come with
//! Phai Browser, or that Phai Server hands out). A line is a host (`bad.example`), a hosts-file
//! line (`0.0.0.0 bad.example`) or `*.bad.example`; `#` starts a comment. A site is listed when
//! its host or any domain above it is (as Safe Browsing looks at a host's suffixes).
//!
//! The lists Phai Browser fetches itself (`FEEDS`, the owner, 2026-12-09: "โหลดเลย") are
//! downloaded once a day into the profile's `blocked` folder, the whole list (no site a person
//! visits is sent anywhere), and filtered: such lists name a whole service when a page of one of
//! its people deceives (`docs.google.com`, `sites.google.com` were in Phishing.Database on
//! 2026-12-09), so a big service's own names (`OWNED`) and a shared platform's own name
//! (`PLATFORMS`, whose people each have a name below it, still listed) are never taken from a
//! fetched list. A site of a Thai or other public body (`go.th`, `ac.th`... `SOFT`), whose own
//! site was broken into rather than made to deceive, gets a warning the person can pass at once.
//!
//! What if: a list is huge (at most 2,000,000 sites and 256 MB a file are read; each site is kept
//! as a 64-bit hash, about 5 MB for 400,000; a site takes a hash lookup per label, never a walk
//! over the list); a line is broken (skipped); a list is changed while the browser runs (read
//! again from the settings page); the person goes on anyway (that site is let through until the
//! window closes, never kept); the lists are still being read as the first page opens (every
//! tab's address is looked at again once they are read); a download fails, is cut, is an error
//! page, or is nearly empty (the list kept is not replaced: a new one must give at least 1,000
//! sites and half of the old one's); there is no network (tried again within the hour, the old
//! list kept); two windows fetch at once (each writes its own file, then one moves into place).

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, SystemTime};

/// At most this many sites are kept, whatever the lists hold.
const MOST_SITES: usize = 2_000_000;
/// A list bigger than this is not read (nor downloaded).
const MOST_BYTES: u64 = 256 << 20;
/// Labels looked at above a host (a.b.c.example: five lookups at most).
const MOST_LABELS: usize = 12;
/// A fetched list is fetched again after this long.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// A list Phai Browser fetches itself.
pub struct Feed {
    /// Its file in the profile's `blocked` folder: `NAME.txt`.
    pub name: &'static str,
    pub url: &'static str,
    /// Whose it is and its licence, as the settings show it.
    pub source: &'static str,
}

pub const FEEDS: &[Feed] = &[Feed {
    name: "phishing-database",
    url: "https://raw.githubusercontent.com/Phishing-Database/Phishing.Database/master/phishing-domains-ACTIVE.txt",
    source: "Phishing.Database, Mitchell Krog and its contributors (MIT)",
}];

/// Services whose every name is their own: never taken from a fetched list, nor any name below.
const OWNED: &[&str] = &[
    "google.com", "google.co.th", "youtube.com", "gmail.com", "microsoft.com", "live.com", "office.com",
    "microsoftonline.com", "outlook.com", "bing.com", "apple.com", "icloud.com", "facebook.com",
    "instagram.com", "whatsapp.com", "messenger.com", "line.me", "x.com", "twitter.com", "amazon.com",
    "github.com", "gitlab.com", "wikipedia.org", "wikimedia.org", "cloudflare.com", "dropbox.com",
    "zoom.us", "tiktok.com", "shopee.co.th", "lazada.co.th", "mozilla.org", "monrak.net",
];

/// Platforms whose people each get a name below theirs: the platform's own name is never taken
/// from a fetched list (a person's name below it still is).
const PLATFORMS: &[&str] = &[
    "github.io", "githubusercontent.com", "googleusercontent.com", "sharepoint.com", "web.app",
    "firebaseapp.com", "appspot.com", "blogspot.com", "wixsite.com", "weebly.com", "weeblysite.com",
    "000webhostapp.com", "vercel.app", "netlify.app", "pages.dev", "workers.dev", "r2.dev",
    "herokuapp.com", "glitch.me", "ipfs.io", "cloudflare-ipfs.com", "dweb.link", "azurewebsites.net",
    "cloudfront.net", "amazonaws.com", "square.site", "godaddysites.com", "mystrikingly.com",
    "framer.app", "webflow.io", "notion.site", "gitbook.io", "replit.app", "onrender.com", "fly.dev",
    "surge.sh", "translate.goog", "ngrok-free.app", "wordpress.com", "medium.com", "canva.site",
];

/// Public bodies' domains: their sites are broken into, not made to deceive; a softer warning.
const SOFT: &[&str] = &["go.th", "ac.th", "or.th", "mi.th", "gov", "edu", "mil"];

#[derive(Default)]
struct Lists {
    /// Each listed name's hash (`key`).
    sites: HashSet<u64>,
    /// Each list read: its file and how many sites it gave.
    files: Vec<(PathBuf, usize)>,
    /// Names a fetched list gave that were left out (`OWNED`, `PLATFORMS`).
    left_out: usize,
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

/// A name's key: the same for the same name in this program (SipHash with fixed keys).
fn key(name: &str) -> u64 {
    #[allow(deprecated)]
    let mut h = std::hash::SipHasher::new();
    name.hash(&mut h);
    h.finish()
}

/// `name` is `domain` or a name below it.
fn is_under(name: &str, domain: &str) -> bool {
    name == domain || (name.len() > domain.len() && name.ends_with(domain) && name.as_bytes()[name.len() - domain.len() - 1] == b'.')
}

/// A name a fetched list gave that is not taken from it (a big service or a shared platform).
pub fn left_out(name: &str) -> bool {
    OWNED.iter().any(|d| is_under(name, d)) || PLATFORMS.contains(&name)
}

/// A listed site of a public body: the warning can be passed at once.
pub fn soft(site: &str) -> bool {
    SOFT.iter().any(|d| site.len() > d.len() && is_under(site, d))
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

fn profile_lists() -> PathBuf {
    crate::places::folder().join("blocked")
}

/// Every list's file: the profile's, then the program's own; with whether it was fetched (and so
/// filtered).
fn list_files() -> Vec<(PathBuf, bool)> {
    let mut files = vec![(crate::places::folder().join("blocked-sites.txt"), false)];
    let mut folders = vec![profile_lists()];
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        folders.push(dir.join("blocked"));
    }
    for dir in folders {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let mut found: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt"))).collect();
        found.sort();
        files.extend(found.into_iter().map(|p| (p, true)));
    }
    files
}

/// The names of one list's text into `into`: how many it gave, and how many were left out
/// (`filter`: a list from outside, not one the person wrote).
fn read_list(text: &str, filter: bool, into: &mut HashSet<u64>) -> (usize, usize) {
    let before = into.len();
    let mut left = 0;
    for line in text.lines() {
        if into.len() >= MOST_SITES {
            break;
        }
        let Some(site) = site_of_line(line) else { continue };
        if filter && left_out(&site) {
            left += 1;
            continue;
        }
        into.insert(key(&site));
    }
    (into.len() - before, left)
}

/// Reads the lists again (as the browser starts, on a thread of its own, after a fetch, and when
/// the settings page asks). The sites are swapped in whole, so a look meanwhile sees the old
/// lists or the new.
pub fn load() {
    let mut fresh = Lists::default();
    for (file, filter) in list_files() {
        let Ok(meta) = std::fs::metadata(&file) else { continue };
        if meta.len() > MOST_BYTES {
            fresh.files.push((file, 0));
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else { continue };
        let (gave, left) = read_list(&String::from_utf8_lossy(&bytes), filter, &mut fresh.sites);
        fresh.left_out += left;
        fresh.files.push((file, gave));
    }
    fresh.sites.shrink_to_fit();
    *lists().write().unwrap_or_else(|e| e.into_inner()) = fresh;
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// How many sites are listed, and the lists read (each with how many sites it gave).
pub fn counts() -> (usize, Vec<(PathBuf, usize)>) {
    let l = lists().read().unwrap_or_else(|e| e.into_inner());
    (l.sites.len(), l.files.clone())
}

/// How many names of fetched lists were left out (big services, shared platforms).
pub fn left_out_count() -> usize {
    lists().read().unwrap_or_else(|e| e.into_inner()).left_out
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

fn listed_in(sites: &HashSet<u64>, host: &str) -> Option<String> {
    if sites.is_empty() {
        return None;
    }
    let mut at = host;
    for _ in 0..MOST_LABELS {
        if sites.contains(&key(at)) {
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

/// A fetched list's file, and when it was last fetched (its file's time), if it was.
pub fn fetched(feed: &Feed) -> (PathBuf, Option<SystemTime>) {
    let file = profile_lists().join(format!("{}.txt", feed.name));
    let when = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    (file, when)
}

/// Whether a fetched list may take the place of the one kept: enough sites, and not far fewer
/// than before (a cut download, an error page, a list emptied by mistake).
fn may_replace(new_sites: usize, old_sites: usize) -> bool {
    new_sites >= 1000 && new_sites >= old_sites / 2
}

/// Fetches each list that is a day old (`now`: every one), then reads the lists again if one
/// came. What each gave: its name and the sites it has, or why not.
pub fn update(now: bool) -> Vec<(&'static str, Result<usize, String>)> {
    let mut said = Vec::new();
    let mut any = false;
    for feed in FEEDS {
        let (file, when) = fetched(feed);
        let fresh = when.and_then(|w| SystemTime::now().duration_since(w).ok()).is_some_and(|age| age < EVERY);
        if fresh && !now {
            continue;
        }
        let got = fetch(feed, &file);
        any |= got.is_ok();
        said.push((feed.name, got));
    }
    if any {
        load();
    }
    said
}

fn fetch(feed: &Feed, file: &Path) -> Result<usize, String> {
    let dir = file.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{}.{}.part", feed.name, std::process::id()));
    let cleanup = |e: String| {
        let _ = std::fs::remove_file(&part);
        Err(e)
    };
    let max = MOST_BYTES.to_string();
    let part_s = part.to_string_lossy().to_string();
    let out = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args(["-s", "-L", "--compressed", "--proto", "=https", "--proto-redir", "=https", "--max-time", "600", "--max-filesize", &max, "-w", "%{http_code}", "-o", &part_s, feed.url])
        .output();
    let out = match out {
        Ok(o) => o,
        Err(e) => return cleanup(format!("curl: {e}")),
    };
    let status = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || status != "200" {
        return cleanup(format!("HTTP {status}"));
    }
    let Ok(bytes) = std::fs::read(&part) else { return cleanup("no file".into()) };
    let mut sites = HashSet::new();
    let (new_sites, _) = read_list(&String::from_utf8_lossy(&bytes), true, &mut sites);
    let old_sites = std::fs::read(file).map(|b| read_list(&String::from_utf8_lossy(&b), true, &mut HashSet::new()).0).unwrap_or(0);
    if !may_replace(new_sites, old_sites) {
        return cleanup(format!("{new_sites} sites, kept the list of {old_sites}"));
    }
    if let Err(e) = std::fs::rename(&part, file) {
        return cleanup(e.to_string());
    }
    Ok(new_sites)
}

/// As the browser starts: the lists read, then fetched when a day old, then looked at each hour
/// for as long as the browser runs (on a thread of its own).
pub fn keep() {
    load();
    loop {
        update(false);
        std::thread::sleep(Duration::from_secs(60 * 60));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> HashSet<u64> {
        names.iter().map(|s| key(s)).collect()
    }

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
        // lines seen in Phishing.Database: a tab after the name, a path, an address with a query
        assert_eq!(site_of_line("akarllc.com\t"), Some("akarllc.com".into()));
        assert_eq!(site_of_line("40.70.42.104?rid=8i4dr5f"), None);
        assert_eq!(site_of_line("%20mandrillapp.com"), None);
    }

    #[test]
    fn a_site_is_listed_by_its_host_or_a_domain_above() {
        let sites = set(&["bad.example", "phish.co.th"]);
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
        let sites: HashSet<u64> = (0..200_000).map(|i| key(&format!("s{i}.example"))).collect();
        let t = std::time::Instant::now();
        for i in 0..10_000 {
            assert!(listed_in(&sites, &format!("www.s{i}.example")).is_some());
        }
        assert!(t.elapsed().as_millis() < 2000, "{:?}", t.elapsed());
    }

    #[test]
    fn a_fetched_list_never_takes_a_whole_service() {
        // as Phishing.Database had them on 2026-12-09
        let list = "docs.google.com\nsites.google.com\ncloudflare-ipfs.com\nbad.000webhostapp.com\n000webhostapp.com\nfake-bank.example\nlogin.microsoftonline.com.evil.example\nnotgoogle.com\n";
        let mut fetched = HashSet::new();
        let (gave, left) = read_list(list, true, &mut fetched);
        assert_eq!((gave, left), (4, 4));
        assert_eq!(listed_in(&fetched, "docs.google.com"), None, "Google Docs for everyone");
        assert_eq!(listed_in(&fetched, "x.000webhostapp.com"), None, "another person's site on the platform");
        assert!(listed_in(&fetched, "bad.000webhostapp.com").is_some(), "the one person's site");
        assert!(listed_in(&fetched, "login.microsoftonline.com.evil.example").is_some(), "a look-alike is no Microsoft");
        assert!(listed_in(&fetched, "notgoogle.com").is_some(), "a name that only ends the same is not Google");
        // the person's own list is taken as written
        let mut own = HashSet::new();
        assert_eq!(read_list(list, false, &mut own), (8, 0));
    }

    #[test]
    fn a_public_bodys_site_gets_the_soft_warning() {
        assert!(soft("banann.go.th") && soft("blog.acl.ac.th") && soft("x.state.gov"));
        assert!(!soft("go.th") && !soft("drglam.co.th") && !soft("bad.example") && !soft("cargo.th"));
    }

    #[test]
    fn a_fetch_replaces_the_list_only_with_a_list() {
        assert!(may_replace(393_000, 390_000));
        assert!(may_replace(1000, 0), "the first list");
        assert!(!may_replace(0, 0), "an error page, nothing of a list");
        assert!(!may_replace(999, 0));
        assert!(!may_replace(150_000, 393_000), "a cut download");
    }

    /// The real list, if one was downloaded (`PHAI_SAFELIST=<file>`): how long and how much.
    #[test]
    #[ignore]
    fn a_real_list() {
        let Ok(path) = std::env::var("PHAI_SAFELIST") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let t = std::time::Instant::now();
        let mut sites = HashSet::new();
        let (gave, left) = read_list(&text, true, &mut sites);
        sites.shrink_to_fit();
        let read = t.elapsed();
        let t = std::time::Instant::now();
        let hits = (0..100_000).filter(|i| listed_in(&sites, &format!("www.s{i}.example")).is_some()).count();
        eprintln!("{gave} sites, {left} left out, read in {read:?}, about {} MB, 100,000 looks in {:?} ({hits} found)", sites.capacity() * 9 / (1 << 20), t.elapsed());
    }
}
