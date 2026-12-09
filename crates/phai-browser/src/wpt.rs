//! Web Platform Tests run inside Phai Browser (the owner: say which CSS and HTML it supports):
//! the tests in `servo/tests/wpt/tests` served from 127.0.0.1 by a small server of our own (as
//! the suite's wptserve does: `.any.js` and `.window.js` wrapped into pages, `{{host}}` and
//! `{{ports}}` in `.sub.` files, `.headers` files), then
//! - testharness tests: our own `testharnessreport.js` keeps every subtest's result;
//! - reftests: the test and its references drawn at 800 x 600 once `reftest-wait` is gone and
//!   fonts are loaded, compared pixel by pixel within the test's `fuzzy` allowance.
//!
//!   phai-browser --wpt ROOT OUT.jsonl [PATH-FILTER] [PROCESSES]
//!
//! Parts run in processes of their own, several at once (Servo starts once a process; a test
//! that never ends stops only its part).

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

const SKIP_DIRS: [&str; 8] = ["support", "resources", "tools", "reference", "references", "common", "crashtests", ".git"];

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Harness,
    Reftest,
}

/// A test: its path under the root (as served), and what it is.
pub(crate) struct Test {
    pub path: String,
    pub kind: Kind,
}

fn walk(root: &Path, dir: &Path, filter: &str, out: &mut Vec<Test>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if p.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                walk(root, &p, filter, out);
            }
            continue;
        }
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if !rel.contains(filter) {
            continue;
        }
        if let Some(base) = name.strip_suffix(".any.js").or(name.strip_suffix(".window.js")) {
            let page = if name.ends_with(".any.js") { format!("{base}.any.html") } else { format!("{base}.window.html") };
            out.push(Test { path: rel.replace(&name, &page), kind: Kind::Harness });
            continue;
        }
        let markup = [".html", ".htm", ".xht", ".xhtml", ".svg"].iter().any(|e| name.ends_with(e));
        if !markup || name.contains("-ref.") || name.contains("-notref.") || name.contains("-manual") || name.contains("-ref-") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let text = String::from_utf8_lossy(&bytes[..bytes.len().min(20000)]).to_string();
        if text.contains("/resources/testharness.js") {
            out.push(Test { path: rel, kind: Kind::Harness });
        } else if text.contains("rel=\"match\"") || text.contains("rel='match'") || text.contains("rel=match") || text.contains("rel=\"mismatch\"") {
            out.push(Test { path: rel, kind: Kind::Reftest });
        }
    }
}

fn tests(root: &Path, filter: &str) -> Vec<Test> {
    let mut out = Vec::new();
    // the deepest folder the filter names (css/css-grid/...) is walked, so nothing else is read
    let parts: Vec<&str> = filter.split('/').collect();
    let top = (0..=parts.len()).rev().map(|n| parts[..n].join("/")).find(|t| root.join(t).is_dir()).unwrap_or_default();
    walk(root, &root.join(&top), filter, &mut out);
    out
}

/// The tests, found once and kept in `list` (a line each: `h` or `r`, a tab, the path): the
/// parts and a run going on later read the list instead of walking thousands of files again.
fn tests_kept(root: &Path, filter: &str, list: &Path) -> Vec<Test> {
    if let Ok(text) = std::fs::read_to_string(list) {
        let kept: Vec<Test> = text
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(k, p)| Test { path: p.to_string(), kind: if k == "r" { Kind::Reftest } else { Kind::Harness } })
            .collect();
        if !kept.is_empty() {
            return kept;
        }
    }
    let found = tests(root, filter);
    let text: String = found.iter().map(|t| format!("{}\t{}\n", if t.kind == Kind::Reftest { "r" } else { "h" }, t.path)).collect();
    let _ = std::fs::write(list, text);
    found
}

// ---------------------------------------------------------------- the server

/// Our own report: every subtest's result kept where the runner reads it.
const REPORT: &str = r#"
add_completion_callback(function (tests, status) {
  window.__wpt = { status: status.status, message: status.message || '',
    tests: tests.map(function (t) { return [t.name, t.status, t.message || '']; }) };
});
"#;

