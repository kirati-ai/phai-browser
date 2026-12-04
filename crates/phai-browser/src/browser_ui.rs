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
        Control { kind: Kind::Tabs, id: "tabs", text: "", bounds: [0, 0, 962, 42], anchor: 7, class: "", image: "web", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "caption", text: "", bounds: [962, 0, 138, 42], anchor: 6, class: "frame", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Panel, id: "bar", text: "", bounds: [0, 42, 1100, 48], anchor: 7, class: "bar", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "back", text: "", bounds: [10, 47, 38, 38], anchor: 3, class: "flat", image: "back", font_size: 0, bold: false, on_click: "back" },
        Control { kind: Kind::Button, id: "forward", text: "", bounds: [52, 47, 38, 38], anchor: 3, class: "flat", image: "forward", font_size: 0, bold: false, on_click: "forward" },
        Control { kind: Kind::Button, id: "reload", text: "", bounds: [94, 47, 38, 38], anchor: 3, class: "flat", image: "restart", font_size: 0, bold: false, on_click: "reload" },
        Control { kind: Kind::Edit, id: "address", text: "", bounds: [140, 47, 680, 38], anchor: 7, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        Control { kind: Kind::Button, id: "bookmark", text: "", bounds: [828, 47, 38, 38], anchor: 6, class: "flat", image: "bookmark", font_size: 0, bold: false, on_click: "bookmark" },
        Control { kind: Kind::Button, id: "places", text: "", bounds: [870, 47, 38, 38], anchor: 6, class: "flat", image: "clock", font_size: 0, bold: false, on_click: "places" },
        Control { kind: Kind::Button, id: "firefox", text: "เปิดด้วย Firefox", bounds: [914, 47, 176, 38], anchor: 6, class: "flat", image: "web", font_size: 0, bold: false, on_click: "firefox" },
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
        _ => {}
    }
}
