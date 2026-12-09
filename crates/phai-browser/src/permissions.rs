//! What sites may use, as the person decided (docs/security.md ส6; Chrome's site settings):
//! camera, microphone, location, notifications and the rest, asked in Thai the first time a
//! page wants one, and kept per origin in `permissions.txt` in the profile (`origin feature
//! allow|block` a line, tab-separated). A private window keeps its decisions in memory only.
//! Taken back from the key in the address box or the settings page.
//!
//! What if:
//! - a frame of another site asks: it is asked for under its own origin and both are named
//!   ("maps.example ในหน้า shop.example"), never as the tab's site;
//! - a page asks again and again: one question at a time for each tab, at most [`MOST_WAITING`]
//!   waiting, the rest refused; a question already decided is answered without asking;
//! - the tab goes elsewhere or closes while asked: the question goes, unanswered (refused,
//!   not kept);
//! - an opaque origin (`null`: a sandboxed frame, `data:`) asks: refused, never kept (it has no
//!   site to keep it for);
//! - the file is edited by hand, broken or huge: lines that do not read are skipped, and at most
//!   [`MOST_KEPT`] are read.

use std::sync::Mutex;

use servo::PermissionFeature as F;

/// Most decisions read from the file (the oldest past it are dropped when one is added).
pub const MOST_KEPT: usize = 10_000;

/// Most questions waiting in a window; past it new ones are refused.
pub const MOST_WAITING: usize = 32;

/// One decision: an origin (`https://example.com`), a feature (its key) and allowed or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub origin: String,
    pub feature: String,
    pub allow: bool,
}

/// The decisions, read from the file once (None: not yet), and whether they go to the file.
struct Store {
    kept: Option<Vec<Kept>>,
    private: bool,
}

static STORE: Mutex<Store> = Mutex::new(Store { kept: None, private: false });

/// Counts the changes to the decisions, so a window looks again only after one.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The count of changes so far.
pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

fn changed() {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// A private window: decisions are kept in memory only, and none from the file are used.
pub fn set_private(private: bool) {
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    s.private = private;
    s.kept = if private { Some(Vec::new()) } else { None };
    changed();
}

fn file() -> std::path::PathBuf {
    crate::places::folder().join("permissions.txt")
}

/// Reads `text` as the file's lines.
pub fn parse(text: &str) -> Vec<Kept> {
    text.lines()
        .filter_map(|l| {
            let mut parts = l.split('\t');
            let (origin, feature, allow) = (parts.next()?, parts.next()?, parts.next()?);
            let allow = match allow.trim() {
                "allow" => true,
                "block" => false,
                _ => return None,
            };
            (origin.contains("://") && !feature.is_empty()).then(|| Kept { origin: origin.to_string(), feature: feature.to_string(), allow })
        })
        .take(MOST_KEPT)
        .collect()
}

/// Writes the decisions as the file's lines.
pub fn unparse(kept: &[Kept]) -> String {
    kept.iter().map(|k| format!("{}\t{}\t{}\n", k.origin, k.feature, if k.allow { "allow" } else { "block" })).collect()
}

fn with<R>(f: impl FnOnce(&mut Vec<Kept>, bool) -> R) -> R {
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if s.kept.is_none() {
        s.kept = Some(std::fs::read_to_string(file()).map(|t| parse(&t)).unwrap_or_default());
    }
    let private = s.private;
    f(s.kept.as_mut().expect("read above"), private)
}

fn save(kept: &[Kept], private: bool) {
    if !private {
        let _ = std::fs::create_dir_all(crate::places::folder());
        let _ = std::fs::write(file(), unparse(kept));
    }
}

/// The decision kept for `origin` and `feature`, if any.
pub fn decided(origin: &str, feature: F) -> Option<bool> {
    let key = key(feature);
    with(|kept, _| kept.iter().find(|k| k.origin == origin && k.feature == key).map(|k| k.allow))
}

/// Keeps a decision (in place of an older one for the same origin and feature).
pub fn decide(origin: &str, feature: F, allow: bool) {
    decide_key(origin, key(feature), allow)
}

/// Keeps a decision for the feature of key `key` (the settings page's choice).
pub fn decide_key(origin: &str, key: &str, allow: bool) {
    if !keepable(origin) {
        return;
    }
    with(|kept, private| {
        kept.retain(|k| !(k.origin == origin && k.feature == key));
        if kept.len() >= MOST_KEPT {
            kept.remove(0);
        }
        kept.push(Kept { origin: origin.to_string(), feature: key.to_string(), allow });
        save(kept, private);
    });
    changed();
}

/// Everything kept for `origin`.
pub fn of(origin: &str) -> Vec<Kept> {
    with(|kept, _| kept.iter().filter(|k| k.origin == origin).cloned().collect())
}

/// Everything kept, origin by origin.
pub fn all() -> Vec<Kept> {
    let mut v = with(|kept, _| kept.clone());
    v.sort_by(|a, b| a.origin.cmp(&b.origin).then(a.feature.cmp(&b.feature)));
    v
}

/// Takes back one decision (`feature` None: all of `origin`'s; `origin` empty: all of them).
pub fn forget(origin: &str, feature: Option<&str>) {
    with(|kept, private| {
        kept.retain(|k| !((origin.is_empty() || k.origin == origin) && feature.is_none_or(|f| k.feature == f)));
        save(kept, private);
    });
    changed();
}

/// May a decision be kept for `origin`? Not for an opaque one (`null`), which has no site.
pub fn keepable(origin: &str) -> bool {
    origin.contains("://")
}

/// The feature's key in the file.
pub fn key(feature: F) -> &'static str {
    match feature {
        F::Geolocation => "location",
        F::Notifications => "notifications",
        F::Push => "push",
        F::Midi => "midi",
        F::Camera => "camera",
        F::Microphone => "microphone",
        F::Speaker => "speaker",
        F::DeviceInfo => "device-info",
        F::BackgroundSync => "background-sync",
        F::Bluetooth => "bluetooth",
        F::PersistentStorage => "persistent-storage",
        F::ScreenWakeLock(_) => "screen-wake-lock",
        F::Gamepad => "gamepad",
    }
}

