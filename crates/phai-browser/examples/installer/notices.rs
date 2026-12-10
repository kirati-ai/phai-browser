//! `THIRD-PARTY-NOTICES.txt`: what Phai Browser carries that others made, under which licence,
//! with every licence's text and where each source is. Made by make_installer from what is on this
//! machine, never by hand, so it lists exactly what is packed:
//! - Servo, Stylo (phai-css-style), WebRender and SpiderMonkey (MPL-2.0): the commits, and where
//!   Phai's changes to them are (this repository's `patches/`, `crates/phai-css-style`);
//! - SpiderMonkey's own third-party parts (their licence files in the mozjs_sys crate);
//! - every Rust crate built into phai-browser.exe (`cargo metadata`, normal dependencies on
//!   Windows), each crate's own licence files, the same text given once for all who share it;
//! - ANGLE (mozangle's checkout), GStreamer and the libraries under it (GStreamer's own
//!   `share/licenses`), Visual C++'s runtime.
//! A shipped part whose licence cannot be found stops the build: nothing ships without its notice.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

/// The GStreamer parts packed (make_installer's list: Servo's own), with the folder of
/// `share/licenses` that holds each one's licence. gst-plugins-good and gst-libav have no folder
/// there: they are LGPL as GStreamer is (their notice says so).
const GST_LICENCES: &[(&str, &str)] = &[
    ("gstreamer-1.0", "GStreamer core"),
    ("gst-plugins-base-1.0", "GStreamer base plugins"),
    ("gst-plugins-bad-1.0", "GStreamer bad plugins (codecparsers, webrtc, dtls, sctp...)"),
    ("ffmpeg", "FFmpeg (avcodec, avfilter, avformat, avutil, swresample), built LGPL"),
    ("glib", "GLib, GIO, GObject, GModule"),
    ("libffi", "libffi"),
    ("proxy-libintl", "proxy-libintl (intl-8.dll)"),
    ("pcre2", "PCRE2"),
    ("orc", "ORC"),
    ("graphene", "Graphene"),
    ("bzip2", "bzip2"),
    ("zlib", "zlib"),
    ("openssl", "OpenSSL 1.1 (libcrypto, libssl)"),
    ("libjpeg-turbo", "libjpeg-turbo"),
    ("libpng", "libpng"),
    ("libogg", "libogg"),
    ("libvorbis", "libvorbis"),
    ("libtheora", "libtheora"),
    ("opus", "Opus"),
    ("libvpx", "libvpx (in gstvpx)"),
    ("libnice", "libnice"),
    ("mingw-runtime", "MinGW runtime (libwinpthread)"),
];

/// SpiderMonkey's parts from others that are built into it, in mozjs_sys's `mozjs` folder.
const SPIDERMONKEY_PARTS: &[(&str, &str)] = &[
    ("LICENSE", "SpiderMonkey (Mozilla), MPL-2.0"),
    ("js/src/irregexp/LICENSE.v8", "irregexp, V8's regular expressions"),
    ("js/src/xsum/LICENSE", "xsum, exact sums"),
    ("mfbt/double-conversion/LICENSE", "double-conversion"),
    ("modules/fdlibm/src/LICENSE", "fdlibm"),
    ("mozglue/static/lz4/LICENSE", "LZ4"),
    ("third_party/fmt/LICENSE", "{fmt}"),
    ("third_party/function2/LICENSE.txt", "function2"),
];

