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
        Control { kind: Kind::Button, id: "site_kept", text: "", bounds: [128, 45, 24, 24], anchor: 3, class: "flat", image: "key", font_size: 0, bold: false, on_click: "site_info" },
        Control { kind: Kind::Button, id: "site_insecure", text: "", bounds: [128, 45, 24, 24], anchor: 3, class: "flat", image: "warning", font_size: 0, bold: false, on_click: "site_info" },
        Control { kind: Kind::Edit, id: "address", text: "ค้นหาหรือพิมพ์ที่อยู่เว็บ", bounds: [148, 40, 870, 34], anchor: 7, class: "address", image: "", font_size: 9, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "bookmark", text: "", bounds: [1022, 42, 30, 30], anchor: 6, class: "flat", image: "bookmark", font_size: 0, bold: false, on_click: "bookmark" },
        Control { kind: Kind::Button, id: "install", text: "", bounds: [994, 45, 24, 24], anchor: 6, class: "flat", image: "install", font_size: 0, bold: false, on_click: "install" },
        Control { kind: Kind::Button, id: "open_app", text: "เปิดในแอป", bounds: [926, 45, 90, 24], anchor: 6, class: "primary soft", image: "", font_size: 9, bold: false, on_click: "open_app" },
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
        Control { kind: Kind::Label, id: "zoom_note", text: "", bounds: [972, 86, 120, 26], anchor: 6, class: "float", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "status", text: "", bounds: [4, 694, 640, 24], anchor: 9, class: "dim float", image: "", font_size: 0, bold: false, on_click: "" },
    ],
};

/// The window opens maximized (the form's `maximized`): the program's `maximized()` gives it.
pub const MAXIMIZED: bool = true;

/// The languages the form has words in besides its own (Thai): a table beside it each
/// (`<form>.<lang>.phs`), and English from its controls' `text_en` too.
pub const LANGUAGES: &[&str] = &["en"];

/// The form's words in en, by key (`ok.Text`, `menu.file.new`), sorted.
pub static WORDS_EN: phai_surface::words::Table = &[
    ("address.Text", "Search or type a web address"),
    ("find.Text", "Find in page"),
    ("menu.main.11", "Zoom"),
    ("menu.main.18", "Theme"),
    ("menu.main.19", "Language"),
    ("menu.main.about", "About Phai Browser"),
    ("menu.main.apps", "My apps"),
    ("menu.main.bookmarks", "Bookmarks"),
    ("menu.main.clear_history", "Clear browsing history"),
    ("menu.main.devtools", "Developer tools"),
    ("menu.main.downloads", "Downloads"),
    ("menu.main.find_open", "Find in page"),
    ("menu.main.history", "History"),
    ("menu.main.install_app", "Install this site as an app…"),
    ("menu.main.new_tab", "New tab"),
    ("menu.main.new_window", "New window"),
    ("menu.main.print", "Print…"),
    ("menu.main.private_window", "New private window"),
    ("menu.main.profiles", "Profiles"),
    ("menu.main.quit", "Exit"),
    ("menu.main.save_image", "Save page as picture"),
    ("menu.main.save_page", "Save page"),
    ("menu.main.settings", "Settings"),
    ("menu.main.show_bookmarks_bar", "Bookmarks bar"),
    ("menu.main.theme_dark", "Dark"),
    ("menu.main.theme_light", "Light"),
    ("menu.main.theme_phai", "Phai"),
    ("menu.main.theme_system", "System"),
    ("open_app.Text", "Open in app"),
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
        "main" => Some(menu_main_in(table)),
        _ => None,
    }
}

/// The menu "main" as designed.
pub fn menu_main() -> Vec<phai_surface::MenuItem> {
    menu_main_in(None)
}

/// The menu "main", in English when `english`.
pub fn menu_main_for(english: bool) -> Vec<phai_surface::MenuItem> {
    menu_main_in(if english { words("en") } else { None })
}

