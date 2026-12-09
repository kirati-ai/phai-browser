//! Conformance runs (the owner: Phai Browser must say which JavaScript and CSS it supports):
//! Test262, ECMAScript's own test suite (servo-deps/test262, TC39's, BSD), run inside the
//! browser as the suite says (its INTERPRETING.md): each test in a fresh realm (an iframe),
//! twice unless its flags say once (non-strict and strict), its harness files first, `async`
//! tests finished by `$DONE`, `negative` tests passing only when they throw the error named,
//! module tests as module scripts. Results: one JSON line per run, and a summary by area.
//!
//!   phai-browser --test262 SUITE OUT.jsonl [PATH-FILTER]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A test file's metadata (its `/*--- ... ---*/` block, the parts a runner needs).
#[derive(Default, Debug)]
struct Meta {
    includes: Vec<String>,
    flags: Vec<String>,
    negative: Option<(String, String)>,
}

/// A YAML list written `[a, b]` or as `- a` lines under the key.
fn list(block: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = block.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim_start().strip_prefix(&format!("{key}:")) else { continue };
        let rest = rest.trim();
        if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.split(']').next()) {
            out.extend(inner.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        } else {
            while let Some(next) = lines.peek() {
                match next.trim_start().strip_prefix("- ") {
                    Some(item) => {
                        out.push(item.trim().to_string());
                        lines.next();
                    }
                    None => break,
                }
            }
        }
        break;
    }
    out
}

fn meta(source: &str) -> Meta {
    // a file written with CR alone between lines (Function.prototype.toString's
    // line-terminator tests) has its block read as lines too
    let source = &source.replace("\r\n", "\n").replace('\r', "\n");
    let Some(start) = source.find("/*---") else { return Meta::default() };
    let Some(len) = source[start..].find("---*/") else { return Meta::default() };
    let block = &source[start + 5..start + len];
    let mut m = Meta { includes: list(block, "includes"), flags: list(block, "flags"), negative: None };
    if let Some(at) = block.find("negative:") {
        let after = &block[at..];
        let field = |k: &str| after.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}:")).map(|v| v.trim().to_string()));
        if let (Some(phase), Some(kind)) = (field("phase"), field("type")) {
            m.negative = Some((phase, kind));
        }
    }
    m
}

/// One run of one test: the file, strict or not.
struct Run {
    path: String,
    strict: bool,
    module: bool,
    raw: bool,
    asynchronous: bool,
    includes: Vec<String>,
    negative: Option<String>,
    source: String,
    dir_url: String,
}

