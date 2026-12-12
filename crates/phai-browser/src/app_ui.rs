// Made by Phai Studio from app.phf - do not change this file; change the form.
// Everything here is written again on every save. A form for Phai OS (platform = "phai"):
// phai-surface lays it out and draws it in water-drop glass.

#![allow(dead_code)]

use phai_surface::{Control, Form, Kind};

/// The form as designed.
pub static FORM: Form = Form {
    name: "App",
    title: "แอป",
    size: [900, 640],
    controls: &[
        Control { kind: Kind::Panel, id: "title_row", text: "", bounds: [0, 0, 900, 36], anchor: 7, class: "frame", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "back", text: "", bounds: [656, 3, 30, 30], anchor: 6, class: "flat", image: "back", font_size: 0, bold: false, on_click: "back" },
        Control { kind: Kind::Button, id: "reload", text: "", bounds: [690, 3, 30, 30], anchor: 6, class: "flat", image: "restart", font_size: 0, bold: false, on_click: "reload" },
        Control { kind: Kind::Picture, id: "app_icon", text: "", bounds: [12, 10, 16, 16], anchor: 3, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "app_title", text: "", bounds: [36, 0, 610, 36], anchor: 7, class: "", image: "", font_size: 9, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "menu", text: "", bounds: [726, 2, 32, 32], anchor: 6, class: "flat", image: "menu", font_size: 0, bold: false, on_click: "open_app_menu" },
        Control { kind: Kind::Panel, id: "caption", text: "", bounds: [762, 0, 138, 36], anchor: 6, class: "frame", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "page", text: "", bounds: [0, 36, 900, 604], anchor: 15, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "find_box", text: "", bounds: [488, 40, 404, 44], anchor: 6, class: "float card", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Edit, id: "find", text: "ค้นหาในหน้า", bounds: [496, 45, 224, 34], anchor: 6, class: "float", image: "", font_size: 9, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "find_count", text: "", bounds: [724, 45, 64, 34], anchor: 6, class: "float dim", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "find_prev", text: "", bounds: [790, 47, 30, 30], anchor: 6, class: "float flat", image: "back", font_size: 0, bold: false, on_click: "find_prev" },
        Control { kind: Kind::Button, id: "find_next", text: "", bounds: [822, 47, 30, 30], anchor: 6, class: "float flat", image: "forward", font_size: 0, bold: false, on_click: "find_next" },
        Control { kind: Kind::Button, id: "find_close", text: "", bounds: [856, 47, 30, 30], anchor: 6, class: "float flat", image: "close", font_size: 0, bold: false, on_click: "find_close" },
        Control { kind: Kind::Label, id: "zoom_note", text: "", bounds: [772, 44, 120, 26], anchor: 6, class: "float", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "status", text: "", bounds: [4, 614, 640, 24], anchor: 9, class: "dim float", image: "", font_size: 0, bold: false, on_click: "" },
    ],
};

/// The languages the form has words in besides its own (Thai): a table beside it each
/// (`<form>.<lang>.phs`), and English from its controls' `text_en` too.
pub const LANGUAGES: &[&str] = &["en"];

/// The form's words in en, by key (`ok.Text`, `menu.file.new`), sorted.
pub static WORDS_EN: phai_surface::words::Table = &[
    ("find.Text", "Find in page"),
    ("menu.app.3", "Zoom"),
    ("menu.app.app_copy_url", "Copy address"),
    ("menu.app.app_in_browser", "Open in Phai Browser"),
    ("menu.app.app_info", "App info"),
    ("menu.app.app_uninstall", "Uninstall…"),
    ("menu.app.find_open", "Find in page"),
    ("menu.app.print", "Print…"),
];

/// The form's words in `lang` (`en`); none when it has none in that language: its own then.
pub fn words(lang: &str) -> Option<phai_surface::words::Table> {
    match lang {
        "en" => Some(WORDS_EN),
        _ => None,
    }
}

