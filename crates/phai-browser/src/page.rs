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

/// Servo is driven here by asking it again and again; it needs no one woken.
#[derive(Clone)]
struct Waker;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(Waker)
    }
    fn wake(&self) {}
}

/// Hears from the web view: a new frame is ready, the address, the title, loading.
#[derive(Default)]
struct Heard {
    ready: Cell<bool>,
    changed: Cell<bool>,
    url: RefCell<String>,
    title: RefCell<String>,
    loading: Cell<bool>,
    /// Files asked for (download.rs), held back from Servo.
    downloads: RefCell<Vec<url::Url>>,
    /// The tab reached a file: it goes back to the page before.
    step_back: Cell<bool>,
    /// The pointer's shape the page wants (a link: the hand), as CSS's `cursor`.
    cursor: Cell<servo::Cursor>,
    /// What the page says of where the pointer is (a link's address).
    status: RefCell<Option<String>>,
}

impl WebViewDelegate for Heard {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.ready.set(true);
    }
    fn notify_url_changed(&self, _: WebView, url: url::Url) {
        // a file reached through a redirect (a download button that counts its downloads): it is
        // fetched into ดาวน์โหลด and the tab steps back to the page it came from
        if crate::download::is_file(&url) {
            self.downloads.borrow_mut().push(url);
            self.step_back.set(true);
            self.changed.set(true);
            return;
        }
        *self.url.borrow_mut() = url.to_string();
        self.changed.set(true);
    }
    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        *self.title.borrow_mut() = title.unwrap_or_default();
        self.changed.set(true);
    }
    fn request_navigation(&self, _: WebView, request: servo::NavigationRequest) {
        // a file (a .zip, a .pdf...) is not a page: Phai Browser fetches it into ดาวน์โหลด
        if crate::download::is_file(&request.url) {
            self.downloads.borrow_mut().push(request.url.clone());
            self.changed.set(true);
            request.deny();
        } else {
            request.allow();
        }
    }
    fn notify_cursor_changed(&self, _: WebView, cursor: servo::Cursor) {
        self.cursor.set(cursor);
    }
    fn notify_status_text_changed(&self, _: WebView, status: Option<String>) {
        *self.status.borrow_mut() = status;
        self.changed.set(true);
    }
    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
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

/// What a person typed in the address box, as an address: a URL as it is, a name with a dot as
/// https, anything else searched for.
pub fn address(typed: &str) -> Option<url::Url> {
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(u) = url::Url::parse(t) {
        if u.has_host() || matches!(u.scheme(), "file" | "about" | "data") {
            return Some(u);
        }
    }
    if !t.contains(' ') && t.contains('.') {
        return url::Url::parse(&format!("https://{t}")).ok();
    }
    let mut u = url::Url::parse("https://duckduckgo.com/html/").ok()?;
    u.query_pairs_mut().append_pair("q", t);
    Some(u)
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
}

/// Servo, open, with its tabs (web views sharing one rendering context; the one shown is
/// painted) and the shown tab's pixels.
pub struct Page {
    servo: Servo,
    rc: Rc<SoftwareRenderingContext>,
    tabs: Vec<Tab>,
    shown: usize,
    size: (u32, u32),
    /// The last frame Servo drew of the shown tab.
    pub picture: Option<Picture>,
}

impl Page {
    /// Opens `url` in a first tab at `width` x `height` pixels.
    pub fn open(url: url::Url, width: u32, height: u32) -> Result<Page, String> {
        let (width, height) = (width.max(1), height.max(1));
        let rc = Rc::new(SoftwareRenderingContext::new(PhysicalSize::new(width, height)).map_err(|e| format!("Servo's software rendering: {e:?}"))?);
        let _ = rc.make_current();
        // the language asked of web sites (Accept-Language): Thai first, as the person chose
        // (Servo sends one language only, against fingerprinting: components/shared/net)
        let mut prefs = servo::Preferences::default();
        prefs.intl_locale_override = if crate::places::setting("lang").as_deref() == Some("en") { "en-US" } else { "th-TH" }.to_string();
        let servo = ServoBuilder::default().preferences(prefs).event_loop_waker(Box::new(Waker)).build();
        let mut p = Page { servo, rc, tabs: Vec::new(), shown: 0, size: (width, height), picture: None };
        p.new_tab(url);
        Ok(p)
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.shown]
    }

    /// A new tab opening `url`, shown.
    pub fn new_tab(&mut self, url: url::Url) {
        let heard = Rc::new(Heard { url: RefCell::new(url.to_string()), loading: Cell::new(true), ..Heard::default() });
        let webview = WebViewBuilder::new(&self.servo, self.rc.clone()).url(url).delegate(heard.clone()).build();
        self.tabs.push(Tab { webview, heard });
        self.show(self.tabs.len() - 1);
    }

    /// Shows tab `i`.
    pub fn show(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        for (j, t) in self.tabs.iter().enumerate() {
            if j == i {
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
            if title.is_empty() { t.heard.url.borrow().clone() } else { title }
        });
        (self.shown, names.collect())
    }

    /// Lets Servo work; true when a new frame was drawn or what is shown about the tabs changed.
    pub fn tick(&mut self) -> bool {
        self.servo.spin_event_loop();
        let mut news = false;
        for t in &self.tabs {
            news |= t.heard.changed.replace(false);
        }
        if self.tab().heard.ready.replace(false) {
            let _ = self.rc.make_current();
            self.tab().webview.paint();
            let (w, h) = self.size;
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(w as i32, h as i32));
            if let Some(img) = self.rc.read_to_image(rect) {
                self.picture = Some(Picture { width: img.width(), height: img.height(), rgba: img.into_raw() });
                news = true;
            }
        }
        news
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
        self.tab().webview.load(url);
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
    pub fn title(&self) -> String {
        self.tab().heard.title.borrow().clone()
    }
    pub fn loading(&self) -> bool {
        self.tab().heard.loading.get()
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
        self.tab().webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, button, Self::at(x, y))));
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

    /// A named key (Enter, Backspace, the arrows...).
    pub fn named(&self, k: NamedKey) {
        self.key(servo::Key::Named(k));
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
    use super::*;

    #[test]
    fn what_is_typed_becomes_an_address() {
        assert_eq!(address("https://phai-erp.monrak.net/").unwrap().as_str(), "https://phai-erp.monrak.net/");
        assert_eq!(address("phai-erp.monrak.net").unwrap().as_str(), "https://phai-erp.monrak.net/");
        assert_eq!(address("about:blank").unwrap().as_str(), "about:blank");
        let s = address("ข่าว วันนี้").unwrap();
        assert_eq!(s.host_str(), Some("duckduckgo.com"));
        assert!(s.query_pairs().any(|(k, v)| k == "q" && v == "ข่าว วันนี้"), "{s}");
        assert!(address("   ").is_none());
        let wiki = "https://th.wikipedia.org/wiki/%E0%B8%AB%E0%B8%99%E0%B9%89%E0%B8%B2%E0%B8%AB%E0%B8%A5%E0%B8%B1%E0%B8%81?q=a%20b";
        assert_eq!(readable(wiki), "https://th.wikipedia.org/wiki/หน้าหลัก?q=a%20b");
        assert_eq!(address(&readable(wiki)).unwrap().as_str(), wiki, "read back, the same address");
        assert_eq!(readable("https://x/%E0%B8"), "https://x/%E0%B8", "not UTF-8: as it was");
        assert_eq!(readable("https://x/%"), "https://x/%");
    }
}
