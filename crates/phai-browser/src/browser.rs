//! Browser: what its controls do. Phai Studio made this file once; it is yours.
//! The form itself is in browser_ui.rs, which Phai Studio writes from browser.phf; the page in
//! the panel "page" is Servo's pixels (page.rs).

use crate::browser_ui::{clicked, menu_main_for, BrowserEvents, ENGLISH, FORM};
use crate::page::{self, Page};
use crate::places;
use phai_app::{Key, Order, Pointer, Program};
use phai_surface::{Control, Cursor, Edit, Form, Live, Menu, Painter, Rect, TabHit, Tabs, Theme};

/// The page sizes the zoom steps through, as Chrome's (1 is 100 %).
const ZOOMS: [f32; 15] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

pub struct Browser {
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
    /// A short word for the person (a bookmark kept), shown in the corner until then.
    note: Option<(String, std::time::Instant)>,
}

impl Browser {
    /// The window, opening `url`.
    pub fn open(url: &str) -> Browser {
        Browser::open_as(url, false)
    }

    /// The window, opening `url`; `private`: a private window (no history kept).
    pub fn open_as(url: &str, private: bool) -> Browser {
        let mut b = Browser { live: Live::default(), page: None, trouble: String::new(), area: Rect::new(0, 0, FORM.size[0], FORM.size[1]), kept: String::new(), downloads: Vec::new(), private, orders: Vec::new(), note: None };
        // the theme chosen last, light when none was (the owner: "default theme เป็นสีสว่าง")
        b.live.theme = places::setting("theme").and_then(|t| Theme::named(&t)).unwrap_or(Theme::LIGHT);
        // Thai unless English was chosen (the owner: "มีเปลี่ยนภาษาไหม?")
        if places::setting("lang").as_deref() == Some("en") {
            b.live.english = Some(ENGLISH);
        }
        b.live.edits.insert("address".into(), Edit::new(url));
        let r = b.page_rect();
        match page::address(url).ok_or_else(|| format!("ที่อยู่นี้ใช้ไม่ได้: {url}")).and_then(|u| Page::open(u, r.w as u32, r.h as u32)) {
            Ok(p) => b.page = Some(p),
            Err(e) => b.trouble = e,
        }
        b.show();
        b
    }

    fn page_rect(&self) -> Rect {
        FORM.rect(self.area, "page").unwrap_or(self.area)
    }

    /// The page's title and address shown, as they are now.
    fn show(&mut self) {
        let Some(p) = &self.page else {
            self.live.set_text("status", self.trouble.clone());
            return;
        };
        // the row of tabs (Studio's tabs kind): each tab's title, which one is shown
        let (shown, names) = p.tabs();
        self.live.tabs.insert("tabs".into(), Tabs { names, shown });
        // a page that has finished loading goes into the history, once
        if !self.private && !p.loading() && places::worth_keeping(&p.url()) && self.kept != p.url() {
            self.kept = p.url();
            let _ = places::add(&places::folder().join("history.txt"), &p.url(), &p.title());
        }
        // the address as Chrome shows it: without "https://" and "www."
        let url = page::readable(&p.url());
        let url = url.strip_prefix("https://").map(str::to_string).unwrap_or(url);
        let url = url.strip_prefix("www.").map(str::to_string).unwrap_or(url);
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
        if let (Some(p), Some(u)) = (&self.page, page::address(&typed)) {
            p.load(u);
            self.live.focus = None;
        }
    }

    /// (x, y) in the window, on the page: its place there, if it is on it.
    fn on_page(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let r = self.page_rect();
        (x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h).then(|| (x - r.x, y - r.y))
    }

    /// A new tab opening `url`, shown.
    pub fn open_tab(&mut self, url: &str) {
        if let (Some(p), Some(u)) = (&mut self.page, page::address(url)) {
            p.new_tab(u);
        }
        self.show();
    }

    /// The current address.
    pub fn url(&self) -> String {
        self.page.as_ref().map(Page::url).unwrap_or_default()
    }