/// What the runner page does in the browser: each run in a new iframe, its scripts added
/// through the DOM (so a test's text is never cut by a `</script>` inside it), errors caught by
/// the iframe's own `error` event, results in `window.__results`.
const RUNNER: &str = r#"
window.addEventListener('error', function (e) { window.__err = (window.__err || '') + ' ' + e.message; });
var RESULTS = [], AT = 0;
function finish(i, ok, msg, f) {
  if (RESULTS[i]) return;
  RESULTS[i] = [ok ? 1 : 0, String(msg || '').slice(0, 300)];
  try { f.remove(); } catch (e) {}
  AT = i + 1;
  setTimeout(function () { runOne(i + 1); }, 0);
}
function runOne(i) {
  if (i >= RUNS.length) { window.__done = true; return; }
  var r = RUNS[i];
  var f = document.createElement('iframe');
  document.body.appendChild(f);
  var w = f.contentWindow, d = w.document;
  var err = null, timer = null;
  var done = function (ok, msg) { if (timer) clearTimeout(timer); finish(i, ok, msg, f); };
  // an error of a script $262.evalScript added is evalScript's to throw, not the test's
  w.addEventListener('error', function (e) { if (w.__evalDepth > 0) return; if (err === null) err = e.error || new Error(e.message); e.preventDefault(); });
  w.print = function (m) {
    m = String(m);
    if (m.indexOf('Test262:AsyncTestComplete') === 0) judge(null);
    else if (m.indexOf('Test262:AsyncTestFailure') === 0) done(false, m);
  };
  function name(e) { try { return e && (e.constructor && e.constructor.name || e.name); } catch (x) { return '?'; } }
  function judge(late) {
    var e = err || late;
    if (r.neg) {
      if (e && name(e) === r.neg) done(true);
      else done(false, e ? 'threw ' + name(e) + ' not ' + r.neg : 'expected ' + r.neg);
    } else if (e) {
      var m; try { m = name(e) + ': ' + e.message; } catch (x) { m = String(e); }
      done(false, m);
    } else done(true);
  }
  function add(code, type) {
    var s = d.createElement('script');
    if (type) s.type = type;
    s.text = code;
    (d.head || d.documentElement).appendChild(s);
    return s;
  }
  try {
    // the test's own folder is the frame's base: a module's imports and a script's import()
    // are found from where the test is, as the suite expects
    var b = d.createElement('base'); b.href = r.dir; (d.head || d.documentElement).appendChild(b);
    w.__prelude = PRELUDE;
    if (!r.raw) {
      add(PRELUDE);
      for (var k = 0; k < r.inc.length; k++) add(H[r.inc[k]]);
    }
    if (r.module) {
      // loaded by its address (the server adds the line that says it ran), so a fixture that
      // imports the test back gets this same module, as the suite's cycles expect
      var s = d.createElement('script'); s.type = 'module'; s.src = r.file;
      (d.head || d.documentElement).appendChild(s);
      s.onerror = function () { if (err === null) err = new w.Error('module fetch or link failed'); };
      var started = Date.now();
      (function wait() {
        if (RESULTS[i]) return;
        if (w.__moduleDone || err) { if (r.async && !err) { timer = setTimeout(function () { done(false, 'timeout'); }, 10000); } else judge(null); return; }
        if (Date.now() - started > 5000) { judge(err || (r.neg ? null : new Error('module never ran'))); return; }
        setTimeout(wait, 5);
      })();
    } else {
      add(r.strict ? '"use strict";\n' + r.src : r.src);
      if (r.async && !err) timer = setTimeout(function () { done(false, 'timeout'); }, 10000);
      else judge(null);
    }
  } catch (e) { judge(e); }
}
runOne(0);
"#;

/// `$262`, the host's part (INTERPRETING.md "Host-Defined Functions"), as far as a browser has it.
const PRELUDE: &str = r#"
var $262 = {
  global: globalThis,
  gc: function () { throw new Test262Error('gc() is not offered'); },
  detachArrayBuffer: function (b) { structuredClone(b, { transfer: [b] }); },
  evalScript: function (src) {
    var e = null, h = function (ev) { if (e === null) e = ev.error; ev.preventDefault(); };
    window.addEventListener('error', h);
    window.__evalDepth = (window.__evalDepth || 0) + 1;
    try {
      var s = document.createElement('script'); s.text = src; document.documentElement.appendChild(s);
    } finally {
      window.__evalDepth--;
      window.removeEventListener('error', h);
    }
    if (e) throw e;
  },
  createRealm: function () {
    var f = document.createElement('iframe'); document.documentElement.appendChild(f);
    var w = f.contentWindow; w.__prelude = window.__prelude; w.eval(window.__prelude); return w.$262;
  },
  IsHTMLDDA: document.all,
  agent: (function () {
    // INTERPRETING.md's agents, as workers. The main thread may not wait on messages while a
    // test spins, so all that must be seen at once goes through shared memory (only on the
    // runner's cross-origin isolated pages): C[0] agents running, C[1] broadcasts received,
    // C[2] a lock, C[3] where the next report is written, then the reports (length, chars).
    // Without SharedArrayBuffer there are no agents: start throws, as a host without them.
    var SIZE = 1 << 16, C = null, read = 4, workers = [];
    var WORKER = 'var C, $262 = { agent: { cb: null,' +
      ' receiveBroadcast: function (f) { this.cb = f; },' +
      ' report: function (m) { m = String(m);' +
      '   while (Atomics.compareExchange(C, 2, 0, 1) !== 0) {}' +
      '   var at = C[3]; if (at + 1 + m.length <= C.length) { C[at] = m.length;' +
      '     for (var i = 0; i < m.length; i++) C[at + 1 + i] = m.charCodeAt(i); C[3] = at + 1 + m.length; }' +
      '   Atomics.store(C, 2, 0); },' +
      ' leaving: function () {},' +
      ' sleep: function (ms) { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms); },' +
      ' monotonicNow: function () { return performance.now(); } } };\n' +
      'onmessage = function (e) { var d = e.data;' +
      ' if (d.c) { C = d.c; importScripts(d.src); Atomics.add(C, 0, 1); return; }' +
      ' Atomics.add(C, 1, 1); if ($262.agent.cb) $262.agent.cb(d.sab, d.num); };';
    function spin(until, what) {
      var end = performance.now() + 10000;
      while (!until()) if (performance.now() > end) throw new Error('agent: ' + what + ' timed out');
    }
    return {
      start: function (src) {
        if (typeof SharedArrayBuffer !== 'function') throw new Error('agents need SharedArrayBuffer');
        if (!C) { C = new Int32Array(new SharedArrayBuffer(SIZE * 4)); C[3] = 4; }
        var url = function (t) { return URL.createObjectURL(new Blob([t], { type: 'text/javascript' })); };
        var w = new Worker(url(WORKER)), n = workers.length + 1;
        workers.push(w);
        w.postMessage({ c: C, src: url(src) });
        spin(function () { return Atomics.load(C, 0) >= n; }, 'start');
      },
      broadcast: function (sab, num) {
        Atomics.store(C, 1, 0);
        for (var i = 0; i < workers.length; i++) workers[i].postMessage({ sab: sab, num: num });
        spin(function () { return Atomics.load(C, 1) >= workers.length; }, 'broadcast');
      },
      getReport: function () {
        if (!C) return null;
        while (Atomics.compareExchange(C, 2, 0, 1) !== 0) {}
        var m = null;
        if (read < C[3]) {
          var n = C[read], cs = [];
          for (var i = 0; i < n; i++) cs.push(C[read + 1 + i]);
          read += 1 + n; m = String.fromCharCode.apply(null, cs);
        }
        Atomics.store(C, 2, 0);
        return m;
      },
      sleep: function (ms) { var end = performance.now() + ms; while (performance.now() < end) {} },
      monotonicNow: function () { return performance.now(); }
    };
  })()
};
"#;

