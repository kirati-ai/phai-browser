//! Phai Web Runtime: Phai's web engine for every Phai program (Phai Studio's plan ว3,
//! docs/plan-big-requests.md and docs/webview.md there). A program made with Phai Studio starts it
//! and talks to it through its standard input and output (crate phai-webview): commands come in,
//! the page's pictures and what happens on it go out. Servo draws the page off screen
//! (`SoftwareRenderingContext`: on Windows ANGLE uses the graphics card all the same) and each new
//! frame is read back and sent. Servo is used as a library through its embedding API, as
//! phai-browser's page.rs does; nothing of servoshell is copied.
//!
//! `phai-web-runtime [--profile NAME] [--size W H]`: NAME keeps that program's cookies and site
//! storage (`%LOCALAPPDATA%\Phai\WebRuntime\profiles\NAME`); without it nothing is kept.
//! `--page URL OUT.bmp` draws one page to a picture and ends (to check an installed runtime).

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use phai_webview::{Button, Command, DialogKind, Event, Host, Mouse};
use servo::{
    DevicePoint, EmbedderControl, EventLoopWaker, InputEvent, KeyState, KeyboardEvent, LoadStatus, Modifiers, MouseButton, MouseButtonAction, MouseButtonEvent, MouseLeftViewportEvent,
    MouseMoveEvent, RenderingContext, Servo, ServoBuilder, SimpleDialog, SoftwareRenderingContext, WebView, WebViewBuilder, WebViewDelegate, WebViewPoint, WheelDelta, WheelEvent,
    WheelMode,
};

/// What a page posts to its program goes through its console with this mark before it.
const POST_MARK: &str = "\u{1}phai-post\u{1}";

/// `window.chrome.webview` as WebView2 gives it, so pages made for it work: `postMessage` to the
/// program, `addEventListener("message", f)` to hear it (`f({data})`), `onmessage` too.
const SHIM_JS: &str = r#"(function () {
  if (window.chrome && window.chrome.webview) return;
  var heard = [];
  var wv = {
    postMessage: function (m) { console.log("\u0001phai-post\u0001" + (typeof m === "string" ? m : JSON.stringify(m))); },
    addEventListener: function (t, f) { if (t === "message") heard.push(f); },
    removeEventListener: function (t, f) { heard = heard.filter(function (g) { return g !== f; }); },
    __phaiDeliver: function (d) { var e = { data: d }; heard.forEach(function (f) { try { f(e); } catch (x) {} }); if (typeof wv.onmessage === "function") wv.onmessage(e); }
  };
  window.chrome = window.chrome || {};
  window.chrome.webview = wv;
})();"#;

/// Wakes the main loop: Servo has work, or a command came.
#[derive(Clone)]
struct Waker(std::thread::Thread);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }
    fn wake(&self) {
        self.0.unpark();
    }
}

/// What the page told us since the last look.
#[derive(Default)]
struct Heard {
    ready: Cell<bool>,
    events: RefCell<Vec<Event>>,
    dialogs: RefCell<Vec<SimpleDialog>>,
    others: RefCell<Vec<EmbedderControl>>,
    trusted: RefCell<Vec<String>>,
}

impl Heard {
    fn say(&self, e: Event) {
        self.events.borrow_mut().push(e);
    }
}

impl WebViewDelegate for Heard {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.ready.set(true);
    }
    fn notify_url_changed(&self, _: WebView, url: url::Url) {
        self.say(Event::Url(url.to_string()));
    }
    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        self.say(Event::Title(title.unwrap_or_default()));
    }
    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        self.say(Event::Loading(!matches!(status, LoadStatus::Complete)));
    }
    fn notify_cursor_changed(&self, _: WebView, cursor: servo::Cursor) {
        self.say(Event::Cursor(css_cursor(cursor).to_string()));
    }
    fn notify_status_text_changed(&self, _: WebView, status: Option<String>) {
        self.say(Event::Status(status.unwrap_or_default()));
    }
    fn show_console_message(&self, _: WebView, level: servo::ConsoleLogLevel, message: String) {
        match message.strip_prefix(POST_MARK) {
            Some(m) => self.say(Event::Message(m.to_string())),
            None => self.say(Event::Log(format!("{level:?}\t{message}"))),
        }
    }
    fn request_create_new(&self, _: WebView, request: servo::CreateNewWebViewRequest) {
        // the program decides where a new window goes: it is told the address (when there is one
        // to tell, the page's own request is let go)
        let _ = request;
        self.say(Event::NewWindow(String::new()));
    }
    fn show_embedder_control(&self, _: WebView, control: EmbedderControl) {
        match control {
            EmbedderControl::SimpleDialog(d) => self.dialogs.borrow_mut().push(d),
            other => self.others.borrow_mut().push(other),
        }
    }
}

