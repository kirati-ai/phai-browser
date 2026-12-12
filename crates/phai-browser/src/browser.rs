//! Browser: what its controls do. Phai Studio made this file once; it is yours.
//! The form itself is in browser_ui.rs, which Phai Studio writes from browser.phf; the page in
//! the panel "page" is Servo's pixels (page.rs).

use crate::browser_ui::{clicked, menu_main_for, set_language, BrowserEvents, FORM};
use crate::page::{self, Page};
use crate::places;
use phai_ui::drawn::{Key, Order, Pointer, Program};
use phai_surface::{Chip, Control, Cursor, Dialog, Edit, Form, Live, Menu, MenuItem, Painter, Rect, TabGroup, TabHit, Tabs, Theme};

/// Where Phai Browser's releases are (its setup and SHA-256 on GitHub Releases).
/// The maker's public keys: a new version is installed only when its setup carries a signature
/// by one of them (`<setup>.sig`, phai-update's `download_signed`). The secret is kept outside git
/// (`%USERPROFILE%\.phai\keys\phai-browser-update.seed`); a second key may be added here a
/// version before the first is retired.
const UPDATE_KEYS: &[&str] = &["bf7bc16abc9c0d7c34f59c3e2b5e8fd48050c040373a00cb74a605e9ca7c082e"];

fn update_keys() -> Vec<[u8; 32]> {
    UPDATE_KEYS.iter().filter_map(|k| phai_update::key_of_hex(k)).collect()
}

pub const APP: phai_update::App = phai_update::App { name: "Phai Browser", repo: "kirati-ai/phai-browser", site: "", version: env!("CARGO_PKG_VERSION") };

/// Find in page (Servo has none of its own): the page's words walked, each match a Range, the
/// one shown chosen (the page draws a choice) and scrolled to; gives "3/12", or "0/0".
const FIND_JS: &str = r#"(function(q, d) {
  // as Chrome: every match yellow, the one shown orange, scrolled to; marks of the last search
  // taken away first (their text joined back), so the page is as it was
  var old = document.querySelectorAll('mark[data-phai-find]');
  for (var m = 0; m < old.length; m++) {
    var e = old[m], par = e.parentNode;
    par.replaceChild(document.createTextNode(e.textContent), e);
    par.normalize();
  }
  var s = window.__phaiFind || (window.__phaiFind = { q: null, i: -1 });
  if (s.q !== q) { s.q = q; s.i = -1; }
  if (!q) return '';
  var lq = q.toLowerCase(), hits = [];
  var w = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
  var n;
  while ((n = w.nextNode())) {
    var p = n.parentNode && n.parentNode.nodeName;
    if (p === 'SCRIPT' || p === 'STYLE' || p === 'NOSCRIPT') continue;
    var t = n.data.toLowerCase(), k = t.indexOf(lq), at = [];
    while (k >= 0) { at.push(k); k = t.indexOf(lq, k + q.length); }
    if (at.length) hits.push([n, at]);
  }
  var total = 0;
  for (var h = 0; h < hits.length; h++) total += hits[h][1].length;
  if (!total) return '0/0';
  if (d === 0 && s.i < 0) d = 1;
  s.i = ((s.i + d) % total + total) % total;
  var count = 0, shown = null;
  for (var h = 0; h < hits.length; h++) {
    var node = hits[h][0], at = hits[h][1], first = count;
    count += at.length;
    // from the last match back, so the offsets before it stay right
    for (var a = at.length - 1; a >= 0; a--) {
      var r = document.createRange();
      r.setStart(node, at[a]); r.setEnd(node, at[a] + q.length);
      var mk = document.createElement('mark');
      mk.setAttribute('data-phai-find', '');
      var cur = (first + a) === s.i;
      mk.style.cssText = 'background:' + (cur ? '#ff9632' : '#ffff00') + ';color:#000;border-radius:2px';
      r.surroundContents(mk);
      if (cur) shown = mk;
    }
  }
  if (shown) {
    var b = shown.getBoundingClientRect();
    if (b.top < 0 || b.bottom > window.innerHeight) window.scrollBy(0, b.top - window.innerHeight / 3);
  }
  return (s.i + 1) + '/' + total;
})"#;

/// The ids of the find bar's controls (hidden until Ctrl+F).
const FIND_BAR: [&str; 6] = ["find_box", "find", "find_count", "find_prev", "find_next", "find_close"];

/// Words as a JavaScript string, every letter escaped (Thai, quotes and all).
fn js_string(s: &str) -> String {
    let mut o = String::from("'");
    for u in s.encode_utf16() {
        o.push_str(&format!("\\u{u:04x}"));
    }
    o.push('\'');
    o
}

/// The page sizes the zoom steps through, as Chrome's (1 is 100 %).
const ZOOMS: [f32; 15] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

pub struct Browser {
    /// What the page asked to show and waits on (a <select>'s list open as a menu, a dialog, a
    /// file picker): answered by the person, or dropped (Servo then takes it as dismissed). First
    /// of the fields, so it is dropped before the page: a page waiting in confirm() would hold
    /// Servo's shutting down for ever.
    control: Option<servo::EmbedderControl>,
    live: Live,
    page: Option<Page>,
    /// Why there is no page.
    trouble: String,
    /// The window's size, as last drawn: the page's area follows it.
    area: Rect,
    /// The address last put in the history.
    kept: String,
    /// The downloads, newest last.
    downloads: Vec<crate::download::Download>,
    /// A private window: nothing goes into the history.
    private: bool,
    /// What the window is asked to do next (full screen, close).
    orders: Vec<Order>,
    /// The first address, kept until the window opens (its page drawn by the graphics card in it).
    start: Option<String>,
    /// What is asked before the window opens (more tabs; the profile picker), done once it has.
    later: Vec<Later>,
    /// The wheel's scrolling still to give the page, as Chrome glides it (Glide).
    glide: Glide,
    /// Ctrl with the wheel turned and not yet a whole zoom step (a touchpad's pinch comes in
    /// many small turns): see [`zoom_steps`].
    zoom_turned: f32,
    /// The page's size said top right after a zoom step (the form's `zoom_note`), until then.
    zoom_said: Option<(String, std::time::Instant)>,
    /// The addresses of the tabs closed, the last at the end, for Ctrl+Shift+T (at most CLOSED_KEPT).
    closed: Vec<String>,
    /// The words of the last search with no engine chosen (the search page, written again on a
    /// theme or language change).
    last_search: String,
    /// The bookmarks bar shown only while the address box is in use (setting "focus").
    bar_on_focus: bool,
    /// The bar's chips: the bookmark or folder of each (marks.rs ids), and where each was drawn
    /// last (a right-click finds its chip there).
    bar_ids: Vec<String>,
    bar_rects: Vec<Rect>,
    /// The bookmark manager's folder shown, and where the bar's folder list opened (its rows of
    /// folders inside open there in turn).
    bm_folder: String,
    bm_menu_at: (i32, i32),
    /// The bookmarks as they were before the last change, and what it was (the manager's undo,
    /// Ctrl+Z: one step, as Chrome's).
    bm_undo: Option<(Vec<crate::marks::Mark>, String)>,
    /// The bar shows (or is opening), and how far it is out now (0 to BAR_H, as it slides).
    bar_open: bool,
    bar_h: f32,
    /// A slide going on: where it started from and when.
    bar_from: f32,
    /// Since when the bar has been wanted other than it is (the hover's and the leave's wait).
    bar_since: Option<std::time::Instant>,
    bar_at: Option<std::time::Instant>,
    /// Where the pointer was last (the bar stays while it is on it).
    bar_pointer: std::cell::Cell<Option<(i32, i32)>>,
    /// The site whose notification Windows showed last (its tab comes forward when it is clicked).
    noted_from: Option<String>,
    /// Markdown files from the web being fetched, to be made into pages to read.
    markdown: Vec<(url::Url, crate::download::Download)>,
    /// A short word for the person (a bookmark kept), shown in the corner until then.
    note: Option<(String, std::time::Instant)>,
    /// A newer Phai Browser, looked for quietly as it starts (a thread of its own), as Chrome does.
    newer: std::sync::Arc<std::sync::Mutex<Option<phai_update::Release>>>,
    /// The newer one's setup being downloaded: its path when it is here and checked, or why not.
    fetching: Option<std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>>,
    /// The find bar's count, as the page answers it ("3/12").
    found: std::rc::Rc<std::cell::RefCell<Option<String>>>,
    /// A page being printed: scrolled a screen at a time, each screen's pixels kept.
    printing: Option<Printing>,
    /// A sign-in the page sent, waiting for "keep it?" to be answered.
    login: Option<crate::passwords::Login>,
    /// A page's question being asked (may it use the camera...): the request, the tab and the
    /// tab's origin then; dropped (refused, not kept) when the tab is no longer there.
    asking: Option<(servo::PermissionRequest, usize, String)>,
    /// A form held before going to an insecure address, and its tab (ส7).
    form_asking: Option<(servo::NavigationRequest, usize)>,
    /// The origin and the generation of kept decisions the key in the address box was shown
    /// for (permissions.rs), to look again only when one changes.
    kept_for: (String, u64),
    /// Groups of tabs (as Chrome's), and each tab's group, in the tabs' order.
    groups: Vec<TabGroup>,
    group_of: Vec<Option<usize>>,
    /// What was typed in the last dialog's line (a group's name).
    typed: String,
    /// The console tab (F12): the tab it looks at, and what was run there and came back.
    inspect: Option<usize>,
    console_out: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    console_news: std::rc::Rc<std::cell::Cell<bool>>,
    /// The scrollbar lit (Servo draws them): its scroller, and whether the vertical one
    scroll_lit: Option<(Scroller, bool)>,
    /// A thumb held: which bar, where the pointer took it along the bar (in its box's
    /// coordinates), the offset then, the offset asked last
    scroll_drag: Option<(Scroller, bool, f32, f32, f32)>,
    /// An arrow held: which bar, its step in CSS pixels, when it scrolls again
    scroll_hold: Option<(Scroller, bool, f32, std::time::Instant)>,
    /// The shown page's web app manifest, looked for as it is shown (webapps.rs).
    apps_look: crate::webapps::Looker,
    /// The web apps installed (read as the window opens, again after an install or a removal).
    apps: Vec<crate::webapps::App>,
    /// The install question open: what it installs.
    app_asking: Option<std::sync::Arc<crate::webapps::Found>>,
    /// This window is an installed app's (`--app`): app.phf's form, no tabs or address.
    app: Option<crate::webapps::App>,
    /// The address `beforeinstallprompt` was fired at (once per load of an installable page).
    install_told: Option<String>,
    /// The page's own install button asked (`prompt()`): answered when the question closes.
    install_req: Option<servo::InstallRequest>,
}

/// The whole page captured for printing, a screen at a time.
struct Printing {
    /// The page's height and the screen's, as the page told (0: not yet told).
    told: std::rc::Rc<std::cell::RefCell<Option<(i32, i32, i32)>>>,
    /// The tab captured and its address: the place on the page is put back there, and only if
    /// the page is still the same (not gone to another while it was captured).
    tab: usize,
    url: String,
    /// One long picture of the whole page into the downloads folder, not A4 pages to print.
    to_image: bool,
    asked: Option<std::time::Instant>,
}

impl Browser {
    /// The window, opening `url`.
    pub fn open(url: &str) -> Browser {
        Browser::open_as(url, false)
    }

    /// The window, opening `url`; `private`: a private window (no history kept).
    pub fn open_as(url: &str, private: bool) -> Browser {
        let mut b = Browser { live: Live::default(), page: None, trouble: String::new(), area: Rect::new(0, 0, FORM.size[0], FORM.size[1]), kept: String::new(), downloads: Vec::new(), private, orders: Vec::new(), start: None, later: Vec::new(), glide: Glide::default(), zoom_turned: 0.0, zoom_said: None, closed: Vec::new(), last_search: String::new(), bar_on_focus: false, bar_ids: Vec::new(), bar_rects: Vec::new(), bm_folder: String::new(), bm_menu_at: (0, 0), bm_undo: None, bar_open: false, bar_h: 0.0, bar_from: 0.0, bar_since: None, bar_at: None, bar_pointer: Default::default(), noted_from: None, markdown: Vec::new(), note: None, control: None, newer: Default::default(), fetching: None, found: Default::default(), printing: None, login: None, asking: None, form_asking: None, kept_for: (String::new(), u64::MAX), groups: Vec::new(), group_of: Vec::new(), typed: String::new(), inspect: None, console_out: Default::default(), console_news: Default::default(), scroll_lit: None, scroll_drag: None, scroll_hold: None, apps_look: Default::default(), apps: if private { Vec::new() } else { crate::webapps::installed() }, app_asking: None, app: None, install_told: None, install_req: None };
        b.bar_refresh();
        // decisions on what sites may use: a private window keeps them in memory only
        crate::permissions::set_private(private);
        b.live.hidden.insert("site_kept".into());
        b.live.hidden.insert("site_insecure".into());
        // the page's size shows only just after a zoom step
        b.live.hidden.insert("zoom_note".into());
        // the web app chips, shown when the page is an app's (webapps.rs)
        b.live.hidden.insert("install".into());
        b.live.hidden.insert("open_app".into());
        // the find bar hidden until Ctrl+F
        for id in FIND_BAR {
            b.live.hidden.insert(id.into());
        }
        // a newer Phai Browser looked for without asking (a release on GitHub with its SHA-256)
        if std::env::var_os("PHAI_NO_UPDATE").is_none() {
            let newer = b.newer.clone();
            std::thread::spawn(move || {
                if let Some(r) = phai_update::newer_quietly(&APP) {
                    *newer.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                }
            });
        }
        // the lists of sites known to harm, read on a thread of their own, then fetched once a
        // day for as long as the browser runs (safelist.rs)
        std::thread::spawn(crate::safelist::keep);
        // the theme chosen last, light when none was (the owner: "default theme เป็นสีสว่าง")
        // the window's look from its theme sheet (browser.css, named by browser.phf): the menus' words
        b.live.css = crate::browser_ui::sheet();
        b.live.theme = places::theme_named(&places::setting("theme").unwrap_or_default(), places::system_dark());
        // Thai unless English was chosen (the owner: "มีเปลี่ยนภาษาไหม?")
        if places::setting("lang").as_deref() == Some("en") {
            set_language(&mut b.live, "en");
        }
        b.live.edits.insert("address".into(), Edit::new(url));
        // in a window the page waits for it (opened), to be drawn there by the graphics card
        if page::WINDOWED.load(std::sync::atomic::Ordering::Relaxed) {
            b.start = Some(url.to_string());
        } else {
            b.make_page(url, None);
        }
        b
    }

    /// The first page opened: in window `hwnd` by the graphics card, else (tests, or when the
    /// card cannot) off screen and read back.
    fn make_page(&mut self, url: &str, hwnd: Option<isize>) {
        let r = self.page_rect();
        let s = phai_ui::drawn::scale();
        let dev = |v: i32| ((v as f32) * s).round() as u32;
        let private = self.private;
        let made = page::address(url).ok_or_else(|| format!("ที่อยู่นี้ใช้ไม่ได้: {url}")).and_then(|u| match hwnd {
            Some(h) => Page::open_on_window(u.clone(), h, (dev(self.form().size[0]), dev(self.form().size[1])), (dev(r.w), dev(r.h)), private).or_else(|e| {
                eprintln!("phai-browser: drawn off screen, as {e}");
                Page::open_as(u, dev(r.w), dev(r.h), private)
            }),
            None => Page::open_as(u, r.w as u32, r.h as u32, private),
        });
        match made {
            Ok(p) => self.page = Some(p),
            Err(e) => self.trouble = e,
        }
        // the page zoom chosen in the settings
        if let (Some(p), Some(z)) = (&self.page, places::setting("zoom").and_then(|z| z.parse::<f32>().ok())) {
            p.set_zoom(z);
        }
        self.show();
    }

    fn page_rect(&self) -> Rect {
        let r = self.form().rect(self.area, "page").unwrap_or(self.area);
        // the bookmarks bar, when shown, takes the page's top 31 (as Chrome's); while it slides
        // ("when the address box is clicked") the page is drawn over the part not yet out
        let bar = self.bar_h.round() as i32;
        if bar > 0 {
            Rect::new(r.x, r.y + bar, r.w, (r.h - bar).max(1))
        } else {
            r
        }
    }

    /// "With the address box": the bar wanted now. The address box has the keyboard, or the
    /// pointer rests on it (the owner: "ไม่ต้อง enter ก็ได้ แค่ over ก็แสดง"), or, once out, the
    /// pointer is on the bar or between the two (on its way to a bookmark).
    fn bar_wanted(&self) -> bool {
        if self.live.focus.as_deref() == Some("address") {
            return true;
        }
        let Some((x, y)) = self.bar_pointer.get() else { return false };
        let address = self.form().rect(self.area, "address");
        if address.is_some_and(|r| r.contains(x, y)) {
            return true;
        }
        // out already: from the address box's top to the bar's bottom, the window's width
        let bar = self.form().rect(self.area, "bookmarks_bar");
        self.bar_shown() && matches!((address, bar), (Some(a), Some(b)) if y >= a.y && y < b.y + b.h && x >= b.x && x < b.x + b.w)
    }

    /// "When the address box is clicked": the bar shown or hidden as it is wanted now; true when it
    /// changed (the page moves by the bar's height).
    fn bar_follow(&mut self) -> bool {
        if !self.bar_on_focus || self.bar_wanted() == self.bar_shown() {
            self.bar_since = None;
            return false;
        }
        // the pointer passing by does not move it: it must rest a moment on the way in, and be
        // gone a moment on the way out (a click on the address box opens it at once)
        let since = *self.bar_since.get_or_insert_with(std::time::Instant::now);
        let focused = self.live.focus.as_deref() == Some("address");
        let wait = if self.bar_shown() { BAR_LEAVE } else if focused { 0.0 } else { BAR_HOVER };
        if since.elapsed().as_secs_f32() < wait {
            return false;
        }
        self.bar_since = None;
        self.bar_open = self.bar_wanted();
        self.bar_from = self.bar_h;
        self.bar_at = Some(std::time::Instant::now());
        if self.bar_open {
            for id in ["bookmarks_bar", "bar_line"] {
                self.live.hidden.remove(id);
            }
        }
        true
    }

    /// The bar's slide, a frame at a time: down as it opens, up as it closes (hidden only when up,
    /// so it is seen going). True while it moves.
    fn bar_slide(&mut self) -> bool {
        let Some(at) = self.bar_at else { return false };
        let to = if self.bar_open { BAR_H } else { 0.0 };
        // by the clock, not by frames (a slow frame does not slow it): quick at first, settling
        // gently (ease-out cubic), as the system's own panels move
        let t = (at.elapsed().as_secs_f32() / BAR_SLIDE).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.bar_h = self.bar_from + (to - self.bar_from) * eased;
        if t >= 1.0 {
            self.bar_h = to;
            self.bar_at = None;
        }
        if self.bar_at.is_none() && !self.bar_open {
            for id in ["bookmarks_bar", "bar_line"] {
                self.live.hidden.insert(id.into());
            }
        }
        true
    }

    /// Whether the bookmarks bar shows (or is opening).
    fn bar_shown(&self) -> bool {
        self.bar_open
    }

    /// The bookmarks bar filled from the bookmarks, and shown or hidden as the settings say
    /// (unset: shown when there are bookmarks).
    fn bar_refresh(&mut self) {
        let all = crate::marks::load();
        let marks: Vec<&crate::marks::Mark> = crate::marks::children(&all, crate::marks::BAR);
        let mode = places::setting("bookmarks_bar");
        self.bar_on_focus = mode.as_deref() == Some("focus") && self.app.is_none();
        let show = self.app.is_none() && match mode.as_deref() {
            Some("0") => false,
            // only while the address box has the keyboard, or the pointer is on the bar (to click one)
            Some("focus") => self.bar_wanted(),
            Some(_) => true,
            None => !marks.is_empty(),
        };
        // set at once (a setting chosen, the window opened): no slide
        self.bar_open = show;
        self.bar_h = if show { BAR_H } else { 0.0 };
        self.bar_at = None;
        for id in ["bookmarks_bar", "bar_line"] {
            if show {
                self.live.hidden.remove(id);
            } else {
                self.live.hidden.insert(id.into());
            }
        }
        // the bar's bookmarks and folders, in their order (a folder opens a list of its own)
        let chips = marks
            .iter()
            .map(|b| {
                if b.is_folder() {
                    return Chip { id: b.id.clone(), words: b.title.clone(), picture: Vec::new(), icon: "folder".into(), holds: true };
                }
                let words = if b.title.trim().is_empty() { page::readable(&b.url) } else { b.title.clone() };
                Chip { id: b.id.clone(), words, picture: places::icon_of(&b.url), icon: "web".into(), holds: false }
            })
            .collect();
        self.bar_ids = marks.iter().map(|m| m.id.clone()).collect();
        self.live.chips.insert("bookmarks_bar".into(), chips);
    }

