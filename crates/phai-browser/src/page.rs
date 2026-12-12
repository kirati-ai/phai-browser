//! A page drawn by Servo in software: its pixels, for the shell to paint into its form's page area
//! (HANDOFF, "the shell's design"). Servo is used as a library through its embedding API
//! (ServoBuilder, WebViewBuilder, SoftwareRenderingContext); nothing of servoshell is copied.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::{
    DevicePoint, EventLoopWaker, InputEvent, KeyState, KeyboardEvent, LoadStatus, Modifiers, MouseButton, MouseButtonAction, MouseButtonEvent, MouseMoveEvent,
    NamedKey, RenderingContext, Servo, ServoBuilder, SoftwareRenderingContext, WebView, WebViewBuilder, WebViewDelegate, WebViewPoint, WheelDelta, WheelEvent,
    WheelMode,
};

/// Servo, when it has work for the window's thread (a frame ready): the window's loop woken at
/// once, so the frame is shown now and not at the loop's next 16 ms (Chrome shows a frame as
/// soon as it is drawn).
#[derive(Clone)]
struct Waker;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(Waker)
    }
    fn wake(&self) {
        phai_ui::drawn::wake();
    }
}

/// Stylo's switches for what Phai turned on in it: set in each process that reads CSS (the
/// browser's, and each site's process: `processes::run_child`), before the first stylesheet.
pub fn style_switches() {
    // CSS counters (counter-reset, counter-increment, counter-set): Phai's counters in Servo's
    // layout (patches/servo/0006) need Stylo to read them; Servo's preferences have no switch
    // for it. Set before Servo starts, so its own stylesheet is read with them.
    // (PHAI_COUNTERS_OFF=1: without them, to compare in a test)
    if std::env::var_os("PHAI_COUNTERS_OFF").is_none() {
        stylo_static_prefs::set_pref!("layout.css.counters.enabled", true);
    }
    // CSS containment (contain, content-visibility, contain-intrinsic-size): patches/servo/0008
    // and patches/stylo/0003; PHAI_CONTAIN_OFF=1 to compare without
    if std::env::var_os("PHAI_CONTAIN_OFF").is_none() {
        stylo_static_prefs::set_pref!("layout.css.contain.enabled", true);
    }
    // SVG inside a page: transform-box and the SVG properties (stop-color, paint-order...), so
    // the page's CSS reaches what resvg draws (patches/servo/0009)
    stylo_static_prefs::set_pref!("layout.css.transform-box.enabled", true);
    // scrollbar-color and scrollbar-width, which the browser's scrollbar takes
    stylo_static_prefs::set_pref!("layout.css.scrollbar-styling.enabled", true);
    stylo_static_prefs::set_pref!("layout.css.svg-properties.enabled", true);
    // Vertical writing (writing-mode, text-orientation, text-combine-upright): Servo's
    // preference above does not reach Stylo before the first stylesheets are read, so the
    // property was never parsed; grid lays it out (patches/servo/0011).
    // PHAI_WRITING_MODE_OFF=1 to compare without
    if std::env::var_os("PHAI_WRITING_MODE_OFF").is_none() {
        stylo_static_prefs::set_pref!("layout.css.writing-mode.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.writing-mode.sideways.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.writing-mode.text-orientation.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.text-combine-upright.enabled", true);
    }
}