/// Servo's pointer shape as CSS names it.
fn css_cursor(c: servo::Cursor) -> &'static str {
    use servo::Cursor as S;
    match c {
        S::None => "none",
        S::Default => "default",
        S::Pointer => "pointer",
        S::ContextMenu => "context-menu",
        S::Help => "help",
        S::Progress => "progress",
        S::Wait => "wait",
        S::Cell => "cell",
        S::Crosshair => "crosshair",
        S::Text => "text",
        S::VerticalText => "vertical-text",
        S::Alias => "alias",
        S::Copy => "copy",
        S::Move => "move",
        S::NoDrop => "no-drop",
        S::NotAllowed => "not-allowed",
        S::Grab => "grab",
        S::Grabbing => "grabbing",
        S::EResize => "e-resize",
        S::NResize => "n-resize",
        S::NeResize => "ne-resize",
        S::NwResize => "nw-resize",
        S::SResize => "s-resize",
        S::SeResize => "se-resize",
        S::SwResize => "sw-resize",
        S::WResize => "w-resize",
        S::EwResize => "ew-resize",
        S::NsResize => "ns-resize",
        S::NeswResize => "nesw-resize",
        S::NwseResize => "nwse-resize",
        S::ColResize => "col-resize",
        S::RowResize => "row-resize",
        S::AllScroll => "all-scroll",
        S::ZoomIn => "zoom-in",
        S::ZoomOut => "zoom-out",
    }
}

/// The engine: Servo, the one page, what it is drawn on.
struct Engine {
    servo: Servo,
    rc: Rc<SoftwareRenderingContext>,
    view: WebView,
    heard: Rc<Heard>,
    size: (u32, u32),
    /// Dialogs waiting for the program's answer, by id.
    asked: Vec<(u32, SimpleDialog)>,
    next_dialog: u32,
    /// The first (blank) page has loaded: until then an address asked for waits in `pending`
    /// (one loaded sooner is lost to the blank page's own loading).
    started: bool,
    pending: Option<url::Url>,
}

fn profile_dir(name: &str) -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME"))?;
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    Some(std::path::PathBuf::from(base).join("Phai").join("WebRuntime").join("profiles").join(clean))
}

impl Engine {
    fn new(waker: Waker, profile: Option<&str>, size: (u32, u32)) -> Result<Engine, String> {
        let rc = Rc::new(SoftwareRenderingContext::new(PhysicalSize::new(size.0, size.1)).map_err(|e| format!("Servo's rendering: {e:?}"))?);
        let _ = rc.make_current();
        // what phai-browser turns on (page.rs): counters, containment, SVG properties, vertical writing
        stylo_static_prefs::set_pref!("layout.css.counters.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.contain.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.transform-box.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.svg-properties.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.writing-mode.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.writing-mode.text-orientation.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.text-combine-upright.enabled", true);
        let mut prefs = servo::Preferences::default();
        prefs.intl_locale_override = "th-TH".to_string();
        for p in [
            "dom_intersection_observer_enabled",
            "dom_fontface_enabled",
            "dom_indexeddb_enabled",
            "dom_exec_command_enabled",
            "dom_offscreen_canvas_enabled",
            "layout_css_aspect_ratio_enabled",
            "layout_css_backdrop_filter_enabled",
            "layout_css_masking_enabled",
            "layout_css_scroll_behavior_enabled",
            "layout_css_columns_enabled",
            "layout_css_container_queries_enabled",
            "layout_css_font_variations_enabled",
            "layout_css_writing_mode_enabled",
        ] {
            prefs.set_value(p, servo::PrefValue::Bool(true));
        }
        let mut opts = servo::Opts::default();
        match profile.and_then(profile_dir) {
            Some(dir) => {
                let _ = std::fs::create_dir_all(&dir);
                opts.config_dir = Some(dir);
            }
            None => opts.temporary_storage = true,
        }
        let servo = ServoBuilder::default().opts(opts).preferences(prefs).event_loop_waker(Box::new(waker)).build();
        let ucm = Rc::new(servo::UserContentManager::new(&servo));
        ucm.add_script(Rc::new(servo::UserScript::new(SHIM_JS.to_string(), None)));
        let heard = Rc::new(Heard::default());
        let blank = url::Url::parse("about:blank").expect("about:blank");
        let view = WebViewBuilder::new(&servo, rc.clone()).url(blank).delegate(heard.clone()).user_content_manager(ucm).build();
        view.show();
        view.set_focused(true);
        Ok(Engine { servo, rc, view, heard, size, asked: Vec::new(), next_dialog: 1, started: false, pending: None })
    }

