//! Downloads: Servo has none of its own, so a link to a file (by its name's ending: .zip, .iso,
//! .exe, .pdf, .docx...) is held back from Servo and fetched here into the person's ดาวน์โหลด
//! folder, with the same HTTPS pieces Servo itself uses (hyper, rustls with aws-lc-rs, Mozilla's
//! root certificates from webpki-roots). Redirects are followed; the file is written as
//! `NAME.part` and renamed when it is whole.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Endings of addresses that are files to keep, not pages to show (media Servo plays itself).
const ENDINGS: &[&str] = &[
    "zip", "7z", "rar", "gz", "tgz", "xz", "bz2", "zst", "tar", "iso", "img", "exe", "msi", "deb", "rpm", "apk", "dmg", "pdf", "doc", "docx", "xls", "xlsx",
    "ppt", "pptx", "odt", "ods", "odp", "csv", "phu", "phai", "bin", "torrent",
];

/// Whether `url` is a file to download (its path's last part ends in one of ENDINGS).
pub fn is_file(url: &url::Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let last = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
    last.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && ENDINGS.contains(&ext.to_ascii_lowercase().as_str()))
}

/// The person's download folder: XDG_DOWNLOAD_DIR when set, else `ดาวน์โหลด` in their home.
pub fn folder() -> PathBuf {
    // the folder chosen in the settings first
    if let Some(d) = crate::places::setting("download_dir").filter(|d| !d.trim().is_empty()) {
        return PathBuf::from(d.trim());
    }
    if let Some(d) = std::env::var_os("XDG_DOWNLOAD_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    // Windows' own Downloads where there is one (as Chrome keeps them), else ดาวน์โหลด
    let windows = home.join("Downloads");
    if cfg!(windows) && windows.is_dir() {
        return windows;
    }
    home.join("ดาวน์โหลด")
}

/// A file name for `url` in `dir`: its path's last part, read as letters (Thai stays Thai),
/// without characters a file name cannot have, and not one already there (`ชื่อ (2).zip`).
pub fn name_for(url: &url::Url, dir: &Path) -> String {
    let last = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
    let read = crate::page::readable(last);
    let mut name: String = read.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect();
    name = name.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    if name.is_empty() {
        name = "ดาวน์โหลด".to_string();
    }
    if !dir.join(&name).exists() {
        return name;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    (2..).map(|n| format!("{stem} ({n}){ext}")).find(|n| !dir.join(n).exists()).unwrap_or(name)
}

/// How a download is going.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Going { got: u64, of: Option<u64> },
    Done(PathBuf),
    Failed(String),
}

/// A download running in its own thread.
pub struct Download {
    pub name: String,
    pub state: Arc<Mutex<State>>,
}

impl Download {
    /// Starts fetching `url` into `dir`.
    /// The file when it is here, or why it is not; None while it comes.
    pub fn done(&self) -> Option<Result<PathBuf, String>> {
        match &*self.state.lock().unwrap_or_else(|e| e.into_inner()) {
            State::Done(f) => Some(Ok(f.clone())),
            State::Failed(e) => Some(Err(e.clone())),
            _ => None,
        }
    }

    pub fn start(url: url::Url, dir: PathBuf) -> Download {
        let _ = std::fs::create_dir_all(&dir);
        let name = name_for(&url, &dir);
        let state = Arc::new(Mutex::new(State::Going { got: 0, of: None }));
        let (s, file) = (state.clone(), dir.join(&name));
        std::thread::spawn(move || {
            let end = match fetch(&url, &file, &s) {
                Ok(()) => State::Done(file),
                Err(e) => State::Failed(e),
            };
            *s.lock().unwrap_or_else(|e| e.into_inner()) = end;
        });
        Download { name, state }
    }

    /// The words for the status line.
    pub fn words(&self) -> String {
        match &*self.state.lock().unwrap_or_else(|e| e.into_inner()) {
            State::Going { got, of: Some(of) } if *of > 0 => format!("กำลังดาวน์โหลด {} · {}%", self.name, got * 100 / of),
            State::Going { got, .. } => format!("กำลังดาวน์โหลด {} · {}", self.name, size(*got)),
            State::Done(p) => {
                // the folder and the name, as the file manager shows them
                let part = |q: Option<&std::ffi::OsStr>| q.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                format!("ดาวน์โหลดแล้ว: {}/{}", part(p.parent().and_then(Path::file_name)), part(p.file_name()))
            }
            State::Failed(e) => format!("ดาวน์โหลด {} ไม่ได้: {e}", self.name),
        }
    }

    /// How far it has come while it comes: Some(Some(part)) with its size known, Some(None)
    /// without; None when it has ended.
    pub fn part(&self) -> Option<Option<(u64, u64)>> {
        match &*self.state.lock().unwrap_or_else(|e| e.into_inner()) {
            State::Going { got, of: Some(of) } if *of > 0 => Some(Some((*got, *of))),
            State::Going { .. } => Some(None),
            _ => None,
        }
    }

    pub fn going(&self) -> bool {
        matches!(*self.state.lock().unwrap_or_else(|e| e.into_inner()), State::Going { .. })
    }
}

/// Bytes as a person reads them.
pub fn size(n: u64) -> String {
    match n {
        n if n >= 1 << 30 => format!("{:.1} GB", n as f64 / (1u64 << 30) as f64),
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / (1u64 << 20) as f64),
        n if n >= 1 << 10 => format!("{} KB", n >> 10),
        n => format!("{n} ไบต์"),
    }
}