/// Whether a page that fails ends the whole program (Servo's `hard_fail`): only for the
/// conformance runner, whose parent starts a new part where one ended.
pub static STOP_ON_CRASH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Forms held before going to an insecure address. A tab closed with one waiting: refused (a
/// navigation dropped unanswered would go).
#[derive(Default)]
struct HeldForms(RefCell<Vec<servo::NavigationRequest>>);

impl std::ops::Deref for HeldForms {
    type Target = RefCell<Vec<servo::NavigationRequest>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for HeldForms {
    fn drop(&mut self) {
        for f in self.0.get_mut().drain(..) {
            f.deny();
        }
    }
}

/// Hears from the web view: a new frame is ready, the address, the title, loading.
#[derive(Default)]
struct Heard {
    /// Whether the tab's media plays (Some(true)), is paused (Some(false)), or it has none: the
    /// keyboard's play/pause key goes to the tab playing, else the one paused last.
    playing: Cell<Option<bool>>,
    /// When `playing` last changed, for "the one paused last".
    played_at: Cell<Option<Instant>>,
    ready: Cell<bool>,
    changed: Cell<bool>,
    url: RefCell<String>,
    title: RefCell<String>,
    loading: Cell<bool>,
    /// Files asked for (download.rs), held back from Servo.
    downloads: RefCell<Vec<url::Url>>,
    /// Choices made on Phai Browser's own pages (settings, profiles): their `?key=value`.
    asks: RefCell<Vec<(String, String)>>,
    /// Markdown files a link went to: made into pages to read by the browser.
    markdown: RefCell<Vec<url::Url>>,
    /// Sign-ins the page sent (passwords.rs), to offer to keep.
    logins: RefCell<Vec<crate::passwords::Login>>,
    /// The page finished loading (a kept sign-in may be filled in).
    loaded: Cell<bool>,
    /// What the page wrote to its console (the last 500), for the console tab (F12).
    logs: RefCell<Vec<String>>,
    /// The tab reached a file: it goes back to the page before.
    step_back: Cell<bool>,
    /// The pointer's shape the page wants (a link: the hand), as CSS's `cursor`.
    cursor: Cell<servo::Cursor>,
    /// What the page says of where the pointer is (a link's address).
    status: RefCell<Option<String>>,
    /// What the page asks the browser to show (a <select>'s list, a right-click menu, alert(),
    /// a file to upload), oldest first.
    controls: RefCell<Vec<servo::EmbedderControl>>,
    /// Pages the page opens (a link with target=_blank, window.open, a sign-in popup).
    opened: RefCell<Vec<servo::CreateNewWebViewRequest>>,
    /// What the page asks to use (camera, location...) that the person has not decided yet,
    /// oldest first (permissions.rs); refused as the page goes elsewhere.
    permissions: RefCell<Vec<servo::PermissionRequest>>,
    /// The page's own install button asked (`BeforeInstallPromptEvent.prompt()`): the newest one
    /// only (an older one, unanswered, is dismissed as it is dropped).
    install: RefCell<Option<servo::InstallRequest>>,
    /// Forms the page is sending to an insecure address, held until the person says (ส7);
    /// refused, never let through, when the page or the tab goes.
    forms: HeldForms,
    /// A listed site the page went to or was sent to (safelist.rs): the address and the site,
    /// for the warning page to take its place.
    turned_away: RefCell<Option<(url::Url, String)>>,
    /// Notifications the page showed (title, words), the last few, for the window to show if the
    /// site is allowed to.
    notes: RefCell<Vec<(String, String)>>,
    /// The site's icon changed.
    icon_changed: Cell<bool>,
    /// A <select>'s list was taken back as it opened (the first click focuses it, and focusing
    /// closes it in Servo): the click is made again, so one click opens it as in Chrome.
    reopen: Cell<bool>,
    /// The page failed (its process ended, or it panicked): what Servo said, for the crash page,
    /// when, and whether Servo's own crash page has loaded since (ours goes after it, or it
    /// would replace ours).
    crashed: RefCell<Option<(String, Instant)>>,
    crash_loaded: Cell<bool>,
    /// Whether the page answers (Page::unanswering): when the question now waiting was asked,
    /// when one was last asked, and when the page was last heard from at all (a frame, an
    /// address, a title, loading).
    ping: Cell<Option<Instant>>,
    last_ping: Cell<Option<Instant>>,
    heard_at: Cell<Option<Instant>>,
}

impl WebViewDelegate for Heard {
    fn notify_media_session_event(&self, _: WebView, event: servo::MediaSessionEvent) {
        if let servo::MediaSessionEvent::PlaybackStateChange(state) = event {
            self.playing.set(match state {
                servo::MediaSessionPlaybackState::Playing => Some(true),
                servo::MediaSessionPlaybackState::Paused => Some(false),
                servo::MediaSessionPlaybackState::None_ => None,
            });
            self.played_at.set(Some(Instant::now()));
        }
    }

    fn notify_new_frame_ready(&self, _: WebView) {
        self.heard_at.set(Some(Instant::now()));
        self.ready.set(true);
    }
    fn notify_url_changed(&self, _: WebView, url: url::Url) {
        // a listed site reached another way (a redirect, history, a load from the address box):
        // the warning takes its place
        if let Some(site) = crate::safelist::listed(&url) {
            *self.turned_away.borrow_mut() = Some((url.clone(), site));
            self.changed.set(true);
        }
        // a file reached through a redirect (a download button that counts its downloads): it is
        // fetched into ดาวน์โหลด and the tab steps back to the page it came from
        if crate::download::is_file(&url) {
            self.downloads.borrow_mut().push(url);
            self.step_back.set(true);
            self.changed.set(true);
            return;
        }
        *self.url.borrow_mut() = url.to_string();
        // questions of the page that was here go with it, unanswered (refused, not kept)
        self.permissions.borrow_mut().clear();
        for f in self.forms.borrow_mut().drain(..) {
            f.deny();
        }
        self.changed.set(true);
    }
    fn request_install(&self, _: WebView, request: servo::InstallRequest) {
        *self.install.borrow_mut() = Some(request);
    }

    fn request_permission(&self, _: WebView, request: servo::PermissionRequest) {
        use crate::permissions as kept;
        let feature = request.feature();
        if kept::given_unasked(feature) {
            return request.allow();
        }
        if !kept::keepable(request.origin()) {
            return request.deny();
        }
        match kept::decided(request.origin(), feature) {
            Some(true) => request.allow(),
            Some(false) => request.deny(),
            None => {
                let mut waiting = self.permissions.borrow_mut();
                if waiting.len() >= kept::MOST_WAITING {
                    drop(waiting);
                    return request.deny();
                }
                waiting.push(request);
                self.changed.set(true);
            }
        }
    }
    fn show_notification(&self, _: WebView, n: servo::Notification) {
        let mut notes = self.notes.borrow_mut();
        if notes.len() >= 8 {
            notes.remove(0);
        }
        notes.push((n.title.chars().take(200).collect(), n.body.chars().take(400).collect()));
        self.changed.set(true);
    }
    fn remembered_permission(&self, _: WebView, feature: servo::PermissionFeature, origin: &str) -> Option<bool> {
        use crate::permissions as kept;
        if kept::given_unasked(feature) {
            return Some(true);
        }
        kept::decided(origin, feature)
    }
    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        *self.title.borrow_mut() = title.unwrap_or_default();
        self.changed.set(true);
    }
    fn request_navigation(&self, _: WebView, request: servo::NavigationRequest) {
        if std::env::var_os("PHAI_BROWSER_DEBUG").is_some() {
            eprintln!("phai-browser: navigation to {}", request.url);
        }
        // a Markdown file: made into a page to read (the browser fetches one from the web first)
        if is_markdown(&request.url) {
            self.markdown.borrow_mut().push(request.url.clone());
            self.changed.set(true);
            request.deny();
            return;
        }
        // a choice on Phai Browser's own settings or profiles page: taken, not loaded
        // (any `page-*.html` of the browser's folder: settings, profiles, console, the new tab
        // page's shortcuts, the column of the history and bookmarks pages)
        let own = request.url.scheme() == "file" &&
            request.url.to_file_path().is_ok_and(|f| {
                f.parent() == Some(crate::places::folder().as_path()) &&
                    f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("page-"))
            });
        if own && request.url.query().is_some_and(|q| !q.is_empty()) {
            self.asks.borrow_mut().extend(request.url.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())));
            self.changed.set(true);
            request.deny();
            return;
        }
        // a site known to harm (safelist.rs): not loaded; the warning page in its tab
        if let Some(site) = crate::safelist::listed(&request.url) {
            *self.turned_away.borrow_mut() = Some((request.url.clone(), site));
            self.changed.set(true);
            request.deny();
            return;
        }
        // a form sent to an insecure address: held for the person to say (docs/security.md ส7),
        // unless they said send for that site already in this window; at most a few waiting
        if request.form_submission && insecure(&request.url) && !sent_insecurely(&request.url) {
            let mut waiting = self.forms.borrow_mut();
            if waiting.len() >= 8 {
                drop(waiting);
                request.deny();
            } else {
                waiting.push(request);
                drop(waiting);
                self.changed.set(true);
            }
            return;
        }
        // a file (a .zip, a .pdf...) is not a page: Phai Browser fetches it into ดาวน์โหลด
        if crate::download::is_file(&request.url) {
            self.downloads.borrow_mut().push(request.url.clone());
            self.changed.set(true);
            request.deny();
        } else {
            request.allow();
        }
    }
    fn show_embedder_control(&self, _: WebView, control: servo::EmbedderControl) {
        if std::env::var_os("PHAI_BROWSER_DEBUG").is_some() {
            eprintln!("phai-browser: the page asks to show {:?}", std::mem::discriminant(&control));
        }
        self.controls.borrow_mut().push(control);
        self.changed.set(true);
    }
    fn hide_embedder_control(&self, _: WebView, id: servo::EmbedderControlId) {
        if std::env::var_os("PHAI_BROWSER_DEBUG").is_some() {
            eprintln!("phai-browser: the page takes it back");
        }
        let mut c = self.controls.borrow_mut();
        if c.iter().any(|c| c.id() == id && matches!(c, servo::EmbedderControl::SelectElement(_))) {
            self.reopen.set(true);
        }
        c.retain(|c| c.id() != id);
        self.changed.set(true);
    }
    fn request_create_new(&self, _: WebView, request: servo::CreateNewWebViewRequest) {
        self.opened.borrow_mut().push(request);
        self.changed.set(true);
    }
    fn notify_favicon_changed(&self, _: WebView) {
        self.icon_changed.set(true);
        self.changed.set(true);
    }
    fn notify_cursor_changed(&self, _: WebView, cursor: servo::Cursor) {
        self.cursor.set(cursor);
    }
    fn notify_status_text_changed(&self, _: WebView, status: Option<String>) {
        *self.status.borrow_mut() = status;
        self.changed.set(true);
    }
    fn show_console_message(&self, _: WebView, level: servo::ConsoleLogLevel, message: String) {
        if !message.starts_with(crate::passwords::MARK) {
            let mut logs = self.logs.borrow_mut();
            logs.push(format!("{level:?}\t{message}"));
            if logs.len() > 500 {
                logs.remove(0);
            }
        }
        if let Some(l) = crate::passwords::from_message(&message) {
            let mut v = self.logins.borrow_mut();
            if !v.contains(&l) {
                v.push(l);
            }
            self.changed.set(true);
        }
    }
    fn notify_crashed(&self, _: WebView, reason: String, _backtrace: Option<String>) {
        // the first line only: a backtrace is for Servo's people, not for the page
        let reason: String = reason.lines().next().unwrap_or_default().chars().take(300).collect();
        *self.crashed.borrow_mut() = Some((reason, Instant::now()));
        self.crash_loaded.set(false);
        self.loading.set(false);
        self.changed.set(true);
    }
    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        self.heard_at.set(Some(Instant::now()));
        if matches!(status, LoadStatus::Complete) && self.crashed.borrow().is_some() {
            self.crash_loaded.set(true);
        }
        if matches!(status, LoadStatus::Complete) {
            self.loaded.set(true);
        }
        self.loading.set(!matches!(status, LoadStatus::Complete));
        self.changed.set(true);
    }
}

