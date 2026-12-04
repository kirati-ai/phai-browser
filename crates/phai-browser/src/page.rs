//! A page drawn by Servo in software: its pixels, for the shell to paint into its form's page area
//! (HANDOFF, "the shell's design"). Servo is used as a library through its embedding API
//! (ServoBuilder, WebViewBuilder, SoftwareRenderingContext); nothing of servoshell is copied.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::{EventLoopWaker, RenderingContext, ServoBuilder, SoftwareRenderingContext, WebView, WebViewBuilder, WebViewDelegate};

/// Servo is driven here by asking it again and again; it needs no one woken.
#[derive(Clone)]
struct Waker;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(Waker)
    }
    fn wake(&self) {}
}

/// Hears from the web view that a new frame is ready to be painted.
#[derive(Default)]
struct Frames {
    ready: Cell<bool>,
}

impl WebViewDelegate for Frames {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.ready.set(true);
    }
}

/// A picture: width, height, R G B A each.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Opens `url` at `width` x `height` and gives the last frame drawn within `seconds`.
pub fn picture(url: &str, width: u32, height: u32, seconds: u64) -> Result<Picture, String> {
    let url = url::Url::parse(url).map_err(|e| format!("{url}: {e}"))?;
    let rc = Rc::new(SoftwareRenderingContext::new(PhysicalSize::new(width, height)).map_err(|e| format!("Servo's software rendering: {e:?}"))?);
    let _ = rc.make_current();
    let servo = ServoBuilder::default().event_loop_waker(Box::new(Waker)).build();
    let frames = Rc::new(Frames::default());
    let webview = WebViewBuilder::new(&servo, rc.clone()).url(url).delegate(frames.clone()).build();
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs(seconds) {
        servo.spin_event_loop();
        if frames.ready.replace(false) {
            let _ = rc.make_current();
            webview.paint();
            let rect = euclid::Box2D::from_size(euclid::Size2D::new(width as i32, height as i32));
            if let Some(img) = rc.read_to_image(rect) {
                last = Some(Picture { width: img.width(), height: img.height(), rgba: img.into_raw() });
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    last.ok_or_else(|| format!("no frame in {seconds} s"))
}