fn mime(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("");
    match ext {
        "html" | "htm" => "text/html; charset=utf-8",
        "xht" | "xhtml" => "application/xhtml+xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "xml" => "application/xml",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// `// META: script=...` lines of a `.any.js` / `.window.js` file, as wptserve reads them.
fn meta_scripts(js: &str) -> Vec<String> {
    js.lines()
        .take_while(|l| l.starts_with("//") || l.trim().is_empty())
        .filter_map(|l| l.trim_start_matches('/').trim().strip_prefix("META:").map(str::trim).and_then(|m| m.strip_prefix("script=")).map(|s| s.trim().to_string()))
        .collect()
}

/// The file under `root` that address path `path` names, or `None` for one that would leave it
/// or that Windows would read as something else: `..`, a drive (`C:`), a network path (`\\host`,
/// which Windows would wait on), a device (`CON`, `NUL`, `COM1`... with any ending), a stream
/// (`a:b`), a control character. Found by fuzzing (`phai-browser --fuzz run wpt-server`).
fn file_under(root: &Path, path: &str) -> Option<std::path::PathBuf> {
    let mut file = root.to_path_buf();
    for part in path.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        let stem = part.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") ||
            ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
        if part == ".." || device || part.ends_with(['.', ' ']) || part.chars().any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
            return None;
        }
        file.push(part);
    }
    Some(file)
}

pub(crate) fn respond(root: &Path, port: u16, target: &str) -> (u16, String, Vec<u8>, Vec<(String, String)>) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let path = percent_decode(path);
    let not_found = || (404, "text/plain".to_string(), b"not found".to_vec(), vec![]);
    if path == "/resources/testharnessreport.js" {
        return (200, "text/javascript".into(), REPORT.as_bytes().to_vec(), vec![]);
    }
    // .any.html / .window.html: the .js wrapped into a page
    for (suffix, js_suffix) in [(".any.html", ".any.js"), (".window.html", ".window.js")] {
        if let Some(base) = path.strip_suffix(suffix) {
            let js_path = format!("{base}{js_suffix}");
            let Some(js_file) = file_under(root, &js_path) else { return not_found() };
            if let Ok(js) = std::fs::read_to_string(js_file) {
                let name = js_path.rsplit('/').next().unwrap_or("");
                let extra: String = meta_scripts(&js).iter().map(|s| format!("<script src=\"{s}\"></script>\n")).collect();
                let page = format!(
                    "<!doctype html><meta charset=utf-8><script>self.GLOBAL = {{isWindow: () => true, isWorker: () => false, isShadowRealm: () => false}};</script>\n<script src=\"/resources/testharness.js\"></script>\n<script src=\"/resources/testharnessreport.js\"></script>\n{extra}<div id=log></div>\n<script src=\"{name}\"></script>\n"
                );
                return (200, "text/html; charset=utf-8".into(), page.into_bytes(), vec![]);
            }
        }
    }
    let Some(file) = file_under(root, &path) else { return not_found() };
    let Ok(mut body) = std::fs::read(&file) else { return not_found() };
    let mut headers = Vec::new();
    let mut ctype = mime(&path).to_string();
    // a .headers file beside it adds or changes headers
    if let Ok(h) = std::fs::read_to_string(format!("{}.headers", file.display())) {
        for line in h.lines() {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-type") {
                    ctype = v.trim().to_string();
                } else {
                    headers.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
        }
    }
    // .sub. files: wptserve's templates, the ones a single host has
    if path.contains(".sub.") {
        let text = String::from_utf8_lossy(&body).to_string();
        let mut out = String::new();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("{{") {
            out.push_str(&rest[..at]);
            let Some(end) = rest[at..].find("}}") else { break };
            let key = rest[at + 2..at + end].trim();
            let value = if key.starts_with("host") || key.starts_with("domains[") || key.starts_with("hosts[") {
                "127.0.0.1".to_string()
            } else if key.starts_with("ports[") {
                port.to_string()
            } else if let Some(name) = key.strip_prefix("GET[").and_then(|k| k.strip_suffix(']')) {
                query.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| percent_decode(v))).unwrap_or_default()
            } else if key == "uuid()" {
                format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
            } else if key.starts_with("location[") {
                format!("http://127.0.0.1:{port}")
            } else {
                String::new()
            };
            out.push_str(&value);
            rest = &rest[at + end + 2..];
        }
        out.push_str(rest);
        body = out.into_bytes();
    }
    (200, ctype, body, headers)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        // two hex digits after %, read as bytes (a slice of the text could cut a letter in two)
        if b[i] == b'%' && i + 3 <= b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Serves `root` on 127.0.0.1 (a port of the system's choosing), each request in its own thread.
pub(crate) fn serve(root: PathBuf) -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let root = root.clone();
            std::thread::spawn(move || {
                let mut stream = stream;
                let mut reader = BufReader::new(stream.try_clone().expect("a stream"));
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let target = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                // the rest of the request (headers; a body is not read)
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).map(|n| n == 0).unwrap_or(true) || h == "\r\n" || h == "\n" {
                        break;
                    }
                }
                let (code, ctype, body, headers) = respond(&root, port, &target);
                let reason = if code == 200 { "OK" } else { "Not Found" };
                let mut head = format!("HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n", body.len());
                for (k, v) in headers {
                    head.push_str(&format!("{k}: {v}\r\n"));
                }
                head.push_str("\r\n");
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
                let mut sink = [0u8; 64];
                let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
                let _ = stream.read(&mut sink);
            });
        }
    });
    Ok(port)
}