/// Servo's pointer shape as Phai's: both are CSS's `cursor` keywords.
pub fn cursor_of(c: servo::Cursor) -> phai_surface::Cursor {
    use phai_surface::Cursor as P;
    use servo::Cursor as S;
    match c {
        S::None => P::None,
        S::Default => P::Default,
        S::Pointer => P::Pointer,
        S::ContextMenu => P::ContextMenu,
        S::Help => P::Help,
        S::Progress => P::Progress,
        S::Wait => P::Wait,
        S::Cell => P::Cell,
        S::Crosshair => P::Crosshair,
        S::Text => P::Text,
        S::VerticalText => P::VerticalText,
        S::Alias => P::Alias,
        S::Copy => P::Copy,
        S::Move => P::Move,
        S::NoDrop => P::NoDrop,
        S::NotAllowed => P::NotAllowed,
        S::Grab => P::Grab,
        S::Grabbing => P::Grabbing,
        S::EResize => P::EResize,
        S::NResize => P::NResize,
        S::NeResize => P::NeResize,
        S::NwResize => P::NwResize,
        S::SResize => P::SResize,
        S::SeResize => P::SeResize,
        S::SwResize => P::SwResize,
        S::WResize => P::WResize,
        S::EwResize => P::EwResize,
        S::NsResize => P::NsResize,
        S::NeswResize => P::NeswResize,
        S::NwseResize => P::NwseResize,
        S::ColResize => P::ColResize,
        S::RowResize => P::RowResize,
        S::AllScroll => P::AllScroll,
        S::ZoomIn => P::ZoomIn,
        S::ZoomOut => P::ZoomOut,
    }
}

/// A picture: width, height, R G B A each.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Whether what is sent to `url` can be read or changed on the way: `http:` to anywhere but this
/// machine (localhost, 127.0.0.0/8, ::1, a `.localhost` name: secure contexts, as HTML has them).
pub fn insecure(url: &url::Url) -> bool {
    if url.scheme() != "http" {
        return false;
    }
    match url.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            d != "localhost" && !d.ends_with(".localhost")
        }
        Some(url::Host::Ipv4(ip)) => !ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => !ip.is_loopback(),
        None => true,
    }
}

thread_local! {
    /// Sites a person said to send a form to insecurely, for this window's life (never kept).
    static SENT_INSECURELY: RefCell<std::collections::HashSet<String>> = RefCell::default();
}

fn site_key(url: &url::Url) -> String {
    format!("{}:{}", url.host_str().unwrap_or(""), url.port_or_known_default().unwrap_or(0))
}

/// Whether the person said to send forms to `url`'s site already.
pub fn sent_insecurely(url: &url::Url) -> bool {
    SENT_INSECURELY.with(|s| s.borrow().contains(&site_key(url)))
}

/// The person said to send forms to `url`'s site (until the window closes; at most 1,000 sites).
pub fn send_insecurely(url: &url::Url) {
    SENT_INSECURELY.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() < 1000 {
            s.insert(site_key(url));
        }
    });
}

/// What a person typed in the address box, as an address: a URL as it is, a name with a dot as
/// https, anything else searched for.
pub fn address(typed: &str) -> Option<url::Url> {
    address_with(typed, crate::places::setting("search").as_deref())
}

/// What is typed into the address box, with `engine` the search engine chosen (`google`, `bing`,
/// `duckduckgo`, or none).
pub fn address_with(typed: &str, engine: Option<&str>) -> Option<url::Url> {
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    // a path on this computer (D:\docs\README.md): its file
    if (t.len() > 2 && t.as_bytes()[1] == b':' && (t.as_bytes()[2] == b'\\' || t.as_bytes()[2] == b'/')) || t.starts_with("\\\\") {
        return url::Url::from_file_path(t).ok();
    }
    if let Ok(u) = url::Url::parse(t) {
        if u.has_host() || matches!(u.scheme(), "file" | "about" | "data") {
            return Some(u);
        }
    }
    if !t.contains(' ') && t.contains('.') {
        return url::Url::parse(&format!("https://{t}")).ok();
    }
    // words, not an address: asked of the search engine chosen in the settings; none chosen
    // (as it starts: the owner, "set default search เป็น nothing"): not asked of anyone
    let (base, key) = match engine {
        Some("google") => ("https://www.google.com/search", "q"),
        Some("bing") => ("https://www.bing.com/search", "q"),
        Some("duckduckgo") => ("https://duckduckgo.com/html/", "q"),
        _ => return None,
    };
    let mut u = url::Url::parse(base).ok()?;
    u.query_pairs_mut().append_pair(key, t);
    Some(u)
}

/// Set before the browser opens when a window is to show it: the first page then waits for the
/// window (Browser::opened) to be drawn by the graphics card in it.
pub static WINDOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How long the page's frames take: Servo drawing it, and its pixels read back (`--bench`).
pub struct Times {
    pub frames: std::sync::atomic::AtomicU64,
    pub paint_us: std::sync::atomic::AtomicU64,
    pub read_us: std::sync::atomic::AtomicU64,
}

pub static TIMES: Times = Times { frames: std::sync::atomic::AtomicU64::new(0), paint_us: std::sync::atomic::AtomicU64::new(0), read_us: std::sync::atomic::AtomicU64::new(0) };

impl Times {
    fn note(&self, paint: std::time::Duration, read: std::time::Duration) {
        use std::sync::atomic::Ordering::Relaxed;
        self.frames.fetch_add(1, Relaxed);
        self.paint_us.fetch_add(paint.as_micros() as u64, Relaxed);
        self.read_us.fetch_add(read.as_micros() as u64, Relaxed);
    }

    /// Frames, and the average milliseconds of drawing and of reading back, since last asked.
    pub fn take(&self) -> (u64, f64, f64) {
        use std::sync::atomic::Ordering::Relaxed;
        let n = self.frames.swap(0, Relaxed);
        let (p, r) = (self.paint_us.swap(0, Relaxed), self.read_us.swap(0, Relaxed));
        let avg = |us: u64| if n == 0 { 0.0 } else { us as f64 / n as f64 / 1000.0 };
        (n, avg(p), avg(r))
    }
}

/// Whether `u` is a Markdown file (`.md`, `.markdown`).
pub fn is_markdown(u: &url::Url) -> bool {
    let p = u.path().to_ascii_lowercase();
    matches!(u.scheme(), "file" | "http" | "https") && (p.ends_with(".md") || p.ends_with(".markdown"))
}

/// The pages made from Markdown files: each page's address, and the file's (shown in the address
/// box, kept in the history).
static MADE: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// The Markdown file a page was made from, if it was.
pub fn source_of(url: &str) -> Option<String> {
    MADE.lock().ok()?.iter().find(|(made, _)| made == url).map(|(_, src)| src.clone())
}

/// Markdown `text` from `source` made into a page to read: its address.
pub fn markdown_page(text: &str, source: &url::Url) -> Option<url::Url> {
    let name = source.path_segments().and_then(|mut s| s.next_back()).unwrap_or("README.md").to_string();
    let html = crate::markdown::page(text, source.as_str(), &readable(&name));
    // a name of its own for each source, so two files are two pages
    let mut h: u64 = 1469598103934665603;
    for b in source.as_str().bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    let made = crate::places::write_page(&format!("md-{h:016x}"), &html).ok()?;
    if let Ok(mut m) = MADE.lock() {
        m.retain(|(p, _)| p != made.as_str());
        m.push((made.to_string(), source.to_string()));
    }
    Some(made)
}

/// The page to load for `u`: a Markdown file on this computer made into a page to read; else `u`.
pub fn to_show(u: url::Url) -> url::Url {
    if is_markdown(&u) && u.scheme() == "file" {
        if let Some(text) = u.to_file_path().ok().and_then(|p| std::fs::read(p).ok()) {
            if let Some(made) = markdown_page(&String::from_utf8_lossy(&text), &u) {
                return made;
            }
        }
    }
    u
}