    /// The page's title and address shown, as they are now.
    fn show(&mut self) {
        let Some(p) = &self.page else {
            self.live.set_text("status", self.trouble.clone());
            return;
        };
        // the row of tabs (Studio's tabs kind): each tab's title, which one is shown
        let (shown, names) = p.tabs();
        let names = names.into_iter().map(|n| if n.is_empty() { self.w("แท็บใหม่", "New tab").to_string() } else { n }).collect();
        let pictures = p.icons();
        // each tab's group, kept in step with the tabs (a tab a page opened has none)
        let n = p.urls().len();
        self.group_of.resize(n, None);
        // the address box's globe: the shown site's own icon, as its tab shows it (the owner,
        // 2026-12-10: "ลูกโลกหน้า url เป็นไปตาม favicon"); none yet or a broken one: the globe
        match pictures.get(shown).filter(|rgba| rgba.len() == 16 * 16 * 4) {
            Some(rgba) => {
                if self.live.images.get("site").is_none_or(|pic| *pic.rgba != rgba[..]) {
                    self.live.images.insert("site".into(), phai_surface::Picture::new(16, 16, rgba.clone()));
                }
            }
            None => {
                self.live.images.remove("site");
            }
        }
        let tabs = Tabs { names, shown, pictures, group: self.group_of.clone(), groups: self.groups.clone(), ..Default::default() };
        self.live.tabs.insert("tabs".into(), tabs);
        // a page that has finished loading goes into the history, once
        if !self.private && !p.loading() && places::worth_keeping(&p.url()) && self.kept != p.url() {
            self.kept = p.url();
            let _ = places::add(&places::folder().join("history.txt"), &p.url(), &p.title());
        }
        // the address as Chrome shows it: without "https://" and "www."
        // a page made from a Markdown file shows the file's address
        let url = page::readable(&page::source_of(&p.url()).unwrap_or_else(|| p.url()));
        let url = url.strip_prefix("https://").map(str::to_string).unwrap_or(url);
        let url = url.strip_prefix("www.").map(str::to_string).unwrap_or(url);
        // a blank page and the new tab page: the address box empty, its hint showing; the
        // browser's other own pages by their name (as Chrome's chrome://settings)
        let url = if url == "about:blank" || own_page_name(&p.url()).as_deref() == Some("newtab") {
            String::new()
        } else if let Some(name) = own_page_name(&p.url()) {
            format!("phai://{name}")
        } else {
            url
        };
        // the chip over the page's corner, as Chrome's: a link's address under the pointer, else
        // loading, else a download going; nothing at all when there is nothing to say
        let going = self.downloads.iter().rev().find(|d| d.going()).map(|d| d.words());
        let note = self.note.as_ref().filter(|(_, until)| std::time::Instant::now() < *until).map(|(w, _)| w.clone());
        // the ☆ lit when the page shown is bookmarked
        let marked = places::read(&places::folder().join("bookmarks.txt")).iter().any(|b| b.url == p.url());
        if marked {
            self.live.checked.insert("bookmark".into());
        } else {
            self.live.checked.remove("bookmark");
        }
        let status = note.or_else(|| p.status()).map(|s| page::readable(&s)).or_else(|| p.loading().then(|| self.w("กำลังเปิด…", "Loading…").to_string())).or(going).unwrap_or_default();
        self.live.set_text("status", status);
        // the page's size top right, just after a zoom step, never over the find bar
        let zoom = self.zoom_said.as_ref().filter(|(_, until)| std::time::Instant::now() < *until).map(|(w, _)| w.clone());
        match zoom.filter(|_| self.live.hidden.contains("find_box")) {
            Some(w) => {
                self.live.set_text("zoom_note", w);
                self.live.hidden.remove("zoom_note");
            }
            None => {
                self.live.set_text("zoom_note", String::new());
                self.live.hidden.insert("zoom_note".into());
            }
        }
        if self.live.focus.as_deref() != Some("address") {
            let typed = self.live.edits.get("address").map(|e| e.text.clone());
            if typed.as_deref() != Some(url.as_str()) {
                self.live.edits.insert("address".into(), Edit::new(url));
            }
        }
    }

    /// Goes to what is typed in the address box.
    fn go(&mut self) {
        let typed = self.live.edits.get("address").map(|e| e.text.clone()).unwrap_or_default();
        match (&self.page, page::address(&typed)) {
            (Some(p), Some(u)) => {
                p.load(u);
                self.live.focus = None;
            }
            // words, and no search engine chosen: a page of Phai's own offers the engines (one
            // click each) and what this computer has of them; nothing asked of anyone yet
            (Some(_), None) if !typed.trim().is_empty() => {
                self.last_search = typed.trim().to_string();
                if let Some(html) = self.own_page_now("search") {
                    self.own_page("search", &html);
                }
                self.live.focus = None;
            }
            _ => {}
        }
    }

    /// (x, y) in the window, on the page: its place there, if it is on it, in the page's device
    /// pixels (the window's units times the screen's scale).
    fn on_page(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let r = self.page_rect();
        let s = self.page.as_ref().map(Page::scale).unwrap_or(1.0);
        (x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h).then(|| (((x - r.x) as f32 * s) as i32, ((y - r.y) as f32 * s) as i32))
    }

    /// The profile picker, as the window opens.
    pub fn show_profiles(&mut self) {
        if self.start.is_some() {
            return self.later.push(Later::Profiles);
        }
        self.profiles_page();
    }

    /// A new tab opening `url`, shown.
    pub fn open_tab(&mut self, url: &str) {
        if self.start.is_some() {
            return self.later.push(Later::Tab(url.to_string()));
        }
        if let (Some(p), Some(u)) = (&mut self.page, page::address(url)) {
            p.new_tab(u);
        }
        self.show();
    }

    /// The current address.
    pub fn url(&self) -> String {
        self.page.as_ref().map(Page::url).unwrap_or_default()
    }

    /// Shows what the page asks (Servo's embedder controls), as Chrome shows them: a <select>'s
    /// list and a right-click menu as menus at their place, alert()/confirm()/prompt() as a dialog
    /// under the toolbar, a file to upload in the system's Open dialog.
    fn take_control(&mut self) -> bool {
        use servo::EmbedderControl as C;
        // a menu for an earlier one was closed without a choice: that one is dismissed (dropped)
        if matches!(self.control, Some(C::SelectElement(_) | C::ContextMenu(_))) && self.live.menu.is_none() {
            self.control = None;
        }
        if self.control.is_some() || self.live.dialog.is_some() {
            return false;
        }
        let Some(page) = &self.page else { return false };
        let Some(c) = page.take_control() else { return false };
        let sc = page.scale();
        let u = |v: i32| (v as f32 / sc).round() as i32;
        if std::env::var_os("PHAI_BROWSER_DEBUG").is_some() {
            eprintln!("phai-browser: showing what the page asked");
        }
        let at = self.page_rect();
        match &c {
            C::SelectElement(s) => {
                let r = s.position();
                let chosen = s.selected_options();
                let mut items = Vec::new();
                let add = |o: &servo::SelectElementOption, items: &mut Vec<MenuItem>| {
                    let id = if o.is_disabled { String::new() } else { format!("sel:{}", o.id) };
                    // the one chosen now marked, as Chrome marks it
                    let item = MenuItem::new(&id, &o.label);
                    items.push(if chosen.contains(&o.id) { item.icon("ok") } else { item });
                };
                for o in s.options() {
                    match o {
                        servo::SelectElementOptionOrOptgroup::Option(o) => add(o, &mut items),
                        servo::SelectElementOptionOrOptgroup::Optgroup { label, options } => {
                            items.push(MenuItem::new("", label));
                            for o in options {
                                add(o, &mut items);
                            }
                        }
                    }
                }
                let width = u(r.max.x - r.min.x).max(180);
                let mut m = Menu::new(items, at.x + u(r.min.x) + width, at.y + u(r.max.y) + 2);
                m.width = width;
                self.live.menu = Some(m);
            }
            C::ContextMenu(cm) => {
                let r = cm.position();
                let items = cm
                    .items()
                    .iter()
                    .enumerate()
                    .map(|(i, it)| match it {
                        servo::ContextMenuItem::Item { label, enabled, .. } => MenuItem::new(&if *enabled { format!("ctx:{i}") } else { String::new() }, &self.context_words(label)),
                        servo::ContextMenuItem::Separator => MenuItem::line(),
                    })
                    .collect();
                let mut m = Menu::new(items, at.x + u(r.min.x) + 240, at.y + u(r.min.y));
                m.width = 240;
                self.live.menu = Some(m);
            }
            C::SimpleDialog(d) => {
                // as Chrome: "<site> says", or "This page says" for a page with no site (a file)
                let host = page.host();
                let title = if host.is_empty() { self.w("หน้านี้บอกว่า", "This page says").to_string() } else { format!("{host} {}", self.w("บอกว่า", "says")) };
                let (ok, cancel) = (self.w("ตกลง", "OK"), self.w("ยกเลิก", "Cancel"));
                let mut dlg = match d {
                    servo::SimpleDialog::Alert(a) => Dialog::alert(&title, a.message(), ok),
                    servo::SimpleDialog::Confirm(c) => Dialog::confirm(&title, c.message(), cancel, ok),
                    servo::SimpleDialog::Prompt(p) => Dialog::prompt(&title, p.message(), p.current_value(), cancel, ok),
                };
                dlg.top = at.y + 6;
                self.live.dialog = Some(dlg);
            }
            C::FilePicker(f) => self.orders.push(Order::PickFiles { many: f.allow_select_multiple() }),
            C::Tooltip(t) => {
                let text = t.text.clone();
                self.say(&text);
                return true;
            }
            // an input method (the system's keyboard does it) and a colour picker: not asked yet
            _ => return true,
        }
        self.control = Some(c);
        true
    }

    /// The shown page stopped answering: "รอ" or "ปิดหน้านี้" asked, as Chrome asks; the question
    /// taken away when the page answers again or another tab is shown.
    fn ask_if_unanswering(&mut self) -> bool {
        let Some(page) = &self.page else { return false };
        let hung = page.unanswering(self.control.is_some());
        let asking = self.live.dialog.as_ref().is_some_and(|d| d.buttons.first().is_some_and(|b| b.0 == "hang_end"));
        if hung && self.live.dialog.is_none() {
            let host = page.host();
            let mut d = Dialog::confirm(
                self.w("หน้านี้ไม่ตอบสนอง", "Page unresponsive"),
                &format!("{}{}", if host.is_empty() { self.w("หน้านี้", "This page ").to_string() } else { format!("{host} ") }, self.w("ไม่ตอบสนอง จะรอต่อ หรือปิดหน้านี้ก็ได้ (แท็บอื่นไม่เป็นไร)", "is not responding. Wait for it, or exit the page (your other tabs are fine).")),
                self.w("ปิดหน้านี้", "Exit page"),
                self.w("รอ", "Wait"),
            );
            d.buttons[0].0 = "hang_end".into();
            d.buttons[1].0 = "hang_wait".into();
            // Escape and Enter both wait, as Chrome's default is to wait
            d.cancel = Some(1);
            d.top = self.page_rect().y + 6;
            self.live.dialog = Some(d);
            return true;
        }
        if asking && !hung {
            self.live.dialog = None;
            return true;
        }
        false
    }

    /// A right-click menu's words in the window's language (Servo's are English).
    fn context_words(&self, label: &str) -> String {
        if self.live.english() {
            return label.to_string();
        }
        match label {
            "Back" => "ย้อนกลับ",
            "Forward" => "ไปข้างหน้า",
            "Reload" => "โหลดซ้ำ",
            "Copy Link" => "คัดลอกที่อยู่ลิงก์",
            "Open Link in New View" | "Open Link in New Tab" => "เปิดลิงก์ในแท็บใหม่",
            "Copy Image Link" => "คัดลอกที่อยู่รูปภาพ",
            "Open Image in New View" | "Open Image in New Tab" => "เปิดรูปภาพในแท็บใหม่",
            "Cut" => "ตัด",
            "Copy" => "คัดลอก",
            "Paste" => "วาง",
            "Select All" => "เลือกทั้งหมด",
            other => other,
        }
        .to_string()
    }

    /// Printing begins: the page asked its height, the screen's, and where it is scrolled to.
    fn print_start(&mut self) {
        self.capture_start(false);
    }

    /// The whole page captured (a screen at a time): to print, or (`to_image`) as one picture.
    fn capture_start(&mut self, to_image: bool) {
        let Some(p) = &self.page else { return };
        if self.printing.is_some() {
            return;
        }
        let told = std::rc::Rc::new(std::cell::RefCell::new(None));
        let t = told.clone();
        p.eval("[document.documentElement.scrollHeight, window.innerHeight, window.scrollY].join(' ')", move |w| {
            let v: Vec<i32> = w.split_whitespace().filter_map(|n| n.parse::<f64>().ok().map(|f| f as i32)).collect();
            if v.len() == 3 {
                *t.borrow_mut() = Some((v[0], v[1], v[2]));
            }
        });
        self.printing = Some(Printing { told, tab: p.shown(), url: p.url(), asked: None, to_image });
        self.say(if to_image { self.w("กำลังจับภาพทั้งหน้า…", "Capturing the whole page…") } else { self.w("กำลังเตรียมพิมพ์…", "Preparing to print…") });
    }