// ---------------------------------------------------------------- running

/// A browser tab the tests run in: Phai Browser's own page, or Chrome's (chrome.rs) to compare.
pub(crate) trait Tab {
    /// Asks the page `js` and waits up to `limit` for its answer (a string).
    fn ask(&mut self, js: &str, limit: Duration) -> Option<String>;
    /// Starts loading `url`.
    fn go(&mut self, url: &url::Url);
    /// Lets the browser work a moment.
    fn idle(&mut self);
    /// The page as drawn in a frame after now.
    fn drawn(&mut self) -> Option<crate::page::Picture>;
}

impl Tab for crate::page::Page {
    fn ask(&mut self, js: &str, limit: Duration) -> Option<String> {
        let got: Rc<RefCell<Option<String>>> = Default::default();
        let g = got.clone();
        self.eval(js, move |s| *g.borrow_mut() = Some(s));
        let start = Instant::now();
        while got.borrow().is_none() && start.elapsed() < limit {
            self.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        let answer = got.borrow_mut().take();
        answer
    }
    fn go(&mut self, url: &url::Url) {
        self.load(url.clone());
    }
    fn idle(&mut self) {
        self.tick();
        std::thread::sleep(Duration::from_millis(3));
    }
    fn drawn(&mut self) -> Option<crate::page::Picture> {
        let before = self.frames;
        let start = Instant::now();
        while self.frames <= before + 1 && start.elapsed() < Duration::from_millis(400) {
            self.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        self.picture.as_ref().map(|p| crate::page::Picture { width: p.width, height: p.height, rgba: p.rgba.clone() })
    }
}

fn ask<T: Tab>(page: &mut T, js: &str, limit: Duration) -> Option<String> {
    page.ask(js, limit)
}

/// Loads `url` and waits until the page is it (not the one before) and has loaded.
fn load<T: Tab>(page: &mut T, url: &str, limit: Duration) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    page.go(&u);
    let start = Instant::now();
    while start.elapsed() < limit {
        page.idle();
        if let Some(a) = ask(page, "location.href + '|' + document.readyState", Duration::from_secs(2)) {
            if a.starts_with(url) && a.ends_with("|complete") {
                return true;
            }
        }
    }
    false
}

/// A testharness test: its subtests' results, or why there are none.
pub(crate) fn harness<T: Tab>(page: &mut T, url: &str) -> serde_json::Value {
    if !load(page, url, Duration::from_secs(30)) {
        return serde_json::json!({"status": "TIMEOUT", "passed": 0, "total": 1, "message": "did not load"});
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if let Some(a) = ask(page, "window.__wpt ? JSON.stringify(window.__wpt) : ''", Duration::from_secs(5)) {
            if !a.is_empty() {
                let v: serde_json::Value = serde_json::from_str(&a).unwrap_or_default();
                let tests = v["tests"].as_array().cloned().unwrap_or_default();
                let passed = tests.iter().filter(|t| t[1].as_i64() == Some(0)).count();
                let status = ["OK", "ERROR", "TIMEOUT", "PRECONDITION_FAILED"].get(v["status"].as_u64().unwrap_or(1) as usize).copied().unwrap_or("ERROR");
                let failed: Vec<String> = tests.iter().filter(|t| t[1].as_i64() != Some(0)).take(3).map(|t| format!("{}: {}", t[0].as_str().unwrap_or(""), t[2].as_str().unwrap_or(""))).collect();
                return serde_json::json!({"status": status, "passed": passed, "total": tests.len().max(1), "message": format!("{} {}", v["message"].as_str().unwrap_or(""), failed.join(" | ")).trim().chars().take(400).collect::<String>()});
            }
        }
        page.idle();
    }
    serde_json::json!({"status": "TIMEOUT", "passed": 0, "total": 1, "message": "no result in 30 s"})
}

/// The page drawn once it is ready (no `reftest-wait`, fonts loaded) and a frame after that.
fn screenshot<T: Tab>(page: &mut T, url: &str) -> Option<crate::page::Picture> {
    if !load(page, url, Duration::from_secs(30)) {
        return None;
    }
    let start = Instant::now();
    loop {
        let ready = ask(page, "(!document.documentElement.classList.contains('reftest-wait') && (!document.fonts || document.fonts.status == 'loaded')) ? '1' : '0'", Duration::from_secs(5));
        if ready.as_deref() == Some("1") {
            break;
        }
        if start.elapsed() > Duration::from_secs(20) {
            return None;
        }
        page.idle();
    }
    // a frame drawn after it was ready
    page.drawn()
}

/// The test's `fuzzy` allowance for `reference` (largest channel difference, pixels that may
/// differ), from its `<meta name=fuzzy>`; (0, 0) when it has none.
fn fuzzy(source: &str, reference: &str) -> (u32, u64) {
    let mut allow = (0u32, 0u64);
    for (at, _) in source.match_indices("name=\"fuzzy\"").chain(source.match_indices("name=fuzzy")) {
        let tag_start = source[..at].rfind('<').unwrap_or(0);
        let tag = &source[tag_start..source[at..].find('>').map(|e| at + e).unwrap_or(source.len())];
        let Some(c) = tag.find("content=") else { continue };
        let content = tag[c + 8..].trim_start_matches(['"', '\'']).split(['"', '\'']).next().unwrap_or("");
        // "ref.html:maxDifference=0-3;totalPixels=0-100" names the reference it is for
        let (for_ref, spec) = match content.split_once(':') {
            Some((r, s)) if !r.contains('=') => (Some(r), s),
            _ => (None, content),
        };
        if for_ref.is_some_and(|r| !reference.ends_with(r)) {
            continue;
        }
        let top = |v: &str| v.rsplit('-').next().and_then(|x| x.trim().parse::<u64>().ok()).unwrap_or(0);
        for part in spec.split(';') {
            let (k, v) = part.split_once('=').map(|(k, v)| (k.trim(), v)).unwrap_or(("", part));
            match k {
                "maxDifference" => allow.0 = top(v) as u32,
                "totalPixels" => allow.1 = top(v),
                // positional: "0-3;0-100"
                "" if allow.0 == 0 && !part.contains('=') => allow.0 = top(v) as u32,
                _ => {}
            }
        }
        if !spec.contains('=') {
            let parts: Vec<&str> = spec.split(';').collect();
            if parts.len() == 2 {
                allow = (top(parts[0]) as u32, top(parts[1]));
            }
        }
    }
    allow
}

/// Pixels that differ, and by how much at most.
fn compare(a: &crate::page::Picture, b: &crate::page::Picture) -> (u64, u32) {
    if a.width != b.width || a.height != b.height {
        return (u64::MAX, 255);
    }
    let (mut n, mut most) = (0u64, 0u32);
    for (p, q) in a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)) {
        let d = (0..3).map(|i| (p[i] as i32 - q[i] as i32).unsigned_abs()).max().unwrap_or(0);
        if d > 0 {
            n += 1;
            most = most.max(d);
        }
    }
    (n, most)
}