/// The host's own `safeBroadcast` (INTERPRETING.md: a host may override the harness's
/// functions): the harness checks that the array can be waited on with `Atomics.wait` on the
/// main thread, which a browser's main thread may never do ([[CanBlock]] is false there); the
/// same check without waiting: an Int32Array or a BigInt64Array on a SharedArrayBuffer. And
/// `$262.agent.setTimeout` bound to the window.
const ATOMICS_HELPER_HOST: &str = r#"
;$262.agent.safeBroadcast = function (typedArray) {
  var Constructor = Object.getPrototypeOf(typedArray).constructor;
  if ((Constructor !== Int32Array && Constructor !== BigInt64Array) ||
      !(typedArray.buffer instanceof SharedArrayBuffer)) {
    throw new Test262Error(Constructor.name + ' cannot be used as a shared typed array.');
  }
  $262.agent.broadcast(typedArray.buffer);
};
// the harness gives the window's own setTimeout to be called as `$262.agent.setTimeout(...)`,
// which a browser refuses (a Window operation called on another object: "Illegal invocation")
$262.agent.setTimeout = function (f, ms) { return setTimeout(f, ms); };
"#;

fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// `%xx` in a path made bytes again (a name with spaces or Thai letters).
fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The file an address asks for: `/suite/...` in the suite, `/batch/...` in the batch folder;
/// its `?query` and `#part` set aside, `%xx` decoded; none for a path that climbs (`..`) or is
/// not one of the two.
fn served_file(path: &str, suite: &Path, work: &Path) -> Option<PathBuf> {
    let path = path.split(['?', '#']).next().unwrap_or("");
    let path = percent_decoded(path);
    let (root, rest) = if let Some(r) = path.strip_prefix("/suite/") {
        (suite, r)
    } else if let Some(r) = path.strip_prefix("/batch/") {
        (work, r)
    } else {
        return None;
    };
    let mut file = root.to_path_buf();
    for part in rest.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return None,
            p if p.contains(':') => return None,
            p => file.push(p),
        }
    }
    Some(file)
}

/// The line a test's file ends with when served, so the runner knows a module test ran.
const DONE_LINE: &str = "\n;globalThis.__moduleDone = 1;\n";