    fn at(x: i32, y: i32) -> WebViewPoint {
        WebViewPoint::Device(DevicePoint::new(x as f32, y as f32))
    }

    fn input(&self, e: InputEvent) {
        self.view.notify_input_event(e);
    }

    fn key(&self, down: bool, key: servo::Key, mods: Modifiers) {
        let state = if down { KeyState::Down } else { KeyState::Up };
        self.input(InputEvent::Keyboard(KeyboardEvent::new_without_event(state, key, servo::Code::Unidentified, servo::Location::Standard, mods, false, false)));
    }

    /// Does one command; false when the engine is to end.
    fn command(&mut self, host: &mut Host, c: Command) -> bool {
        match c {
            Command::Open(u) => match url::Url::parse(&u) {
                Ok(u) if self.started => self.view.load(u),
                Ok(u) => self.pending = Some(u),
                Err(e) => {
                    host.send(&Event::Failed(format!("{u}: {e}")));
                }
            },
            Command::Resize { width, height, scale } => {
                let (w, h) = (width.max(1), height.max(1));
                if (w, h) != self.size {
                    self.size = (w, h);
                    self.view.resize(PhysicalSize::new(w, h));
                }
                self.view.set_hidpi_scale_factor(euclid::Scale::new(if scale > 0.0 { scale } else { 1.0 }));
                self.heard.ready.set(true);
            }
            Command::Mouse(m) => {
                let button = |b: Button| match b {
                    Button::Right => MouseButton::Secondary,
                    Button::Middle => MouseButton::Auxiliary,
                    Button::Back => MouseButton::Back,
                    Button::Forward => MouseButton::Forward,
                    Button::Left => MouseButton::Primary,
                };
                match m {
                    Mouse::Move { x, y } => self.input(InputEvent::MouseMove(MouseMoveEvent::new(Self::at(x, y)))),
                    Mouse::Down { x, y, button: b } => self.input(InputEvent::MouseButton(MouseButtonEvent::new(MouseButtonAction::Down, button(b), Self::at(x, y)))),
                    Mouse::Up { x, y, button: b } => self.input(InputEvent::MouseButton(MouseButtonEvent::new(MouseButtonAction::Up, button(b), Self::at(x, y)))),
                    Mouse::Leave => self.input(InputEvent::MouseLeftViewport(MouseLeftViewportEvent::default())),
                }
            }
            Command::Wheel { x, y, dx, dy } => {
                // a line is 48 pixels, as phai-browser scrolls; a positive y in Servo shows what is above
                let delta = WheelDelta { x: -(dx as f64) * 48.0, y: -(dy as f64) * 48.0, z: 0.0, mode: WheelMode::DeltaPixel };
                self.input(InputEvent::Wheel(WheelEvent::new(delta, Self::at(x, y), Modifiers::empty())));
            }
            Command::Key(k) => {
                let mut mods = Modifiers::empty();
                mods.set(Modifiers::CONTROL, k.ctrl);
                mods.set(Modifiers::SHIFT, k.shift);
                mods.set(Modifiers::ALT, k.alt);
                mods.set(Modifiers::META, k.meta);
                let key: servo::Key = k.key.parse().unwrap_or_else(|_| servo::Key::Character(k.key.clone()));
                self.key(k.down, key, mods);
            }
            Command::Text(s) => {
                for ch in s.chars() {
                    let key = servo::Key::Character(ch.to_string());
                    self.key(true, key.clone(), Modifiers::empty());
                    self.key(false, key, Modifiers::empty());
                }
            }
            Command::Back => {
                if self.view.can_go_back() {
                    self.view.go_back(1);
                }
            }
            Command::Forward => {
                if self.view.can_go_forward() {
                    self.view.go_forward(1);
                }
            }
            Command::Reload => self.view.reload(),
            Command::Stop => {}
            Command::Eval { id, script } => {
                let heard = self.heard.clone();
                self.view.evaluate_javascript(&script, move |r| {
                    let result = match r {
                        Ok(servo::JSValue::String(s)) => s,
                        Ok(servo::JSValue::Number(n)) => n.to_string(),
                        Ok(servo::JSValue::Boolean(b)) => b.to_string(),
                        Ok(servo::JSValue::Null) => "null".to_string(),
                        Ok(servo::JSValue::Undefined) => String::new(),
                        Ok(v) => format!("{v:?}"),
                        Err(e) => format!("error: {e:?}"),
                    };
                    heard.say(Event::EvalDone { id, result });
                });
            }
            Command::Post(m) => {
                // a string as it is, as WebView2's PostWebMessageAsString gives it
                let quoted: String = m.chars().flat_map(|c| match c {
                    '\\' => "\\\\".chars().collect::<Vec<_>>(),
                    '"' => "\\\"".chars().collect(),
                    '\n' => "\\n".chars().collect(),
                    '\r' => "\\r".chars().collect(),
                    '\u{2028}' => "\\u2028".chars().collect(),
                    '\u{2029}' => "\\u2029".chars().collect(),
                    c => vec![c],
                }).collect();
                self.view.evaluate_javascript(&format!("window.chrome && window.chrome.webview && window.chrome.webview.__phaiDeliver(\"{quoted}\")"), |_| {});
            }
            Command::Focus(f) => self.view.set_focused(f),
            Command::Answer { id, ok, text } => {
                if let Some(i) = self.asked.iter().position(|(d, _)| *d == id) {
                    let (_, d) = self.asked.remove(i);
                    match (d, ok) {
                        (SimpleDialog::Prompt(mut p), true) => {
                            p.set_current_value(&text);
                            p.confirm();
                        }
                        (d, true) => d.confirm(),
                        (d, false) => d.dismiss(),
                    }
                }
            }
            Command::TrustHost(h) => self.heard.trusted.borrow_mut().push(h),
            Command::Quit => return false,
        }
        true
    }