    /// A step of printing: the page's drawing made as tall as the whole page for a moment (as
    /// Chrome's full-size capture: a header that stays at the top is drawn once, pictures that
    /// load as they come into view load), one frame kept, then the window's size again; the
    /// frame cut into A4 pages for the Print dialog, or kept whole as one picture.
    fn print_step(&mut self) -> bool {
        let Some(job) = &mut self.printing else { return false };
        let Some((total, _screen, was)) = *job.told.borrow() else { return false };
        let Some(p) = &mut self.page else { return false };
        let s = p.scale();
        // at most 16 000 pixels down (a taller page is cut there: the drawing has a limit)
        let tall = ((total.max(1) as f32) * s).round().min(16_000.0) as u32;
        let wide = p.size().0;
        match job.asked {
            None => {
                p.resize(wide, tall);
                job.asked = Some(std::time::Instant::now());
                false
            }
            // the tall frame here (and a moment for what loads as it comes into view)
            Some(t) if t.elapsed() > std::time::Duration::from_millis(1200) && p.picture.as_ref().is_some_and(|pic| pic.height >= tall.saturating_sub(2)) => {
                let Some(pic) = p.picture.as_ref() else { return false };
                let (w, h) = (pic.width as usize, (pic.height as usize).min(tall as usize));
                let all = pic.rgba[..w * h * 4].to_vec();
                let title = p.title();
                let to_image = job.to_image;
                p.scroll_back(job.tab, &job.url, was, tall as f32 / s);
                self.printing = None;
                // one long picture: into the downloads folder, named after the page
                if to_image {
                    let dir = crate::download::folder();
                    let _ = std::fs::create_dir_all(&dir);
                    let stem: String = title.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || ('\u{0E00}'..='\u{0E7F}').contains(c)).take(60).collect();
                    let stem = if stem.trim().is_empty() { "หน้าเว็บ".to_string() } else { stem.trim().to_string() };
                    let mut file = dir.join(format!("{stem}.png"));
                    let mut n = 2;
                    while file.exists() {
                        file = dir.join(format!("{stem} ({n}).png"));
                        n += 1;
                    }
                    let words = match phai_ui::drawn::save_rgba_png(w as u32, h as u32, &all, &file) {
                        Ok(()) => format!("{}: {}", self.w("บันทึกภาพทั้งหน้าแล้ว", "The whole page saved"), file.display()),
                        Err(e) => format!("{}: {e}", self.w("บันทึกภาพไม่ได้", "Cannot save the picture")),
                    };
                    self.say(&words);
                    return true;
                }
                let page_h = (w as f64 * 297.0 / 210.0) as usize;
                let mut pages = Vec::new();
                let mut y = 0;
                while y < h {
                    let ph = page_h.min(h - y);
                    let mut px = vec![255u8; w * page_h * 4];
                    px[..w * ph * 4].copy_from_slice(&all[y * w * 4..(y + ph) * w * 4]);
                    pages.push((w as u32, page_h as u32, px));
                    y += page_h;
                }
                phai_ui::drawn::print_later(phai_ui::drawn::Printout { title, pages });
                self.orders.push(Order::Print);
                true
            }
            // waited long and no tall frame came: given up
            Some(t) if t.elapsed() > std::time::Duration::from_secs(20) => {
                p.scroll_back(job.tab, &job.url, was, tall as f32 / s);
                self.printing = None;
                self.say(self.w("จับภาพทั้งหน้าไม่ได้", "Cannot capture the whole page"));
                true
            }
            Some(_) => false,
        }
    }

    /// A page's question on what it may use (docs/security.md ส6): one at a time, for the tab
    /// shown, in Thai; gone, unanswered, when its tab is no longer shown or went elsewhere. Also
    /// shows the key in the address box while the shown site has decisions kept. True when
    /// something changed on screen.
    fn ask_permission(&mut self) -> bool {
        let mut news = false;
        let Some(p) = &self.page else { return false };
        let (tab, origin) = (p.shown(), p.origin());
        // the key: looked at again only when the site or the decisions change
        let now = (origin.clone(), crate::permissions::generation());
        if self.kept_for != now {
            // in the globe's place: a warning on an insecure page (Chrome's "Not secure"), else
            // the key when the site holds a decision, else the globe
            let has = !crate::permissions::of(&origin).is_empty();
            let insecure = url::Url::parse(&origin).is_ok_and(|u| page::insecure(&u));
            let want = if insecure { "site_insecure" } else if has { "site_kept" } else { "site" };
            for id in ["site", "site_kept", "site_insecure"] {
                news |= if id == want { self.live.hidden.remove(id) } else { self.live.hidden.insert(id.into()) };
            }
            self.kept_for = now;
        }
        if let Some((_, t, o)) = &self.asking {
            let ours = self.live.dialog.as_ref().is_some_and(|d| d.buttons.iter().any(|b| b.0 == "perm_allow"));
            if *t != tab || *o != origin || !ours {
                // its tab went elsewhere: the question goes (refused, not kept)
                self.asking = None;
                if ours {
                    self.live.dialog = None;
                }
                news = true;
            }
        }
        if self.asking.is_some() || self.live.dialog.is_some() {
            return news;
        }
        let Some(p) = &self.page else { return news };
        while let Some(r) = p.take_permission() {
            // decided meanwhile (the same question twice): answered without asking
            match crate::permissions::decided(r.origin(), r.feature()) {
                Some(true) => r.allow(),
                Some(false) => r.deny(),
                None => {
                    let en = self.live.english();
                    let key = crate::permissions::key(r.feature());
                    let who = crate::permissions::host(r.origin());
                    let mut msg = crate::permissions::wants(key, en).to_string();
                    // a frame of another site: both named, as Chrome does
                    if r.origin() != origin {
                        msg = format!("{msg}\n({} {})", self.w("ในหน้า", "on"), crate::permissions::host(&origin));
                    }
                    let mut d = Dialog::confirm(&format!("{who} {}", self.w("ต้องการ", "wants to")), &msg, self.w("ไม่อนุญาต", "Block"), self.w("อนุญาตทุกครั้ง", "Allow always"));
                    d.buttons = vec![
                        ("perm_block".into(), self.w("ไม่อนุญาต", "Block").into()),
                        ("perm_once".into(), self.w("อนุญาตครั้งนี้", "Allow this time").into()),
                        ("perm_allow".into(), self.w("อนุญาตทุกครั้ง", "Allow always").into()),
                    ];
                    // Escape closes it unanswered (refused this time, not kept)
                    d.cancel = None;
                    d.top = self.page_rect().y + 6;
                    self.live.dialog = Some(d);
                    self.asking = Some((r, tab, origin));
                    return true;
                }
            }
        }
        news
    }

    /// A form of the shown tab going to an insecure address: asked in Thai before it goes, as
    /// Chrome warns of a form not secure (docs/security.md ส7). Going back is the default.
    fn ask_form(&mut self) -> bool {
        let Some(p) = &self.page else { return false };
        let tab = p.shown();
        let ours = self.live.dialog.as_ref().is_some_and(|d| d.buttons.iter().any(|b| b.0 == "form_send"));
        if let Some((_, t)) = &self.form_asking {
            if *t != tab || !ours {
                // another tab shown, or the question closed another way: not sent
                if let Some((r, _)) = self.form_asking.take() {
                    r.deny();
                }
                if ours {
                    self.live.dialog = None;
                }
                return true;
            }
            return false;
        }
        if self.asking.is_some() || self.live.dialog.is_some() {
            return false;
        }
        let Some(p) = &self.page else { return false };
        let Some(r) = p.take_form() else { return false };
        // said send for the site meanwhile (two forms at once): sent
        if page::sent_insecurely(&r.url) {
            r.allow();
            return true;
        }
        let host = r.url.host_str().unwrap_or("").to_string();
        let msg = if self.live.english() {
            format!("What you typed in this form goes to {host} unencrypted: others on the network can read or change it.
Do not send passwords or card numbers.")
        } else {
            format!("ข้อมูลที่กรอกในแบบฟอร์มนี้จะส่งไปที่ {host} โดยไม่เข้ารหัส ผู้อื่นในเครือข่ายอ่านหรือแก้ไขได้
อย่าส่งรหัสผ่านหรือเลขบัตร")
        };
        let mut d = Dialog::confirm(self.w("แบบฟอร์มนี้ไม่ปลอดภัย", "This form is not secure"), &msg, self.w("ส่งต่อ", "Send anyway"), self.w("กลับไป", "Go back"));
        d.buttons = vec![("form_send".into(), self.w("ส่งต่อ", "Send anyway").into()), ("form_stop".into(), self.w("กลับไป", "Go back").into())];
        // Escape and Enter: not sent
        d.cancel = Some(1);
        d.top = self.page_rect().y + 6;
        self.live.dialog = Some(d);
        self.form_asking = Some((r, tab));
        true
    }

    /// The settings page (Chrome's chrome://settings), in the tab shown.
    fn settings_page(&mut self) {
        let get = |k: &str| match k {
            "theme" => places::setting("theme").filter(|t| t == "system").unwrap_or_else(|| self.live.theme.name.to_string()),
            "lang" => if self.live.english() { "en".into() } else { "th".into() },
            "start" => places::setting("start").unwrap_or_else(|| "blank".into()),
            "search" => places::setting("search").unwrap_or_else(|| "none".into()),
            "zoom" => places::setting("zoom").unwrap_or_else(|| "1".into()),
            k => places::setting(k).unwrap_or_default(),
        };
        let html = places::settings_page(self.live.english(), &get, env!("CARGO_PKG_VERSION"));
        self.own_page("settings", &html);
    }

    /// One of the browser's own pages as it is now (its theme, its language, what it lists), by
    /// its name; None for one written only from what it was opened with (the console, the
    /// warning and crash pages), which keeps what it shows.
    fn own_page_now(&self, name: &str) -> Option<String> {
        let en = self.live.english();
        let dir = places::folder();
        Some(match name {
            "newtab" => places::newtab_page(en),
            "settings" => {
                let get = |k: &str| match k {
                    "theme" => places::setting("theme").filter(|t| t == "system").unwrap_or_else(|| self.live.theme.name.to_string()),
                    "lang" => if en { "en".into() } else { "th".into() },
                    "start" => places::setting("start").unwrap_or_else(|| "blank".into()),
                    "search" => places::setting("search").unwrap_or_else(|| "none".into()),
                    "zoom" => places::setting("zoom").unwrap_or_else(|| "1".into()),
                    k => places::setting(k).unwrap_or_default(),
                };
                places::settings_page(en, &get, env!("CARGO_PKG_VERSION"))
            }
            "profiles" => places::profiles_page(en),
            "history" => places::list_page(en, places::List::History, &places::read(&dir.join("history.txt")), 1000),
            "bookmarks" => self.bm_html(&self.bm_folder, None, None, false),
            "downloads" => places::list_page(en, places::List::Downloads, &places::files(&crate::download::folder()), 1000),
            "apps" => places::apps_page(en, &crate::webapps::installed()),
            "search" if !self.last_search.is_empty() => {
                places::search_page(en, &self.last_search, &places::read(&dir.join("history.txt")), &places::read(&dir.join("bookmarks.txt")), 50)
            }
            "about" => {
                let newer = self.newer.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.version.clone());
                places::about(en, env!("CARGO_PKG_VERSION"), newer.as_deref())
            }
            _ => return None,
        })
    }

    /// After the theme or the language is changed: each of the browser's own pages open in any
    /// tab is written again as it is now and those tabs reloaded, so the page behind the window
    /// takes the window's colours at once (the owner, 2026-12-10: "ทำให้พื้นด้านหลังเปลี่ยนสีตาม
    /// theme"). Each page once, however many tabs show it.
    fn own_pages_anew(&mut self) {
        let Some(p) = &self.page else { return };
        let mut names: Vec<String> = (0..p.tabs().1.len()).filter_map(|i| own_page_name(&p.tab_url_title(i).0)).collect();
        names.sort();
        names.dedup();
        let written: Vec<String> = names.into_iter().filter(|n| self.own_page_now(n).is_some_and(|html| places::write_page(n, &html).is_ok())).collect();
        if let Some(p) = &self.page {
            p.reload_where(|u| own_page_name(u).is_some_and(|n| written.contains(&n)));
        }
    }

    /// The profile picker (Chrome's "Who's using Chrome?"), in the tab shown.
    fn profiles_page(&mut self) {
        let html = places::profiles_page(self.live.english());
        self.own_page("profiles", &html);
    }

    /// Phai Browser again in profile `name` (None: a guest, keeping nothing); this window closes
    /// when it is only the picker.
    fn start_profile(&mut self, name: Option<&str>) {
        let Ok(exe) = std::env::current_exe() else { return };
        let mut c = std::process::Command::new(exe);
        match name {
            Some(n) => {
                c.arg("--profile").arg(if n.is_empty() { "." } else { n });
            }
            None => {
                c.arg("--private");
            }
        }
        if c.spawn().is_ok() && self.page.as_ref().is_some_and(|p| p.urls().len() == 1 && p.url().ends_with("/page-profiles.html")) {
            self.orders.push(Order::Close);
        }
    }

    /// What the new tab page and the column of the browser's own pages ask (`page-nav.html?...`):
    /// a page of the column opened, a search or address from the new tab page's box, a shortcut
    /// added, edited or removed (the page then made again). False when it was none of these.
    fn own_pages(&mut self, asks: &[(String, String)]) -> bool {
        let get = |k: &str| asks.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
        if let Some(key) = get("app_open") {
            let key = key.to_string();
            if let Some(a) = crate::webapps::read_app(&key) {
                self.open_in_app(&key, a.manifest.start_url.as_str());
            }
            return true;
        }
        if let Some(key) = get("app_remove") {
            if let Some(a) = crate::webapps::read_app(key) {
                if let Err(e) = crate::webapps::uninstall(&a) {
                    self.say(&format!("{}: {e}", self.w("ถอนการติดตั้งไม่ได้", "Cannot uninstall it")));
                }
            }
            self.apps_page();
            self.apps_look.forget();
            return true;
        }
        if let Some(what) = get("open") {
            match what {
                "settings" => self.settings_page(),
                "history" | "bookmarks" | "downloads" | "apps" => self.choose(what),
                _ => {}
            }
            return true;
        }
        // the warning page of a site known to harm (safelist.rs): back to safety is the new tab
        // page (going back could reach the site again); going on lets that site through
        if get("back").is_some() {
            let html = places::newtab_page(self.live.english());
            self.own_page("newtab", &html);
            return true;
        }
        if let Some(u) = get("go_on") {
            if let Ok(url) = url::Url::parse(u) {
                if let Some(site) = crate::safelist::listed(&url) {
                    crate::safelist::go_on(&site);
                }
                if matches!(url.scheme(), "http" | "https") {
                    if let Some(p) = &self.page {
                        p.load(url);
                    }
                }
            }
            return true;
        }
        // an engine chosen on the search page: asked this once, or kept as the setting too
        if let (Some(id), Some(q)) = (get("search_with"), get("q")) {
            if places::ENGINES.iter().any(|(e, _)| *e == id) {
                if get("keep") == Some("1") {
                    let _ = places::set_setting("search", id);
                }
                if let (Some(p), Some(u)) = (&self.page, page::address_with(q, Some(id))) {
                    p.load(u);
                }
            }
            return true;
        }
        if let Some(what) = get("bm") {
            let what = what.to_string();
            self.bm_asked(&what, asks);
            return true;
        }
        if let Some(typed) = get("go") {
            self.live.edits.insert("address".into(), Edit::new(typed));
            self.go();
            return true;
        }
        let name = get("name").unwrap_or("");
        let changed = if let Some(url) = get("add") {
            places::change_shortcuts(Some((name, url)), None, None);
            true
        } else if let Some(from) = get("edit") {
            places::change_shortcuts(None, Some((from, name, get("url").unwrap_or(""))), None);
            true
        } else if let Some(url) = get("remove") {
            places::change_shortcuts(None, None, Some(url));
            true
        } else {
            false
        };
        if changed {
            let html = places::newtab_page(self.live.english());
            self.own_page("newtab", &html);
        }
        changed
    }

    /// A choice made on the settings or profiles page (`key=value`), kept and put to use.
    fn settle(&mut self, key: &str, value: &str) {
        let v = value.trim();
        match key {
            "theme" => self.set_theme(v),
            "lang" => {
                set_language(&mut self.live, if v == "en" { "en" } else { "" });
                let _ = places::set_setting("lang", if v == "en" { "en" } else { "th" });
                self.own_pages_anew();
            }
            "bookmarks_bar" => {
                let _ = places::set_setting("bookmarks_bar", match v {
                    "0" => "0",
                    "focus" => "focus",
                    _ => "1",
                });
                self.bar_refresh();
            }
            // a site's decision turned or taken back on the settings page ("origin feature act";
            // origin empty and feature "*": all of them)
            "perm" => {
                let mut parts = v.split(' ');
                if let (Some(origin), Some(feature), Some(act)) = (parts.next(), parts.next(), parts.next()) {
                    match act {
                        "allow" | "block" => crate::permissions::decide_key(origin, feature, act == "allow"),
                        "forget" => crate::permissions::forget(origin, (feature != "*").then_some(feature)),
                        _ => {}
                    }
                }
                self.settings_page();
            }
            "start" | "search" | "home" | "download_dir" => {
                let _ = places::set_setting(key, v);
            }
            "zoom" => {
                if let Ok(z) = v.parse::<f32>() {
                    let _ = places::set_setting("zoom", v);
                    if let Some(p) = &self.page {
                        p.set_zoom(z);
                    }
                }
            }
            // the console tab: run a line in the page it looks at, read again, clear
            "js" => {
                if let (Some(i), Some(p)) = (self.inspect, &self.page) {
                    let out = self.console_out.clone();
                    let news = self.console_news.clone();
                    out.borrow_mut().push(format!("> {v}"));
                    p.eval_tab(i, v, move |w| {
                        out.borrow_mut().push(w);
                        news.set(true);
                    });
                }
                return self.console_refresh();
            }
            "do" if v == "refresh" => return self.console_refresh(),
            "do" if v == "clear" => {
                self.console_out.borrow_mut().clear();
                return self.console_refresh();
            }
            "devtools" => {
                let _ = places::set_setting("devtools", if v == "1" { "1" } else { "0" });
            }
            // a kind of file offered in Windows for Phai Browser to open, or no longer
            "kind" => {
                if let Some((ext, on)) = v.split_once(':') {
                    if crate::kinds::KINDS.iter().any(|k| k.0 == ext) && !places::offer_kind(ext, on == "1") {
                        self.say(self.w("Windows ไม่ยอมบันทึกชนิดไฟล์นี้", "Windows did not take this kind of file"));
                    }
                }
            }
            "picker" => {
                let _ = set_global("picker", if v == "0" { "0" } else { "1" });
            }
            "do" => match v {
                "clear" => return self.choose("clear_history"),
                "forget_passwords" => {
                    let _ = std::fs::remove_file(places::folder().join("passwords.dat"));
                    self.say(self.w("ลบรหัสผ่านที่บันทึกไว้ทั้งหมดแล้ว", "All saved passwords deleted"));
                }
                "import_chrome" => {
                    // Chrome's bookmarks brought over (the bar's first), each address once
                    self.bm_import();
                }
                "profiles" => return self.profiles_page(),
                // the lists of sites known to harm read again (a list added or changed)
                "safelist" => {
                    crate::safelist::load();
                    let n = crate::safelist::counts().0;
                    self.say(&format!("{} {n}", self.w("อ่านรายชื่อเว็บอันตรายแล้ว:", "Dangerous-site lists read:")));
                }
                // the fetched lists downloaded now, on a thread (the tabs are looked at again
                // when they arrive; the settings page shows each list's date)
                "safelist_fetch" => {
                    std::thread::spawn(|| crate::safelist::update(true));
                    self.say(&self.w("กำลังดาวน์โหลดรายชื่อเว็บอันตราย", "Downloading the dangerous-site lists"));
                }
                // Windows' own page: a program may offer itself, the person makes it the default
                "default_apps" => {
                    let _ = std::process::Command::new("explorer.exe").arg("ms-settings:defaultapps?registeredAppUser=Phai%20Browser").spawn();
                }
                "update" => {
                    let newer = self.newer.clone();
                    std::thread::spawn(move || {
                        if let Some(r) = phai_update::newer_quietly(&APP) {
                            *newer.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                        }
                    });
                    return self.say(self.w("กำลังตรวจหารุ่นใหม่… ถ้ามีจะขึ้นในเมนู ⋮", "Looking for a new version… it shows in the ⋮ menu if there is one"));
                }
                _ => {}
            },
            "use" => return self.start_profile(Some(if v == "." { "" } else { v })),
            "add" => {
                if let Some(name) = places::clean_profile_name(v) {
                    let _ = std::fs::create_dir_all(places::base().join("profiles").join(&name));
                    return self.start_profile(Some(&name));
                }
                return;
            }
            "guest" => return self.start_profile(None),
            _ => return,
        }
        // the page shown again with the new choice
        if self.page.as_ref().is_some_and(|p| p.url().ends_with("/page-settings.html")) {
            self.settings_page();
        } else if self.page.as_ref().is_some_and(|p| p.url().ends_with("/page-profiles.html")) {
            self.profiles_page();
        }
    }

    /// The theme named (`system`: Windows' light or dark, followed as it changes) put on and kept.
    fn set_theme(&mut self, name: &str) {
        if name != "system" && Theme::named(name).is_none() {
            return;
        }
        self.live.theme = places::theme_named(name, places::system_dark());
        let _ = places::set_setting("theme", name);
        self.own_pages_anew();
    }

    /// The taskbar button: the downloads' progress on it (all of them together; a moving bar while
    /// a size is not known), and the jump list written once as the first window opens.
    fn taskbar(&mut self) {
        let parts: Vec<Option<(u64, u64)>> = self.downloads.iter().filter_map(|d| d.part()).collect();
        let p = match (parts.is_empty(), parts.iter().all(Option::is_some)) {
            (true, _) => phai_ui::drawn::Progress::None,
            (false, true) => {
                let (got, of) = parts.iter().flatten().fold((0u64, 0u64), |(g, o), (a, b)| (g + a, o + b));
                phai_ui::drawn::Progress::Part(got as f32 / of.max(1) as f32)
            }
            (false, false) => phai_ui::drawn::Progress::Unknown,
        };
        phai_ui::drawn::set_progress(p);
        static JUMP: std::sync::Once = std::sync::Once::new();
        if !self.private {
            let en = self.live.english();
            JUMP.call_once(|| {
                // its own thread: Windows' shell may take a moment, the window does not wait
                std::thread::spawn(move || {
                    let w = |th: &str, e: &str| if en { e.to_string() } else { th.to_string() };
                    phai_ui::drawn::taskbar::set_jump_list(&[
                        phai_ui::drawn::taskbar::Task { words: w("หน้าต่างใหม่", "New window"), args: String::new(), icon: None },
                        phai_ui::drawn::taskbar::Task { words: w("หน้าต่างส่วนตัวใหม่", "New private window"), args: "--private".into(), icon: None },
                    ]);
                });
            });
        }
    }

    /// Back (true) or forward in the shown tab's history.
    fn history_step(&mut self, back: bool) {
        if let Some(p) = &self.page {
            if back { p.back() } else { p.forward() }
        }
    }

    /// Ctrl+Shift+T: the tab closed last opens again, in a new tab.
    fn reopen_closed(&mut self) {
        let Some(u) = self.closed.pop() else { return };
        // the browser's own page written again (its theme and language may have changed since),
        // any other page by the address it had
        let url = match own_page_name(&u) {
            Some(name) => self.own_page_now(&name).and_then(|html| places::write_page(&name, &html).ok()),
            None => url::Url::parse(&u).ok(),
        };
        if let (Some(p), Some(url)) = (&mut self.page, url) {
            p.new_tab(url);
            self.live.focus = None;
        }
        self.show();
    }

    /// The find bar: shown with the keyboard in it and its words chosen (Ctrl+F again finds anew).
    fn find_open(&mut self) {
        for id in FIND_BAR {
            self.live.hidden.remove(id);
        }
        // the find bar takes the corner where the page's size was said
        self.zoom_said = None;
        self.live.hidden.insert("zoom_note".into());
        self.live.focus = Some("find".into());
        self.live.edits.entry("find".into()).or_default().select_all();
    }

    /// The find bar away, the page's choice with it.
    fn find_close(&mut self) {
        for id in FIND_BAR {
            self.live.hidden.insert(id.into());
        }
        if self.live.focus.as_deref() == Some("find") {
            self.live.focus = None;
        }
        self.live.set_text("find_count", "");
        if let Some(p) = &self.page {
            // the marks taken away, the page as it was
            p.eval(&format!("({FIND_JS})('', 0), window.__phaiFind = null"), |_| {});
        }
    }

    /// `--eval JS` (tests): what a script gives in the looked-at tab, the browser working until it
    /// answers or `limit` passes.
    pub(crate) fn ask(&mut self, js: &str, limit: std::time::Duration) -> Option<String> {
        let got: std::rc::Rc<std::cell::RefCell<Option<String>>> = Default::default();
        let g = got.clone();
        self.page.as_ref()?.eval(js, move |s| *g.borrow_mut() = Some(s));
        let start = std::time::Instant::now();
        while got.borrow().is_none() && start.elapsed() < limit {
            phai_ui::drawn::Program::tick(self);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let answer = got.borrow_mut().take();
        answer
    }

    /// Looks for what is typed in the find bar: `step` 1 the next, -1 the one before, 0 from the
    /// start (the words changed).
    fn find(&mut self, step: i32) {
        let q = self.live.edits.get("find").map(|e| e.text.clone()).unwrap_or_default();
        let Some(p) = &self.page else { return };
        let found = self.found.clone();
        p.eval(&format!("{FIND_JS}({}, {step})", js_string(&q)), move |w| *found.borrow_mut() = Some(w));
    }

    /// The console page: the looked-at tab's console messages, what was run and its answers, and
    /// a line to run JavaScript in that page (its form comes back as `?js=`).
    fn console_html(&self) -> String {
        use phai_surface::page::{self, Values};
        let (i, p) = match (self.inspect, &self.page) {
            (Some(i), Some(p)) => (i, p),
            _ => return String::new(),
        };
        let (url, title) = p.tab_url_title(i);
        let mut lines: Vec<Values> = p
            .logs(i)
            .iter()
            .map(|l| {
                let (level, words) = l.split_once('\t').unwrap_or(("Log", l));
                let kind = match level {
                    "Error" => "e",
                    "Warn" => "w",
                    _ => "",
                };
                Values::new().text("kind", kind).text("level", level).text("words", words)
            })
            .collect();
        lines.extend(self.console_out.borrow().iter().map(|o| Values::new().text("kind", "r").text("level", "").text("words", o.as_str())));
        let devtools_on = places::setting("devtools").as_deref() == Some("1");
        let server = if devtools_on {
            self.w("เซิร์ฟเวอร์ devtools เปิดอยู่ที่ 127.0.0.1:7000: ใน Firefox เปิด about:debugging แล้วเชื่อมต่อ localhost:7000 เพื่อตรวจ DOM, CSS และเครือข่าย", "The devtools server is on at 127.0.0.1:7000: in Firefox open about:debugging and connect to localhost:7000 to inspect the DOM, CSS and network")
        } else {
            self.w("ตรวจ DOM/CSS แบบเต็ม: เปิดเซิร์ฟเวอร์ devtools ในการตั้งค่า แล้วเปิดโปรแกรมใหม่", "To inspect the DOM and CSS in full: turn on the devtools server in the settings and start again")
        };
        // its look is pages/console.html, in the window's theme
        let v = places::page_values(self.live.english(), &title)
            .text("url", url)
            .list("lines", lines)
            .text("refresh", self.w("อ่านใหม่", "Refresh"))
            .text("clear", self.w("ล้าง", "Clear"))
            .text("hint", self.w("พิมพ์ JavaScript แล้วกด Enter: รันในหน้านั้น", "Type JavaScript and press Enter: it runs in that page"))
            .text("server", server);
        page::fill(places::PAGE_CONSOLE, &v).into_string()
    }

    /// The console page drawn again (in its own tab).
    fn console_refresh(&mut self) {
        let html = self.console_html();
        if !html.is_empty() {
            self.own_page("console", &html);
        }
    }

    /// Tab `i`'s own menu (the right button on it), under it: a new group, one of the groups,
    /// out of its group, close it, close the others.
    fn tab_menu(&mut self, i: usize) {
        let Some(r) = self.form().rect(self.area, "tabs") else { return };
        let tabs = self.live.tabs.get("tabs").cloned().unwrap_or_default();
        let (places, _, _) = phai_surface::tabs::layout(r, &tabs);
        let Some(t) = places.get(i).copied().flatten() else { return };
        let mut items = vec![MenuItem::new(&format!("tab_newgroup:{i}"), self.w("เพิ่มแท็บไปยังกลุ่มใหม่", "Add tab to new group")).icon("add")];
        for (g, grp) in self.groups.iter().enumerate() {
            if self.group_of.get(i).copied().flatten() != Some(g) {
                let name = if grp.name.is_empty() { format!("{} {}", self.w("กลุ่ม", "Group"), g + 1) } else { grp.name.clone() };
                items.push(MenuItem::new(&format!("tab_togroup:{i}:{g}"), &format!("{} {name}", self.w("ย้ายไปกลุ่ม", "Move to group"))));
            }
        }
        if self.group_of.get(i).copied().flatten().is_some() {
            items.push(MenuItem::new(&format!("tab_ungroup:{i}"), self.w("นำออกจากกลุ่ม", "Remove from group")));
        }
        items.push(MenuItem::line());
        items.push(MenuItem::new(&format!("tab_close:{i}"), self.w("ปิดแท็บ", "Close tab")).keys("Ctrl+W"));
        items.push(MenuItem::new(&format!("tab_others:{i}"), self.w("ปิดแท็บอื่น", "Close other tabs")));
        let mut m = Menu::new(items, t.x + 260, t.bottom() + 2);
        m.width = 260;
        self.live.menu = Some(m);
    }

    /// A choice in a tab's own menu.
    fn tab_menu_choice(&mut self, id: &str) {
        let parts: Vec<&str> = id.split(':').collect();
        let num = |k: usize| parts.get(k).and_then(|v| v.parse::<usize>().ok());
        let Some(i) = num(1) else { return };
        match parts[0] {
            "tab_newgroup" => {
                // a new group of the next colour, its name asked (empty: a dot of its colour)
                let g = self.groups.len();
                self.groups.push(TabGroup { name: String::new(), color: (g + 1) % phai_surface::tabs::GROUP_COLORS.len(), collapsed: false });
                if i < self.group_of.len() {
                    self.group_of[i] = Some(g);
                }
                let mut d = Dialog::prompt(self.w("ตั้งชื่อกลุ่ม", "Name the group"), self.w("ชื่อกลุ่ม (เว้นว่างได้)", "The group's name (may be empty)"), "", self.w("ไม่ตั้ง", "Skip"), self.w("ตกลง", "OK"));
                d.buttons[1].0 = format!("tab_name:{g}");
                d.top = self.page_rect().y + 6;
                self.live.dialog = Some(d);
            }
            "tab_name" => {
                if let Some(grp) = self.groups.get_mut(i) {
                    grp.name = self.typed.trim().chars().take(30).collect();
                }
            }
            "tab_togroup" => {
                if let (Some(g), true) = (num(2), i < self.group_of.len()) {
                    self.group_of[i] = Some(g);
                }
            }
            "tab_ungroup" => {
                if i < self.group_of.len() {
                    self.group_of[i] = None;
                }
            }
            "tab_close" => self.tab("tabs", TabHit::Close(i)),
            "tab_others" => {
                let n = self.page.as_ref().map(|p| p.urls().len()).unwrap_or(0);
                for k in (0..n).rev().filter(|k| *k != i) {
                    self.tab("tabs", TabHit::Close(k));
                }
            }
            _ => {}
        }
        self.show();
    }

    /// Words in the window's language: Thai, or English when chosen.
    fn w(&self, th: &'static str, en: &'static str) -> &'static str {
        if self.live.english() {
            en
        } else {
            th
        }
    }

    /// A short word in the corner for a few seconds (a bookmark kept, the history cleared).
    fn say(&mut self, words: &str) {
        self.note = Some((words.to_string(), std::time::Instant::now() + std::time::Duration::from_millis(2500)));
        self.show();
    }

    /// A page of Phai Browser's own, opened in the tab shown.
    fn own_page(&mut self, name: &str, html: &str) {
        match (places::write_page(name, html), &self.page) {
            (Ok(u), Some(p)) => p.load(u),
            (Err(e), _) => self.say(&format!("{}: {e}", self.w("เปิดหน้านี้ไม่ได้", "Cannot open this page"))),
            _ => {}
        }
    }

    /// The zoom one step in (`up`) or out, or back to 100 %.
    fn zoom(&mut self, step: Option<bool>) {
        let Some(p) = &self.page else { return };
        let now = p.zoom();
        let z = match step {
            None => 1.0,
            Some(true) => ZOOMS.iter().copied().find(|z| *z > now + 0.001).unwrap_or(now),
            Some(false) => ZOOMS.iter().rev().copied().find(|z| *z < now - 0.001).unwrap_or(now),
        };
        p.set_zoom(z);
        // an open menu shows the new size; else a note says it, as Chrome's zoom bubble does (the
        // owner, 2026-12-10: Ctrl with the wheel "ให้แสดงเลข % ด้วย"), at the end of the steps too
        if let Some(m) = &mut self.live.menu {
            set_zoom_words(m, z);
        } else {
            let words = format!("{} {}%", self.w("ขนาดหน้า", "Zoom"), (z * 100.0).round() as i32);
            // top right, where people look for it (the owner: "% เอาไว้มุมขวาบน"); the find bar
            // is there while it is open, so then the corner below says it
            if self.live.hidden.contains("find_box") {
                self.zoom_said = Some((words, std::time::Instant::now() + std::time::Duration::from_millis(2500)));
                self.show();
            } else {
                self.say(&words);
            }
        }
    }

    /// Another window of Phai Browser (`private`: a private one), as its own program.
    fn new_window(&mut self, private: bool) {
        let mut c = match std::env::current_exe() {
            Ok(exe) => std::process::Command::new(exe),
            Err(e) => return self.say(&format!("{}: {e}", self.w("เปิดหน้าต่างใหม่ไม่ได้", "Cannot open a new window"))),
        };
        if private {
            c.arg("--private");
        }
        if let Err(e) = c.spawn() {
            self.say(&format!("{}: {e}", self.w("เปิดหน้าต่างใหม่ไม่ได้", "Cannot open a new window")));
        }
    }

    /// The shown page's manifest looked for, and the chip at the end of the address shown as it
    /// says (docs/webapps.md): "เปิดในแอป" on an installed app's page, the install icon on a site
    /// that can be installed, nothing else. Never in a private window. True when the chips changed.
    fn apps_step(&mut self) -> bool {
        let Some(p) = &self.page else { return false };
        let (url, loading) = (p.url(), p.loading());
        if let Some(a) = &self.app {
            // a page the app opened (target=_blank, window.open) outside its scope goes to the
            // browser: an app's window has no tabs to find it by (one still blank waits for its address)
            let away: Vec<(usize, String)> = p
                .urls()
                .into_iter()
                .enumerate()
                .skip(1)
                .filter(|(_, u)| url::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && !a.manifest.owns(&u)))
                .collect();
            for (i, u) in away.into_iter().rev() {
                self.in_browser(Some(&u));
                self.tab("tabs", TabHit::Close(i));
            }
            return self.app_title(&url);
        }
        let mut news = self.apps_look.step(&url, loading, |js, done| p.eval(js, move |w| done(w)));
        // the page's own install button (`beforeinstallprompt`, `prompt()`): told once per load of
        // a site that can be installed and is not yet; its prompt() asks as the chip does
        let installable = !self.private && self.apps_look.found().is_some_and(|f| f.why.is_none() && f.document.as_str() == url) && crate::webapps::owner_of(&self.apps, &url).is_none();
        if loading {
            self.install_told = None;
        } else if installable && self.install_told.as_deref() != Some(url.as_str()) {
            p.install_event(servo::InstallEvent::BeforeInstallPrompt);
            self.install_told = Some(url.clone());
        }
        if let Some(req) = p.take_install() {
            let same = url::Url::parse(&url).is_ok_and(|u| u.origin().ascii_serialization() == req.origin);
            if installable && same && self.live.dialog.is_none() {
                self.install_req = Some(req);
                self.ask_install();
                news = true;
            }
            // otherwise dropped: the page hears "dismissed"
        }
        let want = if self.private {
            None
        } else if crate::webapps::owner_of(&self.apps, &url).is_some() {
            Some("open_app")
        } else if self.apps_look.found().is_some_and(|f| f.why.is_none()) {
            Some("install")
        } else {
            None
        };
        for id in ["install", "open_app"] {
            news |= if Some(id) == want { self.live.hidden.remove(id) } else { self.live.hidden.insert(id.into()) };
        }
        // the address's words stop short of the chip (Studio's end_room)
        let room = match want {
            Some(id) => self.form().rect(self.area, "address").zip(self.form().rect(self.area, id)).map_or(0, |(a, c)| (a.right() - c.x + 4).max(0)),
            None => 0,
        };
        if self.live.end_room.get("address").copied().unwrap_or(0) != room {
            self.live.end_room.insert("address".into(), room);
            news = true;
        }
        // the question about a page no longer shown goes
        if let Some(f) = &self.app_asking {
            let ours = self.live.dialog.as_ref().is_some_and(|d| d.buttons.iter().any(|b| b.0 == "app_install"));
            if !ours || f.document.as_str() != url {
                if ours {
                    self.live.dialog = None;
                }
                self.app_asking = None;
                // the question closed without installing: the page's prompt() hears "dismissed"
                self.install_req = None;
                news = true;
            }
        }
        news
    }

    /// The install question, as Chrome's: the app's icon and name (which the person may change),
    /// where it comes from; Install or Cancel.
    fn ask_install(&mut self) {
        if self.private || self.app.is_some() {
            return;
        }
        let Some(f) = self.apps_look.found().cloned() else {
            return self.say(self.w("เว็บนี้ไม่ได้บอกว่าเป็นแอป (ไม่มี manifest)", "This site is not an app (it has no manifest)"));
        };
        if let Some(why) = f.why {
            let (th, en) = why.words();
            return self.say(if self.live.english() { en } else { th });
        }
        let host = f.manifest.start_url.host_str().unwrap_or_default().to_string();
        let title = self.w("ติดตั้งแอปนี้?", "Install app?");
        let mut d = Dialog::confirm(title, &host, self.w("ยกเลิก", "Cancel"), self.w("ติดตั้ง", "Install"));
        d.buttons = vec![("cancel".into(), self.w("ยกเลิก", "Cancel").into()), ("app_install".into(), self.w("ติดตั้ง", "Install").into())];
        d.fields = vec![(self.w("ชื่อ", "Name").into(), Edit::new(&f.manifest.title()))];
        d.picture = f.icon.as_ref().map(|i| phai_surface::Picture::new(40, 40, i.square(40)));
        d.cancel = Some(0);
        d.top = self.page_rect().y + 6;
        self.live.dialog = Some(d);
        self.app_asking = Some(f);
    }

    /// Installs the app asked about, under the name typed: kept in the profile, given to the
    /// system (a Start menu entry...), then opened in its own window, as Chrome does.
    fn install_app(&mut self) {
        let Some(f) = self.app_asking.take() else { return };
        let name = if self.typed.trim().is_empty() { f.manifest.title() } else { self.typed.trim().to_string() };
        match crate::webapps::install(&f, &name) {
            Ok(app) => {
                // the page hears it: its prompt() "accepted", then `appinstalled`
                if let Some(req) = self.install_req.take() {
                    req.answer(servo::InstallOutcome::Accepted);
                }
                if let Some(p) = &self.page {
                    p.install_event(servo::InstallEvent::AppInstalled);
                }
                if let Err(e) = crate::webapps::to_system(&app) {
                    self.say(&format!("{}: {e}", self.w("ติดตั้งแล้ว แต่สร้างทางลัดไม่ได้", "Installed, but its shortcut could not be made")));
                }
                self.apps = crate::webapps::installed();
                self.apps_look.forget();
                self.open_in_app(&app.key, f.document.as_str());
            }
            Err(e) => {
                self.install_req = None;
                self.say(&format!("{}: {e}", self.w("ติดตั้งไม่ได้", "Cannot install it")))
            }
        }
    }

    /// Opens `url` in app `key`'s own window (another Phai Browser, `--app`).
    fn open_in_app(&mut self, key: &str, url: &str) {
        let mut c = match std::env::current_exe() {
            Ok(exe) => std::process::Command::new(exe),
            Err(e) => return self.say(&format!("{}: {e}", self.w("เปิดแอปไม่ได้", "Cannot open the app"))),
        };
        let profile = places::profile();
        if !profile.is_empty() {
            c.args(["--profile", &profile]);
        }
        c.args(["--app", key, url]);
        if let Err(e) = c.spawn() {
            self.say(&format!("{}: {e}", self.w("เปิดแอปไม่ได้", "Cannot open the app")));
        }
    }

    /// This window as installed app `app`'s (`--app`): app.phf's form, the app's name and icon in
    /// its title row, the row in the app's theme_color (the theme's frame), back and reload only
    /// for an app shown as minimal-ui (Chrome's app windows).
    pub fn as_app(&mut self, app: crate::webapps::App) {
        self.live.hidden.clear();
        for id in FIND_BAR {
            self.live.hidden.insert(id.into());
        }
        self.live.hidden.insert("zoom_note".into());
        if let Some(i) = &app.icon {
            self.live.set_image("app_icon", 32, 32, i.square(32));
        }
        if let Some([r, g, b]) = app.manifest.theme_color {
            // a dark colour: the dark theme, so the words on it are light
            let dark = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 < 140;
            let mut t = if dark { phai_surface::Theme::DARK } else { phai_surface::Theme::LIGHT };
            t.frame = (r, g, b);
            self.live.theme = t;
        }
        self.apps.clear();
        self.app = Some(app);
        // no bookmarks bar in an app's window
        self.bar_refresh();
        let url = self.page.as_ref().map(Page::url).unwrap_or_default();
        self.app_title(&url);
    }

    /// The app window's title row: the app's name; the site's address with it when the page has
    /// left the app's scope (as Chrome shows). True when it changed.
    fn app_title(&mut self, url: &str) -> bool {
        let Some(a) = &self.app else { return false };
        let name = a.manifest.title();
        let left = url::Url::parse(url).ok().filter(|u| matches!(u.scheme(), "http" | "https") && !a.manifest.owns(u));
        // back and reload: always for minimal-ui; for the others only once the page has left the
        // app (Chrome's way back to it), else the person has nothing to return by
        let minimal = matches!(a.manifest.shown_as(), phai_webapp::Display::MinimalUi | phai_webapp::Display::Browser);
        let mut news = false;
        for id in ["back", "reload"] {
            news |= if minimal || left.is_some() { self.live.hidden.remove(id) } else { self.live.hidden.insert(id.into()) };
        }
        let words = match left {
            Some(u) => format!("{name}  ·  {}", u.host_str().unwrap_or_default()),
            None => name,
        };
        if self.live.text.get("app_title") == Some(&words) {
            return news;
        }
        self.live.set_text("app_title", words);
        true
    }

    /// Phai Browser's own window, opening `url` (None: as it opens).
    fn in_browser(&mut self, url: Option<&str>) {
        let mut c = match std::env::current_exe() {
            Ok(exe) => std::process::Command::new(exe),
            Err(e) => return self.say(&format!("{}: {e}", self.w("เปิดเบราว์เซอร์ไม่ได้", "Cannot open the browser"))),
        };
        let profile = places::profile();
        if !profile.is_empty() {
            c.args(["--profile", &profile]);
        }
        if let Some(u) = url {
            c.arg(u);
        }
        if let Err(e) = c.spawn() {
            self.say(&format!("{}: {e}", self.w("เปิดเบราว์เซอร์ไม่ได้", "Cannot open the browser")));
        }
    }

    /// The app window's ⋮ menu (app.phf's menu "app").
    pub(crate) fn app_menu(&mut self) {
        let Some(r) = self.form().rect(self.area, "menu") else { return };
        let mut items = crate::app_ui::menu_app_for(self.live.english());
        if let Some(a) = &self.app {
            let words = format!("{} {}…", self.w("ถอนการติดตั้ง", "Uninstall"), a.manifest.title());
            if let Some(i) = items.iter_mut().find(|i| i.id == "app_uninstall") {
                i.words = words;
            }
        }
        let mut m = Menu::new(items, r.right(), r.bottom() + 2);
        set_zoom_words(&mut m, self.page.as_ref().map(Page::zoom).unwrap_or(1.0));
        self.live.menu = Some(m);
    }

    /// What the app is: its icon and name, where it comes from, what it covers.
    fn app_info(&mut self) {
        let Some(a) = &self.app else { return };
        let m = &a.manifest;
        let lines = format!(
            "{}: {}\n{}: {}\n{}: {}",
            self.w("ที่มา", "From"),
            m.start_url.origin().ascii_serialization(),
            self.w("เปิดที่", "Opens"),
            m.start_url,
            self.w("ขอบเขต", "Scope"),
            m.scope
        );
        let mut d = Dialog::confirm(&m.title(), &lines, self.w("ปิด", "Close"), self.w("ปิด", "Close"));
        d.buttons = vec![("cancel".into(), self.w("ปิด", "Close").into())];
        d.cancel = Some(0);
        d.picture = a.icon.as_ref().map(|i| phai_surface::Picture::new(40, 40, i.square(40)));
        d.top = self.page_rect().y + 6;
        self.live.dialog = Some(d);
    }

    /// "Uninstall ‹app›?": its shortcut and what was kept of it go; the site's own data (cookies,
    /// storage) stays, as the browser's.
    fn ask_uninstall(&mut self) {
        let Some(a) = &self.app else { return };
        let title = format!("{} {}?", self.w("ถอนการติดตั้ง", "Uninstall"), a.manifest.title());
        let words = self.w("แอปจะหายไปจากเมนูเริ่ม ข้อมูลของเว็บยังอยู่ในเบราว์เซอร์ไผ่", "The app leaves the Start menu; the site's data stays in Phai Browser");
        let mut d = Dialog::confirm(&title, words, self.w("ยกเลิก", "Cancel"), self.w("ถอนการติดตั้ง", "Uninstall"));
        d.buttons = vec![("cancel".into(), self.w("ยกเลิก", "Cancel").into()), ("app_uninstall_yes".into(), self.w("ถอนการติดตั้ง", "Uninstall").into())];
        d.cancel = Some(0);
        d.picture = a.icon.as_ref().map(|i| phai_surface::Picture::new(40, 40, i.square(40)));
        d.top = self.page_rect().y + 6;
        self.live.dialog = Some(d);
    }

    /// "แอปของฉัน": the apps installed, each opened or uninstalled from here (Chrome's chrome://apps).
    fn apps_page(&mut self) {
        self.apps = crate::webapps::installed();
        let html = places::apps_page(self.live.english(), &self.apps);
        self.own_page("apps", &html);
    }

    /// What a menu row (or a shortcut) does.
    fn choose(&mut self, id: &str) {
        let dir = places::folder();
        match id {
            "new_tab" => self.tab("tabs", TabHit::New),
            // the shown page stopped answering: ended (its tab shows the crash page), or waited for
            "hang_end" => {
                if let Some(p) = &self.page {
                    if p.unanswering(false) {
                        p.end_shown();
                    }
                }
            }
            "hang_wait" => {
                if let Some(p) = &self.page {
                    p.wait_more();
                }
            }
            "new_window" => self.new_window(false),
            "app_install" => self.install_app(),
            "install_app" => self.ask_install(),
            "apps" => self.apps_page(),
            "app_in_browser" => {
                let url = self.page.as_ref().map(Page::url);
                self.in_browser(url.as_deref());
            }
            "app_copy_url" => {
                if let Some(p) = &self.page {
                    phai_ui::drawn::win::set_clipboard_text(&p.url());
                    self.say(self.w("คัดลอกที่อยู่แล้ว", "Address copied"));
                }
            }
            "app_info" => self.app_info(),
            "app_uninstall" => self.ask_uninstall(),
            "app_uninstall_yes" => {
                if let Some(a) = self.app.clone() {
                    match crate::webapps::uninstall(&a) {
                        Ok(()) => self.orders.push(Order::Close),
                        Err(e) => self.say(&format!("{}: {e}", self.w("ถอนการติดตั้งไม่ได้", "Cannot uninstall it"))),
                    }
                }
            }
            "private_window" => self.new_window(true),
            "history" => {
                let html = places::list_page(self.live.english(), places::List::History, &places::read(&dir.join("history.txt")), 1000);
                self.own_page("history", &html);
            }
            "bookmarks" => {
                let html = self.bm_html(&self.bm_folder, None, None, false);
                self.own_page("bookmarks", &html);
            }
            "downloads" => {
                let html = places::list_page(self.live.english(), places::List::Downloads, &places::files(&crate::download::folder()), 1000);
                self.own_page("downloads", &html);
            }
            "clear_history" => {
                // asked first, as Chrome asks: what goes, and that logins go with it
                let mut d = Dialog::confirm(
                    self.w("ล้างข้อมูลการท่องเว็บ", "Delete browsing data"),
                    self.w("ประวัติ, cookie และข้อมูลที่เว็บเก็บไว้จะถูกลบทั้งหมด เว็บที่ล็อกอินไว้ต้องล็อกอินใหม่ ที่คั่นหน้าและไฟล์ที่ดาวน์โหลดยังอยู่", "History, cookies and the data sites keep are all deleted; sites you are signed in to will ask you to sign in again. Bookmarks and downloaded files stay."),
                    self.w("ยกเลิก", "Cancel"),
                    self.w("ล้างข้อมูล", "Delete data"),
                );
                d.buttons[1].0 = "clear_all".into();
                d.top = self.page_rect().y + 6;
                self.live.dialog = Some(d);
            }
            "clear_all" => {
                if let Some(p) = &self.page {
                    p.clear_site_data();
                }
                let words = match std::fs::write(dir.join("history.txt"), "") {
                    Ok(()) => self.w("ล้างข้อมูลการท่องเว็บแล้ว (ที่คั่นหน้ายังอยู่)", "Browsing data deleted (bookmarks kept)").to_string(),
                    Err(e) => format!("{}: {e}", self.w("ล้างประวัติไม่ได้", "Cannot clear the history")),
                };
                self.kept.clear();
                self.say(&words);
            }
            "zoom_in" => self.zoom(Some(true)),
            "zoom_out" => self.zoom(Some(false)),
            "zoom_reset" => self.zoom(None),
            "fullscreen" => {
                // full screen from the menu: the menu goes with it
                self.live.menu = None;
                self.orders.push(Order::Fullscreen);
            }
            "find_open" => self.find_open(),
            "devtools" => {
                // the console of the page shown, in a tab of its own beside it
                let Some(p) = &self.page else { return };
                self.inspect = Some(p.shown());
                if let Ok(u) = places::write_page("console", &self.console_html()) {
                    self.open_tab(u.as_str());
                }
            }
            t if t.starts_with("tab_") => self.tab_menu_choice(t),
            "form_send" | "form_stop" => {
                if let Some((r, _)) = self.form_asking.take() {
                    if id == "form_send" {
                        page::send_insecurely(&r.url);
                        r.allow();
                    } else {
                        r.deny();
                    }
                }
            }
            "perm_block" | "perm_once" | "perm_allow" => {
                if let Some((r, _, _)) = self.asking.take() {
                    let allow = id != "perm_block";
                    if id != "perm_once" {
                        crate::permissions::decide(r.origin(), r.feature(), allow);
                    }
                    if allow { r.allow() } else { r.deny() }
                }
            }
            t if t.starts_with("perm_forget:") => {
                let origin = self.page.as_ref().map(Page::origin).unwrap_or_default();
                let feature = &t["perm_forget:".len()..];
                crate::permissions::forget(&origin, (!feature.is_empty()).then_some(feature));
                self.say(self.w("ลบสิทธิ์ที่ให้ไว้แล้ว มีผลเมื่อโหลดหน้าใหม่", "Permission removed; it takes effect when the page reloads"));
            }
            "pw_save" => {
                if let Some(l) = self.login.take() {
                    let dir = places::folder();
                    let mut all = crate::passwords::load(&dir);
                    all.retain(|k| !(k.origin == l.origin && k.user == l.user));
                    all.push(l);
                    let words = match crate::passwords::save(&dir, &all) {
                        Ok(()) => self.w("บันทึกรหัสผ่านแล้ว", "Password saved").to_string(),
                        Err(e) => format!("{}: {e}", self.w("บันทึกรหัสผ่านไม่ได้", "Cannot save the password")),
                    };
                    self.say(&words);
                }
            }
            "show_bookmarks_bar" => {
                let on = !self.bar_shown();
                let _ = places::set_setting("bookmarks_bar", if on { "1" } else { "0" });
                self.bar_refresh();
            }
            "print" => self.print_start(),
            "save_image" => self.capture_start(true),
            "settings" => self.settings_page(),
            "profiles" => self.profiles_page(),
            "save_page" => {
                if let Some(u) = self.page.as_ref().and_then(|p| url::Url::parse(&p.url()).ok()).filter(|u| matches!(u.scheme(), "http" | "https")) {
                    self.downloads.push(crate::download::Download::start(u, crate::download::folder()));
                }
            }
            "about" => {
                let newer = self.newer.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.version.clone());
                let html = places::about(self.live.english(), env!("CARGO_PKG_VERSION"), newer.as_deref());
                self.own_page("about", &html);
            }
            "quit" => self.orders.push(Order::Close),
            "update" => {
                // downloaded and checked on a thread; its setup runs and Phai Browser closes for it
                let newer = self.newer.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if let (Some(r), true) = (newer, self.fetching.is_none()) {
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        // signed by its maker, not only the file the server has
                        let _ = tx.send(phai_update::download_signed(&r, &update_keys()));
                    });
                    self.fetching = Some(rx);
                    self.say(self.w("กำลังดาวน์โหลดรุ่นใหม่…", "Downloading the new version…"));
                }
            }
            "lang_th" | "lang_en" => {
                let en = id == "lang_en";
                set_language(&mut self.live, if en { "en" } else { "" });
                let _ = places::set_setting("lang", if en { "en" } else { "th" });
                self.own_pages_anew();
                // the language asked of web sites (Accept-Language) is set as Servo starts
                self.say(self.w("เปลี่ยนภาษาแล้ว: หน้าเว็บจะขอภาษานี้เมื่อเปิดโปรแกรมครั้งหน้า", "Language changed: web sites are asked for it from the next start"));
            }
            t if t.starts_with("theme_") => self.set_theme(&t["theme_".len()..]),
            _ => {}
        }
        self.show();
    }
}