/// A test file of the suite (not a fixture nor a harness file) served with `DONE_LINE` after it:
/// a module test is loaded by its address, and a test that imports a test file gets the line too,
/// which says nothing to it.
fn with_done_line(path: &str, mut body: Vec<u8>) -> Vec<u8> {
    let path = path.split(['?', '#']).next().unwrap_or("");
    if path.starts_with("/suite/test/") && path.ends_with(".js") && !path.contains("_FIXTURE") {
        body.extend_from_slice(DONE_LINE.as_bytes());
    }
    body
}

/// What a file is served as, by its name.
fn content_type(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// A small HTTP server on 127.0.0.1 (a port the system gives) for the suite and the batch pages:
/// module tests import other files, which a browser fetches only from an origin (never from
/// `file:`), and an origin can say COOP and COEP (cross-origin isolation, for `SharedArrayBuffer`
/// once Servo offers it). Each connection its own thread, one answer, then closed: nothing kept.
/// Its address, `http://127.0.0.1:PORT`.
fn serve(suite: PathBuf, work: PathBuf) -> Result<String, String> {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| format!("a local server: {e}"))?;
    let origin = format!("http://{}", listener.local_addr().map_err(|e| e.to_string())?);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (suite, work) = (suite.clone(), work.clone());
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let mut reader = BufReader::new(&stream);
                let mut first = String::new();
                if reader.read_line(&mut first).is_err() {
                    return;
                }
                // the headers read to their end (the request has no body that matters)
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let mut parts = first.split_whitespace();
                let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let file = served_file(path, &suite, &work).filter(|f| f.is_file());
                let body = file.as_ref().and_then(|f| std::fs::read(f).ok()).map(|b| with_done_line(path, b));
                let mut out = &stream;
                let head = |status: &str, kind: &str, len: usize| {
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {len}\r\nCache-Control: no-store\r\n\
                         Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n\
                         Cross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n\r\n"
                    )
                };
                let _ = match (file, body) {
                    (Some(f), Some(b)) => {
                        let sent = out.write_all(head("200 OK", content_type(&f), b.len()).as_bytes());
                        if method == "HEAD" { sent } else { sent.and_then(|_| out.write_all(&b)) }
                    }
                    _ => out.write_all(head("404 Not Found", "text/plain", 0).as_bytes()),
                };
                let _ = out.flush();
            });
        }
    });
    Ok(origin)
}

/// Every test file under `dir` (not the `_FIXTURE` files tests import).
fn tests_in(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            tests_in(&p, out);
        } else if p.extension().is_some_and(|e| e == "js") && !p.to_string_lossy().contains("_FIXTURE") {
            out.push(p);
        }
    }
}

fn runs_for(suite: &Path, file: &Path) -> Vec<Run> {
    let Ok(source) = std::fs::read_to_string(file) else { return vec![] };
    let m = meta(&source);
    let has = |f: &str| m.flags.iter().any(|x| x == f);
    // the browser's main thread may not block (Atomics.wait): CanBlockIsTrue tests do not apply
    if has("CanBlockIsTrue") {
        return vec![];
    }
    let (module, raw, asynchronous) = (has("module"), has("raw"), has("async"));
    let mut includes = Vec::new();
    if !raw {
        includes.extend(["assert.js".to_string(), "sta.js".to_string()]);
        if asynchronous {
            includes.push("doneprintHandle.js".to_string());
        }
        includes.extend(m.includes.iter().cloned());
    }
    let rel = file.strip_prefix(suite).unwrap_or(file).to_string_lossy().replace('\\', "/");
    // its folder on the local server's origin (a module's imports are found from there)
    let dir_url = format!("/suite/{}/", rel.rsplit_once('/').map_or("", |(d, _)| d));
    let modes: &[bool] = if module || raw || has("noStrict") {
        &[false]
    } else if has("onlyStrict") {
        &[true]
    } else {
        &[false, true]
    };
    modes
        .iter()
        .map(|&strict| Run {
            path: rel.clone(),
            strict,
            module,
            raw,
            asynchronous,
            includes: includes.clone(),
            negative: m.negative.as_ref().map(|n| n.1.clone()),
            source: source.clone(),
            dir_url: dir_url.clone(),
        })
        .collect()
}