/// Fetches `url` into memory for the browser itself (a web app's manifest and icon), without the
/// person's cookies: at most `max` bytes, ten redirects (http and https only), 20 s in all. With
/// `cors_from`, a document's origin, an answer from another origin must allow it
/// (`Access-Control-Allow-Origin` of `*` or that origin), as the manifest's CORS fetch asks.
/// The address it came from at last, and its bytes.
pub fn get(url: &url::Url, max: usize, accept: &str, cors_from: Option<&url::Origin>) -> Result<(url::Url, Vec<u8>), String> {
    use http_body_util::BodyExt;
    if url.scheme() == "data" {
        return data_url(url, max).ok_or_else(|| "a data: address that is not an image".to_string()).map(|b| (url.clone(), b));
    }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let go = async {
            let client = https_client()?;
            let mut at = url.clone();
            for _ in 0..10 {
                if !matches!(at.scheme(), "http" | "https") {
                    return Err(format!("{} is not a web address", at.scheme()));
                }
                let req = hyper::Request::get(at.as_str()).header("user-agent", "PhaiBrowser/0.1").header("accept", accept).body(http_body_util::Empty::new()).map_err(|e| e.to_string())?;
                let res = client.request(req).await.map_err(|e| format!("{e}"))?;
                let status = res.status();
                if status.is_redirection() {
                    let to = res.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("a redirect with nowhere to go")?;
                    at = at.join(to).map_err(|e| e.to_string())?;
                    continue;
                }
                if !status.is_success() {
                    return Err(format!("เซิร์ฟเวอร์ตอบ {}", status.as_u16()));
                }
                if let Some(from) = cors_from.filter(|o| **o != at.origin()) {
                    let allow = res.headers().get("access-control-allow-origin").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
                    if allow != "*" && allow != from.ascii_serialization() {
                        return Err("another site's file that does not allow this one (CORS)".into());
                    }
                }
                if res.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<usize>().ok()).is_some_and(|n| n > max) {
                    return Err(format!("larger than {}", size(max as u64)));
                }
                let mut body = res.into_body();
                let mut out = Vec::new();
                while let Some(frame) = body.frame().await {
                    let frame = frame.map_err(|e| e.to_string())?;
                    if let Some(data) = frame.data_ref() {
                        if out.len() + data.len() > max {
                            return Err(format!("larger than {}", size(max as u64)));
                        }
                        out.extend_from_slice(data);
                    }
                }
                return Ok((at, out));
            }
            Err("ถูกส่งต่อเกินสิบครั้ง".to_string())
        };
        match tokio::time::timeout(std::time::Duration::from_secs(20), go).await {
            Ok(r) => r,
            Err(_) => Err("too slow (20 s)".into()),
        }
    })
}

/// A `data:` address's bytes (base64 or not), when they are at most `max`.
fn data_url(url: &url::Url, max: usize) -> Option<Vec<u8>> {
    use base64::Engine;
    let rest = url.as_str().strip_prefix("data:")?;
    let (head, body) = rest.split_once(',')?;
    let body = percent_decode(body);
    let bytes = if head.to_ascii_lowercase().ends_with(";base64") {
        let clean: Vec<u8> = body.into_iter().filter(|b| !b.is_ascii_whitespace()).collect();
        base64::engine::general_purpose::STANDARD.decode(clean).ok()?
    } else {
        body
    };
    (bytes.len() <= max).then_some(bytes)
}

fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// The HTTPS client the browser's own fetches use (Mozilla's roots, as Servo's).
fn https_client() -> Result<hyper_util::client::legacy::Client<hyper_rustls::HttpsConnector<hyper_util::client::legacy::connect::HttpConnector>, http_body_util::Empty<bytes::Bytes>>, String> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|e| e.to_string())?.with_root_certificates(roots).with_no_client_auth();
    let https = hyper_rustls::HttpsConnectorBuilder::new().with_tls_config(tls).https_or_http().enable_http1().build();
    Ok(hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new()).build(https))
}