    /// Words in the window's language: Thai, or English when chosen.
    fn w(&self, th: &'static str, en: &'static str) -> &'static str {
        if self.live.english.is_some() {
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
        // an open menu shows the new size
        if let Some(m) = &mut self.live.menu {
            set_zoom_words(m, z);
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

    /// What a menu row (or a shortcut) does.
    fn choose(&mut self, id: &str) {
        let dir = places::folder();
        match id {
            "new_tab" => self.tab("tabs", TabHit::New),
            "new_window" => self.new_window(false),
            "private_window" => self.new_window(true),
            "history" => {
                let html = places::page(self.w("ประวัติ", "History"), &places::read(&dir.join("history.txt")), 500, self.w("ยังไม่มีประวัติ", "No history yet"));
                self.own_page("history", &html);
            }
            "bookmarks" => {
                let html = places::page(self.w("ที่คั่นหน้า", "Bookmarks"), &places::read(&dir.join("bookmarks.txt")), 500, self.w("ยังไม่มีที่คั่นหน้า: กดปุ่ม ☆ บนหน้าที่อยากเก็บไว้", "No bookmarks yet: press ☆ on a page to keep it"));
                self.own_page("bookmarks", &html);
            }
            "downloads" => {
                let html = places::page(self.w("ดาวน์โหลด", "Downloads"), &places::files(&crate::download::folder()), 500, self.w("ยังไม่มีไฟล์ที่ดาวน์โหลด", "No downloads yet"));
                self.own_page("downloads", &html);
            }
            "clear_history" => {
                let words = match std::fs::write(dir.join("history.txt"), "") {
                    Ok(()) => self.w("ล้างประวัติการท่องเว็บแล้ว (ที่คั่นหน้ายังอยู่)", "Browsing history cleared (bookmarks kept)").to_string(),
                    Err(e) => format!("{}: {e}", self.w("ล้างประวัติไม่ได้", "Cannot clear the history")),
                };
                self.kept.clear();
                self.say(&words);
            }
            "zoom_in" => self.zoom(Some(true)),
            "zoom_out" => self.zoom(Some(false)),
            "zoom_reset" => self.zoom(None),
            "fullscreen" => self.orders.push(Order::Fullscreen),
            "save_page" => {
                if let Some(u) = self.page.as_ref().and_then(|p| url::Url::parse(&p.url()).ok()).filter(|u| matches!(u.scheme(), "http" | "https")) {
                    self.downloads.push(crate::download::Download::start(u, crate::download::folder()));
                }
            }
            "about" => {
                let html = places::about(env!("CARGO_PKG_VERSION"));
                self.own_page("about", &html);
            }
            "quit" => self.orders.push(Order::Close),
            "lang_th" | "lang_en" => {
                let en = id == "lang_en";
                self.live.english = en.then_some(ENGLISH);
                let _ = places::set_setting("lang", if en { "en" } else { "th" });
                // the language asked of web sites (Accept-Language) is set as Servo starts
                self.say(self.w("เปลี่ยนภาษาแล้ว: หน้าเว็บจะขอภาษานี้เมื่อเปิดโปรแกรมครั้งหน้า", "Language changed: web sites are asked for it from the next start"));
            }
            t if t.starts_with("theme_") => {
                if let Some(th) = Theme::named(&t["theme_".len()..]) {
                    self.live.theme = th;
                    let _ = places::set_setting("theme", th.name);
                }
            }
            _ => {}
        }
        self.show();
    }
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
        let file = places::folder().join("bookmarks.txt");
        let words = if places::read(&file).iter().any(|b| b.url == url) {
            match places::remove(&file, &url) {
                Ok(()) => self.w("เอาออกจากที่คั่นหน้าแล้ว", "Bookmark removed").to_string(),
                Err(e) => format!("{}: {e}", self.w("เอาออกไม่ได้", "Cannot remove it")),
            }
        } else {
            match places::add(&file, &url, &title) {
                Ok(()) => self.w("คั่นหน้านี้แล้ว", "Bookmarked").to_string(),
                Err(e) => format!("{}: {e}", self.w("คั่นหน้าไม่ได้", "Cannot bookmark it")),
            }
        };
        self.say(&words);
    }

    fn open_menu(&mut self, _sender: &Control) {
        // the ⋮ menu (designed in browser.phf), its top-right corner under the button
        let Some(r) = FORM.rect(self.area, "menu") else { return };
        let mut m = Menu::new(menu_main_for(self.live.english.is_some()), r.right(), r.bottom() + 2);
        set_zoom_words(&mut m, self.page.as_ref().map(Page::zoom).unwrap_or(1.0));
        self.live.menu = Some(m);
    }
}

impl Program for Browser {
    fn form(&self) -> &Form<'static> {
        &FORM
    }

