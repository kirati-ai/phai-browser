//! The same Web Platform Tests run in Chrome, to compare (the owner: "chrome ในเครื่องฉันก็มีนี่นา").
//! Chrome installed on this machine runs headless, with a profile of its own in a folder we give
//! it (never the owner's), driven by its DevTools protocol (a websocket); the tests go through
//! the very same rules as Phai Browser's (wpt.rs: our server, `reftest-wait`, fuzzy, pixels).
//!
//!   phai-browser --wpt-chrome ROOT OURS.jsonl OUT.jsonl [TABS]
//!
//! Only the tests Phai Browser did not pass in OURS.jsonl are run: those Chrome fails too are
//! not ours to chase; those Chrome passes are the work to do.

use crate::wpt::{Kind, Tab, Test};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Socket = tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>;

/// One headless Chrome, its one page driven.
pub struct Chrome {
    process: std::process::Child,
    socket: Socket,
    next: u64,
}

fn chrome_exe() -> PathBuf {
    if let Some(p) = std::env::var_os("PHAI_CHROME") {
        return p.into();
    }
    for base in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(b) = std::env::var_os(base) {
            let p = Path::new(&b).join("Google/Chrome/Application/chrome.exe");
            if p.exists() {
                return p;
            }
        }
    }
    "chrome".into()
}

/// A plain HTTP GET to Chrome's DevTools port.
fn get(port: u16, path: &str) -> Option<String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").ok()?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.split_once("\r\n\r\n").map(|(_, b)| b.to_string())
}