/// What a feature lets a site do, as the question says it ("… ต้องการ<this>"), in Thai or English.
pub fn wants(key: &str, en: bool) -> &'static str {
    let (th, e) = match key {
        "location" => ("รู้ตำแหน่งของคุณ", "know your location"),
        "notifications" => ("แสดงการแจ้งเตือน", "show notifications"),
        "push" => ("ส่งการแจ้งเตือนถึงคุณแม้ปิดหน้าไปแล้ว", "send you notifications when it is closed"),
        "midi" => ("ใช้อุปกรณ์ MIDI", "use your MIDI devices"),
        "camera" => ("ใช้กล้อง", "use your camera"),
        "microphone" => ("ใช้ไมโครโฟน", "use your microphone"),
        "speaker" => ("เลือกลำโพง", "choose your speakers"),
        "device-info" => ("ดูรายชื่อกล้องและอุปกรณ์เสียงของเครื่อง", "see your cameras and sound devices"),
        "background-sync" => ("ทำงานต่อเบื้องหลังหลังปิดหน้า", "finish its work after you leave"),
        "bluetooth" => ("ใช้อุปกรณ์บลูทูธ", "use Bluetooth devices"),
        "persistent-storage" => ("เก็บข้อมูลไว้ในเครื่องนี้อย่างถาวร", "keep its data on this computer for good"),
        "screen-wake-lock" => ("ไม่ให้หน้าจอดับ", "keep your screen on"),
        "gamepad" => ("ใช้จอยเกม", "use your game controllers"),
        _ => ("ใช้สิทธิ์พิเศษ", "use a special permission"),
    };
    if en { e } else { th }
}

/// The feature's name in a list ("กล้อง"), in Thai or English.
pub fn name(key: &str, en: bool) -> &'static str {
    let (th, e) = match key {
        "location" => ("ตำแหน่ง", "Location"),
        "notifications" => ("การแจ้งเตือน", "Notifications"),
        "push" => ("การแจ้งเตือนแบบพุช", "Push notifications"),
        "midi" => ("อุปกรณ์ MIDI", "MIDI devices"),
        "camera" => ("กล้อง", "Camera"),
        "microphone" => ("ไมโครโฟน", "Microphone"),
        "speaker" => ("ลำโพง", "Speakers"),
        "device-info" => ("รายชื่ออุปกรณ์", "Device list"),
        "background-sync" => ("ทำงานเบื้องหลัง", "Background sync"),
        "bluetooth" => ("บลูทูธ", "Bluetooth"),
        "persistent-storage" => ("พื้นที่เก็บข้อมูลถาวร", "Persistent storage"),
        "screen-wake-lock" => ("ไม่ให้หน้าจอดับ", "Keep screen on"),
        "gamepad" => ("จอยเกม", "Game controllers"),
        _ => ("สิทธิ์อื่น", "Other"),
    };
    if en { e } else { th }
}

/// The host to show for an origin (`https://www.example.com:8443` gives `www.example.com:8443`).
pub fn host(origin: &str) -> String {
    url::Url::parse(origin)
        .ok()
        .and_then(|u| u.host_str().map(|h| match u.port() {
            Some(p) => format!("{h}:{p}"),
            None => h.to_string(),
        }))
        .unwrap_or_else(|| origin.to_string())
}

/// Features a site gets without being asked, as Chrome gives them: a game controller and
/// keeping the screen on (for a page that is shown).
pub fn given_unasked(feature: F) -> bool {
    matches!(feature, F::Gamepad | F::ScreenWakeLock(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_back_and_bad_lines_are_skipped() {
        let kept = vec![
            Kept { origin: "https://a.test".into(), feature: "camera".into(), allow: true },
            Kept { origin: "https://b.test:8443".into(), feature: "location".into(), allow: false },
        ];
        let text = unparse(&kept) + "nonsense\nhttps://c.test\tcamera\tmaybe\nnull\tcamera\tallow\n";
        assert_eq!(parse(&text), kept);
    }

    #[test]
    fn the_file_is_read_up_to_its_limit() {
        let text: String = (0..MOST_KEPT + 50).map(|i| format!("https://s{i}.test\tcamera\tallow\n")).collect();
        assert_eq!(parse(&text).len(), MOST_KEPT);
    }

    #[test]
    fn an_opaque_origin_keeps_nothing_and_hosts_show_their_port() {
        assert!(!keepable("null"));
        assert!(keepable("https://a.test"));
        assert_eq!(host("https://www.a.test:8443"), "www.a.test:8443");
        assert_eq!(host("https://a.test"), "a.test");
    }

    #[test]
    fn every_feature_has_words_in_both_languages() {
        for f in [F::Geolocation, F::Notifications, F::Push, F::Midi, F::Camera, F::Microphone, F::Speaker, F::DeviceInfo, F::BackgroundSync, F::Bluetooth, F::PersistentStorage, F::Gamepad] {
            let k = key(f);
            assert_ne!(wants(k, false), wants("?", false), "{k}");
            assert_ne!(name(k, true), name("?", true), "{k}");
        }
    }
}