/// A setting for every profile kept (`base/settings.txt`).
fn set_global(name: &str, value: &str) -> std::io::Result<()> {
    let file = places::base().join("settings.txt");
    std::fs::create_dir_all(places::base())?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != name)).map(str::to_string).collect();
    lines.push(format!("{name}={value}"));
    std::fs::write(file, lines.join("\n") + "\n")
}

/// What a new window opens: the tabs left open, the page chosen, or the new tab page with its
/// clock (the settings' "On start-up"; the owner, 2026-12-10: the first page Phai Browser opens is
/// the new tab, not a blank one). Where nothing is left or chosen, the new tab too.
pub fn start_urls() -> Vec<String> {
    match places::setting("start").as_deref() {
        Some("restore") => {
            let v: Vec<String> = places::setting("session").unwrap_or_default().split_whitespace().map(str::to_string).collect();
            if v.is_empty() { vec![newtab_url()] } else { v }
        }
        Some("home") => vec![places::setting("home").filter(|h| !h.trim().is_empty()).unwrap_or_else(newtab_url)],
        _ => vec![newtab_url()],
    }
}

/// The new tab page written as it is now (in the language chosen), its address; a blank page if
/// it cannot be written (a folder that cannot be written to).
fn newtab_url() -> String {
    let en = places::setting("lang").is_some_and(|l| l == "en" || l.starts_with("en-"));
    places::write_page("newtab", &places::newtab_page(en)).map(|u| u.to_string()).unwrap_or_else(|_| crate::HOME.to_string())
}

