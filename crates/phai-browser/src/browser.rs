//! Browser: what its controls do. Phai Studio made this file once; it is yours.
//! The form itself is in browser_ui.rs, which Phai Studio writes from browser.phf; the page in
//! the panel "page" is Servo's pixels (page.rs).

use crate::browser_ui::{clicked, BrowserEvents, FORM};
use crate::page::{self, Page};
use crate::places;
use phai_app::{Key, Pointer, Program};
use phai_surface::{Control, Edit, Form, Live, Painter, Rect, DIM};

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
}

impl Browser {
    /// The window, opening `url`.
    pub fn open(url: &str) -> Browser {
        let mut b = Browser { live: Live::default(), page: None, trouble: String::new(), area: Rect::new(0, 0, FORM.size[0], FORM.size[1]), kept: String::new(), downloads: Vec::new() };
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
        // the tab buttons: one for each tab (its title, cut short), the one shown checked
        let (shown, names) = p.tabs();
        for i in 0..TABS {
            let id = format!("tab{i}");
            match names.get(i) {
                Some(n) => {
                    self.live.hidden.remove(&id);
                    self.live.set_text(&id, short(n, 16));
                }
                None => {
                    self.live.hidden.insert(id);
                }
            }
        }
        self.live.check_nav(&FORM, &format!("tab{shown}"));
        set_hidden(&mut self.live, "newtab", names.len() >= TABS);
        set_hidden(&mut self.live, "closetab", names.len() < 2);
        // a page that has finished loading goes into the history, once
        if !p.loading() && places::worth_keeping(&p.url()) && self.kept != p.url() {
            self.kept = p.url();
            let _ = places::add(&places::folder().join("history.txt"), &p.url(), &p.title());
        }
        let (url, title) = (page::readable(&p.url()), p.title());
        let status = match (p.loading(), title.is_empty()) {
            (true, _) => "กำลังเปิด…".to_string(),
            (false, true) => url.clone(),
            (false, false) => title,
        };
        // a download going, or the last one's end, says how it is
        let status = match self.downloads.last() {
            Some(d) => d.words(),
            None => status,
        };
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

    /// The current address, for another browser.
    pub fn url(&self) -> String {
        self.page.as_ref().map(Page::url).unwrap_or_default()
    }
}

/// How many tabs the form has buttons for.
const TABS: usize = 6;

/// The first `n` letters of `s`, with … when it was longer (letters, so Thai is never cut inside one).
fn short(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        // a Thai mark (vowel above or below, tone) belongs to the letter before it: keep it
        let rest: String = s.chars().skip(n).take_while(|c| matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)).collect();
        out.push_str(&rest);
        out.push('…');
    }
    out
}

fn set_hidden(live: &mut Live, id: &str, hide: bool) {
    if hide {
        live.hidden.insert(id.to_string());
    } else {
        live.hidden.remove(id);
    }
}

impl BrowserEvents for Browser {
    fn tab(&mut self, sender: &Control) {
        if let (Some(p), Some(i)) = (&mut self.page, sender.id.strip_prefix("tab").and_then(|n| n.parse().ok())) {
            p.show(i);
            self.live.focus = None;
        }
        self.show();
    }

    fn newtab(&mut self, _sender: &Control) {
        if let (Some(p), Some(u)) = (&mut self.page, page::address(crate::HOME)) {
            p.new_tab(u);
            // the address box has the keyboard, empty, for where to go
            self.live.edits.insert("address".into(), Edit::new(""));
            self.live.focus = Some("address".into());
        }
        self.show();
    }

    fn closetab(&mut self, _sender: &Control) {
        if let Some(p) = &mut self.page {
            let (shown, _) = p.tabs();
            p.close(shown);
            self.live.focus = None;
        }
        self.show();
    }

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
        let Some(p) = &self.page else { return };
        let (url, title) = (p.url(), p.title());
        if !places::worth_keeping(&url) {
            return;
        }
        let file = places::folder().join("bookmarks.txt");
        let words = if places::read(&file).iter().any(|b| b.url == url) {
            "หน้านี้คั่นไว้แล้ว".to_string()
        } else {
            match places::add(&file, &url, &title) {
                Ok(()) => "คั่นหน้านี้แล้ว".to_string(),
                Err(e) => format!("คั่นหน้าไม่ได้: {e}"),
            }
        };
        self.live.set_text("status", words);
    }

    fn places(&mut self, _sender: &Control) {
        // one page of Phai Browser's own: the bookmarks, then the history
        let dir = places::folder();
        let marks = places::page("ที่คั่นหน้า", &places::read(&dir.join("bookmarks.txt")), 500, "ยังไม่มีที่คั่นหน้า: กดปุ่มที่คั่นบนหน้าที่อยากเก็บไว้");
        let history = places::page("ประวัติ", &places::read(&dir.join("history.txt")), 300, "ยังไม่มีประวัติ");
        // the two lists on one page: the second's body after the first's
        let body = |h: &str| h.split_once("<body>").and_then(|(_, b)| b.split_once("</body>")).map(|(b, _)| b.to_string()).unwrap_or_default();
        let html = marks.replace("</body>", &format!("<hr style=\"border:0;height:24px\">{}</body>", body(&history))).replacen("<title>ที่คั่นหน้า</title>", "<title>ที่คั่นหน้าและประวัติ</title>", 1);
        match (places::write_page("places", &html), &self.page) {
            (Ok(u), Some(p)) => p.load(u),
            (Err(e), _) => self.live.set_text("status", format!("เปิดประวัติไม่ได้: {e}")),
            _ => {}
        }
    }

    fn firefox(&mut self, _sender: &Control) {
        // the same address in Firefox, Phai Desktop's second browser, for the sites Servo cannot draw yet
        let url = self.url();
        if !url.is_empty() {
            match std::process::Command::new("firefox").arg(&url).spawn() {
                Ok(_) => self.live.set_text("status", "เปิดใน Firefox แล้ว"),
                Err(e) => self.live.set_text("status", format!("เปิด Firefox ไม่ได้: {e}")),
            }
        }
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
        let words = if self.page.is_some() { "กำลังเปิด…" } else { self.trouble.as_str() };
        p.text(words, 15.0, r.x + 24, r.y + 40, DIM, false);
    }

    fn title(&self) -> Option<String> {
        // the page's title, and whose window it is
        let t = self.page.as_ref().map(Page::title).unwrap_or_default();
        Some(if t.is_empty() { "Phai Browser".to_string() } else { format!("{t} - Phai Browser") })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_names_are_cut_between_letters() {
        assert_eq!(short("Phai ERP", 16), "Phai ERP");
        assert_eq!(short("abcdefghij", 4), "abcd…");
        // "ที่" is one letter with two marks: cut after ท, its marks stay with it
        assert_eq!(short("ทที่นี่", 2), "ทที่…");
        assert_eq!(short("วิกิพีเดีย", 1), "วิ…");
    }
}