impl Chrome {
    pub fn open(profile: &Path) -> Result<Chrome, String> {
        let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
        let _ = std::fs::create_dir_all(profile);
        // a relative path is not Chrome's to resolve: given one, it opened the owner's own Chrome
        // ("Opening in existing browser session") and nothing ran
        let profile = &std::path::absolute(profile).map_err(|e| e.to_string())?;
        let process = std::process::Command::new(chrome_exe())
            .args([
                "--headless=new",
                &format!("--remote-debugging-port={port}"),
                &format!("--user-data-dir={}", profile.display()),
                "--no-first-run",
                "--no-default-browser-check",
                "--hide-scrollbars",
                "--mute-audio",
                "--force-device-scale-factor=1",
                "--window-size=800,600",
                "about:blank",
            ])
            .spawn()
            .map_err(|e| format!("Chrome: {e}"))?;
        // the page's websocket, once Chrome is up
        let start = Instant::now();
        let ws = loop {
            if let Some(list) = get(port, "/json/list") {
                let v: serde_json::Value = serde_json::from_str(&list).unwrap_or_default();
                if let Some(u) = v.as_array().and_then(|a| a.iter().find(|t| t["type"] == "page")).and_then(|t| t["webSocketDebuggerUrl"].as_str()) {
                    break u.to_string();
                }
            }
            if start.elapsed() > Duration::from_secs(30) {
                return Err("Chrome did not start".into());
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        let (socket, _) = tungstenite::connect(ws.as_str()).map_err(|e| format!("Chrome's DevTools: {e}"))?;
        let mut c = Chrome { process, socket, next: 1 };
        c.call("Emulation.setDeviceMetricsOverride", serde_json::json!({"width": 800, "height": 600, "deviceScaleFactor": 1, "mobile": false}), Duration::from_secs(10)).ok_or("Chrome: the page size")?;
        Ok(c)
    }

    /// A DevTools command and its result (events in between are passed over).
    fn call(&mut self, method: &str, params: serde_json::Value, limit: Duration) -> Option<serde_json::Value> {
        let id = self.next;
        self.next += 1;
        if let tungstenite::stream::MaybeTlsStream::Plain(s) = self.socket.get_mut() {
            let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
        }
        let msg = serde_json::json!({"id": id, "method": method, "params": params}).to_string();
        self.socket.send(tungstenite::Message::text(msg)).ok()?;
        let start = Instant::now();
        while start.elapsed() < limit {
            match self.socket.read() {
                Ok(tungstenite::Message::Text(t)) => {
                    let v: serde_json::Value = serde_json::from_str(t.as_str()).unwrap_or_default();
                    if v["id"].as_u64() == Some(id) {
                        return if v.get("error").is_some() { None } else { Some(v["result"].clone()) };
                    }
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Chrome {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Tab for Chrome {
    fn ask(&mut self, js: &str, limit: Duration) -> Option<String> {
        let r = self.call("Runtime.evaluate", serde_json::json!({"expression": format!("String({js})"), "returnByValue": true}), limit)?;
        if r.get("exceptionDetails").is_some() {
            return None;
        }
        r["result"]["value"].as_str().map(str::to_string)
    }
    fn go(&mut self, url: &url::Url) {
        let _ = self.call("Page.navigate", serde_json::json!({"url": url.as_str()}), Duration::from_secs(10));
    }
    fn idle(&mut self) {
        std::thread::sleep(Duration::from_millis(5));
    }
    fn drawn(&mut self) -> Option<crate::page::Picture> {
        // two frames after now
        let _ = self.call("Runtime.evaluate", serde_json::json!({"expression": "new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(1))))", "awaitPromise": true}), Duration::from_secs(5));
        let r = self.call("Page.captureScreenshot", serde_json::json!({"format": "png"}), Duration::from_secs(15))?;
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(r["data"].as_str()?).ok()?;
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let px = &buf[..info.buffer_size()];
        let rgba: Vec<u8> = match info.color_type {
            png::ColorType::Rgba => px.to_vec(),
            png::ColorType::Rgb => px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
            png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            _ => return None,
        };
        Some(crate::page::Picture { width: info.width, height: info.height, rgba })
    }
}

/// Phai Browser's tests that did not pass, from its results.
fn not_passed(ours: &Path) -> Vec<Test> {
    let text = std::fs::read_to_string(ours).unwrap_or_default();
    text.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| {
            let full = v["status"] == "OK" && v["passed"].as_u64().is_some_and(|p| Some(p) == v["total"].as_u64());
            v["status"] != "PASS" && !full
        })
        .filter_map(|v| {
            let kind = match v["kind"].as_str()? {
                "reftest" => Kind::Reftest,
                _ => Kind::Harness,
            };
            Some(Test { path: v["path"].as_str()?.to_string(), kind })
        })
        .collect()
}

pub fn run(root: &Path, ours: &Path, out: &Path, tabs: usize) -> Result<(), String> {
    let tests = Arc::new(not_passed(ours));
    // a run stopped earlier goes on: the tests already in OUT are not run again
    let done: std::collections::HashSet<String> = std::fs::read_to_string(out)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?["path"].as_str().map(str::to_string))
        .collect();
    let todo: Vec<usize> = (0..tests.len()).filter(|&i| !done.contains(&tests[i].path)).collect();
    eprintln!("wpt-chrome: {} tests Phai Browser did not pass, {} to run", tests.len(), todo.len());
    let port = crate::wpt::serve(root.to_path_buf()).map_err(|e| e.to_string())?;
    let base = format!("http://127.0.0.1:{port}/");
    let file = Arc::new(Mutex::new(std::fs::OpenOptions::new().append(true).create(true).open(out).map_err(|e| e.to_string())?));
    let queue = Arc::new(Mutex::new(todo.into_iter()));
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let started = Instant::now();
    let mut threads = Vec::new();
    for t in 0..tabs.max(1) {
        let (tests, file, queue, count, base, root) = (tests.clone(), file.clone(), queue.clone(), count.clone(), base.clone(), root.to_path_buf());
        let profile = out.with_extension(format!("chrome-profile-{t}"));
        threads.push(std::thread::spawn(move || {
            let mut chrome: Option<Chrome> = None;
            loop {
                let Some(i) = queue.lock().ok().and_then(|mut q| q.next()) else { break };
                if chrome.is_none() {
                    chrome = Chrome::open(&profile).map_err(|e| eprintln!("wpt-chrome: {e}")).ok();
                }
                let Some(c) = chrome.as_mut() else { break };
                let test = &tests[i];
                let url = format!("{base}{}", test.path);
                let t0 = Instant::now();
                let mut r = match test.kind {
                    Kind::Harness => crate::wpt::harness(c, &url),
                    Kind::Reftest => crate::wpt::reftest(c, &root, test, &url),
                };
                // a Chrome that stopped answering is started again for the next test
                if r["status"] == "TIMEOUT" && c.ask("1", Duration::from_secs(5)).is_none() {
                    chrome = None;
                }
                r["path"] = test.path.clone().into();
                r["kind"] = if test.kind == Kind::Harness { "testharness" } else { "reftest" }.into();
                r["ms"] = (t0.elapsed().as_millis() as u64).into();
                if let Ok(mut f) = file.lock() {
                    let _ = writeln!(f, "{r}");
                }
                let n = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if n % 200 == 0 {
                    eprintln!("wpt-chrome: {n} run, {:.0} s", started.elapsed().as_secs_f64());
                }
            }
        }));
    }
    for t in threads {
        let _ = t.join();
    }
    eprintln!("wpt-chrome: done in {:.0} s", started.elapsed().as_secs_f64());
    Ok(())
}
