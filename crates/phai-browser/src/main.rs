//! `phai-browser [URL]`: Phai Browser (blueprint phai-os 2.8, บ1), Phai's own window around the
//! Servo engine. The window is a Phai Studio form (browser.phf) run by phai-app on Phai Desktop;
//! Servo draws the page in software into its panel.
//!
//! On Windows too:
//! - `phai-browser --window OUT.png URL [SECONDS] [--tab URL] [--click X,Y]...` draws the
//!   whole window, the form and the page (after a second tab and clicks at X,Y, if given).
//! - `phai-browser --picture URL OUT.ppm [WIDTH HEIGHT SECONDS]` draws only the page.

// on Windows a window program, no console beside it (the picture modes take their parent's)
#![cfg_attr(windows, windows_subsystem = "windows")]

mod browser;
mod browser_ui;
mod download;
mod page;
mod places;

use std::time::{Duration, Instant};

/// The page opened when none is given.
pub const HOME: &str = "https://th.wikipedia.org/";

/// The console of whoever started us (a picture mode run from a terminal prints there).
#[cfg(windows)]
fn parent_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    // ATTACH_PARENT_PROCESS
    unsafe { AttachConsole(u32::MAX) };
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if args.first().is_some_and(|a| a.starts_with("--") && a != "--private") {
        parent_console();
    }
    let num = |i: usize, d: u32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    match args.first().map(String::as_str) {
        Some("--picture") if args.len() >= 3 => {
            let (w, h, s) = (num(3, 1280), num(4, 800), num(5, 15) as u64);
            match page::picture(&args[1], w, h, s) {
                Ok(p) => {
                    // PPM (Netpbm P6): the smallest picture file there is, written without a library
                    let mut out = format!("P6\n{} {}\n255\n", p.width, p.height).into_bytes();
                    out.extend(p.rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]));
                    if let Err(e) = std::fs::write(&args[2], out) {
                        fail(&format!("{}: {e}", args[2]));
                    }
                    println!("phai-browser: {} x {} from {}", p.width, p.height, args[1]);
                }
                Err(e) => fail(&e),
            }
        }
        Some("--window") if args.len() >= 3 => {
            let mut b = browser::Browser::open(&args[2]);
            // the page is laid out at the form's size: draw once so it knows it, then let Servo work
            let _ = phai_app::picture(&mut b, None);
            let wait = |b: &mut browser::Browser| {
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(num(3, 15) as u64) {
                    phai_app::Program::tick(b);
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            wait(&mut b);
            // `--tab URL`: a second tab opening URL, then the wait again
            if let Some(u) = args.iter().position(|a| a == "--tab").and_then(|i| args.get(i + 1)) {
                b.open_tab(u);
                wait(&mut b);
            }
            // `--click X,Y`: a click there in the window, as a person's, then the wait again
            // (each `--click` in turn)
            let clicks: Vec<(i32, i32)> = args.windows(2).filter(|w| w[0] == "--click").filter_map(|w| w[1].split_once(',')).filter_map(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))).collect();
            for (x, y) in clicks {
                // as phai-app takes a click: a control's first, else the page's
                use phai_app::{Pointer, Program};
                let area = phai_surface::Rect::new(0, 0, browser_ui::FORM.size[0], browser_ui::FORM.size[1]);
                b.pointer(Pointer::Move(x, y));
                if let Some(c) = browser_ui::FORM.hit(area, b.live(), x, y) {
                    b.clicked(c);
                } else {
                    b.pointer(Pointer::Down(x, y, 0x110));
                    b.pointer(Pointer::Up(x, y, 0x110));
                }
                wait(&mut b);
            }
            let c = phai_app::picture(&mut b, None);
            if let Err(e) = phai_app::save_png(&c, std::path::Path::new(&args[1])) {
                fail(&format!("{}: {e}", args[1]));
            }
            println!("phai-browser: the window, {} x {}, at {}", c.w, c.h, b.url());
        }
        // a private window: nothing kept in the history
        Some("--private") => {
            let mut b = browser::Browser::open_as(args.get(1).map(String::as_str).unwrap_or(HOME), true);
            if let Err(e) = phai_app::run("เว็บ", "phai-browser", &mut b) {
                fail(&e.to_string());
            }
        }
        Some(a) if a.starts_with("--") => {
            eprintln!("usage: phai-browser [URL] | --private [URL] | --window OUT.png URL [SECONDS] [--tab URL] [--click X,Y] | --picture URL OUT.ppm [WIDTH HEIGHT SECONDS]");
            std::process::exit(2);
        }
        given => {
            let mut b = browser::Browser::open(given.unwrap_or(HOME));
            if let Err(e) = phai_app::run("เว็บ", "phai-browser", &mut b) {
                fail(&e.to_string());
            }
        }
    }
}

fn fail(e: &str) -> ! {
    eprintln!("phai-browser: {e}");
    std::process::exit(1);
}