fn read(p: &Path) -> String {
    std::fs::read(p).map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n")).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// A text's key for sharing it: its words, so the same licence with other line breaks is one.
fn key(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The licence files in a crate's or a part's folder (its top only).
fn licence_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    v.retain(|p| {
        let n = p.file_name().unwrap().to_string_lossy().to_uppercase();
        ["LICEN", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE", "PATENTS"].iter().any(|s| n.starts_with(s))
    });
    v.sort();
    v
}

fn rule(out: &mut String, title: &str) {
    out.push_str(&format!("\n{}\n{title}\n{}\n\n", "=".repeat(78), "=".repeat(78)));
}

/// The crates built into the program (`package`): its normal dependencies on 64-bit Windows.
fn crates(root: &Path, package: &str) -> Vec<serde_json::Value> {
    let o = std::process::Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--offline", "--filter-platform", "x86_64-pc-windows-msvc", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .output()
        .expect("cargo metadata");
    assert!(o.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&o.stderr));
    let m: serde_json::Value = serde_json::from_slice(&o.stdout).expect("cargo metadata's JSON");
    let packages: BTreeMap<&str, &serde_json::Value> = m["packages"].as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap(), p)).collect();
    let nodes: BTreeMap<&str, &serde_json::Value> = m["resolve"]["nodes"].as_array().unwrap().iter().map(|n| (n["id"].as_str().unwrap(), n)).collect();
    let root_id = packages.iter().find(|(_, p)| p["name"] == package).map(|(i, _)| *i).expect("the program in the metadata");
    let (mut seen, mut stack) = (HashSet::new(), vec![root_id]);
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        for d in nodes[id]["deps"].as_array().unwrap() {
            // built into the program: normal dependencies (build scripts' and tests' are not shipped)
            if d["dep_kinds"].as_array().unwrap().iter().any(|k| k["kind"].is_null()) {
                stack.push(d["pkg"].as_str().unwrap());
            }
        }
    }
    let mut v: Vec<serde_json::Value> = seen.iter().filter(|i| **i != root_id).map(|i| packages[i].clone()).collect();
    v.sort_by(|a, b| (a["name"].as_str(), a["version"].as_str()).cmp(&(b["name"].as_str(), b["version"].as_str())));
    v
}

/// Whose a crate is: Phai's own (Phai Studio's and Phai OS's crates), Servo's (its components),
/// or another's.
fn whose(p: &serde_json::Value) -> &'static str {
    let path = p["manifest_path"].as_str().unwrap_or("").replace('\\', "/");
    if path.contains("/phai-studio/") || path.contains("/phai-os/") {
        "phai"
    } else if path.contains("/phai-browser/servo/") || path.contains("/phai-browser/crates/phai-css-style/") || path.contains("/phai-browser/servo-deps/") {
        "servo"
    } else {
        "other"
    }
}