    fn live(&self) -> &Live {
        &self.live
    }

    fn live_mut(&mut self) -> &mut Live {
        &mut self.live
    }

    fn clicked(&mut self, c: &Control<'static>) {
        clicked(self, c);
    }

    fn key(&mut self, k: Key) {
        use servo::NamedKey as N;
        // the window's shortcuts, as Chrome's
        let short = match k {
            Key::Ctrl('t', false) => Some("new_tab"),
            Key::Ctrl('n', false) => Some("new_window"),
            Key::Ctrl('n', true) => Some("private_window"),
            Key::Ctrl('h', false) => Some("history"),
            Key::Ctrl('j', false) => Some("downloads"),
            Key::Ctrl('o', true) => Some("bookmarks"),
            Key::Ctrl('s', false) => Some("save_page"),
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
            Key::Left => p.named(N::ArrowLeft),
            Key::Right => p.named(N::ArrowRight),
            Key::Up => p.named(N::ArrowUp),
            Key::Down => p.named(N::ArrowDown),
            Key::Home => p.named(N::Home),
            Key::End => p.named(N::End),
            Key::Ctrl(..) | Key::F(_) => {}
        }
    }

    fn pointer(&mut self, ev: Pointer) -> bool {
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
                if let Some((x, y)) = self.on_page(x, y) {
                    p.wheel(x, y, across, down);
                }
            }
        }
        false
    }

    fn paint(&mut self, p: &mut dyn Painter, area: Rect) {
        self.area = area;
        let r = self.page_rect();
        if let Some(page) = &mut self.page {
            page.resize(r.w.max(1) as u32, r.h.max(1) as u32);
            if let Some(pic) = &page.picture {
                let dest = Rect::new(r.x, r.y, (pic.width as i32).min(r.w), (pic.height as i32).min(r.h));
                p.image(&pic.rgba, pic.width as usize, pic.height as usize, dest);
                return;
            }
        }
        let words = if self.page.is_some() { self.w("กำลังเปิด…", "Loading…") } else { self.trouble.as_str() };
        p.text(words, 15.0, r.x + 24, r.y + 40, self.live.theme.dim, false);
    }

    fn tab(&mut self, _id: &str, hit: TabHit) {
        let Some(p) = &mut self.page else { return };
        match hit {
            TabHit::Show(i) => {
                p.show(i);
                self.live.focus = None;
            }
            TabHit::Close(i) => {
                p.close(i);
                self.live.focus = None;
            }
            TabHit::New => {
                if let Some(u) = page::address(crate::HOME) {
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
        // the row of tabs past the + moves the window, as a title bar would
        let Some(r) = FORM.rect(area, "tabs") else { return Vec::new() };
        let n = self.live.tabs.get("tabs").map(|t| t.names.len()).unwrap_or(1);
        let (_, plus) = phai_surface::tabs::places(r, n);
        let x = plus.right() + 6;
        let caption = FORM.rect(area, "caption").map(|c| Rect::new(c.x, c.y, c.w - phai_app::WINDOW_BUTTONS, c.h));
        let mut v = vec![Rect::new(x, r.y, (r.right() - x).max(0), r.h)];
        v.extend(caption.filter(|c| c.w > 0));
        v
    }

    fn title(&self) -> Option<String> {
        // the page's title, and whose window it is
        let t = self.page.as_ref().map(Page::title).unwrap_or_default();
        let who = if self.private { self.w("Phai Browser (ส่วนตัว)", "Phai Browser (private)") } else { "Phai Browser" };
        Some(if t.is_empty() { who.to_string() } else { format!("{t} - {who}") })
    }

    fn menu(&mut self, id: &str) {
        self.choose(id);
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

    fn tick(&mut self) -> bool {
        let Some(p) = &mut self.page else { return false };
        let mut news = p.tick();
        for u in p.take_downloads() {
            self.downloads.push(crate::download::Download::start(u, crate::download::folder()));
            news = true;
        }
        // a word in the corner goes when its time is up
        if self.note.as_ref().is_some_and(|(_, until)| std::time::Instant::now() >= *until) {
            self.note = None;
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