/// The page that runs `runs`: the harness files they need, once each, and the runner.
fn batch_page(suite: &Path, runs: &[Run]) -> String {
    let mut needed: Vec<&str> = runs.iter().flat_map(|r| r.includes.iter().map(String::as_str)).collect();
    needed.sort();
    needed.dedup();
    let harness: Vec<String> = needed
        .iter()
        .map(|n| {
            let mut text = std::fs::read_to_string(suite.join("harness").join(n)).unwrap_or_default();
            if *n == "atomicsHelper.js" {
                text.push_str(ATOMICS_HELPER_HOST);
            }
            format!("{}:{}", js_string(n), js_string(&text))
        })
        .collect();
    let list: Vec<String> = runs
        .iter()
        .map(|r| {
            format!(
                "{{src:{},file:{},strict:{},module:{},raw:{},async:{},inc:{},neg:{},dir:{}}}",
                if r.module { "''".to_string() } else { js_string(&r.source) },
                js_string(&format!("/suite/{}", r.path)),
                r.strict,
                r.module,
                r.raw,
                r.asynchronous,
                serde_json::to_string(&r.includes).unwrap_or_default(),
                r.negative.as_deref().map(js_string).unwrap_or_else(|| "null".into()),
                js_string(&r.dir_url)
            )
        })
        .collect();
    format!(
        "<!doctype html><meta charset=utf-8><title>test262</title><body><script>var H={{{}}};var PRELUDE={};window.__prelude=PRELUDE;var RUNS=[{}];{}</script>",
        harness.join(","),
        js_string(PRELUDE),
        list.join(","),
        RUNNER
    )
}

fn all_runs(suite: &Path, filter: &str) -> Vec<Run> {
    let mut files = Vec::new();
    tests_in(&suite.join("test"), &mut files);
    let files: Vec<PathBuf> = files.into_iter().filter(|f| f.to_string_lossy().replace('\\', "/").contains(filter)).collect();
    files.iter().flat_map(|f| runs_for(suite, f)).collect()
}

/// Runs Test262 from `suite` (its root), the files whose path holds `filter`, writing a line
/// per run to `out`, then prints a summary by area. Each part runs in a process of its own
/// (this program, `--test262-part`): a test that never ends stops only its part, and the next
/// part goes on after it (Servo starts once a process).
pub fn test262(suite: &Path, out: &Path, filter: &str) -> Result<(), String> {
    let total = all_runs(suite, filter).len();
    eprintln!("test262: {total} runs");
    let _ = std::fs::write(out, "");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut start = 0usize;
    while start < total {
        let status = std::process::Command::new(&exe)
            .args(["--test262-part", &suite.to_string_lossy(), &out.to_string_lossy(), filter, &start.to_string()])
            .status()
            .map_err(|e| e.to_string())?;
        let done = std::fs::read_to_string(out).map(|t| t.lines().count()).unwrap_or(0);
        if status.success() || done >= total {
            break;
        }
        if done <= start {
            return Err(format!("no progress at run {start}"));
        }
        start = done;
    }
    summary(out)
}

/// The summary by area (test/<area>/<part>) from the lines written.
pub fn summary(out: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(out).map_err(|e| e.to_string())?;
    let mut by: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let path = v["path"].as_str().unwrap_or("");
        let ok = v["pass"].as_bool().unwrap_or(false);
        let key: String = path.split('/').skip(1).take(2).collect::<Vec<_>>().join("/");
        let top = path.split('/').nth(1).unwrap_or("").to_string();
        for k in [key, top, "all".to_string()] {
            let e = by.entry(k).or_default();
            e.0 += 1;
            e.1 += ok as usize;
        }
    }
    for (k, (n, p)) in &by {
        println!("{:6.1} %  {:6}/{:<6}  {k}", 100.0 * *p as f64 / *n as f64, p, n);
    }
    Ok(())
}

