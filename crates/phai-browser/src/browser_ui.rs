// Made by Phai Studio from browser.phf - do not change this file; change the form.
// Everything here is written again on every save. A form for Phai OS (platform = "phai"):
// phai-surface lays it out and draws it in water-drop glass.

#![allow(dead_code)]

use phai_surface::{Control, Form, Kind};

/// The form as designed.
pub static FORM: Form = Form {
    name: "Browser",
    title: "เว็บ",
    size: [1100, 720],
    controls: &[
        Control { kind: Kind::Tabs, id: "tabs", text: "", bounds: [0, 0, 962, 36], anchor: 7, class: "", image: "web", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "caption", text: "", bounds: [962, 0, 138, 36], anchor: 6, class: "frame", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "bar", text: "", bounds: [0, 36, 1100, 42], anchor: 7, class: "bar", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "back", text: "", bounds: [6, 40, 34, 34], anchor: 3, class: "flat", image: "back", font_size: 0, bold: false, on_click: "back" },
        Control { kind: Kind::Button, id: "forward", text: "", bounds: [42, 40, 34, 34], anchor: 3, class: "flat", image: "forward", font_size: 0, bold: false, on_click: "forward" },
        Control { kind: Kind::Button, id: "reload", text: "", bounds: [78, 40, 34, 34], anchor: 3, class: "flat", image: "restart", font_size: 0, bold: false, on_click: "reload" },
        Control { kind: Kind::Panel, id: "field", text: "", bounds: [118, 40, 940, 34], anchor: 7, class: "field", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Picture, id: "site", text: "", bounds: [132, 49, 16, 16], anchor: 3, class: "dim", image: "web-16", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Edit, id: "address", text: "ค้นหาหรือพิมพ์ที่อยู่เว็บ", bounds: [148, 40, 870, 34], anchor: 7, class: "address", image: "", font_size: 9, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "bookmark", text: "", bounds: [1022, 42, 30, 30], anchor: 6, class: "flat", image: "bookmark", font_size: 0, bold: false, on_click: "bookmark" },
        Control { kind: Kind::Button, id: "menu", text: "", bounds: [1062, 40, 34, 34], anchor: 6, class: "flat", image: "menu", font_size: 0, bold: false, on_click: "open_menu" },
        Control { kind: Kind::Panel, id: "divider", text: "", bounds: [0, 77, 1100, 1], anchor: 7, class: "line", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "bookmarks_bar", text: "", bounds: [0, 78, 1100, 30], anchor: 7, class: "chips", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "bar_line", text: "", bounds: [0, 108, 1100, 1], anchor: 7, class: "line", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "page", text: "", bounds: [0, 78, 1100, 642], anchor: 15, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "find_box", text: "", bounds: [688, 82, 404, 44], anchor: 6, class: "float card", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Edit, id: "find", text: "ค้นหาในหน้า", bounds: [696, 87, 224, 34], anchor: 6, class: "float", image: "", font_size: 9, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "find_count", text: "", bounds: [924, 87, 64, 34], anchor: 6, class: "float dim", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "find_prev", text: "", bounds: [990, 89, 30, 30], anchor: 6, class: "float flat", image: "back", font_size: 0, bold: false, on_click: "find_prev" },
        Control { kind: Kind::Button, id: "find_next", text: "", bounds: [1022, 89, 30, 30], anchor: 6, class: "float flat", image: "forward", font_size: 0, bold: false, on_click: "find_next" },
        Control { kind: Kind::Button, id: "find_close", text: "", bounds: [1056, 89, 30, 30], anchor: 6, class: "float flat", image: "close", font_size: 0, bold: false, on_click: "find_close" },
        Control { kind: Kind::Label, id: "status", text: "", bounds: [4, 694, 640, 24], anchor: 9, class: "dim float", image: "", font_size: 0, bold: false, on_click: "" },
    ],
};

/// The controls' words in English, by id: `live.english = Some(ENGLISH)` shows the form in English.
pub static ENGLISH: &[(&str, &str)] = &[
    ("address", "Search or type a web address"),
    ("find", "Find in page"),
];

/// The form's theme as designed (its `theme`, the project's sheet): laid over Phai OS's own look.
pub const THEME_CSS: &str = "";
/// The controls' own looks (their properties, their states): over the theme.
pub const OWN_CSS: &str = "";
/// The form's sheet, read once: `live.css = sheet()` (None: Phai OS's own look alone).
pub fn sheet() -> Option<std::sync::Arc<phai_surface::sheet::Sheet>> {
    static SHEET: std::sync::OnceLock<Option<std::sync::Arc<phai_surface::sheet::Sheet>>> = std::sync::OnceLock::new();
    SHEET.get_or_init(|| phai_surface::sheet::layered(THEME_CSS, OWN_CSS)).clone()
}

