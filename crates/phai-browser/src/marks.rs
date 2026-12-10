//! Bookmarks with folders and an order, as Chrome keeps them (the owner, 2026-12-10: "favorite ควรจะ
//! จัดการได้เหมือนๆ chrome คือมี folder และ list", "มันจะย้ายได้ ด้วยนะ เอาทุก function เลย").
//!
//! Still `bookmarks.txt`, one line each, in the order shown: `when \t url \t title \t parent \t id`.
//! A folder's line has `folder:` for its address. `parent` is a folder's id, [`BAR`] (the bookmarks
//! bar, "") or [`OTHER`] ("other", Chrome's Other bookmarks). A line of three fields (written before
//! folders) is a bookmark on the bar; it is given an id when read and keeps it once written again.

use std::collections::HashSet;
use std::path::PathBuf;

/// The bookmarks bar, and the other bookmarks (Chrome's two roots).
pub const BAR: &str = "";
pub const OTHER: &str = "other";
/// A folder's address in the file.
const FOLDER: &str = "folder:";
/// Folders inside folders at most this deep (a file written by hand that loops is cut there).
const DEEPEST: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub id: String,
    /// The folder it is in ([`BAR`], [`OTHER`] or a folder's id).
    pub parent: String,
    pub when: u64,
    /// Empty for a folder.
    pub url: String,
    /// A bookmark's name, or a folder's.
    pub title: String,
}

impl Mark {
    pub fn is_folder(&self) -> bool {
        self.url.is_empty()
    }
}

pub fn file() -> PathBuf {
    crate::places::folder().join("bookmarks.txt")
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The bookmarks in the file's text, in order. Lines that are not bookmarks are passed over; an
/// id met twice is given a new one; a parent that is no folder puts it on the bar.
pub fn parse(text: &str) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let f: Vec<&str> = l.split('\t').collect();
        let Some(when) = f.first().and_then(|w| w.parse().ok()) else { continue };
        let Some(&url) = f.get(1).filter(|u| !u.is_empty()) else { continue };
        let title = f.get(2).copied().unwrap_or("").to_string();
        let parent = f.get(3).copied().unwrap_or(BAR).to_string();
        let id = f.get(4).copied().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("b{i}"));
        let url = if url == FOLDER { String::new() } else { url.to_string() };
        out.push(Mark { id, parent, when, url, title });
    }
    // ids once each; parents that are folders (a folder can never be its own way down: cut there)
    let mut seen = HashSet::new();
    for m in out.iter_mut() {
        if !seen.insert(m.id.clone()) {
            m.id = new_id_from(&seen, if m.is_folder() { "f" } else { "b" });
            seen.insert(m.id.clone());
        }
    }
    let folders: HashSet<String> = out.iter().filter(|m| m.is_folder()).map(|m| m.id.clone()).collect();
    for i in 0..out.len() {
        let p = out[i].parent.clone();
        if p != BAR && p != OTHER && (!folders.contains(&p) || p == out[i].id) {
            out[i].parent = BAR.into();
        }
    }
    // a loop of folders written by hand (a in b, b in a): the first of it goes to the bar
    for i in 0..out.len() {
        if out[i].is_folder() && path_ids(&out, &out[i].id).len() >= DEEPEST {
            out[i].parent = BAR.into();
        }
    }
    out
}

/// The file's text for `marks` (tabs and line ends in names become spaces).
pub fn text(marks: &[Mark]) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    marks
        .iter()
        .map(|m| format!("{}\t{}\t{}\t{}\t{}\n", m.when, if m.is_folder() { FOLDER.to_string() } else { clean(&m.url) }, clean(&m.title), m.parent, m.id))
        .collect()
}

pub fn load() -> Vec<Mark> {
    parse(&std::fs::read_to_string(file()).unwrap_or_default())
}

/// Written whole (to a file beside, then put in its place: never half a file).
pub fn save(marks: &[Mark]) -> std::io::Result<()> {
    let f = file();
    if let Some(dir) = f.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = f.with_extension("txt.new");
    std::fs::write(&tmp, text(marks))?;
    std::fs::rename(&tmp, &f)
}

fn new_id_from(seen: &HashSet<String>, prefix: &str) -> String {
    (0..).map(|n| format!("{prefix}{n}")).find(|id| !seen.contains(id)).unwrap_or_default()
}

/// A new id at once, whatever the count (the time and a counter: never one already kept, as
/// ids read from the file are `b0`, `f3`... or these).
fn new_id(_marks: &[Mark], prefix: &str) -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    format!("{prefix}{:x}{n:x}", nanos >> 16)
}