/// The menu's zoom row shows the page's size.
fn set_zoom_words(m: &mut Menu, z: f32) {
    for it in &mut m.items {
        for (id, words) in &mut it.parts {
            if id.is_empty() && words.ends_with('%') {
                *words = format!("{}%", (z * 100.0).round() as i32);
            }
        }
    }
}

impl BrowserEvents for Browser {
    fn back(&mut self, _sender: &Control) {
        if let Some(p) = &self.page {
            p.back();
        }
    }

    fn forward(&mut self, _sender: &Control) {
        if let Some(p) = &self.page {
            p.forward();
        }
    }

    fn reload(&mut self, _sender: &Control) {
        if let Some(p) = &self.page {
            p.reload();
        }
    }

    fn bookmark(&mut self, _sender: &Control) {
        // as Chrome's ☆: a click keeps the page, a click again takes it away
        let Some(p) = &self.page else { return };
        let (url, title) = (p.url(), p.title());
        if !places::worth_keeping(&url) {
            return self.say(self.w("หน้านี้คั่นไม่ได้", "This page cannot be bookmarked"));
        }
        // as Chrome's: kept at once (on the bar), then a list under the star to choose its folder,
        // edit it or take it away; a page kept already opens that list
        let mut all = crate::marks::load();
        let (id, added) = match crate::marks::of_url(&all, &url) {
            Some(m) => (m.id.clone(), false),
            None => (crate::marks::add(&mut all, crate::marks::BAR, &url, &title), true),
        };
        if added {
            if let Err(e) = crate::marks::save(&all) {
                return self.say(&format!("{}: {e}", self.w("คั่นหน้าไม่ได้", "Cannot bookmark it")));
            }
            self.bar_refresh();
        }
        self.star_menu(&all, &id, added);
    }

    fn install(&mut self, _sender: &Control) {
        self.ask_install();
    }

    fn open_app(&mut self, _sender: &Control) {
        // as Chrome's "Open in app": the page goes to the app's window, its tab closes
        let Some(p) = &self.page else { return };
        let url = p.url();
        let Some(key) = crate::webapps::owner_of(&self.apps, &url).map(|a| a.key.clone()) else { return };
        let shown = p.shown();
        self.open_in_app(&key, &url);
        self.tab("tabs", TabHit::Close(shown));
    }

    fn find_prev(&mut self, _sender: &Control) {
        self.find(-1);
    }

    fn find_next(&mut self, _sender: &Control) {
        self.find(1);
    }

    fn find_close(&mut self, _sender: &Control) {
        Browser::find_close(self);
    }

    fn site_info(&mut self, _sender: &Control) {
        // what this site may use, as kept: each row takes one back (Chrome's site settings)
        let Some(r) = self.form().rect(self.area, "site_kept") else { return };
        let en = self.live.english();
        let origin = self.page.as_ref().map(Page::origin).unwrap_or_default();
        let kept = crate::permissions::of(&origin);
        let mut items = Vec::new();
        // an insecure page says so first, as Chrome's "Not secure" does
        if url::Url::parse(&origin).is_ok_and(|u| page::insecure(&u)) {
            items.push(MenuItem::new("", self.w("การเชื่อมต่อนี้ไม่ปลอดภัย", "Your connection to this site is not secure")).icon("warning"));
            items.push(MenuItem::new("", self.w("อย่ากรอกรหัสผ่านหรือเลขบัตรในหน้านี้", "Do not enter passwords or card numbers here")));
            items.push(MenuItem::line());
        }
        if !kept.is_empty() {
            items.push(MenuItem::new("", &format!("{}: {}", self.w("สิทธิ์ของ", "Permissions of"), crate::permissions::host(&origin))));
            items.push(MenuItem::line());
            for k in &kept {
                let state = if k.allow { self.w("อนุญาต", "Allowed") } else { self.w("ไม่อนุญาต", "Blocked") };
                let words = format!("{} · {state} · {}", crate::permissions::name(&k.feature, en), self.w("กดเพื่อลบ", "click to remove"));
                items.push(MenuItem::new(&format!("perm_forget:{}", k.feature), &words));
            }
            items.push(MenuItem::line());
            items.push(MenuItem::new("perm_forget:", self.w("ลบสิทธิ์ทั้งหมดของเว็บนี้", "Remove all of this site's permissions")).icon("delete"));
        }
        items.push(MenuItem::new("settings", self.w("การตั้งค่าเว็บไซต์ทั้งหมด", "All site settings")).icon("settings"));
        // its top-left corner under the key (Menu::new takes the top-right; menus are 320 wide)
        self.live.menu = Some(Menu::new(items, r.x + 320, r.bottom() + 2));
    }

    fn open_menu(&mut self, _sender: &Control) {
        // the ⋮ menu (designed in browser.phf), its top-right corner under the button
        let Some(r) = self.form().rect(self.area, "menu") else { return };
        let mut items = menu_main_for(self.live.english());
        // a newer Phai Browser: its row first, as Chrome's "Update" row
        if let Some(r) = self.newer.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            let words = format!("{} {}", self.w("อัปเดตเบราว์เซอร์ไผ่เป็นรุ่น", "Update Phai Browser to"), r.version);
            items.insert(0, MenuItem::new("update", &words).icon("update"));
            items.insert(1, MenuItem::line());
        }
        let mut m = Menu::new(items, r.right(), r.bottom() + 2);
        set_zoom_words(&mut m, self.page.as_ref().map(Page::zoom).unwrap_or(1.0));
        self.live.menu = Some(m);
    }
}

impl Program for Browser {
    /// The form's `maximized` (browser.phf): the window opens maximized.
    fn maximized(&self) -> bool {
        crate::browser_ui::MAXIMIZED
    }

    /// Alt+Left and Alt+Right: back and forward; Alt+Home: the home page (Chrome's).
    fn alt(&mut self, a: phai_ui::drawn::Alt) {
        match a {
            phai_ui::drawn::Alt::With(Key::Left, false, false) => self.history_step(true),
            phai_ui::drawn::Alt::With(Key::Right, false, false) => self.history_step(false),
            phai_ui::drawn::Alt::With(Key::Home, false, false) => self.choose("home"),
            _ => {}
        }
    }

    fn takes_files(&self) -> bool {
        true
    }

    /// Files dragged from File Explorer, as Chrome takes them: on the page the first opens in
    /// the tab shown, the rest in tabs of their own; on the tab bar or the toolbar, each in a
    /// new tab. A folder opens as the page that lists it.
    fn files_dropped(&mut self, x: i32, y: i32, files: Vec<std::path::PathBuf>) -> bool {
        let urls: Vec<url::Url> = files.iter().take(DROPPED_KEPT).filter_map(|f| url::Url::from_file_path(f).ok()).collect();
        let on_page = self.on_page(x, y).is_some();
        let Some(p) = &mut self.page else { return false };
        for (i, u) in urls.into_iter().enumerate() {
            if i == 0 && on_page {
                p.load(u);
            } else {
                p.new_tab(u);
            }
        }
        self.live.focus = None;
        self.show();
        true
    }

    /// Windows turned light or dark: followed when the theme is "ตามระบบ".
    fn system_dark(&mut self, dark: bool) -> bool {
        places::tell_system_dark(dark);
        if places::setting("theme").as_deref() != Some("system") {
            return false;
        }
        self.live.theme = places::theme_named("system", dark);
        self.own_pages_anew();
        self.show();
        true
    }

    /// The mouse's side buttons and a keyboard's browser keys.
    fn app_command(&mut self, c: phai_ui::drawn::AppCommand) -> bool {
        use phai_ui::drawn::AppCommand as C;
        match c {
            C::Back => self.history_step(true),
            C::Forward => self.history_step(false),
            C::Refresh => {
                if let Some(p) = &self.page {
                    p.reload();
                }
            }
            C::Home => self.choose("home"),
            C::Favorites => self.choose("bookmarks"),
            C::Search => {
                self.live.focus = Some("address".into());
                if let Some(e) = self.live.edits.get_mut("address") {
                    e.select_all();
                }
            }
            // Servo has no way to stop a page loading yet
            C::Stop => return false,
            // the keyboard's media keys: to the tab playing (else the one paused last); none
            // playing, Windows has them
            C::PlayPause | C::Play | C::Pause | C::MediaStop | C::NextTrack | C::PreviousTrack => {
                use page::Media as M;
                let key = match c {
                    C::PlayPause => M::PlayPause,
                    C::Play => M::Play,
                    C::Pause => M::Pause,
                    C::MediaStop => M::Stop,
                    C::NextTrack => M::Next,
                    _ => M::Previous,
                };
                return self.page.as_ref().is_some_and(|p| p.media(key));
            }
        }
        self.show();
        true
    }