/// The references of a reftest: (url, must match).
fn references(source: &str, test_url: &str) -> Vec<(String, bool)> {
    let Ok(base) = url::Url::parse(test_url) else { return vec![] };
    let mut out = Vec::new();
    let lower = source.to_ascii_lowercase();
    for (at, _) in lower.match_indices("<link") {
        let end = lower[at..].find('>').map(|e| at + e).unwrap_or(lower.len());
        let tag = &source[at..end];
        let t = &lower[at..end];
        let rel = if t.contains("\"mismatch\"") || t.contains("'mismatch'") || t.contains("=mismatch") {
            false
        } else if t.contains("\"match\"") || t.contains("'match'") || t.contains("=match") {
            true
        } else {
            continue;
        };
        if let Some(h) = t.find("href=") {
            let v = tag[h + 5..].trim_start_matches(['"', '\'']);
            let href: String = v.chars().take_while(|c| *c != '"' && *c != '\'' && !c.is_whitespace() && *c != '>').collect();
            if let Ok(u) = base.join(&href) {
                out.push((u.to_string(), rel));
            }
        }
    }
    out
}

pub(crate) fn reftest<T: Tab>(page: &mut T, root: &Path, test: &Test, url: &str) -> serde_json::Value {
    let source = std::fs::read_to_string(root.join(&test.path)).unwrap_or_default();
    let refs = references(&source, url);
    if refs.is_empty() {
        return serde_json::json!({"status": "ERROR", "passed": 0, "total": 1, "message": "no reference"});
    }
    let Some(shot) = screenshot(page, url) else {
        return serde_json::json!({"status": "TIMEOUT", "passed": 0, "total": 1, "message": "the test did not settle"});
    };
    for (r, must_match) in &refs {
        let Some(reference) = screenshot(page, r) else {
            return serde_json::json!({"status": "TIMEOUT", "passed": 0, "total": 1, "message": format!("{r} did not settle")});
        };
        let (n, most) = compare(&shot, &reference);
        let (allow_diff, allow_px) = fuzzy(&source, r);
        let same = n == 0 || (most <= allow_diff && n <= allow_px);
        if same != *must_match {
            return serde_json::json!({"status": "FAIL", "passed": 0, "total": 1, "message": format!("{} {r}: {n} pixels differ, by up to {most}", if *must_match { "!=" } else { "==" })});
        }
    }
    serde_json::json!({"status": "PASS", "passed": 1, "total": 1, "message": ""})
}