    /// Lets Servo work and sends what came of it: a new picture, what the page said, its dialogs.
    fn tick(&mut self, host: &mut Host) -> bool {
        self.servo.spin_event_loop();
        let events: Vec<Event> = self.heard.events.borrow_mut().drain(..).collect();
        for e in events {
            // the first blank page has loaded: the address asked for before it now opens
            if e == Event::Loading(false) && !self.started {
                self.started = true;
                if let Some(u) = self.pending.take() {
                    self.view.load(u);
                }
            }
            if !host.send(&e) {
                return false;
            }
        }
        for d in self.heard.dialogs.borrow_mut().drain(..) {
            let id = self.next_dialog;
            self.next_dialog += 1;
            let (kind, text, value) = match &d {
                SimpleDialog::Alert(a) => (DialogKind::Alert, a.message().to_string(), String::new()),
                SimpleDialog::Confirm(c) => (DialogKind::Confirm, c.message().to_string(), String::new()),
                SimpleDialog::Prompt(p) => (DialogKind::Prompt, p.message().to_string(), p.current_value().to_string()),
            };
            host.send(&Event::Dialog { id, kind, text, value });
            self.asked.push((id, d));
        }
        // a <select>'s list, a file picker, a context menu: not shown by a program yet - let go
        self.heard.others.borrow_mut().clear();
        if self.heard.ready.replace(false) {
            let _ = self.rc.make_current();
            self.view.paint();
            let (w, h) = self.size;
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(w as i32, h as i32));
            if let Some(img) = self.rc.read_to_image(rect) {
                let (width, height) = (img.width(), img.height());
                let mut bgra = img.into_raw();
                for px in bgra.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                if !host.send(&Event::Frame { width, height, bgra }) {
                    return false;
                }
            }
        }
        true
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// `--page URL OUT.bmp`: one page drawn to a picture (24-bit BMP, no other crate needed).
fn page_to_picture(url: &str, out: &str, size: (u32, u32)) -> Result<(), String> {
    let me = Waker(std::thread::current());
    let mut e = Engine::new(me, None, size)?;
    let (r, w) = std::io::pipe().map_err(|e| e.to_string())?;
    drop(r);
    let mut host = Host::over(std::io::empty(), w, || {});
    e.pending = Some(url::Url::parse(url).map_err(|e| e.to_string())?);
    let start = Instant::now();
    let mut last = None;
    // the page asked for, not the blank one before it, has finished: then a second more of frames
    let mut at_page = false;
    let mut done: Option<Instant> = None;
    let debug = std::env::var_os("PHAI_WEB_DEBUG").is_some();
    while start.elapsed() < Duration::from_secs(20) {
        e.servo.spin_event_loop();
        let evs: Vec<Event> = e.heard.events.borrow_mut().drain(..).collect();
        for ev in evs {
            if ev == Event::Loading(false) && !e.started {
                e.started = true;
                if let Some(u) = e.pending.take() {
                    e.view.load(u);
                }
            }
            if debug {
                eprintln!("phai-web-runtime: {ev:?}");
            }
            match ev {
                Event::Url(u) if u != "about:blank" => at_page = true,
                Event::Loading(false) if at_page && done.is_none() => done = Some(Instant::now()),
                _ => {}
            }
        }
        if e.heard.ready.replace(false) {
            let _ = e.rc.make_current();
            e.view.paint();
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(size.0 as i32, size.1 as i32));
            last = e.rc.read_to_image(rect);
        }
        if done.is_some_and(|d| d.elapsed() > Duration::from_secs(1)) && last.is_some() {
            break;
        }
        std::thread::park_timeout(Duration::from_millis(10));
    }
    if debug {
        eprintln!("phai-web-runtime: {:.2} s", start.elapsed().as_secs_f64());
    }
    let _ = host.send(&Event::Gone);
    let img = last.ok_or("no picture in 20 s")?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let rgba = img.into_raw();
    let row = (w * 3 + 3) & !3;
    let mut bmp = Vec::with_capacity(54 + row * h);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((54 + row * h) as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&54u32.to_le_bytes());
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&(w as i32).to_le_bytes());
    bmp.extend_from_slice(&(h as i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&24u16.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    for y in (0..h).rev() {
        let start = bmp.len();
        for x in 0..w {
            let p = &rgba[(y * w + x) * 4..];
            bmp.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        bmp.resize(start + row, 0);
    }
    std::fs::write(out, bmp).map_err(|e| format!("{out}: {e}"))
}

/// This process's standard output as a file of its own, the process's standard output pointed at
/// its standard error from now on.
#[cfg(windows)]
fn own_stdout() -> std::fs::File {
    use std::os::windows::io::FromRawHandle;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    unsafe {
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        SetStdHandle(STD_OUTPUT_HANDLE, GetStdHandle(STD_ERROR_HANDLE));
        std::fs::File::from_raw_handle(out)
    }
}

#[cfg(unix)]
fn own_stdout() -> std::fs::File {
    use std::os::fd::FromRawFd;
    extern "C" {
        fn dup(fd: i32) -> i32;
        fn dup2(from: i32, to: i32) -> i32;
    }
    unsafe {
        let out = dup(1);
        dup2(2, 1);
        std::fs::File::from_raw_fd(out)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let size = match args.iter().position(|a| a == "--size").and_then(|i| Some((args.get(i + 1)?.parse().ok()?, args.get(i + 2)?.parse().ok()?))) {
        Some((w, h)) => (w, h),
        None => (800u32, 600u32),
    };
    if let Some(i) = args.iter().position(|a| a == "--page") {
        let (Some(url), Some(out)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("phai-web-runtime --page URL OUT.bmp");
            std::process::exit(2);
        };
        if let Err(e) = page_to_picture(url, out, size) {
            eprintln!("phai-web-runtime: {e}");
            std::process::exit(1);
        }
        return;
    }
    let me = std::thread::current();
    let waker = Waker(me.clone());
    // the messages go on the real standard output, kept for them alone; what libraries print there
    // (surfman's word about the graphics card) goes to the standard error instead, or it would
    // break the messages
    let wire = own_stdout();
    let mut host = Host::over(std::io::stdin(), wire, move || me.unpark());
    let profile = arg(&args, "--profile");
    let mut engine = match Engine::new(waker, profile.as_deref(), size) {
        Ok(e) => e,
        Err(e) => {
            host.send(&Event::Failed(e));
            host.send(&Event::Gone);
            return;
        }
    };
    host.send(&Event::Ready { engine: format!("Phai Web Runtime {} (Servo)", env!("CARGO_PKG_VERSION")) });
    'run: loop {
        loop {
            match host.commands.try_recv() {
                Ok(c) => {
                    if !engine.command(&mut host, c) {
                        break 'run;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break 'run,
            }
        }
        if !engine.tick(&mut host) {
            break;
        }
        // until Servo or the program wakes us; a page's timers wake Servo itself
        std::thread::park_timeout(Duration::from_millis(16));
    }
    host.send(&Event::Gone);
}