/// An address as a person reads it: escaped letters beyond ASCII (Thai, %E0%B8%AB...) shown as
/// the letters; escaped ASCII (%20, %2F) stays escaped, so it reads back as the same address.
pub fn readable(url: &str) -> String {
    let b = url.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                let v = h * 16 + l;
                if v >= 0x80 {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| url.to_string())
}

/// A tab: a web view and what it told.
struct Tab {
    webview: WebView,
    heard: Rc<Heard>,
    /// The site's icon, 16 x 16 R G B A (empty: none yet).
    icon: Vec<u8>,
}

/// A site's icon (any size, Servo's pixel format) as 16 x 16 R G B A, each pixel the average of
/// the ones it covers.
pub fn icon16(img: &servo::Image) -> Vec<u8> {
    use servo::PixelFormat as F;
    let (w, h) = (img.width as usize, img.height as usize);
    let data = img.data();
    let bpp = match img.format {
        F::K8 => 1,
        F::KA8 => 2,
        F::RGB8 => 3,
        F::RGBA8 | F::BGRA8 => 4,
    };
    if w == 0 || h == 0 || data.len() < w * h * bpp {
        return Vec::new();
    }
    let px = |x: usize, y: usize| -> [u32; 4] {
        let i = (y * w + x) * bpp;
        let d = &data[i..i + bpp];
        let [r, g, b, a] = match img.format {
            F::K8 => [d[0], d[0], d[0], 255],
            F::KA8 => [d[0], d[0], d[0], d[1]],
            F::RGB8 => [d[0], d[1], d[2], 255],
            F::RGBA8 => [d[0], d[1], d[2], d[3]],
            F::BGRA8 => [d[2], d[1], d[0], d[3]],
        };
        [r as u32, g as u32, b as u32, a as u32]
    };
    let mut out = Vec::with_capacity(16 * 16 * 4);
    for oy in 0..16 {
        for ox in 0..16 {
            let (x0, x1) = (ox * w / 16, ((ox + 1) * w / 16).max(ox * w / 16 + 1).min(w));
            let (y0, y1) = (oy * h / 16, ((oy + 1) * h / 16).max(oy * h / 16 + 1).min(h));
            let mut sum = [0u32; 4];
            let mut n = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = px(x, y);
                    for k in 0..4 {
                        sum[k] += p[k];
                    }
                    n += 1;
                }
            }
            out.extend(sum.map(|v| (v / n.max(1)) as u8));
        }
    }
    out
}

/// Servo, open, with its tabs (web views sharing one rendering context; the one shown is
/// painted) and the shown tab's pixels.
pub struct Page {
    servo: Servo,
    /// The reading of the lists of sites known to harm the tabs were last looked at against.
    lists_seen: Cell<u64>,
    /// What the web views draw into: the graphics card's texture in the window (`gpu`), or an
    /// off-screen surface read back each frame (tests, and a machine without the card's drawing).
    rc: Rc<dyn RenderingContext>,
    /// The window shown by the graphics card (gpu.rs), when the page is drawn there.
    pub gpu: Option<crate::gpu::Gpu>,
    /// When the last frame was shown, and how long the screen shows each (its refresh rate).
    shown_at: Cell<Option<std::time::Instant>>,
    frame_time: std::time::Duration,
    /// Frames read back as pictures even on the graphics card (to print, to save a picture).
    pub capture: bool,
    tabs: Vec<Tab>,
    shown: usize,
    size: (u32, u32),
    /// The last frame Servo drew of the shown tab.
    pub picture: Option<Picture>,
    /// How many frames have been read back into `picture` (a test waits for a new one).
    pub frames: u64,
    /// Where the main button last went down on the page.
    last_down: Cell<Option<(i32, i32)>>,
    /// The screen's scale (1.5 at 150 %): pages drawn at the screen's own resolution.
    scale: f32,
    /// What is put into every page (the sign-in watcher; none in a private window).
    contents: Option<Rc<servo::UserContentManager>>,
}

impl Page {
    /// Opens `url` in a first tab at `width` x `height` pixels.
    pub fn open(url: url::Url, width: u32, height: u32) -> Result<Page, String> {
        Page::open_as(url, width, height, false)
    }

    /// Opens `url`; `private`: nothing kept on disk (a private window's cookies end with it).
    /// Drawn off screen and read back: for tests (`--window`, `--bench`) and as a fallback.
    pub fn open_as(url: url::Url, width: u32, height: u32, private: bool) -> Result<Page, String> {
        let (width, height) = (width.max(1), height.max(1));
        // an off-screen surface (on Windows ANGLE draws it with the graphics card all the same:
        // PHAI_GL=1 says which), its pixels read back each frame and drawn in the window
        let rc: Rc<dyn RenderingContext> = Rc::new(SoftwareRenderingContext::new(PhysicalSize::new(width, height)).map_err(|e| format!("Servo's rendering: {e:?}"))?);
        Page::open_with(url, rc, None, width, height, private)
    }

    /// Opens `url` drawn by the graphics card straight into window `hwnd` (`window` pixels),
    /// the page `page` pixels big: no reading back (Chrome's way; gpu.rs).
    pub fn open_on_window(url: url::Url, hwnd: isize, window: (u32, u32), page: (u32, u32), private: bool) -> Result<Page, String> {
        let gpu = crate::gpu::Gpu::new(hwnd, window.0, window.1, page)?;
        let rc: Rc<dyn RenderingContext> = gpu.offscreen.clone();
        Page::open_with(url, rc, Some(gpu), page.0.max(1), page.1.max(1), private)
    }