    fn form(&self) -> &Form<'static> {
        if self.app.is_some() {
            &crate::app_ui::FORM
        } else {
            &FORM
        }
    }

    fn live(&self) -> &Live {
        &self.live
    }

    fn live_mut(&mut self) -> &mut Live {
        &mut self.live
    }

    fn clicked(&mut self, c: &Control<'static>) {
        if self.app.is_some() {
            crate::app_ui::clicked(self, c);
        } else {
            clicked(self, c);
        }
    }

    fn key(&mut self, k: Key) {
        use servo::NamedKey as N;
        // the window's shortcuts, as Chrome's
        let short = match k {
            Key::Ctrl('t', false) => Some("new_tab"),
            Key::Ctrl('n', false) => Some("new_window"),
            Key::Ctrl('n', true) => Some("private_window"),
            Key::Ctrl('h', false) => Some("history"),
            Key::Ctrl('f', false) | Key::F(3) if self.live.hidden.contains("find") => Some("find_open"),
            Key::Ctrl('j', false) => Some("downloads"),
            Key::Ctrl('o', true) => Some("bookmarks"),
            Key::Ctrl('b', true) => Some("show_bookmarks_bar"),
            Key::Ctrl('s', false) => Some("save_page"),
            Key::Ctrl('s', true) => Some("save_image"),
            Key::Ctrl('p', false) => Some("print"),
            Key::F(12) | Key::Ctrl('j', true) | Key::Ctrl('i', true) => Some("devtools"),
            Key::Ctrl('=', _) => Some("zoom_in"),
            Key::Ctrl('-', _) => Some("zoom_out"),
            Key::Ctrl('0', _) => Some("zoom_reset"),
            Key::F(11) => Some("fullscreen"),
            Key::F(5) | Key::Ctrl('r', false) => {
                if let Some(p) = &self.page {
                    p.reload();
                }
                return;
            }
            Key::Ctrl('w', false) => {
                if let Some(i) = self.page.as_ref().map(|p| p.tabs().0) {
                    self.tab("tabs", TabHit::Close(i));
                }
                return;
            }
            // Ctrl+Tab and Ctrl+Shift+Tab: the next and the last tab, round; Ctrl+1 to 8 that
            // tab, Ctrl+9 the last (Chrome's)
            Key::Ctrl('\t', back) => {
                if let Some((i, n)) = self.page.as_ref().map(|p| (p.tabs().0, p.urls().len())) {
                    self.tab("tabs", TabHit::Show(tab_after(i, n, back)));
                }
                return;
            }
            Key::Ctrl(d @ '1'..='9', false) => {
                if let Some(n) = self.page.as_ref().map(|p| p.urls().len()) {
                    if let Some(i) = tab_numbered(d, n) {
                        self.tab("tabs", TabHit::Show(i));
                    }
                }
                return;
            }
            Key::Ctrl('t', true) => return self.reopen_closed(),
            Key::Ctrl('d', false) => {
                if let Some(c) = self.form().get("bookmark") {
                    self.bookmark(c);
                }
                return;
            }
            Key::Ctrl('l', false) | Key::F(6) => {
                // to the address box, all of it chosen
                self.live.focus = Some("address".into());
                if let Some(e) = self.live.edits.get_mut("address") {
                    e.select_all();
                }
                return;
            }
            _ => None,
        };
        if let Some(id) = short {
            self.choose(id);
            return;
        }
        // the find bar's keys: Enter the next (Shift+Enter is not told apart yet), Escape away,
        // F3 the next, Ctrl+F the words chosen again
        if !self.live.hidden.contains("find") {
            match k {
                Key::Enter | Key::F(3) if self.live.focus.as_deref() == Some("find") || k == Key::F(3) => return self.find(1),
                Key::Escape => return self.find_close(),
                Key::Ctrl('f', false) => return self.find_open(),
                _ => {}
            }
        }
        if self.live.focus.as_deref() == Some("address") {
            match k {
                Key::Enter => self.go(),
                Key::Escape => self.live.focus = None,
                _ => {}
            }
            return;
        }
        let Some(p) = &self.page else { return };
        match k {
            Key::Char(c) => p.key(servo::Key::Character(c.to_string())),
            Key::Enter => p.named(N::Enter),
            Key::Backspace => p.named(N::Backspace),
            Key::Delete => p.named(N::Delete),
            Key::Escape => p.named(N::Escape),
            Key::Tab => p.named(N::Tab),
            Key::BackTab => p.back_tab(),
            Key::Left => p.named(N::ArrowLeft),
            Key::Right => p.named(N::ArrowRight),
            Key::Up => p.named(N::ArrowUp),
            Key::Down => p.named(N::ArrowDown),
            Key::Home => p.named(N::Home),
            Key::End => p.named(N::End),
            Key::PageUp => p.named(N::PageUp),
            Key::PageDown => p.named(N::PageDown),
            // the page's own editing keys: copy, cut, paste, select all, undo, redo
            Key::Ctrl(c @ ('c' | 'x' | 'v' | 'a' | 'z' | 'y'), false) => p.ctrl(c),
            Key::Ctrl(..) | Key::F(_) | Key::CtrlF(..) => {}
        }
    }

    fn pointer(&mut self, ev: Pointer) -> bool {
        if let Pointer::Move(x, y) = ev {
            self.bar_pointer.set((x >= 0).then_some((x, y)));
            // a folder's side menu opened or closed as the pointer passes its row (Studio's
            // Menu::point; phai-ui's windows do not ask it yet: HANDOFF)
            if let Some(m) = self.live.menu.as_mut() {
                if m.point(self.area, x, y) {
                    return true;
                }
            }
        }
        if self.scrollbar_pointer(&ev) {
            return true;
        }
        let Some(p) = &self.page else { return false };
        match ev {
            Pointer::Move(x, y) => {
                if let Some((x, y)) = self.on_page(x, y) {
                    p.moved(x, y);
                }
            }
            Pointer::Down(x, y, b) | Pointer::Up(x, y, b) => {
                if let Some((px, py)) = self.on_page(x, y) {
                    let down = matches!(ev, Pointer::Down(..));
                    p.button(px, py, b, down);
                    if down {
                        // a click on the page takes the keyboard from the address box
                        self.live.focus = None;
                    }
                    return true;
                }
            }
            Pointer::Wheel(x, y, across, down) => {
                // Ctrl with the wheel: the page's zoom a step a notch, as Chrome's (never the
                // engine's pinch, which scales the drawn page without laying it out again)
                if ctrl_held() {
                    if self.on_page(x, y).is_some() {
                        self.glide = Glide::default();
                        for _ in 0..zoom_steps(&mut self.zoom_turned, down).unsigned_abs() {
                            self.zoom(Some(down < 0.0));
                        }
                    }
                    return true;
                }
                self.zoom_turned = 0.0;
                if let Some((x, y)) = self.on_page(x, y) {
                    // a notch (48 from the window) as far as Chrome on Windows takes it: 100 px
                    // for Windows' 3 lines, a line 100/3 px of the screen's own units at any
                    // scale (the owner, 2026-12-12: 5 % of the page a line was nearly twice
                    // Chrome's on a tall screen); "a screen at a time" is 87.5 % of what is
                    // seen; given over the next frames, not at once
                    let r = self.page_rect();
                    let (lines_down, lines_across) = wheel_lines();
                    let notch = |n: f32, lines: f32, seen: i32| {
                        n / 48.0 * p.scale() * if lines <= 0.0 { seen as f32 * 0.875 } else { lines * LINE_PX }
                    };
                    self.glide.add(x, y, notch(across, lines_across, r.w), notch(down, lines_down, r.h));
                    return true;
                }
            }
        }
        false
    }

    fn paint(&mut self, p: &mut dyn Painter, area: Rect) {
        self.area = area;
        // where the bar's chips are, measured as they are drawn (a right-click finds its chip)
        if let (Some(r), Some(chips)) = (self.form().rect(area, "bookmarks_bar"), self.live.chips.get("bookmarks_bar")) {
            self.bar_rects = phai_surface::chips::places(p, r, chips);
        }
        let r = self.page_rect();
        if let Some(page) = &mut self.page {
            // the page drawn at the screen's own resolution (sharp at 150 %): its pixels are the
            // window's units times the scale
            let s = phai_ui::drawn::scale();
            page.set_scale(s);
            // while the whole page is being captured its drawing stays tall
            // while the bookmarks bar slides the page keeps its taller size and only moves (laid
            // out again once, when the bar has stopped: no stutter); what is below is cut off
            let h = if self.bar_at.is_some() { FORM.rect(area, "page").map_or(r.h, |f| f.h) } else { r.h };
            if self.printing.as_ref().is_none_or(|j| j.asked.is_none()) {
                page.resize(((r.w.max(1) as f32) * s).round() as u32, ((h.max(1) as f32) * s).round() as u32);
            }
            // drawn by the graphics card under the window: its place left see-through
            if page.gpu.is_some() {
                page.place((r.x as f32 * s).round() as i32, (r.y as f32 * s).round() as i32);
                p.clear(r);
                return;
            }
            if let Some(pic) = &page.picture {
                // at its own size (copied straight, never scaled: a picture larger than its place
                // for a moment, as the bookmarks bar slides or the window is resized, is cut off)
                let (w, h) = ((pic.width as f32 / s).round() as i32, (pic.height as f32 / s).round() as i32);
                p.clip(Some(r));
                p.image(&pic.rgba, pic.width as usize, pic.height as usize, Rect::new(r.x, r.y, w, h));
                p.clip(None);
                return;
            }
        }
        let words = if self.page.is_some() { self.w("กำลังเปิด…", "Loading…") } else { self.trouble.as_str() };
        p.text(words, 15.0, r.x + 24, r.y + 40, self.live.theme.dim, false);
    }

    /// A right-click on the bookmarks bar: Chrome's menu for the bookmark or folder there, or for
    /// the bar itself.
    fn context(&mut self, on: Option<&str>, x: i32, y: i32) -> bool {
        // the page's control lies under the bar in the form (the bar comes and goes over it): the
        // bar's own place, as far as it is out now, says whether the press is on it
        let on_bar = on == Some("bookmarks_bar") || self.form().rect(self.area, "bookmarks_bar").is_some_and(|r| self.bar_h >= 1.0 && Rect::new(r.x, r.y, r.w, self.bar_h as i32).contains(x, y));
        if !on_bar {
            return false;
        }
        let index = self.bar_rects.iter().position(|r| r.contains(x, y));
        self.bm_menu_at = (x, y);
        let id = index.and_then(|i| self.bar_ids.get(i)).cloned();
        self.bar_menu(id.as_deref());
        true
    }

    /// A chip on the bar dragged and let go (Studio's chip drag): before another bookmark, at the
    /// end, or into a folder, as Chrome's bar. Found by the ids the bar was filled with, never by
    /// places alone (another window may have changed the file since); one step of undo.
    fn chip_moved(&mut self, _id: &str, from: usize, to: phai_surface::ChipDrop) {
        use phai_surface::ChipDrop;
        let mut all = crate::marks::load();
        let Some(moved) = self.bar_ids.get(from).filter(|i| crate::marks::get(&all, i).is_some()).cloned() else { return };
        let before = all.clone();
        let done = match to {
            ChipDrop::Into(i) => match self.bar_ids.get(i) {
                Some(folder) if *folder != moved => crate::marks::move_to(&mut all, &moved, folder, usize::MAX),
                _ => false,
            },
            ChipDrop::Before(i) => {
                // its place among the bar's others: before that bookmark if it is still there,
                // else at the end
                let next = self.bar_ids.get(i).filter(|n| **n != moved);
                let at = next
                    .and_then(|n| crate::marks::children(&all, crate::marks::BAR).iter().filter(|m| m.id != moved).position(|m| m.id == *n))
                    .unwrap_or(usize::MAX);
                crate::marks::move_to(&mut all, &moved, crate::marks::BAR, at)
            }
        };
        if done && all != before {
            let words = self.w("ย้ายแล้ว", "Moved").to_string();
            self.bm_changed(before, words, &all);
        }
    }

    fn chip(&mut self, id: &str, index: usize, middle: bool) {
        // a bookmark on the bar: opened here, or (middle button) in a new tab; a folder: its list
        // opens under it (the middle button: all of it in new tabs)
        let _ = id;
        let all = crate::marks::load();
        let Some(m) = self.bar_ids.get(index).and_then(|i| crate::marks::get(&all, i)).cloned() else { return };
        if m.is_folder() {
            if middle {
                return self.bm_open_all(&all, &m.id, "tab");
            }
            let r = self.bar_rects.get(index).copied().unwrap_or(Rect::new(0, 108, 0, 0));
            self.bm_menu_at = (r.x, r.y + r.h + 2);
            return self.folder_menu(&all, &m.id);
        }
        let url = m.url;
        if middle {
            self.open_tab(&url);
        } else if let (Some(p), Some(u)) = (&self.page, page::address(&url)) {
            p.load(u);
            self.live.focus = None;
        }
    }

    fn tab(&mut self, _id: &str, hit: TabHit) {
        let Some(p) = &mut self.page else { return };
        match hit {
            TabHit::Show(i) => {
                p.show(i);
                self.live.focus = None;
            }
            TabHit::Close(i) => {
                // kept for Ctrl+Shift+T (never the last tab, which does not close)
                let urls = p.urls();
                if urls.len() > 1 {
                    if let Some(u) = urls.get(i).filter(|u| !u.is_empty() && u.as_str() != "about:blank") {
                        remember_closed(&mut self.closed, u.clone());
                    }
                }
                p.close(i);
                if i < self.group_of.len() {
                    self.group_of.remove(i);
                }
                self.live.focus = None;
            }
            // a group's label: folded or unfolded
            TabHit::Group(g) => {
                if let Some(grp) = self.groups.get_mut(g) {
                    grp.collapsed = !grp.collapsed;
                }
            }
            TabHit::Menu(i) => {
                self.tab_menu(i);
                return;
            }
            TabHit::New if self.app.is_some() => {
                // an app's window has no tabs: a new tab is the browser's
                return self.in_browser(None);
            }
            TabHit::New => {
                // the new tab page with its shortcuts (as Chrome's), else a blank page
                let newtab = places::write_page("newtab", &places::newtab_page(self.live.english())).ok();
                if let Some(u) = newtab.or_else(|| page::address(crate::HOME)) {
                    p.new_tab(u);
                    // the address box has the keyboard, empty, for where to go
                    self.live.edits.insert("address".into(), Edit::new(""));
                    self.live.focus = Some("address".into());
                }
            }
        }
        self.show();
    }

    fn frameless(&self) -> bool {
        // the tabs take the title bar's place, as a web browser's do
        true
    }

    fn drag_rects(&self, area: Rect) -> Vec<Rect> {
        // an app's window: its title row moves it, past its buttons and up to the ⋮
        if self.app.is_some() {
            let f = self.form();
            let (Some(row), Some(menu)) = (f.rect(area, "title_row"), f.rect(area, "menu")) else { return Vec::new() };
            // up to the first button shown at the right (back, reload, the ⋮)
            let to = ["back", "reload"].iter().filter(|id| !self.live.hidden.contains(**id)).find_map(|id| f.rect(area, id)).map_or(menu.x, |b| b.x);
            let caption = f.rect(area, "caption").map(|c| Rect::new(c.x, c.y, c.w - phai_ui::drawn::WINDOW_BUTTONS, c.h));
            let mut v = vec![Rect::new(row.x, row.y, (to - row.x).max(0), row.h)];
            v.extend(caption.filter(|c| c.w > 0));
            return v;
        }
        // the row of tabs past the + moves the window, as a title bar would
        let Some(r) = FORM.rect(area, "tabs") else { return Vec::new() };
        let tabs = self.live.tabs.get("tabs").cloned().unwrap_or_default();
        let (_, _, plus) = phai_surface::tabs::layout(r, &tabs);
        let x = plus.right() + 6;
        let caption = FORM.rect(area, "caption").map(|c| Rect::new(c.x, c.y, c.w - phai_ui::drawn::WINDOW_BUTTONS, c.h));
        let mut v = vec![Rect::new(x, r.y, (r.right() - x).max(0), r.h)];
        v.extend(caption.filter(|c| c.w > 0));
        v
    }

    fn closing(&mut self) {
        // the tabs kept, to open them again (on start-up: "Where I left off"); an app's window
        // is not the browser's session
        if !self.private && self.app.is_none() {
            if let Some(p) = &self.page {
                let urls: Vec<String> = p.urls().into_iter().filter(|u| places::worth_keeping(u)).collect();
                let _ = places::set_setting("session", &urls.join(" "));
            }
        }
    }

    fn title(&self) -> Option<String> {
        // the page's title, and whose window it is
        let t = self.page.as_ref().map(Page::title).unwrap_or_default();
        // an app's window: its page's title, else the app's name (Chrome's app windows)
        if let Some(a) = &self.app {
            let name = a.manifest.title();
            return Some(if t.is_empty() || t == name { name } else { format!("{t} - {name}") });
        }
        let who = if self.private { self.w("เบราว์เซอร์ไผ่ · Phai Browser (ส่วนตัว)", "เบราว์เซอร์ไผ่ · Phai Browser (private)") } else { "เบราว์เซอร์ไผ่ · Phai Browser" };
        Some(if t.is_empty() { who.to_string() } else { format!("{t} - {who}") })
    }

    fn typed(&mut self, id: &str) {
        // the find bar looks as the words are typed, from the start
        if id == "find" {
            self.find(0);
        }
    }

    /// Windows' notification of a site was clicked: its tab shown (the window is in front).
    fn notification_clicked(&mut self) -> bool {
        let Some(origin) = self.noted_from.clone() else { return false };
        let at = self.page.as_ref().and_then(|p| p.urls().iter().position(|u| url::Url::parse(u).is_ok_and(|u| u.origin().ascii_serialization() == origin)));
        if let Some(i) = at {
            self.tab("tabs", TabHit::Show(i));
        }
        true
    }

    /// The address box's right-click menu: Windows' rows (phai-app's), then Chrome's "Paste and go".
    fn text_menu(&mut self, id: &str, items: &mut Vec<MenuItem>) {
        if id != "address" {
            return;
        }
        let words = phai_ui::drawn::win::clipboard_text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        // its words say what it will do: an address goes there, other words are searched
        let label = match words.as_deref().map(page::address) {
            Some(Some(_)) if words.as_deref().is_some_and(|w| !w.contains(' ')) => self.w("วางแล้วไป", "Paste and go"),
            _ => self.w("วางแล้วค้นหา", "Paste and search"),
        };
        let at = items.iter().position(|i| i.id.ends_with("paste")).map_or(items.len(), |i| i + 1);
        items.insert(at, MenuItem::new("paste_go", label).off(words.is_none()));
    }

    fn menu(&mut self, id: &str) {
        use servo::EmbedderControl as C;
        if let Some(what) = id.strip_prefix("bm:") {
            return self.bm_menu_chosen(what);
        }
        if id == "paste_go" {
            if let Some(words) = phai_ui::drawn::win::clipboard_text().map(|t| t.replace(['\r', '\n'], " ").trim().to_string()).filter(|t| !t.is_empty()) {
                self.live.edits.insert("address".into(), Edit::new(&words));
                self.go();
            }
            return;
        }
        if let Some(n) = id.strip_prefix("sel:").and_then(|n| n.parse::<usize>().ok()) {
            if let Some(C::SelectElement(mut s)) = self.control.take() {
                s.select(vec![n]);
                s.submit();
            }
            return;
        }
        if let Some(i) = id.strip_prefix("ctx:").and_then(|n| n.parse::<usize>().ok()) {
            if let Some(C::ContextMenu(cm)) = self.control.take() {
                if let Some(servo::ContextMenuItem::Item { action, .. }) = cm.items().get(i).cloned() {
                    cm.select(action);
                }
            }
            return;
        }
        self.choose(id);
    }

    fn dialog(&mut self, id: &str, typed: Option<String>) {
        use servo::EmbedderControl as C;
        // the browser's own questions (not a page's)
        if !matches!(self.control, Some(C::SimpleDialog(_))) {
            self.typed = typed.clone().unwrap_or_default();
            if id != "cancel" {
                self.choose(id);
            } else {
                self.login = None;
            }
            return;
        }
        if let Some(C::SimpleDialog(d)) = self.control.take() {
            match (d, id) {
                (servo::SimpleDialog::Prompt(mut p), "ok") => {
                    p.set_current_value(&typed.unwrap_or_default());
                    p.confirm();
                }
                (d, "ok") => d.confirm(),
                (d, _) => d.dismiss(),
            }
        }
    }

    fn files_chosen(&mut self, paths: Vec<std::path::PathBuf>) {
        use servo::EmbedderControl as C;
        if let Some(C::FilePicker(mut f)) = self.control.take() {
            if paths.is_empty() {
                f.dismiss();
            } else {
                f.select(&paths);
                f.submit();
            }
        }
    }

    fn cursor(&self, x: i32, y: i32) -> Option<Cursor> {
        // on the page: the shape the page wants there (a link's hand, a text's I-beam)
        self.on_page(x, y).and(self.page.as_ref()).map(Page::cursor)
    }

    fn order(&mut self) -> Option<Order> {
        (!self.orders.is_empty()).then(|| self.orders.remove(0))
    }

    fn busy(&self) -> bool {
        self.page.as_ref().is_some_and(Page::loading) || self.downloads.iter().any(|d| d.going())
    }

    fn opened(&mut self, window: isize) {
        if let Some(url) = self.start.take() {
            self.make_page(&url, Some(window));
            for l in std::mem::take(&mut self.later) {
                match l {
                    Later::Tab(u) => self.open_tab(&u),
                    Later::Profiles => self.show_profiles(),
                }
            }
        }
    }

    fn present(&mut self, frame: &[u32], w: usize, h: usize) -> bool {
        self.page.as_mut().is_some_and(|p| p.present(frame, w, h))
    }

    fn tick(&mut self) -> bool {
        self.taskbar();
        let bar_moved = self.bar_follow() | self.bar_slide();
        let tested = bar_moved | self.autoscroll() | self.scrollbar_held();
        let printing = self.printing.is_some();
        let en = self.live.english();
        let Some(p) = &mut self.page else { return false };
        // to print or save a picture the frames are read back, even on the graphics card
        p.capture = printing;
        if let Some((x, y, across, down)) = self.glide.step() {
            p.wheel(x, y, across, down);
        }
        let mut news = p.tick() || tested;
        // a tab that reached a site known to harm shows the warning (safelist.rs)
        news |= p.turn_away(en);
        news |= self.take_control();
        news |= self.ask_if_unanswering();
        news |= self.apps_step();
        let Some(p) = &mut self.page else { return news };
        // a tab whose page failed (its site's process ended): the crash page, in that tab only
        for (i, url, why) in p.take_crashed() {
            if !places::is_crashed_page(&url) {
                if let Some(u) = places::crashed_address(self.live.english(), &url, &why) {
                    p.load_in(i, u);
                }
            }
            news = true;
        }
        for u in p.take_downloads() {
            self.downloads.push(crate::download::Download::start(u, crate::download::folder()));
            news = true;
        }
        // the newer one's setup here and checked: it runs, and the window closes for it
        if let Some(got) = self.fetching.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.fetching = None;
            match got.and_then(|setup| std::process::Command::new(&setup).spawn().map(|_| ()).map_err(|e| e.to_string())) {
                Ok(()) => self.orders.push(Order::Close),
                Err(e) => {
                    let e = if self.live.english() { e.as_str() } else { phai_update::in_thai(&e) };
                    self.say(&format!("{}: {e}", self.w("อัปเดตไม่ได้", "Cannot update")));
                }
            }
            news = true;
        }
        // the ⋮ lit while a newer Phai Browser waits, as Chrome lights its menu
        let waiting = self.newer.lock().map(|n| n.is_some()).unwrap_or(false);
        if waiting != self.live.checked.contains("menu") {
            if waiting {
                self.live.checked.insert("menu".into());
            } else {
                self.live.checked.remove("menu");
            }
            news = true;
        }
        news |= self.print_step();
        // a sign-in sent: offered to be kept (as Chrome: "Save password?"), unless kept already
        let logins = self.page.as_ref().map(Page::take_logins).unwrap_or_default();
        if let (Some(l), None, false) = (logins.into_iter().last(), &self.live.dialog, self.private) {
            let kept = crate::passwords::load(&places::folder());
            let same = kept.iter().any(|k| k.origin == l.origin && k.user == l.user && k.pass == l.pass);
            if !same {
                let changed = kept.iter().any(|k| k.origin == l.origin && k.user == l.user);
                let host = url::Url::parse(&l.origin).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
                let title = if changed { self.w("อัปเดตรหัสผ่านไหม", "Update password?") } else { self.w("บันทึกรหัสผ่านไหม", "Save password?") };
                let msg = format!("{host}\n{}: {}", self.w("ชื่อผู้ใช้", "Username"), if l.user.is_empty() { "-" } else { &l.user });
                let mut d = Dialog::confirm(title, &msg, self.w("ไม่ต้อง", "No thanks"), if changed { self.w("อัปเดต", "Update") } else { self.w("บันทึก", "Save") });
                d.buttons[1].0 = "pw_save".into();
                d.top = self.page_rect().y + 6;
                self.live.dialog = Some(d);
                self.login = Some(l);
                news = true;
            }
        }
        news |= self.ask_permission();
        news |= self.ask_form();
        // a page's notification: shown in the window, only for a site the person allowed
        let notes = self.page.as_ref().map(Page::take_notes).unwrap_or_default();
        for (origin, title, body) in notes {
            if crate::permissions::decided(&origin, servo::PermissionFeature::Notifications) == Some(true) {
                // the window not in front: Windows' own notification, as Chrome's; a click on it
                // brings the window and that site's tab forward
                let site = crate::permissions::host(&origin);
                if !phai_ui::drawn::in_front() && phai_ui::drawn::notify(self.w("เบราว์เซอร์ไผ่", "Phai Browser"), &format!("{title} · {site}"), &body) {
                    self.noted_from = Some(origin.clone());
                    continue;
                }
                let words = format!("{site}: {title} {body}");
                // longer than the browser's own notes, as a site's message is read, not glanced at
                self.note = Some((words.trim().to_string(), std::time::Instant::now() + std::time::Duration::from_secs(8)));
                self.show();
                news = true;
            }
        }
        // a page loaded: a sign-in kept for its site filled in
        if self.page.as_ref().is_some_and(Page::take_loaded) && !self.private {
            if let Some(p) = &self.page {
                let origin = p.origin();
                if let Some(k) = crate::passwords::load(&places::folder()).into_iter().find(|k| k.origin == origin) {
                    p.eval(&format!("{}({}, {})", crate::passwords::FILL_JS, js_string(&k.user), js_string(&k.pass)), |_| {});
                }
            }
        }
        // Markdown files a link went to: a file here shown at once, one on the web fetched first
        let mds = self.page.as_ref().map(Page::take_markdown).unwrap_or_default();
        for u in mds {
            if u.scheme() == "file" {
                if let Some(p) = &self.page {
                    p.load(u);
                }
            } else {
                let d = crate::download::Download::start(u.clone(), places::folder().join("md-cache"));
                self.markdown.push((u, d));
            }
            news = true;
        }
        let mut still = Vec::new();
        for (u, d) in std::mem::take(&mut self.markdown) {
            match d.done() {
                Some(Ok(file)) => {
                    let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                    if let (Some(p), Some(made)) = (&self.page, page::markdown_page(&text, &u)) {
                        p.load(made);
                    }
                    let _ = std::fs::remove_file(file);
                    news = true;
                }
                Some(Err(e)) => self.say(&format!("{}: {e}", self.w("เปิดไฟล์ไม่ได้", "Cannot open the file"))),
                None => still.push((u, d)),
            }
        }
        self.markdown = still;
        // choices made on the settings or profiles page, the new tab page and the column of the
        // browser's own pages
        let asks = self.page.as_ref().map(Page::take_asks).unwrap_or_default();
        if !asks.is_empty() && self.own_pages(&asks) {
            news = true;
        } else {
            for (k, v) in asks {
                self.settle(&k, &v);
                news = true;
            }
        }
        // the console's answer came back: drawn again
        if self.console_news.replace(false) {
            self.console_refresh();
            news = true;
        }
        // the page answered the find bar
        if let Some(w) = self.found.borrow_mut().take() {
            self.live.set_text("find_count", w);
            news = true;
        }
        // a word in the corner goes when its time is up
        if self.note.as_ref().is_some_and(|(_, until)| std::time::Instant::now() >= *until) {
            self.note = None;
            news = true;
        }
        if self.zoom_said.as_ref().is_some_and(|(_, until)| std::time::Instant::now() >= *until) {
            self.zoom_said = None;
            self.live.set_text("zoom_note", String::new());
            self.live.hidden.insert("zoom_note".into());
            news = true;
        }
        // a download's progress shows as it goes (and its end once)
        if let Some(d) = self.downloads.last() {
            let words = d.words();
            if self.live.text.get("status") != Some(&words) {
                news = true;
            }
        }
        if news {
            self.show();
        }
        news
    }
}

/// The wheel's scrolling given to the page over a few frames, as Chrome glides it: each frame the
/// part of what is left that an ease-out curve asks (most at first, settling in about 150 ms);
/// whole pixels only, the rest carried, so nothing is lost.
#[derive(Default)]
struct Glide {
    at: (i32, i32),
    left: (f32, f32),
    last: Option<std::time::Instant>,
}