/// A menu by its name (`file` for `menu_file`), for a menu bar's titles (a panel of class `menubar`).
pub fn menu_named(name: &str, english: bool) -> Option<Vec<phai_surface::MenuItem>> {
    let _ = english;
    match name {
        "main" => Some(menu_main_for(english)),
        _ => None,
    }
}

/// The menu "main" as designed.
pub fn menu_main() -> Vec<phai_surface::MenuItem> {
    menu_main_for(false)
}

/// The menu "main", its words in English when `english` (each item's label_en; none: its Thai).
pub fn menu_main_for(english: bool) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    let _ = english;
    vec![
        MenuItem::new("new_tab", if english { "New tab" } else { "แท็บใหม่" }).icon("add").keys("Ctrl+T"),
        MenuItem::new("new_window", if english { "New window" } else { "หน้าต่างใหม่" }).icon("window").keys("Ctrl+N"),
        MenuItem::new("private_window", if english { "New private window" } else { "หน้าต่างส่วนตัวใหม่" }).icon("key").keys("Ctrl+Shift+N"),
        MenuItem::line(),
        MenuItem::new("history", if english { "History" } else { "ประวัติ" }).icon("clock").keys("Ctrl+H"),
        MenuItem::new("downloads", if english { "Downloads" } else { "ดาวน์โหลด" }).icon("disk").keys("Ctrl+J"),
        MenuItem::new("bookmarks", if english { "Bookmarks" } else { "ที่คั่นหน้า" }).icon("bookmark").keys("Ctrl+Shift+O"),
        MenuItem::new("show_bookmarks_bar", if english { "Bookmarks bar" } else { "แถบที่คั่นหน้า" }).icon("bookmark").keys("Ctrl+Shift+B"),
        MenuItem::new("clear_history", if english { "Clear browsing history" } else { "ล้างประวัติการท่องเว็บ" }).icon("delete").keys(""),
        MenuItem::line(),
        MenuItem::new("", if english { "Zoom" } else { "ซูม" }).icon("").parts(&[("zoom_out", "−"), ("", "100%"), ("zoom_in", "+"), ("fullscreen", "@restore")]),
        MenuItem::line(),
        MenuItem::new("print", if english { "Print…" } else { "พิมพ์…" }).icon("office").keys("Ctrl+P"),
        MenuItem::new("find_open", if english { "Find in page" } else { "ค้นหาในหน้า" }).icon("search").keys("Ctrl+F"),
        MenuItem::new("save_page", if english { "Save page" } else { "บันทึกหน้านี้" }).icon("backup").keys("Ctrl+S"),
        MenuItem::new("save_image", if english { "Save page as picture" } else { "บันทึกหน้าเป็นรูปภาพ" }).icon("disk").keys("Ctrl+Shift+S"),
        MenuItem::new("", if english { "Theme" } else { "ธีม" }).icon("").parts(&[("theme_light", if english { "Light" } else { "สว่าง" }), ("theme_dark", if english { "Dark" } else { "มืด" }), ("theme_phai", if english { "Phai" } else { "มรกต" })]),
        MenuItem::new("", if english { "Language" } else { "ภาษา" }).icon("lang-th").parts(&[("lang_th", "ไทย"), ("lang_en", "English")]),
        MenuItem::line(),
        MenuItem::new("devtools", if english { "Developer tools" } else { "เครื่องมือนักพัฒนา" }).icon("edit").keys("F12"),
        MenuItem::new("settings", if english { "Settings" } else { "การตั้งค่า" }).icon("settings").keys(""),
        MenuItem::new("profiles", if english { "Profiles" } else { "โปรไฟล์" }).icon("user").keys(""),
        MenuItem::new("about", if english { "About Phai Browser" } else { "เกี่ยวกับ Phai Browser" }).icon("help").keys(""),
        MenuItem::new("quit", if english { "Exit" } else { "ออก" }).icon("power").keys(""),
    ]
}

/// What its controls do: the method each click calls, given the control clicked (as WinForms'
/// sender: buttons may share a method). Each does nothing until the program says.
pub trait BrowserEvents {
    fn back(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn forward(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn reload(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn bookmark(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn open_menu(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn find_prev(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn find_next(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn find_close(&mut self, sender: &Control) {
        let _ = sender;
    }
}

/// Calls the method of the control clicked (from `FORM.hit`).
pub fn clicked<E: BrowserEvents + ?Sized>(events: &mut E, c: &Control) {
    match c.on_click {
        "back" => events.back(c),
        "forward" => events.forward(c),
        "reload" => events.reload(c),
        "bookmark" => events.bookmark(c),
        "open_menu" => events.open_menu(c),
        "find_prev" => events.find_prev(c),
        "find_next" => events.find_next(c),
        "find_close" => events.find_close(c),
        _ => {}
    }
}