    fn open_with(url: url::Url, rc: Rc<dyn RenderingContext>, gpu: Option<crate::gpu::Gpu>, width: u32, height: u32, private: bool) -> Result<Page, String> {
        if std::env::var_os("PHAI_GL").is_some() {
            let gl = rc.gleam_gl_api();
            eprintln!("phai-browser: drawn by {} ({})", gl.get_string(gleam::gl::RENDERER), gl.get_string(gleam::gl::VENDOR));
        }
        let _ = rc.make_current();
        // the language asked of web sites (Accept-Language): Thai first, as the person chose
        // (Servo sends one language only, against fingerprinting: components/shared/net)
        let mut prefs = servo::Preferences::default();
        prefs.intl_locale_override = if crate::places::setting("lang").as_deref() == Some("en") { "en-US" } else { "th-TH" }.to_string();
        // an installed app's window: CSS's display-mode as its manifest says (webapps.rs; the window
        // is a process of its own, so every page in it)
        prefs.dom_manifest_display_mode = DISPLAY_MODE.load(std::sync::atomic::Ordering::Relaxed) as i64;
        // what sites take for granted, as Chrome has it, which Servo keeps behind switches still
        // (servoshell turns them on with its experimental features): IntersectionObserver above
        // all, as sites fade their cards in with it and show nothing without it (monrak.net).
        // Not the clipboard's (navigator.clipboard), nor location (no position source yet), nor
        // those not ready (WebGPU).
        for p in [
            "dom_intersection_observer_enabled",
            // asked of the person in Thai, kept per site (permissions.rs, docs/security.md ส6)
            "dom_permissions_enabled",
            "dom_notification_enabled",
            "dom_fontface_enabled",
            "dom_indexeddb_enabled",
            "dom_exec_command_enabled",
            "dom_offscreen_canvas_enabled",
            "dom_webgl2_enabled",
            "layout_css_aspect_ratio_enabled",
            "layout_css_backdrop_filter_enabled",
            "layout_css_masking_enabled",
            "layout_css_scroll_behavior_enabled",
            "layout_css_columns_enabled",
            "layout_css_container_queries_enabled",
            "layout_css_ellipse_corners_enabled",
            "layout_css_font_variations_enabled",
            "layout_css_writing_mode_enabled",
        ] {
            prefs.set_value(p, servo::PrefValue::Bool(true));
        }
        // PHAI_PREFS_OFF=a,b: those switched off again (to find which costs what, in a test)
        for p in std::env::var("PHAI_PREFS_OFF").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
            prefs.set_value(p, servo::PrefValue::Bool(false));
        }
        // cookies, logins and site storage kept in the person's profile across starts, as Chrome
        // keeps them (Servo writes them there when it shuts down: components/net resource_thread)
        let mut opts = servo::Opts::default();
        // a process per site (docs/security.md ส1; PHAI_ONE_PROCESS=1 for one process)
        opts.multiprocess = crate::processes::per_site();
        opts.content_process_limit = crate::processes::limit();
        // a page that fails ends its own tab only: it shows the crash page, the browser goes on
        // (Servo's default ends the whole program, for its test runners; ours asks for that)
        opts.hard_fail = STOP_ON_CRASH.load(std::sync::atomic::Ordering::Relaxed);
        if private {
            opts.temporary_storage = true;
        } else {
            let dir = crate::places::folder().join("profile");
            let _ = std::fs::create_dir_all(&dir);
            opts.config_dir = Some(dir);
        }
        // the devtools server, when the settings turn it on (Firefox's DevTools connect to it)
        if crate::places::setting("devtools").as_deref() == Some("1") {
            prefs.devtools_server_enabled = true;
            prefs.devtools_server_listen_address = "127.0.0.1:7000".to_string();
        }
        // Stylo's switches, here and (the same function) in each site's process
        style_switches();
        let servo = ServoBuilder::default().opts(opts).preferences(prefs).event_loop_waker(Box::new(Waker)).build();
        // a little under the screen's frame, so a frame due is never held a whole one
        let frame_time = std::time::Duration::from_secs_f64(0.9 / phai_ui::drawn::refresh_rate().max(1) as f64);
        let mut p = Page { servo, lists_seen: Cell::new(0), rc, gpu, capture: false, shown_at: Cell::new(None), frame_time, tabs: Vec::new(), shown: 0, size: (width, height), picture: None, frames: 0, last_down: Cell::new(None), scale: 1.0, contents: None };
        // sign-ins watched for, to offer to keep (not in a private window, which keeps nothing)
        if !private {
            let ucm = Rc::new(servo::UserContentManager::new(&p.servo));
            ucm.add_script(Rc::new(servo::UserScript::new(crate::passwords::WATCH_JS.to_string(), None)));
            p.contents = Some(ucm);
        }
        p.new_tab(url);
        // PHAI_WR_PROFILER=1: WebRender's own profiler drawn over the page (where its time goes)
        if std::env::var_os("PHAI_WR_PROFILER").is_some() {
            p.tab().webview.toggle_webrender_debugging(servo::WebRenderDebugOption::Profiler);
        }
        Ok(p)
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.shown]
    }

    /// A new tab opening `url`, shown.
    pub fn new_tab(&mut self, url: url::Url) {
        let url = to_show(url);
        let heard = Rc::new(Heard { url: RefCell::new(url.to_string()), loading: Cell::new(true), ..Heard::default() });
        let mut b = WebViewBuilder::new(&self.servo, self.rc.clone()).url(url).delegate(heard.clone()).hidpi_scale_factor(euclid::Scale::new(self.scale));
        if let Some(ucm) = &self.contents {
            b = b.user_content_manager(ucm.clone());
        }
        let webview = b.build();
        self.tabs.push(Tab { webview, heard, icon: Vec::new() });
        self.show(self.tabs.len() - 1);
    }

    /// Shows tab `i`.
    pub fn show(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        for (j, t) in self.tabs.iter().enumerate() {
            if j == i {
                // whether it answers is asked afresh (a hidden tab's question may be old)
                t.heard.ping.set(None);
                t.webview.show();
                t.webview.set_focused(true);
            } else {
                t.webview.hide();
                t.webview.set_focused(false);
            }
        }
        self.shown = i;
        self.picture = None;
        // the tab shown is drawn again
        self.tab().heard.ready.set(true);
        self.tab().heard.changed.set(true);
    }

    /// Closes tab `i` (never the last one); the one beside it is shown.
    pub fn close(&mut self, i: usize) {
        if self.tabs.len() > 1 && i < self.tabs.len() {
            self.tabs.remove(i);
            let next = if self.shown > i || self.shown == self.tabs.len() { self.shown.saturating_sub(1) } else { self.shown };
            self.show(next.min(self.tabs.len() - 1));
        }
    }

    /// How many tabs, which is shown, and each one's title (or address).
    pub fn tabs(&self) -> (usize, Vec<String>) {
        let names = self.tabs.iter().map(|t| {
            let title = t.heard.title.borrow().clone();
            let url = t.heard.url.borrow().clone();
            // a blank tab has no name of its own: the shell names it (แท็บใหม่)
            if !title.is_empty() { title } else if url == "about:blank" { String::new() } else { url }
        });
        (self.shown, names.collect())
    }

    /// Each tab's site icon (16 x 16 R G B A, empty: none).
    pub fn icons(&self) -> Vec<Vec<u8>> {
        self.tabs
            .iter()
            .map(|t| {
                if !t.icon.is_empty() {
                    return t.icon.clone();
                }
                // until the page gives its own: the one kept for its site
                t.webview.url().map(|u| crate::places::icon_of(u.as_str())).unwrap_or_default()
            })
            .collect()
    }

    /// What the shown page asks the browser to show next (its <select>'s list, a right-click
    /// menu, a dialog, a file picker), if anything.
    pub fn take_control(&self) -> Option<servo::EmbedderControl> {
        let mut c = self.tab().heard.controls.borrow_mut();
        (!c.is_empty()).then(|| c.remove(0))
    }

    /// Notifications the pages showed since last asked, each with its tab's origin.
    pub fn take_notes(&self) -> Vec<(String, String, String)> {
        self.tabs
            .iter()
            .flat_map(|t| {
                let origin = url::Url::parse(&t.heard.url.borrow()).map(|u| u.origin().ascii_serialization()).unwrap_or_default();
                t.heard.notes.borrow_mut().drain(..).map(|(a, b)| (origin.clone(), a, b)).collect::<Vec<_>>()
            })
            .collect()
    }

    /// Every tab that reached a listed site shows the warning instead (safelist.rs; `en`: its
    /// words in English). True when one did.
    pub fn turn_away(&self, en: bool) -> bool {
        // the lists read again (or for the first time, after the first pages opened): every
        // tab's address looked at again
        let now = crate::safelist::generation();
        if self.lists_seen.replace(now) != now {
            for t in &self.tabs {
                let Ok(u) = url::Url::parse(&t.heard.url.borrow()) else { continue };
                if let Some(site) = crate::safelist::listed(&u) {
                    *t.heard.turned_away.borrow_mut() = Some((u, site));
                }
            }
        }
        let mut any = false;
        for t in &self.tabs {
            let Some((url, site)) = t.heard.turned_away.borrow_mut().take() else { continue };
            if let Some(warning) = crate::places::blocked_address(en, url.as_str(), &site) {
                t.webview.load(warning);
                any = true;
            }
        }
        any
    }

    /// A form of the shown page waiting to be sent to an insecure address (ส7).
    pub fn take_form(&self) -> Option<servo::NavigationRequest> {
        let mut w = self.tab().heard.forms.borrow_mut();
        (!w.is_empty()).then(|| w.remove(0))
    }

    /// What the shown page asks to use next that the person has not decided (permissions.rs).
    /// The shown page's own install button asked to install its site (webapps.rs answers).
    pub fn take_install(&self) -> Option<servo::InstallRequest> {
        self.tab().heard.install.borrow_mut().take()
    }

    /// Tells the shown page about installing its site: `beforeinstallprompt`, `appinstalled`.
    pub fn install_event(&self, event: servo::InstallEvent) {
        self.tab().webview.notify_install_event(event);
    }

    pub fn take_permission(&self) -> Option<servo::PermissionRequest> {
        let mut w = self.tab().heard.permissions.borrow_mut();
        (!w.is_empty()).then(|| w.remove(0))
    }

    /// The shown page's host, for a dialog's title ("th.wikipedia.org").
    pub fn host(&self) -> String {
        url::Url::parse(&self.url()).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default()
    }

    /// Lets Servo work; true when a new frame was drawn or what is shown about the tabs changed.
    pub fn tick(&mut self) -> bool {
        self.servo.spin_event_loop();
        let mut news = false;
        for t in &self.tabs {
            news |= t.heard.changed.replace(false);
        }
        // pages a page opened: each a new tab, shown (as Chrome opens a target=_blank link)
        let opened: Vec<servo::CreateNewWebViewRequest> = self.tabs.iter().flat_map(|t| t.heard.opened.borrow_mut().drain(..).collect::<Vec<_>>()).collect();
        for request in opened {
            let heard = Rc::new(Heard { loading: Cell::new(true), ..Heard::default() });
            let mut b = request.builder(self.rc.clone()).delegate(heard.clone()).hidpi_scale_factor(euclid::Scale::new(self.scale));
            if let Some(ucm) = &self.contents {
                b = b.user_content_manager(ucm.clone());
            }
            let webview = b.build();
            self.tabs.push(Tab { webview, heard, icon: Vec::new() });
            self.show(self.tabs.len() - 1);
            news = true;
        }
        // a <select> that closed as it opened: the click again, now that it has the focus
        if self.tab().heard.reopen.replace(false) {
            if let Some((x, y)) = self.last_down.get() {
                self.button(x, y, 0x110, true);
                self.button(x, y, 0x110, false);
            }
        }
        // site icons, when they change
        for t in &mut self.tabs {
            if t.heard.icon_changed.replace(false) {
                t.icon = t.webview.favicon().map(|img| icon16(&img)).unwrap_or_default();
                // kept for the bookmarks bar, the history and the new tab page
                if let Some(u) = t.webview.url() {
                    crate::places::keep_icon(u.as_str(), &t.icon);
                }
                news = true;
            }
        }
        // no more frames than the screen shows (Chrome waits for the screen's refresh): a frame
        // ready sooner waits for the next tick
        let soon = self.shown_at.get().is_some_and(|t| t.elapsed() < self.frame_time);
        if self.gpu.is_some() && self.tab().heard.ready.get() && !self.capture && soon {
            return news;
        }
        if self.gpu.is_some() && self.tab().heard.ready.get() && !self.capture {
            self.shown_at.set(Some(std::time::Instant::now()));
            // a new frame of the page: shown at once by the graphics card, the window's own frame
            // laid over it as it is (nothing else drawn again)
            self.tab().heard.ready.set(false);
            if let Some(g) = &self.gpu {
                let (paint, show) = g.show(|| self.tab().webview.paint());
                TIMES.note(paint, show);
            }
        } else if self.tab().heard.ready.replace(false) {
            let t0 = std::time::Instant::now();
            let _ = self.rc.make_current();
            self.tab().webview.paint();
            let t1 = std::time::Instant::now();
            let (w, h) = self.size;
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(w as i32, h as i32));
            if let Some(img) = self.rc.read_to_image(rect) {
                self.picture = Some(Picture { width: img.width(), height: img.height(), rgba: img.into_raw() });
                self.frames += 1;
                news = true;
            }
            TIMES.note(t1 - t0, t1.elapsed());
        }
        news
    }

    /// Where the page is in the window (device pixels), when the graphics card shows it.
    pub fn place(&mut self, x: i32, y: i32) {
        if let Some(g) = &mut self.gpu {
            g.page_at = (x, y);
        }
    }

    /// The window's frame (phai-app's) shown over the page by the graphics card: false when the
    /// page is not drawn there (the frame is then put on the window as always).
    pub fn present(&mut self, frame: &[u32], w: usize, h: usize) -> bool {
        let Some(g) = &mut self.gpu else { return false };
        g.resize_window(w as u32, h as u32);
        g.upload(frame, w, h);
        let g = self.gpu.as_ref().expect("just used");
        let _ = g.show(|| self.tabs[self.shown].webview.paint());
        true
    }

    /// After the whole page was captured (its drawing as tall as the page, `tall` CSS pixels,
    /// which scrolls it to the top), tab `i` put back where it was, `was` CSS pixels down, as
    /// Chrome keeps its place: once the page is the window's size again (frame by frame, up to
    /// two seconds), and only if it is still at `url` (not gone elsewhere meanwhile). By
    /// `scrollingElement` (a page's own `scrollTo` may be changed by its scripts).
    pub fn scroll_back(&self, i: usize, url: &str, was: i32, tall: f32) {
        if was <= 0 {
            return;
        }
        // the address as a JavaScript string: Rust's quoting (\" \\ \u{..}) is JavaScript's too
        let script = format!(
            "(function(){{var n=0;function go(){{if(location.href!=={url:?})return;\
             var e=document.scrollingElement||document.documentElement;\
             if(innerHeight<{tall}-1){{e.scrollTop={was};return}}if(++n<120)requestAnimationFrame(go)}}go()}})()",
            tall = tall.floor()
        );
        self.eval_tab(i, &script, |_| {});
    }

    /// The screen's scale (1.5 at 150 %): every tab's page laid out in CSS pixels that many device
    /// pixels each, so the page is sharp and its size to the eye as at 100 %.
    pub fn set_scale(&mut self, s: f32) {
        if (s - self.scale).abs() < 0.01 {
            return;
        }
        self.scale = s;
        for t in &self.tabs {
            t.webview.set_hidpi_scale_factor(euclid::Scale::new(s));
        }
        self.tab().heard.ready.set(true);
    }

    /// The pages' size in device pixels (as last resized).
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The screen's scale the pages are drawn at.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The pages' size changes with the window.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) != self.size {
            // a web view resizes the rendering context, and so every web view on it (WebView::resize)
            self.size = (width, height);
            self.tab().webview.resize(PhysicalSize::new(width, height));
        }
    }

    pub fn load(&self, url: url::Url) {
        self.tab().webview.load(to_show(url));
    }
    pub fn back(&self) {
        if self.tab().webview.can_go_back() {
            self.tab().webview.go_back(1);
        }
    }
    pub fn forward(&self) {
        if self.tab().webview.can_go_forward() {
            self.tab().webview.go_forward(1);
        }
    }
    pub fn reload(&self) {
        self.tab().webview.reload();
    }
    /// The files asked for in any tab since last asked.
    pub fn take_downloads(&self) -> Vec<url::Url> {
        for t in &self.tabs {
            if t.heard.step_back.replace(false) && t.webview.can_go_back() {
                t.webview.go_back(1);
            }
        }
        self.tabs.iter().flat_map(|t| t.heard.downloads.borrow_mut().drain(..).collect::<Vec<_>>()).collect()
    }
    pub fn url(&self) -> String {
        self.tab().heard.url.borrow().clone()
    }

    /// A keyboard's media key: to the tab whose media plays, else to the one paused last (any tab,
    /// as music goes on behind); true when there was one.
    pub fn media(&self, key: Media) -> bool {
        use servo::MediaSessionActionType as A;
        let playing = self.tabs.iter().find(|t| t.heard.playing.get() == Some(true));
        let paused = self.tabs.iter().filter(|t| t.heard.playing.get() == Some(false)).max_by_key(|t| t.heard.played_at.get());
        let Some((t, plays)) = playing.map(|t| (t, true)).or(paused.map(|t| (t, false))) else { return false };
        let action = match (key, plays) {
            (Media::PlayPause, true) | (Media::Pause | Media::Stop, _) => A::Pause,
            (Media::PlayPause, false) | (Media::Play, _) => A::Play,
            (Media::Next, _) => A::NextTrack,
            (Media::Previous, _) => A::PreviousTrack,
        };
        t.webview.notify_media_session_action_event(action);
        true
    }
    pub fn title(&self) -> String {
        self.tab().heard.title.borrow().clone()
    }
    pub fn loading(&self) -> bool {
        self.tab().heard.loading.get()
    }
    /// Every site's cookies and stored data taken away (logins with them), as Chrome's "Delete
    /// browsing data" does: Servo's site data manager, public and private.
    pub fn clear_site_data(&self) {
        let m = self.servo.site_data_manager();
        let all = servo::StorageType::all();
        let sites: Vec<String> = m.site_data(all).iter().map(|s| s.name()).collect();
        let names: Vec<&str> = sites.iter().map(String::as_str).collect();
        m.clear_site_data(&names, all);
        m.clear_cookies(None);
    }

    /// Runs `script` in the shown page; `done` gets its value as words (a number or words; empty
    /// when it failed).
    pub fn eval(&self, script: &str, done: impl FnOnce(String) + 'static) {
        self.tab().webview.evaluate_javascript(script, move |r| {
            let words = match r {
                Ok(servo::JSValue::String(s)) => s,
                Ok(servo::JSValue::Number(n)) => n.to_string(),
                Ok(servo::JSValue::Boolean(b)) => b.to_string(),
                _ => String::new(),
            };
            done(words);
        });
    }

    /// The choices made on Phai Browser's own pages since last asked.
    pub fn take_asks(&self) -> Vec<(String, String)> {
        self.tabs.iter().flat_map(|t| t.heard.asks.borrow_mut().drain(..).collect::<Vec<_>>()).collect()
    }

    /// Which tab is shown.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// What tab `i`'s page wrote to its console (level, tab, words), oldest first.
    pub fn logs(&self, i: usize) -> Vec<String> {
        self.tabs.get(i).map(|t| t.heard.logs.borrow().clone()).unwrap_or_default()
    }

    /// Reloads every tab whose address `which` picks (the browser's own pages, written again in a
    /// new theme or language), shown or not.
    pub fn reload_where(&self, which: impl Fn(&str) -> bool) {
        for t in &self.tabs {
            if which(&t.heard.url.borrow()) {
                t.webview.reload();
            }
        }
    }

    /// Tab `i`'s address and title.
    pub fn tab_url_title(&self, i: usize) -> (String, String) {
        self.tabs.get(i).map(|t| (t.heard.url.borrow().clone(), t.heard.title.borrow().clone())).unwrap_or_default()
    }

    /// Runs `script` in tab `i`'s page; `done` gets its value as words, or the error.
    pub fn eval_tab(&self, i: usize, script: &str, done: impl FnOnce(String) + 'static) {
        let Some(t) = self.tabs.get(i) else { return };
        t.webview.evaluate_javascript(script, move |r| {
            // as a console shows it: words in quotes, as they are (Thai and all)
            done(match r {
                Ok(servo::JSValue::String(s)) => format!("\"{s}\""),
                Ok(servo::JSValue::Number(n)) => n.to_string(),
                Ok(servo::JSValue::Boolean(b)) => b.to_string(),
                Ok(servo::JSValue::Undefined) => "undefined".to_string(),
                Ok(servo::JSValue::Null) => "null".to_string(),
                Ok(v) => format!("{v:?}"),
                Err(e) => format!("error: {e:?}"),
            })
        });
    }

    /// Tabs whose page failed since last asked: (tab, its address then, what Servo said). Each
    /// once Servo's own crash page has loaded in it (or 2 s on, if that page never loads), so
    /// the page loaded in its place is not replaced by Servo's.
    pub fn take_crashed(&self) -> Vec<(usize, String, String)> {
        self.tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let h = &t.heard;
                let due = h.crashed.borrow().as_ref().is_some_and(|(_, at)| h.crash_loaded.get() || at.elapsed() >= Duration::from_secs(2));
                due.then(|| h.crashed.borrow_mut().take()).flatten().map(|(why, _)| (i, h.url.borrow().clone(), why))
            })
            .collect()
    }

    /// Whether the shown page has stopped answering (a script that never ends; Chrome's "Page
    /// unresponsive"): it is asked a question (a script of nothing) every 2 s, and has stopped
    /// when one waits 15 s while nothing at all is heard from it. Not counted while the person
    /// answers what the page asked (alert() holds the page), nor with one process for all (nothing
    /// could be ended alone). A question lost on the way (the page went to another address) is
    /// asked again once the page is heard from.
    pub fn unanswering(&self, waiting_on_person: bool) -> bool {
        const EVERY: Duration = Duration::from_secs(2);
        const STOPPED: Duration = Duration::from_secs(15);
        let t = self.tab();
        let h = &t.heard;
        let now = Instant::now();
        if waiting_on_person || !crate::processes::per_site() {
            h.ping.set(None);
            return false;
        }
        match h.ping.get() {
            None => {
                if h.last_ping.get().is_none_or(|p| now.duration_since(p) >= EVERY) {
                    h.ping.set(Some(now));
                    h.last_ping.set(Some(now));
                    let heard = t.heard.clone();
                    t.webview.evaluate_javascript("0", move |_| heard.ping.set(None));
                }
                false
            }
            Some(asked) => {
                let heard_since = h.heard_at.get().is_some_and(|a| a > asked);
                if now.duration_since(asked) < STOPPED {
                    false
                } else if heard_since {
                    // alive, the question lost: asked again
                    h.ping.set(None);
                    false
                } else {
                    true
                }
            }
        }
    }

    /// The person chose to wait: asked again only after another while.
    pub fn wait_more(&self) {
        let h = &self.tab().heard;
        if h.ping.get().is_some() {
            h.ping.set(Some(Instant::now()));
        }
    }

    /// Ends the shown page's process (it stopped answering): its tabs show the crash page.
    pub fn end_shown(&self) {
        self.tab().webview.end_process();
    }

    /// Loads `url` in tab `i` (shown or not).
    pub fn load_in(&self, i: usize, url: url::Url) {
        if let Some(t) = self.tabs.get(i) {
            t.webview.load(to_show(url));
        }
    }

    /// Markdown files links went to since last asked.
    pub fn take_markdown(&self) -> Vec<url::Url> {
        self.tabs.iter().flat_map(|t| t.heard.markdown.borrow_mut().drain(..).collect::<Vec<_>>()).collect()
    }

    /// Sign-ins the pages sent since last asked.
    pub fn take_logins(&self) -> Vec<crate::passwords::Login> {
        self.tabs.iter().flat_map(|t| t.heard.logins.borrow_mut().drain(..).collect::<Vec<_>>()).collect()
    }

    /// Whether the shown page has finished loading since last asked.
    pub fn take_loaded(&self) -> bool {
        self.tab().heard.loaded.replace(false)
    }

    /// The shown page's site (`https://host[:port]`).
    pub fn origin(&self) -> String {
        url::Url::parse(&self.url()).map(|u| u.origin().ascii_serialization()).unwrap_or_default()
    }

    /// Every tab's address (to open them again next time).
    pub fn urls(&self) -> Vec<String> {
        self.tabs.iter().map(|t| t.heard.url.borrow().clone()).collect()
    }

    /// The shown page's zoom (1 is 100 %).
    pub fn zoom(&self) -> f32 {
        self.tab().webview.page_zoom()
    }
    pub fn set_zoom(&self, z: f32) {
        self.tab().webview.set_page_zoom(z);
    }
    /// The pointer's shape the shown page wants, as Phai's (the same CSS list).
    pub fn cursor(&self) -> phai_surface::Cursor {
        cursor_of(self.tab().heard.cursor.get())
    }
    /// What the shown page says of where the pointer is (a link's address), if anything.
    pub fn status(&self) -> Option<String> {
        self.tab().heard.status.borrow().clone().filter(|s| !s.is_empty())
    }

    fn at(x: i32, y: i32) -> WebViewPoint {
        WebViewPoint::Device(DevicePoint::new(x as f32, y as f32))
    }

    /// The pointer moved to (x, y) on the page.
    pub fn moved(&self, x: i32, y: i32) {
        self.tab().webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(Self::at(x, y))));
    }

    /// A button (evdev's code) went down or up at (x, y) on the page.
    pub fn button(&self, x: i32, y: i32, code: u32, down: bool) {
        let button = match code {
            0x111 => MouseButton::Secondary,
            0x112 => MouseButton::Auxiliary,
            _ => MouseButton::Primary,
        };
        let action = if down { MouseButtonAction::Down } else { MouseButtonAction::Up };
        if down && button == MouseButton::Primary {
            self.last_down.set(Some((x, y)));
        }
        self.tab().webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, button, Self::at(x, y))));
    }

    /// The boxes of the shown page that scroll (its viewport and its iframes' too), with their
    /// place, scroll state and scrollbars.
    pub fn scroll_boxes(&self) -> Vec<servo::ScrollBox> {
        self.tab().webview.scroll_boxes()
    }

    /// Scrolls a box inside the shown page or one of its iframes (its frame and id, from
    /// `scroll_boxes`) by CSS pixels.
    pub fn scroll_box_by(&self, frame: (u32, u32), id: u64, across: f32, down: f32) {
        self.tab().webview.scroll_box_by(frame, id, across, down);
    }

    /// The scrollbar Servo draws on top at (x, y), the page's device pixels: its box's frame
    /// and id (as in `scroll_boxes`), and whether it is the vertical one.
    pub fn scrollbar_at(&self, x: i32, y: i32) -> Option<((u32, u32), u64, bool)> {
        self.tab().webview.scrollbar_at(Self::at(x, y))
    }

    /// Lights a scrollbar Servo draws (wider, with its track and arrows; a page's own thumb in
    /// its `:hover` colour), or none.
    pub fn light_scrollbar(&self, bar: Option<((u32, u32), u64, bool)>) {
        self.tab().webview.light_scrollbar(bar);
    }

    /// The wheel at (x, y): `down` pixels, positive to read further down.
    pub fn wheel(&self, x: i32, y: i32, across: f32, down: f32) {
        // WheelDelta: a positive y scrolls up (shows what is above), so reading on is negative
        let delta = WheelDelta { x: -across as f64, y: -down as f64, z: 0.0, mode: WheelMode::DeltaPixel };
        self.tab().webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(delta, Self::at(x, y), Modifiers::empty())));
    }

    /// A key typed on the page (when the address box does not have the keyboard).
    pub fn key(&self, key: servo::Key) {
        for state in [KeyState::Down, KeyState::Up] {
            self.tab().webview.notify_input_event(InputEvent::Keyboard(KeyboardEvent::from_state_and_key(state, key.clone())));
        }
    }

    /// Ctrl with a letter (copy, cut, paste, select all, undo) for the page: Servo's editing and
    /// clipboard take it as a person's Ctrl+C.
    pub fn ctrl(&self, c: char) {
        for state in [KeyState::Down, KeyState::Up] {
            let ev = KeyboardEvent::new_without_event(state, servo::Key::Character(c.to_string()), servo::Code::Unidentified, servo::Location::Standard, Modifiers::CONTROL, false, false);
            self.tab().webview.notify_input_event(InputEvent::Keyboard(ev));
        }
    }

    /// A named key (Enter, Backspace, the arrows...).
    pub fn named(&self, k: NamedKey) {
        self.key(servo::Key::Named(k));
    }

    /// Shift+Tab: the focus back to the one before.
    pub fn back_tab(&self) {
        for state in [KeyState::Down, KeyState::Up] {
            let ev = KeyboardEvent::new_without_event(state, servo::Key::Named(NamedKey::Tab), servo::Code::Tab, servo::Location::Standard, Modifiers::SHIFT, false, false);
            self.tab().webview.notify_input_event(InputEvent::Keyboard(ev));
        }
    }
}