/// The whole notice. `gst` is GStreamer's folder (servo/target/dependencies/gstreamer/1.0/msvc_x86_64).
pub fn make(root: &Path, package: &str, version: &str, gst: &Path) -> String {
    let servo = root.join("servo");
    let commit = std::process::Command::new("git")
        .args(["-C"]).arg(&servo).args(["rev-parse", "HEAD"])
        .output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .expect("Servo's commit (servo/ is a git checkout)");
    let crates = crates(root, package);
    let find = |name: &str| crates.iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("{name} among the crates"));
    let mozjs = find("mozjs_sys");
    let mozjs_dir = Path::new(mozjs["manifest_path"].as_str().unwrap()).parent().unwrap().join("mozjs");
    let gst_version = read(&gst.join("lib/pkgconfig/gstreamer-1.0.pc"))
        .lines().find_map(|l| l.strip_prefix("Version:").map(|v| v.trim().to_string())).expect("GStreamer's version");

    let mut out = String::new();
    out.push_str(&format!("Phai Browser {version}: ส่วนที่ผู้อื่นสร้าง และสัญญาอนุญาตของแต่ละส่วน\n"));
    out.push_str(&format!("Phai Browser {version}: third-party notices\n\n"));
    out.push_str("Phai Browser (Monrak Net) is MIT: https://github.com/kirati-ai/phai-browser\n");
    out.push_str("It is built on the work of the people and projects below, each under its own licence, whose\n");
    out.push_str("text is given here. Where a licence asks that its source be offered, the place is named.\n");
    out.push_str("Phai Browser (Monrak Net) ใช้สัญญาอนุญาต MIT และสร้างบนงานของโครงการด้านล่าง แต่ละส่วนใช้สัญญาของตัวเอง\n");
    out.push_str("ตามข้อความที่ให้ไว้ในไฟล์นี้ ส่วนที่สัญญากำหนดให้เปิดซอร์ส บอกที่อยู่ของซอร์สไว้แล้ว\n");

    // 1. Servo and the engines under MPL-2.0
    rule(&mut out, "1. Servo, Stylo, WebRender, SpiderMonkey (Mozilla Public License 2.0)");
    out.push_str(&format!(
        "Servo: https://github.com/servo/servo at commit {commit}.\n\
         Stylo (as phai-css-style), WebRender {} and SpiderMonkey {} (mozjs_sys) are used with it.\n\
         Phai's changes to these files are MPL-2.0 as the files are, and their source is public:\n\
         - https://github.com/kirati-ai/phai-browser/tree/main/patches (Servo, WebRender, Stylo);\n\
         - https://github.com/kirati-ai/phai-browser/tree/main/crates/phai-css-style (Stylo, whole);\n\
         - SpiderMonkey unchanged: https://crates.io/crates/mozjs_sys/{}.\n\
         The text of the MPL-2.0 follows; the crates of Servo and Stylo listed in part 5 are under it.\n\n",
        find("webrender")["version"].as_str().unwrap(),
        mozjs["version"].as_str().unwrap(),
        mozjs["version"].as_str().unwrap(),
    ));
    out.push_str(&read(&servo.join("LICENSE")));

    // 2. SpiderMonkey's own third-party parts
    rule(&mut out, "2. Parts built into SpiderMonkey");
    out.push_str("ICU (Unicode License v3, its text in part 5 with the ICU4X crates) and zlib (the zlib licence,\n\
                  its text in part 4) are built into SpiderMonkey as well.\n");
    for (file, what) in SPIDERMONKEY_PARTS.iter().skip(1) {
        out.push_str(&format!("\n--- {what} ---\n\n{}\n", read(&mozjs_dir.join(file)).trim_end()));
    }

    // 3. ANGLE and Visual C++
    rule(&mut out, "3. ANGLE (libEGL.dll, libGLESv2.dll) and Visual C++'s runtime");
    let angle = Path::new(find_any(&crates, root, "mozangle").as_str()).join("gfx/angle/checkout/LICENSE");
    out.push_str("ANGLE, built by the mozangle crate: https://chromium.googlesource.com/angle/angle (BSD-3-Clause)\n\n");
    out.push_str(read(&angle).trim_end());
    out.push_str("\n\nmsvcp140.dll, vcruntime140.dll, vcruntime140_1.dll: Microsoft Visual C++ Redistributable,\n\
                  carried beside the program as Microsoft's licence terms for Visual Studio allow.\n\n\
                  The setup program is Phai Studio's phai-setup (MIT, Monrak Net) with Microsoft's windows crate\n\
                  (MIT OR Apache-2.0, its text in part 5).\n");

    // 4. GStreamer
    rule(&mut out, &format!("4. GStreamer {gst_version} and the libraries under it (sound and video)"));
    out.push_str(&format!(
        "GStreamer {gst_version}, its plugins and the libraries below are the binaries of GStreamer's own Windows\n\
         build (MSVC x86_64), unchanged, each its own DLL, so it may be replaced by another build.\n\
         Source: https://gstreamer.freedesktop.org/src/ (gstreamer, gst-plugins-base, gst-plugins-good,\n\
         gst-plugins-bad, gst-libav {gst_version}) and https://gitlab.freedesktop.org/gstreamer/cerbero for how\n\
         the build is made. gst-plugins-good and gst-libav are LGPL-2.1-or-later, as GStreamer is.\n\
         Nothing GPL-only is carried (no x264, no gst-plugins-ugly).\n"
    ));
    let lic = gst.join("share/licenses");
    let mut texts: Vec<(String, String, Vec<String>)> = Vec::new(); // key, text, who
    for (dir, what) in GST_LICENCES {
        // every file of the part's folder is its licence (GStreamer names them `LGPL-2+.txt`, `LICENSE`...)
        let mut files: Vec<_> = std::fs::read_dir(lic.join(dir)).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
        files.sort();
        assert!(!files.is_empty(), "GStreamer's licence for {dir} ({})", lic.join(dir).display());
        for f in files {
            let text = read(&f);
            if f.file_name().unwrap().to_string_lossy().starts_with("README-LICENSE-INFO") {
                continue; // cerbero's "use under these files" line: the files themselves follow
            }
            let k = key(&text);
            match texts.iter_mut().find(|t| t.0 == k) {
                Some(t) => t.2.push(what.to_string()),
                None => texts.push((k, text, vec![what.to_string()])),
            }
        }
    }
    for (_, text, who) in &texts {
        out.push_str(&format!("\n--- {} ---\n\n{}\n", who.join("; "), text.trim_end()));
    }

    // 5. Rust crates
    rule(&mut out, &format!("5. Rust crates built into {package}.exe"));
    let mut texts: Vec<(String, String, BTreeSet<String>)> = Vec::new();
    let mut lines = String::new();
    let mut without = Vec::new();
    for p in &crates {
        let name = format!("{} {}", p["name"].as_str().unwrap(), p["version"].as_str().unwrap());
        let licence = p["license"].as_str().unwrap_or("(see its licence file)");
        let w = whose(p);
        let from = match w {
            "phai" => "Phai (Monrak Net)".to_string(),
            _ => p["repository"].as_str().unwrap_or("").to_string(),
        };
        lines.push_str(&format!("{name:<48} {licence:<32} {from}\n"));
        let dir = Path::new(p["manifest_path"].as_str().unwrap()).parent().unwrap().to_path_buf();
        let files = licence_files(&dir);
        if files.is_empty() {
            if w == "other" {
                let authors: Vec<_> = p["authors"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(str::to_string).collect()).unwrap_or_default();
                without.push(format!("{name}: {licence}, copyright {}", if authors.is_empty() { "its authors".to_string() } else { authors.join(", ") }));
            }
            assert!(p["license"].is_string() || w != "other", "{name}: neither a licence nor its file");
            continue;
        }
        for f in files {
            let text = read(&f);
            let k = key(&text);
            match texts.iter_mut().find(|t| t.0 == k) {
                Some(t) => { t.2.insert(name.clone()); }
                None => texts.push((k, text, BTreeSet::from([name.clone()]))),
            }
        }
    }
    out.push_str(&format!("{} crates. Phai's own are MIT (Monrak Net); Servo's components are MPL-2.0 (part 1).\n\n", crates.len()));
    out.push_str(&lines);
    if !without.is_empty() {
        out.push_str("\nThese carry no licence file of their own; their licence is the one named, whose text is\n\
                      given below for other crates under it:\n");
        for w in &without {
            out.push_str(&format!("- {w}\n"));
        }
    }
    out.push_str("\nThe licence texts, each once, with the crates that carry it:\n");
    for (_, text, who) in &texts {
        let who: Vec<_> = who.iter().cloned().collect();
        out.push_str(&format!("\n--- {} ---\n\n{}\n", who.join(", "), text.trim_end()));
    }
    out
}