/// One part: the runs from `start` on, appended to `out`; a run stuck past 20 s is written as a
/// timeout and the process ends (exit code 3) so the next part starts after it.
pub fn test262_part(suite: &Path, out: &Path, filter: &str, start: usize) -> Result<(), String> {
    // a test that brings Servo down ends this part; the parent goes on with the next one
    crate::page::STOP_ON_CRASH.store(true, std::sync::atomic::Ordering::Relaxed);
    let runs = all_runs(suite, filter);
    eprintln!("test262: runs {start} to {}", runs.len());
    let work = std::env::temp_dir().join("phai-test262");
    let _ = std::fs::create_dir_all(&work);
    // the pages and the suite through a local server (modules import from an origin, not `file:`)
    let origin = serve(suite.to_path_buf(), work.clone())?;
    let mut page: Option<crate::page::Page> = None;
    let mut lines = std::fs::OpenOptions::new().append(true).create(true).open(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut results: Vec<(bool, String)> = Vec::with_capacity(runs.len());
    let started = Instant::now();
    const BATCH: usize = 400;
    let mut at = start;
    while at < runs.len() {
        let end = (at + BATCH).min(runs.len());
        // each batch its own file (a new address, so it is loaded and not kept)
        let file = work.join(format!("batch-{at}.html"));
        std::fs::write(&file, batch_page(suite, &runs[at..end])).map_err(|e| e.to_string())?;
        let page_url = url::Url::parse(&format!("{origin}/batch/batch-{at}.html")).map_err(|e| e.to_string())?;
        match &page {
            Some(p) => p.load(page_url.clone()),
            None => page = Some(crate::page::Page::open_as(page_url.clone(), 800, 600, true)?),
        }
        let page = page.as_mut().expect("just opened");
        // the page reports where it is; one stuck past 20 s is a timeout, and the batch goes on
        // from the next run in a new page
        let state: Rc<RefCell<Option<String>>> = Default::default();
        let (mut progress, mut moved) = (0usize, Instant::now());
        let got = loop {
            page.tick();
            std::thread::sleep(Duration::from_millis(5));
            if let Some(s) = state.borrow_mut().take() {
                let (done, n, href, json) = {
                    let mut parts = s.splitn(4, '|');
                    (
                        parts.next() == Some("1"),
                        parts.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0),
                        parts.next().unwrap_or("").to_string(),
                        parts.next().unwrap_or("").to_string(),
                    )
                };
                // an answer from the page before (the new one still loading) is not this batch's
                if href != page_url.as_str() {
                    if moved.elapsed() > Duration::from_secs(20) {
                        break None;
                    }
                    continue;
                }
                if std::env::var_os("PHAI_T262_DEBUG").is_some() {
                    eprintln!("test262: page says done={done} at={n} {}", &json[..json.len().min(300)]);
                }
                if n != progress {
                    progress = n;
                    moved = Instant::now();
                }
                if done {
                    break Some(json);
                }
                if moved.elapsed() > Duration::from_secs(20) {
                    break None;
                }
            }
            if state.borrow().is_none() {
                let st = state.clone();
                let ask = if std::env::var_os("PHAI_T262_DEBUG").is_some() {
                    "(window.__done ? '1' : '0') + '|' + (window.AT || 0) + '|' + location.href + '|' + typeof RUNS + ' ' + (window.__err || '')"
                } else {
                    "(window.__done ? '1' : '0') + '|' + (window.AT || 0) + '|' + location.href + '|' + (window.__done ? JSON.stringify(window.RESULTS) : '')"
                };
                page.eval(ask, move |s| {
                    *st.borrow_mut() = Some(s);
                });
                std::thread::sleep(Duration::from_millis(40));
            }
        };
        match got {
            Some(json) => {
                let v: Vec<(u8, String)> = serde_json::from_str(&json).unwrap_or_default();
                for (i, run) in runs[at..end].iter().enumerate() {
                    let (ok, msg) = v.get(i).map(|(o, m)| (*o == 1, m.clone())).unwrap_or((false, "no result".into()));
                    results.push((ok, msg));
                    let _ = std::io::Write::write_all(&mut lines, format!("{}\n", serde_json::json!({"path": run.path, "strict": run.strict, "pass": ok, "message": results.last().map(|r| r.1.clone())})).as_bytes());
                }
                at = end;
            }
            None => {
                // the runs before the stuck one finished; read them, then the stuck one timed out
                let st: Rc<RefCell<Option<String>>> = Default::default();
                let s2 = st.clone();
                page.eval("JSON.stringify(window.RESULTS || [])", move |s| *s2.borrow_mut() = Some(s));
                let wait = Instant::now();
                while st.borrow().is_none() && wait.elapsed() < Duration::from_secs(5) {
                    page.tick();
                    std::thread::sleep(Duration::from_millis(10));
                }
                let v: Vec<Option<(u8, String)>> = st.borrow().as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
                for (i, run) in runs[at..at + progress].iter().enumerate() {
                    let (ok, msg) = v.get(i).cloned().flatten().map(|(o, m)| (o == 1, m)).unwrap_or((false, "no result".into()));
                    results.push((ok, msg.clone()));
                    let _ = std::io::Write::write_all(&mut lines, format!("{}\n", serde_json::json!({"path": run.path, "strict": run.strict, "pass": ok, "message": msg})).as_bytes());
                }
                let stuck = &runs[at + progress];
                results.push((false, "timeout (20 s)".into()));
                let _ = std::io::Write::write_all(&mut lines, format!("{}\n", serde_json::json!({"path": stuck.path, "strict": stuck.strict, "pass": false, "message": "timeout (20 s)"})).as_bytes());
                // the page is stuck in a loop: this process ends, the next part goes on after it
                std::process::exit(3);
            }
        }
        let passed = results.iter().filter(|r| r.0).count();
        eprintln!("test262: {}/{} runs, {} passed ({:.1} %), {:.0} s", results.len(), runs.len(), passed, 100.0 * passed as f64 / results.len().max(1) as f64, started.elapsed().as_secs_f64());
    }
    Ok(())
}

