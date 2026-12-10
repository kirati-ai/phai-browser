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