fn fetch(url: &url::Url, file: &Path, state: &Arc<Mutex<State>>) -> Result<(), String> {
    use http_body_util::BodyExt;
    use std::io::Write;
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let tls = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|e| e.to_string())?.with_root_certificates(roots).with_no_client_auth();
        let https = hyper_rustls::HttpsConnectorBuilder::new().with_tls_config(tls).https_or_http().enable_http1().build();
        let client: hyper_util::client::legacy::Client<_, http_body_util::Empty<bytes::Bytes>> = hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new()).build(https);
        let mut at = url.clone();
        for _ in 0..10 {
            let req = hyper::Request::get(at.as_str()).header("user-agent", "PhaiBrowser/0.1").body(http_body_util::Empty::new()).map_err(|e| e.to_string())?;
            let res = client.request(req).await.map_err(|e| format!("{e}"))?;
            let status = res.status();
            if status.is_redirection() {
                let to = res.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("a redirect with nowhere to go")?;
                at = at.join(to).map_err(|e| e.to_string())?;
                continue;
            }
            if !status.is_success() {
                return Err(format!("เซิร์ฟเวอร์ตอบ {}", status.as_u16()));
            }
            let of = res.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
            let part = file.with_file_name(format!("{}.part", file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
            let mut body = res.into_body();
            let mut got = 0u64;
            while let Some(frame) = body.frame().await {
                let frame = frame.map_err(|e| e.to_string())?;
                if let Some(data) = frame.data_ref() {
                    out.write_all(data).map_err(|e| e.to_string())?;
                    got += data.len() as u64;
                    *state.lock().unwrap_or_else(|e| e.into_inner()) = State::Going { got, of };
                }
            }
            drop(out);
            if of.is_some_and(|n| n != got) {
                return Err(format!("ได้มา {} จาก {}", size(got), size(of.unwrap_or(0))));
            }
            return std::fs::rename(&part, file).map_err(|e| e.to_string());
        }
        Err("ถูกส่งต่อเกินสิบครั้ง".to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_addresses_give_their_bytes() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert_eq!(data_url(&u("data:image/png;base64,iVBO Rw=="), 100), Some(vec![0x89, 0x50, 0x4e, 0x47]));
        assert_eq!(data_url(&u("data:text/plain,a%20b%zz%4"), 100), Some(b"a b%zz%4".to_vec()));
        assert_eq!(data_url(&u("data:image/png;base64,iVBORw=="), 2), None, "over the limit");
        assert_eq!(data_url(&u("data:image/png;base64,***"), 100), None);
        assert_eq!(get(&u("data:,abc"), 10, "*/*", None).map(|r| r.1), Ok(b"abc".to_vec()));
    }

    #[test]
    fn files_are_told_from_pages() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert!(is_file(&u("https://github.com/kirati-ai/phai-erp/archive/refs/heads/main.zip")));
        assert!(is_file(&u("https://example.org/a/%E0%B8%A3%E0%B8%B2%E0%B8%A2%E0%B8%87%E0%B8%B2%E0%B8%99.PDF?x=1")));
        assert!(!is_file(&u("https://th.wikipedia.org/wiki/หน้าหลัก")));
        assert!(!is_file(&u("https://example.org/index.html")));
        assert!(!is_file(&u("https://example.org/.zip")), "a name, not only an ending");
        assert!(!is_file(&u("file:///home/a/b.zip")), "files here are files already");
    }

    #[test]
    fn names_are_read_as_letters_and_never_taken_twice() {
        let dir = std::env::temp_dir().join(format!("phai-browser-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let u = url::Url::parse("https://example.org/a/%E0%B8%A3%E0%B8%B2%E0%B8%A2%E0%B8%87%E0%B8%B2%E0%B8%99.pdf").unwrap();
        assert_eq!(name_for(&u, &dir), "รายงาน.pdf");
        std::fs::write(dir.join("รายงาน.pdf"), b"x").unwrap();
        assert_eq!(name_for(&u, &dir), "รายงาน (2).pdf");
        let odd = url::Url::parse("https://example.org/a%3Ab%7C.zip").unwrap();
        assert_eq!(name_for(&odd, &dir), "a%3Ab%7C.zip", "escaped ASCII stays escaped, so nothing unsafe");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(size(1536), "1 KB");
        assert_eq!(size(5 << 20), "5.0 MB");
    }
}