/// Opens `url` at `width` x `height` and gives the last frame drawn within `seconds`.
pub fn picture(url: &str, width: u32, height: u32, seconds: u64) -> Result<Picture, String> {
    let url = url::Url::parse(url).map_err(|e| format!("{url}: {e}"))?;
    let mut page = Page::open(url, width, height)?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(seconds) {
        page.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
    page.picture.take().ok_or_else(|| format!("no frame in {seconds} s"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn insecure_is_http_off_this_machine() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert!(insecure(&u("http://example.org/login")));
        assert!(insecure(&u("http://192.168.1.10/")));
        assert!(insecure(&u("http://[2001:db8::1]/")));
        assert!(!insecure(&u("https://example.org/")));
        assert!(!insecure(&u("http://localhost:8080/")));
        assert!(!insecure(&u("http://LOCALHOST./")));
        assert!(!insecure(&u("http://app.localhost/")));
        assert!(!insecure(&u("http://127.0.0.1:8765/")));
        assert!(!insecure(&u("http://127.9.9.9/")));
        assert!(!insecure(&u("http://[::1]/")));
        assert!(!insecure(&u("file:///C:/a.html")));
        assert!(!insecure(&u("data:text/html,x")));
        // said send: for the site (host and port), not for another port or host
        send_insecurely(&u("http://example.org/a"));
        assert!(sent_insecurely(&u("http://example.org:80/b")));
        assert!(!sent_insecurely(&u("http://example.org:8080/")));
        assert!(!sent_insecurely(&u("http://example.com/")));
    }

    use super::*;

    #[test]
    fn what_is_typed_becomes_an_address() {
        // the person's own settings never decide a test: the engine is given
        let address = |t: &str| address_with(t, None);
        assert_eq!(address("https://phai-erp.monrak.net/").unwrap().as_str(), "https://phai-erp.monrak.net/");
        assert_eq!(address("phai-erp.monrak.net").unwrap().as_str(), "https://phai-erp.monrak.net/");
        assert_eq!(address("about:blank").unwrap().as_str(), "about:blank");
        // words: asked of no one until an engine is chosen (the owner: none at first)
        assert!(address("ข่าว วันนี้").is_none());
        for (engine, host) in [("duckduckgo", "duckduckgo.com"), ("google", "www.google.com"), ("bing", "www.bing.com")] {
            let s = address_with("ข่าว วันนี้", Some(engine)).unwrap();
            assert_eq!(s.host_str(), Some(host));
            assert!(s.query_pairs().any(|(k, v)| k == "q" && v == "ข่าว วันนี้"), "{s}");
        }
        assert!(address_with("ข่าว", Some("somewhere-else")).is_none(), "an engine not known: no one");
        assert!(address("   ").is_none());
        let wiki = "https://th.wikipedia.org/wiki/%E0%B8%AB%E0%B8%99%E0%B9%89%E0%B8%B2%E0%B8%AB%E0%B8%A5%E0%B8%B1%E0%B8%81?q=a%20b";
        assert_eq!(readable(wiki), "https://th.wikipedia.org/wiki/หน้าหลัก?q=a%20b");
        assert_eq!(address(&readable(wiki)).unwrap().as_str(), wiki, "read back, the same address");
        assert_eq!(readable("https://x/%E0%B8"), "https://x/%E0%B8", "not UTF-8: as it was");
        assert_eq!(readable("https://x/%"), "https://x/%");
    }
}

/// A keyboard's media keys, as the page is told them ([`Page::media`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    PlayPause,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
}

/// How this process's pages are shown, for CSS's `display-mode` (0 browser, 1 minimal-ui, 2
/// standalone, 3 fullscreen): set for an installed app's window before its first page.
pub static DISPLAY_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