impl Glide {
    /// Time over which about two thirds of a notch is given.
    const SETTLE: f32 = 0.05;

    fn add(&mut self, x: i32, y: i32, across: f32, down: f32) {
        // turning the wheel the other way stops the glide first, as Chrome does
        if self.left.1 * down < 0.0 {
            self.left.1 = 0.0;
        }
        if self.left.0 * across < 0.0 {
            self.left.0 = 0.0;
        }
        self.at = (x, y);
        self.left.0 += across;
        self.left.1 += down;
        if self.last.is_none() {
            self.last = Some(std::time::Instant::now() - std::time::Duration::from_millis(16));
        }
    }

    /// What to give the page now (across, down), if anything is left.
    fn step(&mut self) -> Option<(i32, i32, f32, f32)> {
        let last = self.last?;
        let now = std::time::Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        let part = 1.0 - (-dt / Self::SETTLE).exp();
        let take = |left: f32| -> f32 {
            let t = (left * part).trunc();
            if t == 0.0 && left.abs() >= 1.0 { left.signum() } else if left.abs() < 1.0 { 0.0 } else { t }
        };
        let (a, d) = (take(self.left.0), take(self.left.1));
        self.left.0 -= a;
        self.left.1 -= d;
        if self.left.0.abs() < 1.0 && self.left.1.abs() < 1.0 {
            self.left = (0.0, 0.0);
            self.last = None;
        } else {
            self.last = Some(now);
        }
        (a != 0.0 || d != 0.0).then_some((self.at.0, self.at.1, a, d))
    }
}

/// Bookmarks with folders (marks.rs): the bar's lists and menus, the manager page's asks, the star.
impl Browser {
    /// The list of folder `folder` (a chip of the bar's, or a row chosen in one): its bookmarks
    /// and folders in order, each folder inside opening beside its row as the pointer passes
    /// (Chrome's), then "open all". Opened from a row deeper than the side menus go, a way back up.
    fn folder_menu(&mut self, all: &[crate::marks::Mark], folder: &str) {
        use crate::marks::{get, BAR, OTHER};
        let mut items = Vec::new();
        if let Some(f) = get(all, folder).filter(|f| f.parent != BAR) {
            let up = if f.parent == OTHER { crate::marks::root_name(OTHER, self.live.english()) } else { get(all, &f.parent).map(|p| p.title.clone()).unwrap_or_default() };
            items.push(MenuItem::new(&format!("bm:folder:{}", f.parent), &format!("‹ {up}")));
            items.push(MenuItem::line());
        }
        let mut room = MENU_ROWS_ALL;
        items.extend(self.folder_rows_of(all, folder, 0, &mut room));
        self.open_menu_at(items);
    }

    /// The rows of folder `folder`'s menu: at most [`MENU_MOST`] of its own, folders inside as side
    /// menus [`SIDE_DEEPEST`] deep, and `room` rows in all (thousands of bookmarks in hundreds of
    /// folders: the menus stay small and quick to make; past it a folder's row opens its own list).
    fn folder_rows_of(&self, all: &[crate::marks::Mark], folder: &str, depth: usize, room: &mut usize) -> Vec<MenuItem> {
        let inside = crate::marks::children(all, folder);
        let mut items = Vec::new();
        for m in inside.iter().take(MENU_MOST) {
            *room = room.saturating_sub(1);
            let words = if m.title.trim().is_empty() { page::readable(&m.url) } else { m.title.clone() };
            items.push(if !m.is_folder() {
                MenuItem::new(&format!("bm:open:{}", m.id), &words).icon("bookmark")
            } else if depth < SIDE_DEEPEST && *room > 0 {
                let sub = self.folder_rows_of(all, &m.id, depth + 1, room);
                MenuItem::new("", &words).icon("folder").sub(sub)
            } else {
                MenuItem::new(&format!("bm:folder:{}", m.id), &words).icon("folder").keys("›")
            });
        }
        if inside.len() > MENU_MOST {
            items.push(MenuItem::new(&format!("bm:manager_at:{folder}"), &format!("{} ({})", self.w("ดูทั้งหมดในตัวจัดการ", "See all in the manager"), inside.len())).icon("folder"));
        }
        if inside.is_empty() {
            items.push(MenuItem::new("", self.w("(ว่าง)", "(empty)")).off(true));
        }
        let n = inside.iter().filter(|m| !m.is_folder()).count();
        if n > 0 {
            items.push(MenuItem::line());
            items.push(MenuItem::new(&format!("bm:all:{folder}:tab"), &format!("{} ({})", self.w("เปิดทั้งหมด", "Open all"), n.min(OPEN_ALL_MOST))));
            items.push(MenuItem::new(&format!("bm:all:{folder}:window"), self.w("เปิดทั้งหมดในหน้าต่างใหม่", "Open all in new window")));
            items.push(MenuItem::new(&format!("bm:all:{folder}:private"), self.w("เปิดทั้งหมดในหน้าต่างส่วนตัว", "Open all in private window")));
        }
        items
    }

    /// A menu with its top left at the place kept for it (under a chip, at a right-click).
    fn open_menu_at(&mut self, items: Vec<MenuItem>) {
        let (x, y) = self.bm_menu_at;
        let mut m = Menu::new(items, x + 300, y);
        m.width = 300;
        self.live.menu = Some(m);
    }

    /// The bar's right-click menu: for bookmark or folder `id`, or for the bar itself (None).
    fn bar_menu(&mut self, id: Option<&str>) {
        let all = crate::marks::load();
        let m = id.and_then(|i| crate::marks::get(&all, i)).cloned();
        let mut items = Vec::new();
        let into = match &m {
            Some(m) if m.is_folder() => {
                let id = &m.id;
                items.push(MenuItem::new(&format!("bm:all:{id}:tab"), self.w("เปิดทั้งหมด", "Open all")));
                items.push(MenuItem::new(&format!("bm:all:{id}:window"), self.w("เปิดทั้งหมดในหน้าต่างใหม่", "Open all in new window")));
                items.push(MenuItem::new(&format!("bm:all:{id}:private"), self.w("เปิดทั้งหมดในหน้าต่างส่วนตัว", "Open all in private window")));
                items.push(MenuItem::line());
                items.push(MenuItem::new(&format!("bm:edit:{id}"), self.w("เปลี่ยนชื่อ…", "Rename…")).icon("edit"));
                items.push(MenuItem::new(&format!("bm:delete:{id}"), self.w("ลบ", "Delete")).icon("delete"));
                items.push(MenuItem::new(&format!("bm:moveask:{id}"), self.w("ย้ายไปที่…", "Move to…")).icon("folder"));
                id.clone()
            }
            Some(m) => {
                let id = &m.id;
                items.push(MenuItem::new(&format!("bm:open:{id}"), self.w("เปิด", "Open")));
                items.push(MenuItem::new(&format!("bm:tab:{id}"), self.w("เปิดในแท็บใหม่", "Open in new tab")));
                items.push(MenuItem::new(&format!("bm:window:{id}"), self.w("เปิดในหน้าต่างใหม่", "Open in new window")).icon("window"));
                items.push(MenuItem::new(&format!("bm:private:{id}"), self.w("เปิดในหน้าต่างส่วนตัว", "Open in private window")));
                items.push(MenuItem::line());
                items.push(MenuItem::new(&format!("bm:edit:{id}"), self.w("แก้ไข…", "Edit…")).icon("edit"));
                items.push(MenuItem::new(&format!("bm:delete:{id}"), self.w("ลบ", "Delete")).icon("delete"));
                items.push(MenuItem::new(&format!("bm:moveask:{id}"), self.w("ย้ายไปที่…", "Move to…")).icon("folder"));
                m.parent.clone()
            }
            None => crate::marks::BAR.to_string(),
        };
        if !items.is_empty() {
            items.push(MenuItem::line());
        }
        items.push(MenuItem::new(&format!("bm:addpage:{into}"), self.w("เพิ่มหน้านี้…", "Add page…")).icon("bookmark"));
        items.push(MenuItem::new(&format!("bm:newfolder:{into}"), self.w("เพิ่มโฟลเดอร์…", "Add folder…")).icon("folder"));
        items.push(MenuItem::line());
        items.push(MenuItem::new("bm:manager", self.w("ตัวจัดการที่คั่นหน้า", "Bookmark manager")).keys("Ctrl+Shift+O"));
        let mut bar = MenuItem::new("bm:bar", self.w("แสดงแถบที่คั่นหน้า", "Show bookmarks bar")).keys("Ctrl+Shift+B");
        bar.checked = places::setting("bookmarks_bar").as_deref() != Some("0") && places::setting("bookmarks_bar").as_deref() != Some("focus");
        items.push(bar);
        self.open_menu_at(items);
    }

    /// Where bookmark or folder `id` may go: every folder (never itself or one inside it), its own
    /// ticked; `head`: rows before them (the star's list).
    fn folder_rows(&self, all: &[crate::marks::Mark], id: &str) -> Vec<MenuItem> {
        let en = self.live.english();
        let parent = crate::marks::get(all, id).map(|m| m.parent.clone()).unwrap_or_default();
        crate::marks::folders(all)
            .into_iter()
            .filter(|(f, _, _)| f.is_empty() || f == crate::marks::OTHER || !crate::marks::within(all, f, id))
            .take(MENU_MOST)
            .map(|(f, depth, name)| {
                let name = if depth == 0 { crate::marks::root_name(&f, en) } else { name };
                let mut row = MenuItem::new(&format!("bm:moveto:{id}:{f}"), &format!("{}{name}", "    ".repeat(depth))).icon(if depth == 0 { "bookmark" } else { "folder" });
                row.checked = f == parent;
                row
            })
            .collect()
    }

    /// The star's list (Chrome's "Bookmark added"): which folder, edit, take away.
    fn star_menu(&mut self, all: &[crate::marks::Mark], id: &str, added: bool) {
        let Some(m) = crate::marks::get(all, id).cloned() else { return };
        let mut items = vec![MenuItem { heading: true, ..MenuItem::new("", if added { self.w("คั่นหน้าแล้ว · เลือกโฟลเดอร์", "Bookmark added · choose its folder") } else { self.w("ที่คั่นหน้า · โฟลเดอร์", "Bookmark · folder") }) }];
        items.extend(self.folder_rows(all, id));
        items.push(MenuItem::line());
        items.push(MenuItem::new(&format!("bm:edit:{id}"), self.w("แก้ไขชื่อและที่อยู่…", "Edit name and URL…")).icon("edit"));
        items.push(MenuItem::new(&format!("bm:delete:{id}"), self.w("ลบที่คั่นหน้านี้", "Remove this bookmark")).icon("delete"));
        items.push(MenuItem::new("bm:manager", self.w("ตัวจัดการที่คั่นหน้า", "Bookmark manager")));
        let _ = m;
        let r = self.form().rect(self.area, "bookmark").unwrap_or(Rect::new(self.area.w - 80, 42, 30, 30));
        let mut menu = Menu::new(items, r.x + r.w, r.y + r.h + 4);
        menu.width = 320;
        self.live.menu = Some(menu);
    }

    /// Bookmarks of folder `folder` opened: in tabs here, or in a new (private) window.
    fn bm_open_all(&mut self, all: &[crate::marks::Mark], folder: &str, how: &str) {
        let urls: Vec<String> = crate::marks::children(all, folder).into_iter().filter(|m| !m.is_folder()).map(|m| m.url.clone()).take(OPEN_ALL_MOST).collect();
        if urls.is_empty() {
            return;
        }
        match how {
            "window" | "private" => self.open_window_with(&urls, how == "private"),
            _ => {
                for u in &urls {
                    self.open_tab(u);
                }
            }
        }
    }

    /// A new window of its own with these addresses in tabs (private: keeping nothing).
    fn open_window_with(&mut self, urls: &[String], private: bool) {
        let Ok(exe) = std::env::current_exe() else { return };
        let mut c = std::process::Command::new(exe);
        if private {
            c.arg("--private");
        }
        c.args(urls);
        if let Err(e) = c.spawn() {
            self.say(&format!("{}: {e}", self.w("เปิดหน้าต่างใหม่ไม่ได้", "Cannot open a new window")));
        }
    }

    /// Kept, the bar drawn again and the manager page (if open) written again.
    fn bm_keep(&mut self, all: &[crate::marks::Mark]) {
        if let Err(e) = crate::marks::save(all) {
            return self.say(&format!("{}: {e}", self.w("บันทึกที่คั่นหน้าไม่ได้", "Cannot save bookmarks")));
        }
        self.bar_refresh();
        self.bm_page_again(None, None);
    }

    /// A change kept with the way back to before it (`words`: what was done, for the undo).
    fn bm_changed(&mut self, before: Vec<crate::marks::Mark>, words: String, all: &[crate::marks::Mark]) {
        self.bm_undo = Some((before, words));
        self.bm_keep(all);
    }

    /// The manager page as it is now.
    /// `fresh`: right after a change (its undo offered).
    fn bm_html(&self, folder: &str, edit: Option<&str>, adding: Option<&str>, fresh: bool) -> String {
        let undo = self.bm_undo.as_ref().filter(|_| fresh).map(|u| u.1.as_str()).unwrap_or("");
        places::manager_page(self.live.english(), &crate::marks::load(), folder, edit, adding, undo)
    }

    /// The manager page written again as it is now, and the tabs showing it reloaded.
    fn bm_page_again(&mut self, edit: Option<&str>, adding: Option<&str>) {
        let html = self.bm_html(&self.bm_folder, edit, adding, edit.is_none() && adding.is_none());
        if places::write_page("bookmarks", &html).is_ok() {
            if let Some(p) = &self.page {
                p.reload_where(|u| own_page_name(u).as_deref() == Some("bookmarks"));
            }
        }
    }

    /// The manager page shown with `edit` open, or the form `adding` in folder `folder`.
    fn bm_manager(&mut self, folder: &str, edit: Option<&str>, adding: Option<&str>) {
        self.bm_folder = folder.to_string();
        let html = self.bm_html(folder, edit, adding, false);
        // the folder in the address too, so the page shows it (it keeps its folder there)
        match (places::write_page("bookmarks", &html), &self.page) {
            (Ok(mut u), Some(p)) => {
                u.set_fragment(Some(if folder.is_empty() { "bar" } else { folder }));
                p.load(u);
            }
            (Err(e), _) => self.say(&format!("{}: {e}", self.w("เปิดหน้านี้ไม่ได้", "Cannot open this page"))),
            _ => {}
        }
    }

    /// A row of a bookmark menu chosen (`bm:` taken off): what it says.
    fn bm_menu_chosen(&mut self, what: &str) {
        let mut all = crate::marks::load();
        let parts: Vec<&str> = what.splitn(3, ':').collect();
        let (act, id) = (parts[0], parts.get(1).copied().unwrap_or(""));
        let url_of = |all: &[crate::marks::Mark]| crate::marks::get(all, id).filter(|m| !m.is_folder()).map(|m| m.url.clone());
        match act {
            "open" => {
                if let (Some(u), Some(p)) = (url_of(&all).and_then(|u| page::address(&u)), &self.page) {
                    p.load(u);
                    self.live.focus = None;
                }
            }
            "tab" => {
                if let Some(u) = url_of(&all) {
                    self.open_tab(&u);
                }
            }
            "window" | "private" => {
                if let Some(u) = url_of(&all) {
                    self.open_window_with(&[u], act == "private");
                }
            }
            "folder" => self.folder_menu(&all, id),
            "all" => self.bm_open_all(&all, id, parts.get(2).copied().unwrap_or("tab")),
            "edit" => {
                let folder = crate::marks::get(&all, id).map(|m| m.parent.clone()).unwrap_or_default();
                self.bm_manager(&folder, Some(id), None);
            }
            "delete" => {
                let before = all.clone();
                let name = crate::marks::get(&all, id).map(|m| m.title.clone()).unwrap_or_default();
                let gone = crate::marks::remove(&mut all, id);
                self.bm_changed(before, format!("{} \"{name}\"", self.w("ลบ", "Deleted")), &all);
                if gone > 1 {
                    self.say(&format!("{} {gone} {}", self.w("ลบแล้ว", "Deleted"), self.w("รายการ", "items")));
                }
            }
            "moveask" => {
                let mut items = vec![MenuItem { heading: true, ..MenuItem::new("", self.w("ย้ายไปที่", "Move to")) }];
                items.extend(self.folder_rows(&all, id));
                self.open_menu_at(items);
            }
            "moveto" => {
                let to = parts.get(2).copied().unwrap_or("");
                let before = all.clone();
                if crate::marks::move_to(&mut all, id, to, usize::MAX) {
                    let words = self.w("ย้ายแล้ว", "Moved").to_string();
                    self.bm_changed(before, words, &all);
                }
            }
            "addpage" => {
                let Some(p) = &self.page else { return };
                let (url, title) = (p.url(), p.title());
                if !places::worth_keeping(&url) {
                    return self.say(self.w("หน้านี้คั่นไม่ได้", "This page cannot be bookmarked"));
                }
                let before = all.clone();
                let new = crate::marks::add(&mut all, id, &url, &title);
                let words = self.w("เพิ่มที่คั่นหน้าแล้ว", "Bookmark added").to_string();
                self.bm_changed(before, words, &all);
                self.star_menu(&crate::marks::load(), &new, true);
            }
            "newfolder" => self.bm_manager(id, None, Some("folder")),
            "manager" => self.bm_manager(&self.bm_folder.clone(), None, None),
            "manager_at" => self.bm_manager(id, None, None),
            "bar" => self.choose("show_bookmarks_bar"),
            _ => {}
        }
    }

    /// What the manager page asks (`page-nav.html?bm=...`).
    fn bm_asked(&mut self, what: &str, asks: &[(String, String)]) {
        let get = |k: &str| asks.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
        use crate::marks;
        let mut all = marks::load();
        let before = all.clone();
        let id = get("id").unwrap_or("");
        let name = marks::get(&all, id).map(|m| m.title.clone()).unwrap_or_default();
        if what == "undo" {
            if let Some((was, _)) = self.bm_undo.take() {
                self.bm_keep(&was);
            }
            return;
        }
        let folder_ok = |all: &[marks::Mark], f: &str| f == marks::BAR || f == marks::OTHER || marks::get(all, f).is_some_and(|m| m.is_folder());
        match what {
            "new" => {
                let parent = get("parent").filter(|p| folder_ok(&all, p)).unwrap_or(marks::BAR).to_string();
                let Some(u) = get("url").and_then(page::address) else {
                    return self.say(self.w("ที่อยู่นี้ใช้ไม่ได้", "That URL cannot be used"));
                };
                let title = get("title").map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| page::readable(u.as_str()));
                marks::add(&mut all, &parent, u.as_str(), &title);
                self.bm_folder = parent;
            }
            "folder" => {
                let parent = get("parent").filter(|p| folder_ok(&all, p)).unwrap_or(marks::BAR).to_string();
                marks::add_folder(&mut all, &parent, get("name").unwrap_or(""));
                self.bm_folder = parent;
            }
            "edit" => {
                let url = get("url").filter(|u| !u.trim().is_empty()).and_then(page::address).map(|u| u.to_string());
                if marks::get(&all, id).is_some_and(|m| !m.is_folder()) && url.is_none() {
                    return self.say(self.w("ที่อยู่นี้ใช้ไม่ได้", "That URL cannot be used"));
                }
                marks::edit(&mut all, id, get("title").unwrap_or(""), url.as_deref());
            }
            "delete" => {
                marks::remove(&mut all, id);
            }
            "move" => {
                let to = get("to").unwrap_or("");
                let at = get("at").and_then(|a| a.parse().ok()).unwrap_or(usize::MAX);
                if !marks::move_to(&mut all, id, to, at) {
                    return self.say(self.w("ย้ายไปที่นั่นไม่ได้", "It cannot go there"));
                }
            }
            "open" | "open_all" => {
                let how = get("how").unwrap_or("tab");
                if what == "open_all" {
                    return self.bm_open_all(&all, id, how);
                }
                let Some(u) = marks::get(&all, id).filter(|m| !m.is_folder()).map(|m| m.url.clone()) else { return };
                match how {
                    "here" => {
                        if let (Some(p), Some(u)) = (&self.page, page::address(&u)) {
                            p.load(u);
                        }
                    }
                    "window" | "private" => self.open_window_with(&[u], how == "private"),
                    _ => self.open_tab(&u),
                }
                return;
            }
            "import" => {
                self.bm_folder = get("folder").unwrap_or("").to_string();
                return self.bm_import();
            }
            _ => return,
        }
        let words = match what {
            "new" => self.w("เพิ่มที่คั่นหน้าแล้ว", "Bookmark added").to_string(),
            "folder" => self.w("เพิ่มโฟลเดอร์แล้ว", "Folder added").to_string(),
            "edit" => self.w("แก้ไขแล้ว", "Edited").to_string(),
            "delete" => format!("{} \"{name}\"", self.w("ลบ", "Deleted")),
            _ => self.w("ย้ายแล้ว", "Moved").to_string(),
        };
        self.bm_changed(before, words, &all);
    }

    /// Chrome's bookmarks brought over with their folders, each address once.
    fn bm_import(&mut self) {
        let mut all = crate::marks::load();
        let before = all.clone();
        let mut n = 0;
        for f in crate::marks::chrome_files() {
            if let Ok(json) = std::fs::read_to_string(&f) {
                n += crate::marks::import_chrome(&mut all, &json);
            }
        }
        if places::setting("bookmarks_bar").is_none() {
            let _ = places::set_setting("bookmarks_bar", "1");
        }
        let words = format!("{} {n}", self.w("นำเข้าที่คั่นหน้าจาก Chrome แล้ว:", "Bookmarks brought from Chrome:"));
        self.bm_changed(before, words.clone(), &all);
        self.say(&words);
    }
}

