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

mod app;
mod app_ui;
mod browser;
mod browser_ui;
mod chrome;
mod conformance;
mod wpt;
mod download;
mod gpu;
mod kinds;
mod markdown;
mod marks;
mod markdown_inline;
mod page;
mod passwords;
mod permissions;
mod places;
mod processes;
mod safelist;
mod fuzz;
mod webapps;

use std::time::{Duration, Instant};

/// The page a new window or tab opens: blank, as the owner asked ("new page หรือ new tab ให้เป็น blank").
pub const HOME: &str = "about:blank";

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
    // a site's own process, started by Servo (docs/security.md ส1): Servo's part only
    if args.first().is_some_and(|a| a == "--content-process") {
        return processes::run_child(args.get(1).cloned().unwrap_or_default());
    }
    processes::as_parent();
    #[cfg(windows)]
    if args.first().is_some_and(|a| a.starts_with("--") && a != "--private" && a != "--app") {
        parent_console();
    }
    // Phai Browser's own readers fuzzed (fuzz.rs): `--fuzz all [--minutes M]`, `--fuzz list`...
    if args.first().is_some_and(|a| a == "--fuzz") {
        std::process::exit(phai_fuzz::main_with(&args[1..], fuzz::all, &["--fuzz"]));
    }
    // `--profile NAME` (anywhere): the profile this window is in ("." the first)
    let mut args = args;
    if let Some(i) = args.iter().position(|a| a == "--profile") {
        let name = args.get(i + 1).cloned().unwrap_or_default();
        places::use_profile(if name == "." { "" } else { &name });
        args.drain(i..(i + 2).min(args.len()));
    }
    let picked = std::env::args().any(|a| a == "--profile");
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
        // `--bench URL`: the page scrolled as a wheel scrolls it, two seconds, and how long each part
        // of a frame takes (Servo drawing, reading its pixels back, the whole window drawn)
        Some("--bench") if args.len() >= 2 => {
            if let Some(s) = std::env::var("PHAI_SCALE").ok().and_then(|s| s.parse::<f32>().ok()) {
                phai_ui::drawn::set_scale(s);
            }
            let mut b = browser::Browser::open(&args[1]);
            let _ = phai_ui::drawn::picture_scaled(&mut b, None);
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(8) {
                phai_ui::drawn::Program::tick(&mut b);
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = page::TIMES.take();
            let (mut window_us, mut windows) = (0u128, 0u32);
            // one canvas and one set of letters kept, as the window keeps them
            let sc = phai_ui::drawn::scale();
            let [fw, fh] = phai_ui::drawn::Program::form(&b).size;
            let (pw, ph) = (((fw.max(1) as f32) * sc).round() as usize, ((fh.max(1) as f32) * sc).round() as usize);
            let mut canvas = phai_display::canvas::Canvas::new(pw, ph);
            let mut look = phai_display::look(pw, ph);
            let start = Instant::now();
            let mut next_notch = Instant::now();
            while start.elapsed() < Duration::from_secs(2) {
                // a notch every 100 ms, as a hand turns a wheel
                if Instant::now() >= next_notch {
                    phai_ui::drawn::Program::pointer(&mut b, phai_ui::drawn::Pointer::Wheel(500, 400, 0.0, 48.0));
                    next_notch += Duration::from_millis(100);
                }
                let frame = Instant::now();
                if phai_ui::drawn::Program::tick(&mut b) {
                    let t = Instant::now();
                    phai_ui::drawn::render_at(&mut canvas, &mut look, &mut b, None, sc);
                    window_us += t.elapsed().as_micros();
                    windows += 1;
                }
                // the window's own pace: a frame each 16 ms at most
                std::thread::sleep(Duration::from_millis(16).saturating_sub(frame.elapsed()));
            }
            let (frames, paint, read) = page::TIMES.take();
            println!(
                "phai-browser bench: {frames} page frames in 2 s ({:.0} a second); Servo drawing {paint:.1} ms, reading back {read:.1} ms, the window drawn {:.1} ms ({windows} times)",
                frames as f64 / 2.0,
                if windows == 0 { 0.0 } else { window_us as f64 / windows as f64 / 1000.0 }
            );
        }
        // `--wpt ROOT OUT.jsonl FILTER [PROCESSES]`: the Web Platform Tests run in the browser
        Some("--wpt") if args.len() >= 4 => {
            let n = args.get(4).and_then(|n| n.parse().ok()).unwrap_or(3);
            if let Err(e) = wpt::run(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]), &args[3], n) {
                fail(&e);
            }
        }
        // `--wpt-chrome ROOT OURS.jsonl OUT.jsonl [TABS]`: the tests we did not pass, run in Chrome
        Some("--wpt-chrome") if args.len() >= 4 => {
            let n = args.get(4).and_then(|n| n.parse().ok()).unwrap_or(2);
            if let Err(e) = chrome::run(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]), std::path::Path::new(&args[3]), n) {
                fail(&e);
            }
        }
        Some("--wpt-part") if args.len() >= 6 => {
            if let Err(e) = wpt::part(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]), &args[3], args[4].parse().unwrap_or(0), args[5].parse().unwrap_or(1)) {
                fail(&e);
            }
        }
        Some("--test262-part") if args.len() >= 5 => {
            if let Err(e) = conformance::test262_part(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]), &args[3], args[4].parse().unwrap_or(0)) {
                fail(&e);
            }
        }
        // `--test262-chrome SUITE OUT.jsonl [FILTER]`: the same runs in this machine's Chrome
        Some("--test262-chrome") if args.len() >= 3 => {
            if let Err(e) = conformance::test262_chrome(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]), args.get(3).map(String::as_str).unwrap_or("")) {
                eprintln!("test262-chrome: {e}");
                std::process::exit(1);
            }
            return;
        }
        // `--test262 SUITE OUT.jsonl [FILTER]`: ECMAScript's test suite run in the browser
        Some("--test262") if args.len() >= 3 => {
            if let Err(e) = conformance::test262(std::path::Path::new(&args[1]), std::path::Path::new(&args[2]), args.get(3).map(String::as_str).unwrap_or("")) {
                fail(&e);
            }
        }
        Some("--window") if args.len() >= 3 => {
            // PHAI_SCALE=1.5: drawn as on a screen at 150 % (a test of sharpness)
            if let Some(s) = std::env::var("PHAI_SCALE").ok().and_then(|s| s.parse::<f32>().ok()) {
                phai_ui::drawn::set_scale(s);
            }
            let as_app = args.iter().position(|a| a == "--as-app").and_then(|i| args.get(i + 1)).and_then(|k| webapps::read_app(k));
            if let Some(app) = &as_app {
                page::DISPLAY_MODE.store(webapps::display_mode(app), std::sync::atomic::Ordering::Relaxed);
            }
            let mut b = browser::Browser::open(&args[2]);
            // `--as-app KEY`: the window as installed app KEY's (webapps.rs)
            if let Some(app) = as_app {
                b.as_app(app);
            }
            // the page is laid out at the form's size: draw once so it knows it, then let Servo work
            let _ = phai_ui::drawn::picture_scaled(&mut b, None);
            // the frames ticked, and the window drawn when something changed (at most every 100 ms),
            // as on screen: drawing lays the window out (the page given its size again after a
            // whole-page capture, for one)
            let wait = |b: &mut browser::Browser| {
                let start = Instant::now();
                let mut drawn = Instant::now();
                let mut news = false;
                while start.elapsed() < Duration::from_secs(num(3, 15) as u64) {
                    news |= phai_ui::drawn::Program::tick(b);
                    if news && drawn.elapsed() > Duration::from_millis(100) {
                        let _ = phai_ui::drawn::picture_scaled(b, None);
                        drawn = Instant::now();
                        news = false;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            wait(&mut b);
            // `--tab URL`: a second tab opening URL, then the wait again
            if let Some(u) = args.iter().position(|a| a == "--tab").and_then(|i| args.get(i + 1)) {
                b.open_tab(u);
                wait(&mut b);
            }
            // in their order, each followed by the wait: `--click X,Y` a click there as a person's
            // (a dialog's, a menu's, a control's, else the page's), `--type WORDS` typed,
            // `--key enter|escape|tab|ctrl+f|f3` pressed
            for w in args.windows(2) {
                use phai_ui::drawn::Key;
                match w[0].as_str() {
                    "--click" => {
                        if let Some((x, y)) = w[1].split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                            phai_ui::drawn::click(&mut b, x, y);
                        }
                    }
                    "--rclick" => {
                        if let Some((x, y)) = w[1].split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                            phai_ui::drawn::click_with(&mut b, x, y, 0x111);
                        }
                    }
                    // `--wheel X,Y,NOTCHES`: the wheel turned there (down when NOTCHES > 0)
                    "--wheel" => {
                        let mut it = w[1].split(',').filter_map(|v| v.trim().parse::<f32>().ok());
                        if let (Some(x), Some(y), Some(n)) = (it.next(), it.next(), it.next()) {
                            phai_ui::drawn::Program::pointer(&mut b, phai_ui::drawn::Pointer::Wheel(x as i32, y as i32, 0.0, 48.0 * n));
                        }
                    }
                    // `--drop X,Y,PATH`: a file dropped there from File Explorer
                    "--drop" => {
                        let mut it = w[1].splitn(3, ',');
                        if let (Some(x), Some(y), Some(f)) = (it.next().and_then(|v| v.parse().ok()), it.next().and_then(|v| v.parse().ok()), it.next()) {
                            phai_ui::drawn::Program::files_dropped(&mut b, x, y, vec![std::path::PathBuf::from(f)]);
                        }
                    }
                    // `--command back|forward|playpause|...`: a command of the system's (the mouse's
                    // side buttons, a keyboard's media keys)
                    "--command" => {
                        use phai_ui::drawn::AppCommand as C;
                        let c = match w[1].as_str() {
                            "back" => Some(C::Back),
                            "forward" => Some(C::Forward),
                            "playpause" => Some(C::PlayPause),
                            "pause" => Some(C::Pause),
                            "play" => Some(C::Play),
                            _ => None,
                        };
                        if let Some(c) = c {
                            phai_ui::drawn::Program::app_command(&mut b, c);
                        }
                    }
                    "--dark" => {
                        phai_ui::drawn::Program::system_dark(&mut b, w[1] == "1");
                    }
                    // `--move X,Y`: the pointer moved there, no button down (a hover)
                    "--move" => {
                        if let Some((x, y)) = w[1].split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                            phai_ui::drawn::Program::pointer(&mut b, phai_ui::drawn::Pointer::Move(x, y));
                        }
                    }
                    // `--drag X1,Y1,X2,Y2`: the left button pressed at the first point, moved to the
                    // second in ten steps (frames between them), let go there
                    "--drag" => {
                        let v: Vec<i32> = w[1].split(',').filter_map(|v| v.trim().parse().ok()).collect();
                        if let [x1, y1, x2, y2] = v[..] {
                            use phai_ui::drawn::{Pointer, Program};
                            b.pointer(Pointer::Move(x1, y1));
                            b.pointer(Pointer::Down(x1, y1, 0x110));
                            for i in 1..=10 {
                                let start = Instant::now();
                                while start.elapsed() < Duration::from_millis(40) {
                                    b.tick();
                                    std::thread::sleep(Duration::from_millis(5));
                                }
                                b.pointer(Pointer::Move(x1 + (x2 - x1) * i / 10, y1 + (y2 - y1) * i / 10));
                            }
                            b.pointer(Pointer::Up(x2, y2, 0x110));
                        }
                    }
                    // `--hold X1,Y1,X2,Y2[,go]`: as a person drags through the window's controls (a chip
                    // on the bookmarks bar): pressed at the first point, moved to the second, held
                    // there (the picture shows the drag), or let go with `,go`
                    "--hold" => {
                        let v: Vec<&str> = w[1].split(',').collect();
                        let n: Vec<i32> = v.iter().take(4).filter_map(|v| v.trim().parse().ok()).collect();
                        if let [x1, y1, x2, y2] = n[..] {
                            phai_ui::drawn::drag(&mut b, (x1, y1), (x2, y2), 10, v.get(4) != Some(&"go"));
                        }
                    }
                    // `--eval JS`: the script's answer in the looked-at tab, printed
                    // ("phai-browser eval: ..."), then the wait as after every step
                    "--eval" => {
                        let answer = b.ask(&w[1], Duration::from_secs(10));
                        println!("phai-browser eval: {}", answer.as_deref().unwrap_or("(no answer in 10 s)"));
                    }
                    "--type" => {
                        for c in w[1].chars() {
                            phai_ui::drawn::key(&mut b, Key::Char(c), None);
                        }
                    }
                    "--key" => {
                        let k = match w[1].to_ascii_lowercase().as_str() {
                            "enter" => Some(Key::Enter),
                            "escape" => Some(Key::Escape),
                            "tab" => Some(Key::Tab),
                            f if f.len() <= 3 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => f[1..].parse::<u8>().ok().map(Key::F),
                            "end" => Some(Key::End),
                            "home" => Some(Key::Home),
                            "pageup" => Some(Key::PageUp),
                            "pagedown" => Some(Key::PageDown),
                            "delete" => Some(Key::Delete),
                            "up" => Some(Key::Up),
                            "down" => Some(Key::Down),
                            k => match k.strip_prefix("ctrl+shift+") {
                                Some(c) => c.chars().next().map(|c| Key::Ctrl(c, true)),
                                None => k.strip_prefix("ctrl+").and_then(|c| c.chars().next()).map(|c| Key::Ctrl(c, false)),
                            },
                        };
                        if let Some(k) = k {
                            phai_ui::drawn::key(&mut b, k, None);
                        }
                    }
                    _ => continue,
                }
                wait(&mut b);
            }
            // pages given to print: written beside the picture (OUT-page1.png...), for a test
            if let Some(p) = phai_ui::drawn::take_printout() {
                for (i, (w, h, px)) in p.pages.iter().enumerate() {
                    let f = args[1].replace(".png", &format!("-page{}.png", i + 1));
                    let _ = phai_ui::drawn::save_rgba_png(*w, *h, px, std::path::Path::new(&f));
                }
                println!("phai-browser: {} page(s) to print", p.pages.len());
            }
            let c = phai_ui::drawn::picture_scaled(&mut b, None);
            if let Err(e) = phai_ui::drawn::save_png(&c, std::path::Path::new(&args[1])) {
                fail(&format!("{}: {e}", args[1]));
            }
            println!("phai-browser: the window, {} x {}, at {}", c.w, c.h, b.url());
        }
        // an installed web app's own window (webapps.rs, docs/webapps.md): `--app KEY [URL]`,
        // started from its Start menu entry; its windows are the app's on the taskbar
        Some("--app") if args.len() >= 2 => {
            let Some(app) = webapps::read_app(&args[1]) else { fail(&format!("no app {}", args[1])) };
            let url = args.get(2).filter(|u| url::Url::parse(u).is_ok_and(|u| app.manifest.owns(&u))).cloned().unwrap_or_else(|| app.manifest.start_url.to_string());
            #[cfg(windows)]
            phai_ui::taskbar::set_app_id(&format!("Phai.WebApp.{}", app.key));
            page::WINDOWED.store(std::env::var_os("PHAI_SOFTWARE").is_none(), std::sync::atomic::Ordering::Relaxed);
            let name = app.manifest.title();
            let id = format!("Phai.WebApp.{}", app.key);
            // CSS's display-mode in its pages (page.rs): as its manifest shows it
            page::DISPLAY_MODE.store(webapps::display_mode(&app), std::sync::atomic::Ordering::Relaxed);
            let mut b = browser::Browser::open(&url);
            b.as_app(app);
            if let Err(e) = phai_ui::drawn::run(&name, &id, &mut b) {
                fail(&e.to_string());
            }
        }
        // Settings > Apps' Uninstall of a web app: taken away, nothing asked (Windows asked)
        Some("--uninstall-app") if args.len() >= 2 => {
            if let Some(app) = webapps::read_app(&args[1]) {
                if let Err(e) = webapps::uninstall(&app) {
                    fail(&e);
                }
            }
        }
        // a private window: nothing kept in the history
        Some("--private") => {
            page::WINDOWED.store(true, std::sync::atomic::Ordering::Relaxed);
            let mut b = browser::Browser::open_as(args.get(1).map(String::as_str).unwrap_or(HOME), true);
            for u in args.iter().skip(2).filter(|a| !a.starts_with("--")) {
                b.open_tab(u);
            }
            if let Err(e) = phai_ui::drawn::run("เว็บ", "phai-browser", &mut b) {
                fail(&e.to_string());
            }
        }
        Some(a) if a.starts_with("--") => {
            eprintln!("usage: phai-browser [URL] | --private [URL] | --window OUT.png URL [SECONDS] [--tab URL] [--click X,Y] [--wheel X,Y,NOTCHES] [--type WORDS] [--key KEY] | --picture URL OUT.ppm [WIDTH HEIGHT SECONDS]");
            std::process::exit(2);
        }
        given => {
            // as Chrome: "Who's using Phai Browser?" first when there are profiles to choose from
            // and it is not turned off; else what the settings say to open
            let picker = given.is_none() && !picked && places::profiles().len() > 1 && places::global_setting("picker").as_deref() != Some("0");
            // every address given, each in a tab (a folder of bookmarks opened in a new window)
            let urls = match given {
                Some(_) => args.iter().filter(|a| !a.starts_with("--")).cloned().collect(),
                None => browser::start_urls(),
            };
            // drawn by the graphics card in the window (PHAI_SOFTWARE=1: off screen, read back)
            page::WINDOWED.store(std::env::var_os("PHAI_SOFTWARE").is_none(), std::sync::atomic::Ordering::Relaxed);
            let mut b = browser::Browser::open(&urls[0]);
            // the installed apps' entries follow this program file if it moved (webapps.rs)
            std::thread::spawn(webapps::follow_exe);
            for u in urls.iter().skip(1) {
                b.open_tab(u);
            }
            if picker {
                b.show_profiles();
            }
            if let Err(e) = phai_ui::drawn::run("เว็บ", "phai-browser", &mut b) {
                fail(&e.to_string());
            }
        }
    }
}

fn fail(e: &str) -> ! {
    eprintln!("phai-browser: {e}");
    std::process::exit(1);
}
