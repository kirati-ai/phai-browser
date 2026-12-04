// The kinds of file Phai Browser can open besides web pages (`.htm`, `.html`, always offered):
// asked one by one in the setup, and in the settings later. Windows keeps who opens each kind;
// a program may offer itself (Default apps, "Open with") but the person chooses there.
// This file is also read by `examples/make_installer.rs` (`include!`), so the two lists are one.

/// Each kind: its ending (no dot), what it is in Thai and in English, ticked at first in the setup.
pub const KINDS: &[(&str, &str, &str, bool)] = &[
    ("md", "เอกสาร Markdown", "Markdown document", true),
    ("markdown", "เอกสาร Markdown", "Markdown document", true),
    ("svg", "ภาพ SVG", "SVG picture", false),
    ("txt", "ข้อความ", "Text", false),
    ("json", "ข้อมูล JSON", "JSON data", false),
    ("xml", "เอกสาร XML", "XML document", false),
    ("png", "ภาพ PNG", "PNG picture", false),
    ("jpg", "ภาพ JPEG", "JPEG picture", false),
    ("jpeg", "ภาพ JPEG", "JPEG picture", false),
    ("gif", "ภาพ GIF", "GIF picture", false),
    ("webp", "ภาพ WebP", "WebP picture", false),
];