/// One process's share: every `step`-th test from `first`, appended to `out` (a line each).
pub fn part(root: &Path, out: &Path, filter: &str, first: usize, step: usize) -> Result<(), String> {
    // a test that brings Servo down ends this part; the parent goes on with the next one
    crate::page::STOP_ON_CRASH.store(true, std::sync::atomic::Ordering::Relaxed);
    let all = tests_kept(root, filter, &out.with_extension("tests"));
    // PHAI_WPT_BASE: the suite's own wptserve (tools/wptserve.py) in place of ours
    let base = match std::env::var("PHAI_WPT_BASE") {
        Ok(base) if !base.is_empty() => if base.ends_with('/') { base } else { format!("{base}/") },
        _ => {
            let port = serve(root.to_path_buf()).map_err(|e| e.to_string())?;
            format!("http://127.0.0.1:{port}/")
        },
    };
    let blank = url::Url::parse(&format!("{base}resources/blank.html")).map_err(|e| e.to_string())?;
    let blank_url = blank.to_string();
    let mut page = crate::page::Page::open_as(blank, 800, 600, true)?;
    // the first page loaded before any test (a load asked earlier is lost)
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if ask(&mut page, "location.href + '|' + document.readyState", Duration::from_secs(2)).is_some_and(|a| a.starts_with(&blank_url) && a.ends_with("|complete")) {
            break;
        }
        page.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut lines = std::fs::OpenOptions::new().append(true).create(true).open(out).map_err(|e| e.to_string())?;
    for test in all.iter().skip(first).step_by(step.max(1)) {
        let url = format!("{base}{}", test.path);
        let started = Instant::now();
        let mut r = match test.kind {
            Kind::Harness => harness(&mut page, &url),
            Kind::Reftest => reftest(&mut page, root, test, &url),
        };
        r["path"] = test.path.clone().into();
        r["kind"] = if test.kind == Kind::Harness { "testharness" } else { "reftest" }.into();
        r["ms"] = (started.elapsed().as_millis() as u64).into();
        let _ = writeln!(lines, "{r}");
        // after a test that never settled the engine is not to be trusted (it answers, but no
        // page settles again): this process ends, a fresh one goes on from the next test (4); a
        // page stuck in a loop does not answer at all (3)
        if r["status"] == "TIMEOUT" {
            if ask(&mut page, "1", Duration::from_secs(5)).is_none() {
                std::process::exit(3);
            }
            std::process::exit(4);
        }
    }
    Ok(())
}