/// A crate's folder, among the shipped ones or else at the version Servo's own lock names (ANGLE's
/// DLLs are built by Servo's build, mozangle's build script, so mozangle is in `servo/Cargo.lock`
/// only), in Cargo's registry. Cargo is never run inside `servo/` (its config rebuilds Servo).
fn find_any(crates: &[serde_json::Value], root: &Path, name: &str) -> String {
    if let Some(p) = crates.iter().find(|p| p["name"] == name) {
        return Path::new(p["manifest_path"].as_str().unwrap()).parent().unwrap().display().to_string();
    }
    let lock = read(&root.join("servo/Cargo.lock"));
    let version = lock_version(&lock, name).unwrap_or_else(|| panic!("{name} in servo/Cargo.lock"));
    let home = std::env::var_os("CARGO_HOME").map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(&std::env::var_os("USERPROFILE").expect("USERPROFILE")).join(".cargo"));
    let want = format!("{name}-{version}");
    std::fs::read_dir(home.join("registry/src")).expect("Cargo's registry").flatten()
        .map(|e| e.path().join(&want))
        .find(|p| p.is_dir())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| panic!("{want} in Cargo's registry"))
}

/// The version a Cargo.lock gives a package (its first entry of that name).
fn lock_version(lock: &str, name: &str) -> Option<String> {
    let at = lock.find(&format!("\nname = \"{name}\"\n"))?;
    let rest = &lock[at..];
    let v = rest.find("\nversion = \"")? + "\nversion = \"".len();
    Some(rest[v..v + rest[v..].find('"')?].to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_lock_gives_the_version() {
        let lock = "[[package]]\nname = \"mozangle-x\"\nversion = \"9\"\n\n[[package]]\nname = \"mozangle\"\nversion = \"0.7.1\"\nsource = \"r\"\n";
        assert_eq!(super::lock_version(lock, "mozangle").as_deref(), Some("0.7.1"));
        assert_eq!(super::lock_version(lock, "nothing"), None);
    }

    #[test]
    fn same_licence_other_line_breaks_is_one() {
        assert_eq!(super::key("MIT License\n\nPermission is  hereby"), super::key("MIT License Permission\r\nis hereby"));
    }
}