/// Shows the form in `lang` (`en`; empty, or one it has no words in: its own, Thai): every
/// word changes at once, on the next drawing.
pub fn set_language(live: &mut phai_surface::Live, lang: &str) {
    live.set_words(lang, words(lang));
}

/// The form's title in the language of `table` (`live.words`).
pub fn title_in(table: Option<phai_surface::words::Table>) -> &'static str {
    phai_surface::words::word(table, "form.Title", FORM.title)
}

/// The form's theme as designed (its `theme`, the project's sheet): laid over Phai OS's own look.
pub const THEME_CSS: &str = include_str!("browser.css");
/// The controls' own looks (their properties, their states): over the theme.
pub const OWN_CSS: &str = "";
/// The form's sheet, read once: `live.css = sheet()` (None: Phai OS's own look alone).
pub fn sheet() -> Option<std::sync::Arc<phai_surface::sheet::Sheet>> {
    static SHEET: std::sync::OnceLock<Option<std::sync::Arc<phai_surface::sheet::Sheet>>> = std::sync::OnceLock::new();
    SHEET.get_or_init(|| phai_surface::sheet::layered(THEME_CSS, OWN_CSS)).clone()
}

/// A menu by its name (`file` for `menu_file`), for a menu bar's titles (a panel of class `menubar`),
/// in English when `english` (`live.english()`).
pub fn menu_named(name: &str, english: bool) -> Option<Vec<phai_surface::MenuItem>> {
    menu_named_in(name, if english { words("en") } else { None })
}

/// A menu by its name in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_named_in(name: &str, table: Option<phai_surface::words::Table>) -> Option<Vec<phai_surface::MenuItem>> {
    let _ = table;
    match name {
        "app" => Some(menu_app_in(table)),
        _ => None,
    }
}

/// The menu "app" as designed.
pub fn menu_app() -> Vec<phai_surface::MenuItem> {
    menu_app_in(None)
}

/// The menu "app", in English when `english`.
pub fn menu_app_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_app_in(if english { words("en") } else { None })
}

/// The menu "app" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_app_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("app_in_browser", word(table, "menu.app.app_in_browser", "เปิดในเบราว์เซอร์ไผ่")).icon("web").keys(""),
        MenuItem::new("app_copy_url", word(table, "menu.app.app_copy_url", "คัดลอกที่อยู่")).icon("copy").keys(""),
        MenuItem::line(),
        MenuItem::new("", word(table, "menu.app.3", "ซูม")).icon("").parts(&[("zoom_out", word(table, "menu.app.zoom_out", "−")), ("", word(table, "menu.app.zoom_level", "100%")), ("zoom_in", word(table, "menu.app.zoom_in", "+")), ("fullscreen", word(table, "menu.app.fullscreen", "@restore"))]),
        MenuItem::new("print", word(table, "menu.app.print", "พิมพ์…")).icon("office").keys("Ctrl+P"),
        MenuItem::new("find_open", word(table, "menu.app.find_open", "ค้นหาในหน้า")).icon("search").keys("Ctrl+F"),
        MenuItem::line(),
        MenuItem::new("app_info", word(table, "menu.app.app_info", "เกี่ยวกับแอปนี้")).icon("help").keys(""),
        MenuItem::new("app_uninstall", word(table, "menu.app.app_uninstall", "ถอนการติดตั้ง…")).icon("delete").keys(""),
    ]
}

/// What its controls do: the method each click calls, given the control clicked (as WinForms'
/// sender: buttons may share a method). Each does nothing until the program says.
pub trait AppEvents {
    fn back(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn reload(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn open_app_menu(&mut self, sender: &Control) {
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
pub fn clicked<E: AppEvents + ?Sized>(events: &mut E, c: &Control) {
    match c.on_click {
        "back" => events.back(c),
        "reload" => events.reload(c),
        "open_app_menu" => events.open_app_menu(c),
        "find_prev" => events.find_prev(c),
        "find_next" => events.find_next(c),
        "find_close" => events.find_close(c),
        _ => {}
    }
}
