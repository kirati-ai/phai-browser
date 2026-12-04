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
        Control { kind: Kind::Button, id: "back", text: "", bounds: [10, 8, 40, 36], anchor: 3, class: "", image: "back", font_size: 0, bold: false, on_click: "back" },
        Control { kind: Kind::Button, id: "forward", text: "", bounds: [54, 8, 40, 36], anchor: 3, class: "", image: "forward", font_size: 0, bold: false, on_click: "forward" },
        Control { kind: Kind::Button, id: "reload", text: "", bounds: [98, 8, 40, 36], anchor: 3, class: "", image: "restart", font_size: 0, bold: false, on_click: "reload" },
        Control { kind: Kind::Edit, id: "address", text: "", bounds: [146, 8, 672, 36], anchor: 7, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "bookmark", text: "", bounds: [826, 8, 40, 36], anchor: 6, class: "", image: "bookmark", font_size: 0, bold: false, on_click: "bookmark" },
        Control { kind: Kind::Button, id: "places", text: "", bounds: [870, 8, 40, 36], anchor: 6, class: "", image: "clock", font_size: 0, bold: false, on_click: "places" },
        Control { kind: Kind::Button, id: "firefox", text: "เปิดด้วย Firefox", bounds: [914, 8, 176, 36], anchor: 6, class: "", image: "web", font_size: 0, bold: false, on_click: "firefox" },
        Control { kind: Kind::Button, id: "tab0", text: "", bounds: [10, 52, 150, 32], anchor: 3, class: "nav", image: "web", font_size: 0, bold: false, on_click: "tab" },
        Control { kind: Kind::Button, id: "tab1", text: "", bounds: [166, 52, 150, 32], anchor: 3, class: "nav", image: "web", font_size: 0, bold: false, on_click: "tab" },
        Control { kind: Kind::Button, id: "tab2", text: "", bounds: [322, 52, 150, 32], anchor: 3, class: "nav", image: "web", font_size: 0, bold: false, on_click: "tab" },
        Control { kind: Kind::Button, id: "tab3", text: "", bounds: [478, 52, 150, 32], anchor: 3, class: "nav", image: "web", font_size: 0, bold: false, on_click: "tab" },
        Control { kind: Kind::Button, id: "tab4", text: "", bounds: [634, 52, 150, 32], anchor: 3, class: "nav", image: "web", font_size: 0, bold: false, on_click: "tab" },
        Control { kind: Kind::Button, id: "tab5", text: "", bounds: [790, 52, 150, 32], anchor: 3, class: "nav", image: "web", font_size: 0, bold: false, on_click: "tab" },
        Control { kind: Kind::Button, id: "newtab", text: "", bounds: [946, 52, 36, 32], anchor: 3, class: "", image: "add", font_size: 0, bold: false, on_click: "newtab" },
        Control { kind: Kind::Button, id: "closetab", text: "", bounds: [986, 52, 36, 32], anchor: 3, class: "", image: "close", font_size: 0, bold: false, on_click: "closetab" },
        Control { kind: Kind::Panel, id: "page", text: "", bounds: [0, 90, 1100, 602], anchor: 15, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Label, id: "status", text: "", bounds: [12, 694, 1076, 22], anchor: 13, class: "dim", image: "", font_size: 0, bold: false, on_click: "" },
    ],
};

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
    fn places(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn firefox(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn tab(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn newtab(&mut self, sender: &Control) {
        let _ = sender;
    }
    fn closetab(&mut self, sender: &Control) {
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
        "places" => events.places(c),
        "firefox" => events.firefox(c),
        "tab" => events.tab(c),
        "newtab" => events.newtab(c),
        "closetab" => events.closetab(c),
        _ => {}
    }
}