/// A bookmark menu shows at most this many rows (thousands in a folder: the rest in the manager).
const MENU_MOST: usize = 40;
/// The rows of a folder's menu and the side menus in it, in all.
const MENU_ROWS_ALL: usize = 400;
/// How deep side menus go inside a folder's menu (deeper: a folder's row opens its own list).
const SIDE_DEEPEST: usize = 6;
/// "Open all" opens at most this many tabs at once.
const OPEN_ALL_MOST: usize = 50;

#[cfg(test)]
mod zoom_wheel_tests {
    use super::zoom_steps;

    #[test]
    fn ctrl_with_the_wheel_zooms_a_step_a_notch() {
        let mut t = 0.0;
        assert_eq!(zoom_steps(&mut t, -48.0), 1, "a notch away: in");
        assert_eq!(zoom_steps(&mut t, 48.0), -1, "a notch back: out");
        assert_eq!(zoom_steps(&mut t, -144.0), 3, "three notches at once");
        // a touchpad's pinch: many small turns make a step only when they add up to a notch
        let mut t = 0.0;
        let steps: i32 = (0..24).map(|_| zoom_steps(&mut t, -6.0)).sum();
        assert_eq!(steps, 3, "144 in small turns");
        // turned the other way, what was kept is forgotten
        let mut t = 0.0;
        assert_eq!(zoom_steps(&mut t, -40.0), 0);
        assert_eq!(zoom_steps(&mut t, 40.0), 0);
        assert_eq!(zoom_steps(&mut t, 8.0), -1, "40 + 8 out is a notch out");
        // flung, or nonsense
        let mut t = 0.0;
        assert_eq!(zoom_steps(&mut t, -48_000.0), 8);
        assert_eq!(zoom_steps(&mut t, f32::NAN), 0);
        assert_eq!(zoom_steps(&mut t, 0.0), 0);
    }
}

#[cfg(test)]
mod glide_tests {
    use super::Glide;

    #[test]
    fn a_notch_is_given_whole_over_a_few_frames() {
        let mut g = Glide::default();
        g.add(10, 20, 0.0, 100.0);
        let (mut given, mut frames) = (0.0, 0);
        while let Some((_, _, _, d)) = g.step() {
            given += d;
            frames += 1;
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        assert_eq!(given, 100.0, "every pixel given");
        assert!((4..40).contains(&frames), "over a few frames, not at once: {frames}");
        g.add(0, 0, 0.0, 100.0);
        g.step();
        g.add(0, 0, 0.0, -30.0);
        let back: f32 = std::iter::from_fn(|| g.step().map(|s| s.3)).sum();
        assert_eq!(back, -30.0, "turned back: what was left of the first dropped");
    }
}

impl Browser {
    /// PHAI_AUTOSCROLL=SECONDS: a test in the real window. After the page has had 6 seconds to
    /// load, a wheel notch every 100 ms for SECONDS, then the frames' timing printed and the
    /// window closed.
    fn autoscroll(&mut self) -> bool {
        thread_local! {
            static STARTED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
            static NOTCHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
            static SHOT_TAKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        let Some(secs) = std::env::var("PHAI_AUTOSCROLL").ok().and_then(|s| s.parse::<f32>().ok()) else { return false };
        // PHAI_SHOT=FILE.png (with PHAI_AUTOSCROLL=0): clicks first (PHAI_CLICKS="x,y x,y", the
        // form's units), then the window as the graphics card shows it saved
        let shot = std::env::var("PHAI_SHOT").ok();
        let started = STARTED.with(|s| *s.get().get_or_insert_with(std::time::Instant::now));
        STARTED.with(|s| s.set(Some(started)));
        let t = started.elapsed().as_secs_f32() - 6.0;
        if t < 0.0 {
            let _ = page::TIMES.take();
            return false;
        }
        let r = self.page_rect();
        if let Some(shot) = shot.as_ref().filter(|_| secs <= 0.0) {
            let step = NOTCHES.with(|n| n.get());
            if step == 0 {
                for xy in std::env::var("PHAI_CLICKS").unwrap_or_default().split_whitespace() {
                    if let Some((x, y)) = xy.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                        phai_ui::drawn::click(self, x, y);
                    }
                }
                NOTCHES.with(|n| n.set(1));
            } else if step == 1 && t > 1.5 {
                if let Some(g) = self.page.as_ref().and_then(|p| p.gpu.as_ref()) {
                    *g.shot.borrow_mut() = Some(shot.clone().into());
                }
                NOTCHES.with(|n| n.set(2));
            } else if step == 2 && t > 9.0 {
                self.orders.push(Order::Close);
                NOTCHES.with(|n| n.set(3));
            }
            return true;
        }
        if t < secs {
            // PHAI_SHOT with scrolling: the window half a second before the end, mid-scroll
            // (with WebRender's profiler over it: PHAI_WR_PROFILER)
            if let (Some(shot), Some(g)) = (shot.as_ref().filter(|_| t > secs - 0.5), self.page.as_ref().and_then(|p| p.gpu.as_ref())) {
                if !SHOT_TAKEN.with(|s| s.replace(true)) {
                    *g.shot.borrow_mut() = Some(shot.into());
                }
            }
            let due = (t / 0.1) as u32;
            if NOTCHES.with(|n| n.get()) < due {
                NOTCHES.with(|n| n.set(due));
                phai_ui::drawn::Program::pointer(self, phai_ui::drawn::Pointer::Wheel(r.x + r.w / 2, r.y + r.h / 2, 0.0, 48.0));
            }
        } else if !self.orders.iter().any(|o| matches!(o, Order::Close)) {
            let (frames, paint, read) = page::TIMES.take();
            // PHAI_SHOT with scrolling: the window as it is at the end (WebRender's profiler
            // with PHAI_WR_PROFILER)
            println!("phai-browser autoscroll: {frames} page frames in {secs} s ({:.0} a second), each {paint:.1} ms Servo drawing, {read:.1} ms reading back or (graphics card) laying down and presenting; drawn by the graphics card in the window: {}", frames as f32 / secs, self.page.as_ref().is_some_and(|p| p.gpu.is_some()));
            self.orders.push(Order::Close);
        }
        false
    }
}

/// What waits for the window to open (Browser::later).
enum Later {
    Tab(String),
    Profiles,
}

/// The name of one of the browser's own pages (`page-NAME.html` in its folder), if `url` is one.
fn own_page_name(url: &str) -> Option<String> {
    let file = url::Url::parse(url).ok()?.to_file_path().ok()?;
    if file.parent()? != places::folder().as_path() {
        return None;
    }
    let name = file.file_name()?.to_string_lossy().into_owned();
    Some(name.strip_prefix("page-")?.strip_suffix(".html")?.to_string())
}

/// The scrollbars of the page, of the boxes in it that scroll (`overflow: auto`, `scroll`) and of
/// its iframes' documents. Servo's layout draws them (as Chrome's on Windows 11, or as the page
/// asks: `scrollbar-color`, `scrollbar-width`, `::-webkit-scrollbar`) in each box's own paint
/// order and coordinates, so what is placed over a box covers its bar and a turned box has its
/// bars turned; Servo's painter moves their thumbs as they scroll. The browser handles the
/// pointer on them: which bar is on top under it comes from Servo (`WebView::scrollbar_at`),
/// where on the bar from the bar's shape in its box's coordinates (`ScrollBox::bars`,
/// `to_viewport`). The thumb drags; a click on the track pages; an arrow scrolls a line, again
/// and again while held. A bar is lit (`WebView::light_scrollbar`: wider, with its track and
/// arrows) while the pointer is on it, or on its thumb for a page's own `::-webkit-scrollbar`,
/// or holds its thumb. The scrolling goes straight to Servo's painter
/// (`WebView::scroll_box_by`), not through the page as a wheel would.
///
/// A scroller: its document (a WebRender pipeline id) and its id in that document's scroll tree
/// (0: the document's viewport).
type Scroller = ((u32, u32), u64);

/// A 2D transform, x' = a x + c y + e, y' = b x + d y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Affine([f32; 6]);

impl Affine {
    fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
    /// The transform back (`None` when it flattens everything, as `scale(0)`).
    fn inverse(&self) -> Option<Affine> {
        let [a, b, c, d, e, f] = self.0;
        let det = a * d - b * c;
        if !det.is_finite() || det.abs() < 1.0e-9 {
            return None;
        }
        let (ia, ib, ic, id) = (d / det, -b / det, -c / det, a / det);
        Some(Affine([ia, ib, ic, id, -(ia * e + ic * f), -(ib * e + id * f)]))
    }
}

struct Bar {
    at: Scroller,
    vertical: bool,
    /// As layout drew it, in its box's coordinates (CSS pixels)
    shape: servo::ScrollbarShape,
    /// From the window to its box's coordinates
    from_window: Affine,
    /// How its page or box wants it drawn
    look: servo::ScrollbarLook,
    /// Its box's scroll state along it: offset, lowest and highest offset, scrolling area
    offset: f32,
    range: (f32, f32),
    area: f32,
}

/// What an arrow scrolls at a time, in CSS pixels (Chrome's 40).
const BAR_LINE: f32 = 40.0;

impl Bar {
    /// Along the bar, in its box's coordinates, from the window's (x, y).
    fn along(&self, x: i32, y: i32) -> f32 {
        let (lx, ly) = self.from_window.apply(x as f32 + 0.5, y as f32 + 0.5);
        if self.vertical { ly } else { lx }
    }
    /// Where its track starts and ends along it.
    fn ends(&self) -> (f32, f32) {
        let [x, y, w, h] = self.shape.track;
        if self.vertical { (y, y + h) } else { (x, x + w) }
    }
    /// Where its thumb starts along it, its box scrolled to `offset`.
    fn thumb_at(&self, offset: f32) -> f32 {
        let (low, high) = self.range;
        let fraction = if high > low { ((offset - low) / (high - low)).clamp(0.0, 1.0) } else { 0.0 };
        self.ends().0 + self.shape.arrow + self.shape.room * fraction
    }
    fn on_thumb(&self, x: i32, y: i32) -> bool {
        let start = self.thumb_at(self.offset);
        (start..start + self.shape.thumb).contains(&self.along(x, y))
    }
    /// On an arrow: true for the one at the start.
    fn on_arrow(&self, x: i32, y: i32) -> Option<bool> {
        if self.shape.arrow <= 0.0 {
            return None;
        }
        let a = self.along(x, y);
        let (start, end) = self.ends();
        if a < start + self.shape.arrow {
            Some(true)
        } else if a >= end - self.shape.arrow {
            Some(false)
        } else {
            None
        }
    }
    /// Its box's scrollport along it: what a page up or down goes by.
    fn page(&self) -> f32 {
        (self.area - (self.range.1 - self.range.0)).max(0.0)
    }
    /// Lit while the pointer is on it: a page's own ::-webkit-scrollbar only on its thumb, as
    /// Chrome takes its :hover.
    fn lit_by(&self, x: i32, y: i32) -> bool {
        self.look.thickness.is_none() || self.on_thumb(x, y)
    }
}

impl Browser {
    /// The bar of a scroller, as Servo tells it now (asked only when the pointer is on a bar:
    /// a page may have thousands of boxes).
    fn bar(&self, at: Scroller, vertical: bool) -> Option<Bar> {
        let r = self.page_rect();
        let p = self.page.as_ref()?;
        let zoom = p.zoom();
        let boxes = p.scroll_boxes();
        let b = boxes.iter().find(|b| b.frame == at.0 && b.id == at.1)?;
        let i = vertical as usize;
        let shape = b.bars[i]?;
        // its box's coordinates to the page's viewport (its transform), then to the window
        let [a, bb, c, d, e, f] = b.to_viewport;
        let to_window = Affine([a * zoom, bb * zoom, c * zoom, d * zoom, e * zoom + r.x as f32, f * zoom + r.y as f32]);
        Some(Bar {
            at,
            vertical,
            shape,
            from_window: to_window.inverse()?,
            look: b.look,
            offset: b.offset[i],
            range: (b.range[i][0], b.range[i][1]),
            area: b.area[i],
        })
    }

    /// The bar on top under the window's (x, y), as Servo finds it.
    fn bar_under(&self, x: i32, y: i32) -> Option<Bar> {
        let p = self.page.as_ref()?;
        let (dx, dy) = self.on_page(x, y)?;
        let (frame, id, vertical) = p.scrollbar_at(dx, dy)?;
        self.bar((frame, id), vertical)
    }

    /// Lights a bar, or none, when that changes.
    fn light(&mut self, bar: Option<(Scroller, bool)>) {
        if bar == self.scroll_lit {
            return;
        }
        self.scroll_lit = bar;
        if let Some(p) = &self.page {
            p.light_scrollbar(bar.map(|((frame, id), vertical)| (frame, id, vertical)));
        }
    }

    /// The pointer on a scrollbar: taken (true) while it is over one or drags a thumb.
    fn scrollbar_pointer(&mut self, ev: &Pointer) -> bool {
        match *ev {
            Pointer::Move(x, y) => {
                if let Some((at, vertical, from, from_offset, asked)) = self.scroll_drag {
                    if let Some(bar) = self.bar(at, vertical) {
                        // measured from what was asked last, not from the offset seen, which comes a
                        // frame or two later: else each move asks again for what is on its way
                        let (low, high) = bar.range;
                        let room = bar.shape.room.max(1.0);
                        let want = (from_offset + (bar.along(x, y) - from) * (high - low) / room).clamp(low, high.max(low));
                        self.scroll_page_by(at, vertical, want - asked);
                        self.scroll_drag = Some((at, vertical, from, from_offset, want));
                    }
                    return true;
                }
                let under = self.bar_under(x, y);
                let lit = under.as_ref().filter(|b| b.lit_by(x, y)).map(|b| (b.at, b.vertical));
                self.light(lit);
                under.is_some()
            }
            Pointer::Down(x, y, _) => {
                let Some(bar) = self.bar_under(x, y) else { return false };
                let (at, vertical) = (bar.at, bar.vertical);
                if let Some(start) = bar.on_arrow(x, y) {
                    let step = if start { -BAR_LINE } else { BAR_LINE };
                    self.scroll_page_by(at, vertical, step);
                    // held, it goes on after a moment, as Windows' arrows do
                    self.scroll_hold = Some((at, vertical, step, std::time::Instant::now() + std::time::Duration::from_millis(400)));
                } else if bar.on_thumb(x, y) {
                    self.scroll_drag = Some((at, vertical, bar.along(x, y), bar.offset, bar.offset));
                    self.light(Some((at, vertical)));
                } else {
                    // a click on the track: a page up or down, as Chrome does
                    let page = bar.page() * 0.875;
                    let before = bar.along(x, y) < bar.thumb_at(bar.offset);
                    self.scroll_page_by(at, vertical, if before { -page } else { page });
                }
                true
            }
            Pointer::Up(x, y, ..) if self.scroll_drag.is_some() || self.scroll_hold.is_some() => {
                self.scroll_drag = None;
                self.scroll_hold = None;
                // lit still only if the pointer is on it
                let lit = self.bar_under(x, y).filter(|b| b.lit_by(x, y)).map(|b| (b.at, b.vertical));
                self.light(lit);
                true
            }
            _ => false,
        }
    }

    /// An arrow held: its scrolling again every 50 ms. True when it scrolled.
    fn scrollbar_held(&mut self) -> bool {
        let Some((at, vertical, step, next)) = self.scroll_hold else { return false };
        let now = std::time::Instant::now();
        if now < next {
            return false;
        }
        self.scroll_page_by(at, vertical, step);
        self.scroll_hold = Some((at, vertical, step, now + std::time::Duration::from_millis(50)));
        true
    }

    /// Scrolls the page or a box in it by `css` pixels (positive further down or right),
    /// straight in the painter.
    fn scroll_page_by(&mut self, at: Scroller, vertical: bool, css: f32) {
        if css.abs() < 0.01 {
            return;
        }
        let Some(p) = &self.page else { return };
        let (frame, id) = at;
        if vertical { p.scroll_box_by(frame, id, 0.0, css) } else { p.scroll_box_by(frame, id, css, 0.0) }
    }
}

/// Zoom steps for Ctrl with the wheel turned `down` pixels (48 a notch; negative, away from the
/// person, zooms in): a step each whole notch, the rest kept in `turned` for the next turns (a
/// touchpad's pinch sends many small ones), forgotten when turned the other way; at most 8 steps
/// at once however far it is flung.
fn zoom_steps(turned: &mut f32, down: f32) -> i32 {
    if !down.is_finite() || down == 0.0 {
        return 0;
    }
    if *turned != 0.0 && turned.signum() != down.signum() {
        *turned = 0.0;
    }
    *turned += down;
    let steps = (*turned / 48.0).trunc();
    *turned -= steps * 48.0;
    // up the page (negative) zooms in: positive steps in
    (-steps as i32).clamp(-8, 8)
}

/// Is Ctrl held down now?
fn ctrl_held() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetKeyState(key: i32) -> i16;
        }
        // VK_CONTROL
        // or two fingers pinching on a touch screen (phai-app holds Ctrl for them)
        phai_ui::drawn::mods().1 || unsafe { GetKeyState(0x11) < 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The bookmarks bar's height (Chrome's).
const BAR_H: f32 = 31.0;
/// How long it takes to slide out or back, in seconds.
const BAR_SLIDE: f32 = 0.2;
/// The pointer rests this long on the address box before the bar comes (passing by: nothing),
/// and is gone this long before it goes back.
const BAR_HOVER: f32 = 0.12;
const BAR_LEAVE: f32 = 0.35;

/// A line of the wheel's scrolling, in the screen's own units (Chrome's: 100 a notch of 3 lines).
const LINE_PX: f32 = 100.0 / 3.0;

/// How many lines a wheel notch scrolls, down and across, as Windows is set (Mouse settings);
/// 0 for a page at a time. Elsewhere Windows' default, 3.
fn wheel_lines() -> (f32, f32) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, out: *mut u32, ini: u32) -> i32;
        }
        // SPI_GETWHEELSCROLLLINES, SPI_GETWHEELSCROLLCHARS; WHEEL_PAGESCROLL is u32::MAX
        let get = |action: u32| {
            let mut n = 3u32;
            let ok = unsafe { SystemParametersInfoW(action, 0, &mut n, 0) } != 0;
            match (ok, n) {
                (false, _) => 3.0,
                (true, u32::MAX) => 0.0,
                (true, n) => n as f32,
            }
        };
        (get(0x68), get(0x6C))
    }
    #[cfg(not(windows))]
    {
        (3.0, 3.0)
    }
}

/// How many dropped files open at once (a thousand chosen in File Explorer is not a thousand tabs).
const DROPPED_KEPT: usize = 20;

/// How many closed tabs Ctrl+Shift+T can bring back (Chrome keeps 25).
const CLOSED_KEPT: usize = 25;

/// `u` kept as the last closed, the oldest let go past CLOSED_KEPT.
fn remember_closed(closed: &mut Vec<String>, u: String) {
    closed.push(u);
    if closed.len() > CLOSED_KEPT {
        let extra = closed.len() - CLOSED_KEPT;
        closed.drain(..extra);
    }
}

/// The tab after `i` of `n` (before it when `back`), round.
fn tab_after(i: usize, n: usize, back: bool) -> usize {
    if n == 0 {
        return 0;
    }
    if back { (i + n - 1) % n } else { (i + 1) % n }
}

/// Ctrl+1 to Ctrl+8: that tab if there is one; Ctrl+9 the last.
fn tab_numbered(d: char, n: usize) -> Option<usize> {
    let k = d.to_digit(10)? as usize;
    match k {
        9 if n > 0 => Some(n - 1),
        1..=8 if k <= n => Some(k - 1),
        _ => None,
    }
}

#[cfg(test)]
mod tab_key_tests {
    use super::{remember_closed, tab_after, tab_numbered, CLOSED_KEPT};

    #[test]
    fn ctrl_tab_goes_round() {
        assert_eq!(tab_after(0, 3, false), 1);
        assert_eq!(tab_after(2, 3, false), 0);
        assert_eq!(tab_after(0, 3, true), 2);
        assert_eq!(tab_after(0, 1, false), 0);
        assert_eq!(tab_after(0, 0, true), 0);
    }

    #[test]
    fn ctrl_digits_as_chrome() {
        assert_eq!(tab_numbered('1', 3), Some(0));
        assert_eq!(tab_numbered('3', 3), Some(2));
        assert_eq!(tab_numbered('4', 3), None);
        assert_eq!(tab_numbered('9', 3), Some(2));
        assert_eq!(tab_numbered('9', 12), Some(11));
        assert_eq!(tab_numbered('8', 12), Some(7));
    }

    #[test]
    fn closed_tabs_kept_bounded() {
        let mut c = Vec::new();
        for i in 0..1000 {
            remember_closed(&mut c, format!("https://a.test/{i}"));
        }
        assert_eq!(c.len(), CLOSED_KEPT);
        assert_eq!(c.last().unwrap(), "https://a.test/999");
        assert_eq!(c[0], format!("https://a.test/{}", 1000 - CLOSED_KEPT));
    }
}