/// The menu "main" in the language of `table` (`live.words`; none: the form's own words).
pub fn menu_main_in(table: Option<phai_surface::words::Table>) -> Vec<phai_surface::MenuItem> {
    use phai_surface::MenuItem;
    use phai_surface::words::word;
    let _ = table;
    vec![
        MenuItem::new("new_tab", word(table, "menu.main.new_tab", "แท็บใหม่")).icon("add").keys("Ctrl+T"),
        MenuItem::new("new_window", word(table, "menu.main.new_window", "หน้าต่างใหม่")).icon("window").keys("Ctrl+N"),
        MenuItem::new("private_window", word(table, "menu.main.private_window", "หน้าต่างส่วนตัวใหม่")).icon("key").keys("Ctrl+Shift+N"),
        MenuItem::line(),
        MenuItem::new("history", word(table, "menu.main.history", "ประวัติ")).icon("clock").keys("Ctrl+H"),
        MenuItem::new("downloads", word(table, "menu.main.downloads", "ดาวน์โหลด")).icon("disk").keys("Ctrl+J"),
        MenuItem::new("bookmarks", word(table, "menu.main.bookmarks", "ที่คั่นหน้า")).icon("bookmark").keys("Ctrl+Shift+O"),
        MenuItem::new("show_bookmarks_bar", word(table, "menu.main.show_bookmarks_bar", "แถบที่คั่นหน้า")).icon("bookmark").keys("Ctrl+Shift+B"),
        MenuItem::new("apps", word(table, "menu.main.apps", "แอปของฉัน")).icon("grid").keys(""),
        MenuItem::new("clear_history", word(table, "menu.main.clear_history", "ล้างประวัติการท่องเว็บ")).icon("delete").keys(""),
        MenuItem::line(),
        MenuItem::new("", word(table, "menu.main.11", "ซูม")).icon("").parts(&[("zoom_out", word(table, "menu.main.zoom_out", "−")), ("", word(table, "menu.main.zoom_level", "100%")), ("zoom_in", word(table, "menu.main.zoom_in", "+")), ("fullscreen", word(table, "menu.main.fullscreen", "@restore"))]),
        MenuItem::line(),
        MenuItem::new("print", word(table, "menu.main.print", "พิมพ์…")).icon("office").keys("Ctrl+P"),
        MenuItem::new("find_open", word(table, "menu.main.find_open", "ค้นหาในหน้า")).icon("search").keys("Ctrl+F"),
        MenuItem::new("save_page", word(table, "menu.main.save_page", "บันทึกหน้านี้")).icon("backup").keys("Ctrl+S"),
        MenuItem::new("save_image", word(table, "menu.main.save_image", "บันทึกหน้าเป็นรูปภาพ")).icon("disk").keys("Ctrl+Shift+S"),
        MenuItem::new("install_app", word(table, "menu.main.install_app", "ติดตั้งเว็บนี้เป็นแอป…")).icon("install").keys(""),
        MenuItem::new("", word(table, "menu.main.18", "ธีม")).icon("").parts(&[("theme_light", word(table, "menu.main.theme_light", "สว่าง")), ("theme_dark", word(table, "menu.main.theme_dark", "มืด")), ("theme_phai", word(table, "menu.main.theme_phai", "มรกต")), ("theme_system", word(table, "menu.main.theme_system", "ตามระบบ"))]),
        MenuItem::new("", word(table, "menu.main.19", "ภาษา")).icon("lang-th").parts(&[("lang_th", word(table, "menu.main.lang_th", "ไทย")), ("lang_en", word(table, "menu.main.lang_en", "English"))]),
        MenuItem::line(),
        MenuItem::new("devtools", word(table, "menu.main.devtools", "เครื่องมือนักพัฒนา")).icon("edit").keys("F12"),
        MenuItem::new("settings", word(table, "menu.main.settings", "การตั้งค่า")).icon("settings").keys(""),
        MenuItem::new("profiles", word(table, "menu.main.profiles", "โปรไฟล์")).icon("user").keys(""),
        MenuItem::new("about", word(table, "menu.main.about", "เกี่ยวกับเบราว์เซอร์ไผ่")).icon("help").keys(""),
        MenuItem::new("quit", word(table, "menu.main.quit", "ออก")).icon("power").keys(""),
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
    fn site_info(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn bookmark(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn install(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn open_app(&mut self, sender: &Control) {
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
        "site_info" => events.site_info(c),
        "bookmark" => events.bookmark(c),
        "install" => events.install(c),
        "open_app" => events.open_app(c),
        "open_menu" => events.open_menu(c),
        "find_prev" => events.find_prev(c),
        "find_next" => events.find_next(c),
        "find_close" => events.find_close(c),
        _ => {}
    }
}