pub fn get<'a>(marks: &'a [Mark], id: &str) -> Option<&'a Mark> {
    marks.iter().find(|m| m.id == id)
}

/// What is in folder `parent`, in order.
pub fn children<'a>(marks: &'a [Mark], parent: &str) -> Vec<&'a Mark> {
    marks.iter().filter(|m| m.parent == parent).collect()
}

/// The first bookmark of `url`, wherever it is.
pub fn of_url<'a>(marks: &'a [Mark], url: &str) -> Option<&'a Mark> {
    marks.iter().find(|m| !m.is_folder() && m.url == url)
}

/// The folders from the root down to `id` (its own id last); stops at [`DEEPEST`].
fn path_ids(marks: &[Mark], id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    let mut at = id.to_string();
    while let Some(m) = get(marks, &at) {
        if m.parent == BAR || m.parent == OTHER || out.len() >= DEEPEST {
            break;
        }
        at = m.parent.clone();
        out.push(at.clone());
    }
    out.reverse();
    out
}

/// Whether `id` is `folder` or inside it, however deep.
pub fn within(marks: &[Mark], id: &str, folder: &str) -> bool {
    path_ids(marks, id).iter().any(|p| p == folder)
}

/// The folder's name from its root down (`แถบที่คั่นหน้า › งาน › ลูกค้า`), for menus.
#[cfg(test)]
pub fn path_names(marks: &[Mark], folder: &str, en: bool) -> Vec<String> {
    let root = if folder == OTHER || get(marks, folder).is_some_and(|_| path_ids(marks, folder).first().and_then(|f| get(marks, f)).is_some_and(|m| m.parent == OTHER)) { OTHER } else { BAR };
    let mut out = vec![root_name(root, en)];
    if folder != BAR && folder != OTHER {
        out.extend(path_ids(marks, folder).iter().filter_map(|i| get(marks, i)).map(|m| m.title.clone()));
    }
    out
}

pub fn root_name(root: &str, en: bool) -> String {
    match (root == OTHER, en) {
        (false, false) => "แถบที่คั่นหน้า",
        (false, true) => "Bookmarks bar",
        (true, false) => "ที่คั่นหน้าอื่นๆ",
        (true, true) => "Other bookmarks",
    }
    .into()
}