/// Runs the tests under `root` whose path holds `filter`, in `processes` processes at once,
/// each in parts so a stuck test ends only its part; a line per test in `out`.
pub fn run(root: &Path, out: &Path, filter: &str, processes: usize) -> Result<(), String> {
    let list = std::path::PathBuf::from(format!("{}.tests", out.display()));
    let all = tests_kept(root, filter, &list);
    let total = all.len();
    eprintln!("wpt: {total} tests in {filter}");
    let _ = std::fs::write(out, "");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let started = Instant::now();
    // each process takes every n-th test. A part's file is kept: a run stopped earlier goes on
    // from where each part's lines stop. A part that ends before its last test (a stuck test,
    // a crash) or writes nothing for three minutes (hung) is started again after the test it
    // was on, which is written down as TIMEOUT.
    let n = processes.max(1);
    let part_of = |i: usize| format!("{}.{i}", out.display());
    let lines_of = |i: usize| std::fs::read_to_string(part_of(i)).map(|t| t.lines().count()).unwrap_or(0);
    let wanted = |i: usize| if i < total { (total - i).div_ceil(n) } else { 0 };
    let spawn = |i: usize, first: usize| std::process::Command::new(&exe).args(["--wpt-part", &root.to_string_lossy(), &part_of(i), filter, &first.to_string(), &n.to_string()]).spawn().ok();
    // (part, child, lines when last seen, since when)
    let mut workers: Vec<(usize, std::process::Child, usize, Instant)> = Vec::new();
    for i in 0..n {
        let done = lines_of(i);
        if done < wanted(i) {
            if let Some(c) = spawn(i, i + done * n) {
                workers.push((i, c, done, Instant::now()));
            }
        }
    }
    let mut said = Instant::now();
    while !workers.is_empty() {
        std::thread::sleep(Duration::from_millis(500));
        let mut still = Vec::new();
        for (i, mut child, seen, since) in workers {
            let done = lines_of(i);
            let (seen, since) = if done != seen { (done, Instant::now()) } else { (seen, since) };
            let ended = match child.try_wait() {
                // its line written: a fresh process from the next test
                Ok(Some(status)) if status.code() == Some(4) => {
                    let done = lines_of(i);
                    if done < wanted(i) {
                        if let Some(c) = spawn(i, i + done * n) {
                            still.push((i, c, done, Instant::now()));
                        }
                    }
                    continue;
                }
                Ok(Some(_)) => true,
                Ok(None) if since.elapsed() > Duration::from_secs(180) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    true
                }
                Ok(None) => false,
                Err(_) => true,
            };
            if !ended {
                still.push((i, child, seen, since));
                continue;
            }
            let done = lines_of(i);
            if done >= wanted(i) {
                continue;
            }
            // the test it was on, skipped
            let skipped = all.get(i + done * n).map(|t| t.path.clone()).unwrap_or_default();
            let _ = std::fs::OpenOptions::new().append(true).create(true).open(part_of(i)).and_then(|mut f| writeln!(f, "{}", serde_json::json!({"path": skipped, "status": "TIMEOUT", "passed": 0, "total": 1, "message": "the page never answered, or the engine stopped"})));
            let next = i + (done + 1) * n;
            if next < total {
                if let Some(c) = spawn(i, next) {
                    still.push((i, c, done + 1, Instant::now()));
                }
            }
        }
        workers = still;
        if said.elapsed() >= Duration::from_secs(30) {
            said = Instant::now();
            let done: usize = (0..n).map(lines_of).sum();
            eprintln!("wpt: {done}/{total} tests, {:.0} s", started.elapsed().as_secs_f64());
        }
    }
    // the parts joined into `out`
    let mut all = String::new();
    for i in 0..n {
        let part = format!("{}.{i}", out.display());
        all.push_str(&std::fs::read_to_string(&part).unwrap_or_default());
        let _ = std::fs::remove_file(part);
    }
    std::fs::write(out, all).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&list);
    eprintln!("wpt: done in {:.0} s", started.elapsed().as_secs_f64());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runners_server_stays_in_its_folder() {
        let root = std::env::temp_dir().join(format!("phai-wpt-root-{}", std::process::id()));
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("a/t.html"), "ok").unwrap();
        assert_eq!(respond(&root, 1, "/a/t.html").0, 200);
        assert_eq!(respond(&root, 1, "/a/%74.html").0, 200);
        // found by fuzzing: out of the folder, a network path Windows waits on, a cut letter
        for bad in ["/../../Windows/win.ini", "//./%2e%2e/./..//../../Windows/win.ini", "/\\../../Windows/win.ini", "\\/s/t.html", "\\\\host\\share\\a.html", "/C:/Windows/win.ini", "/a/CON", "/a/nul.txt", "/a/COM1.js", "/a/t.html:stream", "/a/t.html."] {
            assert_eq!(respond(&root, 1, bad).0, 404, "{bad}");
        }
        assert_eq!(percent_decode("/a%e0%b8%81%"), "/aก%");
        assert_eq!(percent_decode("/%ก"), "/%ก");
        assert_eq!(percent_decode("%4"), "%4");
        let _ = std::fs::remove_dir_all(&root);
    }
}