/// The same Test262 runs in the Chrome installed on this machine, to compare (the owner: "วัดสิ
/// ในเครื่องฉันก็มี chrome อยู่"): the same batches, harness, `$262` and judging as Phai
/// Browser's, served by the same local server; Chrome headless with a profile of its own beside
/// OUT (never the owner's). A run stuck past 20 s is written as a timeout and Chrome is started
/// again for the run after it.
///
///   phai-browser --test262-chrome SUITE OUT.jsonl [PATH-FILTER]
pub fn test262_chrome(suite: &Path, out: &Path, filter: &str) -> Result<(), String> {
    use crate::wpt::Tab;
    let runs = all_runs(suite, filter);
    eprintln!("test262-chrome: {} runs", runs.len());
    let work = std::env::temp_dir().join("phai-test262-chrome");
    let _ = std::fs::create_dir_all(&work);
    let origin = serve(suite.to_path_buf(), work.clone())?;
    let profile = out.with_extension("chrome-profile");
    let mut lines = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut write = |run: &Run, ok: bool, msg: &str| {
        let _ = std::io::Write::write_all(&mut lines, format!("{}\n", serde_json::json!({"path": run.path, "strict": run.strict, "pass": ok, "message": msg})).as_bytes());
    };
    let started = Instant::now();
    let (mut passed, mut done_runs) = (0usize, 0usize);
    let mut chrome: Option<crate::chrome::Chrome> = None;
    const BATCH: usize = 400;
    let mut at = 0usize;
    while at < runs.len() {
        let end = (at + BATCH).min(runs.len());
        let name = format!("batch-{at}.html");
        std::fs::write(work.join(&name), batch_page(suite, &runs[at..end])).map_err(|e| e.to_string())?;
        let page_url = url::Url::parse(&format!("{origin}/batch/{name}")).map_err(|e| e.to_string())?;
        if chrome.is_none() {
            chrome = Some(crate::chrome::Chrome::open(&profile)?);
        }
        let c = chrome.as_mut().expect("just opened");
        c.go(&page_url);
        let (mut progress, mut moved) = (0usize, Instant::now());
        let ask = "(window.__done ? '1' : '0') + '|' + (window.AT || 0) + '|' + location.href + '|' + (window.__done ? JSON.stringify(window.RESULTS) : '')";
        let got = loop {
            std::thread::sleep(Duration::from_millis(50));
            if moved.elapsed() > Duration::from_secs(20) {
                break None;
            }
            let Some(s) = c.ask(ask, Duration::from_secs(5)) else { continue };
            let mut parts = s.splitn(4, '|');
            let (fin, n, href, json) = (parts.next() == Some("1"), parts.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            if href != page_url.as_str() {
                continue;
            }
            if n != progress {
                progress = n;
                moved = Instant::now();
            }
            if fin {
                break Some(json.to_string());
            }
        };
        match got {
            Some(json) => {
                let v: Vec<(u8, String)> = serde_json::from_str(&json).unwrap_or_default();
                for (i, run) in runs[at..end].iter().enumerate() {
                    let (ok, msg) = v.get(i).map(|(o, m)| (*o == 1, m.clone())).unwrap_or((false, "no result".into()));
                    passed += ok as usize;
                    write(run, ok, &msg);
                }
                done_runs += end - at;
                at = end;
            }
            None => {
                // what finished before the stuck run, then the stuck run as a timeout
                let v: Vec<Option<(u8, String)>> = c.ask("JSON.stringify(window.RESULTS || [])", Duration::from_secs(5)).and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
                for (i, run) in runs[at..at + progress].iter().enumerate() {
                    let (ok, msg) = v.get(i).cloned().flatten().map(|(o, m)| (o == 1, m)).unwrap_or((false, "no result".into()));
                    passed += ok as usize;
                    write(run, ok, &msg);
                }
                write(&runs[at + progress], false, "timeout (20 s)");
                done_runs += progress + 1;
                at += progress + 1;
                // a page stuck in a loop: Chrome started again
                chrome = None;
            }
        }
        eprintln!("test262-chrome: {done_runs}/{} runs, {passed} passed ({:.1} %), {:.0} s", runs.len(), 100.0 * passed as f64 / done_runs.max(1) as f64, started.elapsed().as_secs_f64());
    }
    drop(chrome);
    summary(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_gives_only_the_suite_and_the_batches() {
        let (suite, work) = (Path::new("S"), Path::new("W"));
        assert_eq!(served_file("/suite/test/a/b.js", suite, work), Some(Path::new("S").join("test").join("a").join("b.js")));
        assert_eq!(served_file("/batch/batch-0.html", suite, work), Some(Path::new("W").join("batch-0.html")));
        // a query, a part, %xx
        assert_eq!(served_file("/suite/x_FIXTURE.js?a=1#b", suite, work), Some(Path::new("S").join("x_FIXTURE.js")));
        assert_eq!(served_file("/suite/a%20b/%E0%B9%84.js", suite, work), Some(Path::new("S").join("a b").join("ไ.js")));
        // climbing out, another drive, elsewhere, a broken %
        assert_eq!(served_file("/suite/../secret.txt", suite, work), None);
        assert_eq!(served_file("/suite/a/%2e%2e/%2e%2e/x", suite, work), None);
        assert_eq!(served_file("/suite/C:/Windows/win.ini", suite, work), None);
        assert_eq!(served_file("/etc/passwd", suite, work), None);
        assert_eq!(served_file("/suite/a%zz.js", suite, work), Some(Path::new("S").join("a%zz.js")));
    }

    #[test]
    fn a_test_file_says_it_ran_and_a_fixture_does_not() {
        let t = |p: &str| String::from_utf8(with_done_line(p, b"x;".to_vec())).unwrap();
        assert!(t("/suite/test/language/module-code/instn-iee-bndng-let.js").ends_with(DONE_LINE));
        assert_eq!(t("/suite/test/language/module-code/instn-iee-bndng-let_FIXTURE.js"), "x;");
        assert_eq!(t("/suite/harness/assert.js"), "x;");
        assert_eq!(t("/batch/batch-0.html"), "x;");
        // a block written with CR alone between lines
        let m = meta("/*---\rdescription: x\rincludes: [nativeFunctionMatcher.js]\rflags: [onlyStrict]\r---*/\rf();");
        assert_eq!(m.includes, ["nativeFunctionMatcher.js"]);
        assert_eq!(m.flags, ["onlyStrict"]);
    }

    #[test]
    fn a_module_is_served_as_javascript_and_json_as_json() {
        assert!(content_type(Path::new("a.js")).starts_with("text/javascript"));
        assert!(content_type(Path::new("a.mjs")).starts_with("text/javascript"));
        assert!(content_type(Path::new("a.json")).starts_with("application/json"));
        assert!(content_type(Path::new("a.html")).starts_with("text/html"));
    }
}
