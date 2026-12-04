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
}

impl WebViewDelegate for Heard {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.ready.set(true);
    }
    fn notify_url_changed(&self, _: WebView, url: url::Url) {
        *self.url.borrow_mut() = url.to_string();
        self.changed.set(true);
    }
    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        *self.title.borrow_mut() = title.unwrap_or_default();
        self.changed.set(true);
    }
    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        self.loading.set(!matches!(status, LoadStatus::Complete));
        self.changed.set(true);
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

/// One page, open: Servo, its web view, its pixels.
pub struct Page {
    servo: Servo,
    rc: Rc<SoftwareRenderingContext>,
    webview: WebView,
    heard: Rc<Heard>,
    size: (u32, u32),
    /// The last frame Servo drew.
    pub picture: Option<Picture>,
}

impl Page {
    /// Opens `url` at `width` x `height` pixels.
    pub fn open(url: url::Url, width: u32, height: u32) -> Result<Page, String> {
        let (width, height) = (width.max(1), height.max(1));
        let rc = Rc::new(SoftwareRenderingContext::new(PhysicalSize::new(width, height)).map_err(|e| format!("Servo's software rendering: {e:?}"))?);
        let _ = rc.make_current();
        let servo = ServoBuilder::default().event_loop_waker(Box::new(Waker)).build();
        let heard = Rc::new(Heard { url: RefCell::new(url.to_string()), loading: Cell::new(true), ..Heard::default() });
        let webview = WebViewBuilder::new(&servo, rc.clone()).url(url).delegate(heard.clone()).build();
        webview.set_focused(true);
        Ok(Page { servo, rc, webview, heard, size: (width, height), picture: None })
    }

    /// Lets Servo work; true when a new frame was drawn or what is shown about the page changed.
    pub fn tick(&mut self) -> bool {
        self.servo.spin_event_loop();
        let mut news = self.heard.changed.replace(false);
        if self.heard.ready.replace(false) {
            let _ = self.rc.make_current();
            self.webview.paint();
            let (w, h) = self.size;
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(w as i32, h as i32));
            if let Some(img) = self.rc.read_to_image(rect) {
                self.picture = Some(Picture { width: img.width(), height: img.height(), rgba: img.into_raw() });
                news = true;
            }
        }
        news
    }

    /// The page's size changes with the window.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) != self.size {
            // the web view resizes its rendering context too (WebView::resize)
            self.size = (width, height);
            self.webview.resize(PhysicalSize::new(width, height));
        }
    }

    pub fn load(&self, url: url::Url) {
        self.webview.load(url);
    }
    pub fn back(&self) {
        if self.webview.can_go_back() {
            self.webview.go_back(1);
        }
    }
    pub fn forward(&self) {
        if self.webview.can_go_forward() {
            self.webview.go_forward(1);
        }
    }
    pub fn reload(&self) {
        self.webview.reload();
    }
    pub fn url(&self) -> String {
        self.heard.url.borrow().clone()
    }
    pub fn title(&self) -> String {
        self.heard.title.borrow().clone()
    }
    pub fn loading(&self) -> bool {
        self.heard.loading.get()
    }

    fn at(x: i32, y: i32) -> WebViewPoint {
        WebViewPoint::Device(DevicePoint::new(x as f32, y as f32))
    }

    /// The pointer moved to (x, y) on the page.
    pub fn moved(&self, x: i32, y: i32) {
        self.webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(Self::at(x, y))));
    }

    /// A button (evdev's code) went down or up at (x, y) on the page.
    pub fn button(&self, x: i32, y: i32, code: u32, down: bool) {
        let button = match code {
            0x111 => MouseButton::Secondary,
            0x112 => MouseButton::Auxiliary,
            _ => MouseButton::Primary,
        };
        let action = if down { MouseButtonAction::Down } else { MouseButtonAction::Up };
        self.webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, button, Self::at(x, y))));
    }

    /// The wheel at (x, y): `down` pixels, positive to read further down.
    pub fn wheel(&self, x: i32, y: i32, across: f32, down: f32) {
        // WheelDelta: a positive y scrolls up (shows what is above), so reading on is negative
        let delta = WheelDelta { x: -across as f64, y: -down as f64, z: 0.0, mode: WheelMode::DeltaPixel };
        self.webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(delta, Self::at(x, y), Modifiers::empty())));
    }

    /// A key typed on the page (when the address box does not have the keyboard).
    pub fn key(&self, key: servo::Key) {
        for state in [KeyState::Down, KeyState::Up] {
            self.webview.notify_input_event(InputEvent::Keyboard(KeyboardEvent::from_state_and_key(state, key.clone())));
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
    }
}