/// Every folder, as (id, depth, name), roots first, each followed by what is inside it: a tree.
pub fn folders(marks: &[Mark]) -> Vec<(String, usize, String)> {
    fn walk(marks: &[Mark], parent: &str, depth: usize, out: &mut Vec<(String, usize, String)>) {
        if depth > DEEPEST {
            return;
        }
        for m in children(marks, parent).into_iter().filter(|m| m.is_folder()) {
            out.push((m.id.clone(), depth, m.title.clone()));
            walk(marks, &m.id, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    for root in [BAR, OTHER] {
        out.push((root.to_string(), 0, String::new()));
        walk(marks, root, 1, &mut out);
    }
    out
}

/// A bookmark added at the end of `parent`; its id.
pub fn add(marks: &mut Vec<Mark>, parent: &str, url: &str, title: &str) -> String {
    let id = new_id(marks, "b");
    marks.push(Mark { id: id.clone(), parent: parent.into(), when: now(), url: url.into(), title: title.into() });
    id
}

/// A folder added at the end of `parent`; its id.
pub fn add_folder(marks: &mut Vec<Mark>, parent: &str, name: &str) -> String {
    let id = new_id(marks, "f");
    let name = if name.trim().is_empty() { "โฟลเดอร์ใหม่" } else { name.trim() };
    marks.push(Mark { id: id.clone(), parent: parent.into(), when: now(), url: String::new(), title: name.into() });
    id
}

/// Its name changed, and a bookmark's address (a folder keeps none). False when it is not there
/// or the address is no address.
pub fn edit(marks: &mut [Mark], id: &str, title: &str, url: Option<&str>) -> bool {
    let Some(m) = marks.iter_mut().find(|m| m.id == id) else { return false };
    if let Some(u) = url.filter(|_| !m.is_folder()) {
        if u.trim().is_empty() {
            return false;
        }
        m.url = u.trim().into();
    }
    m.title = title.trim().into();
    true
}

/// Taken away, with all inside it (a folder). How many went.
pub fn remove(marks: &mut Vec<Mark>, id: &str) -> usize {
    // the folder, then what is in what is gone, a pass a level (never every one against every one)
    let mut gone: HashSet<String> = marks.iter().filter(|m| m.id == id).map(|m| m.id.clone()).collect();
    loop {
        let more: Vec<String> = marks.iter().filter(|m| !gone.contains(&m.id) && gone.contains(&m.parent)).map(|m| m.id.clone()).collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }
    marks.retain(|m| !gone.contains(&m.id));
    gone.len()
}

/// Moved into folder `parent` at place `at` among what is there (past the end: last). A folder
/// never into itself or one inside it. False when it could not.
pub fn move_to(marks: &mut Vec<Mark>, id: &str, parent: &str, at: usize) -> bool {
    let Some(i) = marks.iter().position(|m| m.id == id) else { return false };
    if parent != BAR && parent != OTHER && (get(marks, parent).is_none_or(|p| !p.is_folder()) || within(marks, parent, id)) {
        return false;
    }
    let mut m = marks.remove(i);
    m.parent = parent.into();
    // the place in the file: before the `at`-th of the new folder's, else after its last
    let places: Vec<usize> = marks.iter().enumerate().filter(|(_, x)| x.parent == parent).map(|(i, _)| i).collect();
    let to = match places.get(at) {
        Some(&p) => p,
        None => places.last().map_or(marks.len(), |&p| p + 1),
    };
    marks.insert(to, m);
    true
}

/// Chrome's bookmarks (its `Bookmarks` JSON) with their folders, the bar's on the bar and the others
/// in Other bookmarks; addresses already in `have` passed over. Added to `marks`; how many.
pub fn import_chrome(marks: &mut Vec<Mark>, json: &str) -> usize {
    fn walk(v: &serde_json::Value, parent: &str, marks: &mut Vec<Mark>, have: &mut HashSet<String>, n: &mut usize, depth: usize) {
        if depth > DEEPEST {
            return;
        }
        for c in v["children"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            match c["type"].as_str() {
                Some("url") => {
                    if let Some(u) = c["url"].as_str().filter(|u| u.starts_with("http") || u.starts_with("file:")) {
                        if have.insert(u.to_string()) {
                            add(marks, parent, u, name);
                            *n += 1;
                        }
                    }
                }
                Some("folder") => {
                    // a folder of the same name there already: filled, not made twice
                    let id = match marks.iter().find(|m| m.is_folder() && m.parent == parent && m.title == name) {
                        Some(m) => m.id.clone(),
                        None => add_folder(marks, parent, name),
                    };
                    walk(c, &id, marks, have, n, depth + 1);
                }
                _ => {}
            }
        }
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return 0 };
    let mut have: HashSet<String> = marks.iter().filter(|m| !m.is_folder()).map(|m| m.url.clone()).collect();
    let mut n = 0;
    walk(&v["roots"]["bookmark_bar"], BAR, marks, &mut have, &mut n, 0);
    for root in ["other", "synced"] {
        walk(&v["roots"][root], OTHER, marks, &mut have, &mut n, 0);
    }
    n
}

/// Chrome's `Bookmarks` files on this computer (each profile's).
pub fn chrome_files() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return Vec::new() };
    let data = PathBuf::from(local).join("Google").join("Chrome").join("User Data");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&data).into_iter().flatten().flatten().map(|e| e.path().join("Bookmarks")).filter(|p| p.is_file()).collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&Mark]) -> Vec<String> {
        v.iter().map(|m| m.id.clone()).collect()
    }

    #[test]
    fn a_file_written_before_folders_reads_as_the_bar() {
        let m = parse("100\thttps://a.th/\tA\n200\thttps://b.th/\tB\nnot a line\n");
        assert_eq!(m.len(), 2);
        assert!(m.iter().all(|m| m.parent == BAR && !m.is_folder()));
        assert_eq!((m[0].id.as_str(), m[1].id.as_str()), ("b0", "b1"));
        // written and read again: the same
        assert_eq!(parse(&text(&m)), m);
        // the old reader (places::parse) still sees the bookmarks, never a folder
        let mut all = m.clone();
        add_folder(&mut all, BAR, "งาน");
        let old = crate::places::parse(&text(&all));
        assert_eq!(old.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    }

    #[test]
    fn folders_hold_bookmarks_in_order_and_move() {
        let mut m = Vec::new();
        let a = add(&mut m, BAR, "https://a.th/", "A");
        let work = add_folder(&mut m, BAR, "งาน");
        let b = add(&mut m, &work, "https://b.th/", "B");
        let c = add(&mut m, &work, "https://c.th/", "C");
        let inner = add_folder(&mut m, &work, "ลูกค้า");
        assert_eq!(ids(&children(&m, BAR)), [a.clone(), work.clone()]);
        assert_eq!(ids(&children(&m, &work)), [b.clone(), c.clone(), inner.clone()]);
        // reordered inside a folder: C first
        assert!(move_to(&mut m, &c, &work, 0));
        assert_eq!(ids(&children(&m, &work)), [c.clone(), b.clone(), inner.clone()]);
        // into another folder, at its end
        assert!(move_to(&mut m, &a, &inner, 99));
        assert_eq!(ids(&children(&m, &inner)), [a.clone()]);
        assert_eq!(ids(&children(&m, BAR)), [work.clone()]);
        // a folder never into itself or what is inside it
        assert!(!move_to(&mut m, &work, &inner, 0));
        assert!(!move_to(&mut m, &work, &work, 0));
        // to Other bookmarks
        assert!(move_to(&mut m, &b, OTHER, 0));
        assert_eq!(path_names(&m, &inner, false), ["แถบที่คั่นหน้า", "งาน", "ลูกค้า"]);
        // the tree of folders
        let tree: Vec<(String, usize)> = folders(&m).into_iter().map(|(i, d, _)| (i, d)).collect();
        assert_eq!(tree, [(BAR.into(), 0), (work.clone(), 1), (inner.clone(), 2), (OTHER.into(), 0)]);
        // kept and read back the same
        assert_eq!(parse(&text(&m)), m);
        // a folder taken away takes what is in it
        assert_eq!(remove(&mut m, &work), 4, "the folder, C, ลูกค้า and A inside it");
        assert_eq!(ids(&m.iter().collect::<Vec<_>>()), [b]);
    }

    #[test]
    fn edited_and_what_if_odd_files() {
        let mut m = Vec::new();
        let a = add(&mut m, BAR, "https://a.th/", "A");
        let f = add_folder(&mut m, BAR, "  ");
        assert_eq!(get(&m, &f).unwrap().title, "โฟลเดอร์ใหม่", "a folder with no name gets one");
        assert!(edit(&mut m, &a, "เอ\tใหม่", Some("https://a2.th/")));
        assert!(!edit(&mut m, &a, "x", Some("  ")), "no address: not changed");
        assert!(edit(&mut m, &f, "งาน", Some("https://never/")));
        assert!(get(&m, &f).unwrap().is_folder(), "a folder takes no address");
        let back = parse(&text(&m));
        assert_eq!(back[0].title, "เอ ใหม่", "a tab in a name is a space in the file");
        // a parent that is no folder, an id twice, a loop written by hand
        let odd = "1\thttps://x/\tX\tnowhere\tb0\n2\thttps://y/\tY\t\tb0\n3\tfolder:\tP\tq\tp\n4\tfolder:\tQ\tp\tq\n";
        let m = parse(odd);
        assert_eq!(m[0].parent, BAR);
        assert_ne!(m[0].id, m[1].id);
        assert!(folders(&m).len() >= 3, "the loop is cut, both folders are reachable");
    }

    #[test]
    fn chromes_bookmarks_come_with_their_folders() {
        let json = r#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","name":"Phai ERP","url":"https://phai-erp.monrak.net/"},{"type":"folder","name":"Thai","children":[{"type":"url","name":"วิกิพีเดีย","url":"https://th.wikipedia.org/"},{"type":"url","name":"x","url":"chrome://settings"}]}]},"other":{"type":"folder","children":[{"type":"url","name":"Monrak","url":"https://monrak.net/"}]}}}"#;
        let mut m = Vec::new();
        assert_eq!(import_chrome(&mut m, json), 3, "chrome:// is not a page to keep");
        let thai = m.iter().find(|x| x.is_folder()).unwrap().id.clone();
        assert_eq!(children(&m, &thai).len(), 1);
        assert_eq!(children(&m, OTHER)[0].title, "Monrak");
        // again: nothing twice, the folder not made twice
        assert_eq!(import_chrome(&mut m, json), 0);
        assert_eq!(m.iter().filter(|x| x.is_folder()).count(), 1);
    }

    #[test]
    fn thousands_of_bookmarks_stay_quick() {
        let mut m = Vec::new();
        let f = add_folder(&mut m, BAR, "many");
        for i in 0..5000 {
            add(&mut m, &f, &format!("https://site{i}.th/"), "x");
        }
        let t = std::time::Instant::now();
        let back = parse(&text(&m));
        assert_eq!(back.len(), 5001);
        let tenth = m[10].id.clone();
        assert!(move_to(&mut m, &tenth, BAR, 0));
        assert_eq!(remove(&mut m, &f), 5000, "the folder and the rest of its bookmarks");
        assert!(t.elapsed().as_millis() < 2000, "{:?}", t.elapsed());
    }
}
