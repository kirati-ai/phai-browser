//! Web apps installed from Phai Browser (docs/webapps.md): a site's Web App Manifest processed as
//! W3C's "Web Application Manifest" says (its "processing a manifest" steps, member by member), whether
//! the site can be installed, and which of its icons to show at a size.
//!
//! Nothing here fetches or draws: the browser gives the manifest's text and the two addresses, and
//! gets back what it may show and keep. Whatever the text holds, the result is bounded (at most
//! [`MAX_ICONS`] icons, [`MAX_SHORTCUTS`] shortcuts, names of [`MAX_NAME`] characters) and every
//! address in it is of the document's own origin, except icons (which may be on another server, as
//! the specification allows; the browser fetches them without the person's cookies).

pub mod color;

use url::Url;

/// The longest manifest read, in bytes: a bigger one is taken as none (real ones are a few KB).
pub const MAX_BYTES: usize = 1 << 20;
/// At most this many icons are kept, in the manifest's order.
pub const MAX_ICONS: usize = 100;
/// At most this many shortcuts (a jump list shows about ten).
pub const MAX_SHORTCUTS: usize = 20;
/// Names and descriptions are cut to this many characters.
pub const MAX_NAME: usize = 300;

/// How the app asks to be shown (the `display` member; `display_override` adds the last two).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Fullscreen,
    Standalone,
    MinimalUi,
    Browser,
    WindowControlsOverlay,
    Tabbed,
}

impl Display {
    fn of(s: &str) -> Option<Display> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "fullscreen" => Display::Fullscreen,
            "standalone" => Display::Standalone,
            "minimal-ui" => Display::MinimalUi,
            "browser" => Display::Browser,
            "window-controls-overlay" => Display::WindowControlsOverlay,
            "tabbed" => Display::Tabbed,
            _ => return None,
        })
    }

    /// Its name as the manifest and CSS's `display-mode` write it.
    pub fn name(self) -> &'static str {
        match self {
            Display::Fullscreen => "fullscreen",
            Display::Standalone => "standalone",
            Display::MinimalUi => "minimal-ui",
            Display::Browser => "browser",
            Display::WindowControlsOverlay => "window-controls-overlay",
            Display::Tabbed => "tabbed",
        }
    }
}

/// What an icon is for (`purpose`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Any,
    Monochrome,
    Maskable,
}

/// An icon's size: `any` (a drawing that scales, SVG) or width by height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Any,
    Px(u32, u32),
}

/// An image the manifest names (its `icons`, a shortcut's `icons`).
#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    pub src: Url,
    pub sizes: Vec<Size>,
    /// The MIME type it says, lowercased (empty: not said).
    pub kind: String,
    pub purpose: Vec<Purpose>,
}

/// A place in the app a person may go to straight from its icon (a jump list).
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcut {
    pub name: String,
    pub short_name: Option<String>,
    pub description: Option<String>,
    pub url: Url,
    pub icons: Vec<Icon>,
}

/// A manifest as processed: every member with its value or the specification's default.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// What the app is known by, kept as installed: start_url's origin with the `id` path.
    pub id: Url,
    pub start_url: Url,
    pub scope: Url,
    pub name: Option<String>,
    pub short_name: Option<String>,
    pub description: Option<String>,
    pub display: Display,
    pub display_override: Vec<Display>,
    pub icons: Vec<Icon>,
    pub shortcuts: Vec<Shortcut>,
    pub theme_color: Option<[u8; 3]>,
    pub background_color: Option<[u8; 3]>,
    pub orientation: Option<String>,
    pub lang: Option<String>,
    /// Right to left (`dir: "rtl"`).
    pub rtl: bool,
}

/// Why a site cannot be installed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Not HTTPS (nor the machine itself).
    NotSecure,
    /// No `name` and no `short_name`.
    NoName,
    /// No icon of 144 pixels or more for any use (or one that scales).
    NoIcon,
    /// It asks to be shown as a page in the browser (`display: browser`, the default).
    AsPage,
}

impl Why {
    /// Words for a person, Thai and English.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Why::NotSecure => ("เว็บนี้ไม่ได้ใช้การเชื่อมต่อที่ปลอดภัย (HTTPS)", "This site does not use a secure connection (HTTPS)"),
            Why::NoName => ("เว็บนี้ไม่ได้บอกชื่อแอป", "This site gives no name for its app"),
            Why::NoIcon => ("เว็บนี้ไม่มีไอคอนขนาดพอสำหรับแอป", "This site has no icon large enough for an app"),
            Why::AsPage => ("เว็บนี้ขอให้เปิดเป็นหน้าเว็บ ไม่ใช่แอป", "This site asks to be opened as a page, not an app"),
        }
    }
}

impl Manifest {
    /// The name to show: `name`, else `short_name`, else the host.
    pub fn title(&self) -> String {
        self.name.clone().or_else(|| self.short_name.clone()).unwrap_or_else(|| self.start_url.host_str().unwrap_or_default().to_string())
    }

    /// How the app is shown: the first of `display_override` this browser does, else `display`
    /// (Phai Browser's app window does all but tabbed; window-controls-overlay is shown standalone).
    pub fn shown_as(&self) -> Display {
        self.display_override.iter().copied().find(|d| *d != Display::Tabbed).unwrap_or(self.display)
    }

    /// Whether the site can be installed from `document` (the page whose manifest this is), and if
    /// not, why (the first reason found).
    pub fn installable(&self, document: &Url) -> Result<(), Why> {
        if !secure(document) {
            return Err(Why::NotSecure);
        }
        if self.name.is_none() && self.short_name.is_none() {
            return Err(Why::NoName);
        }
        let big = |i: &&Icon| i.purpose.contains(&Purpose::Any) && i.sizes.iter().any(|s| matches!(s, Size::Any) || matches!(*s, Size::Px(w, h) if w.min(h) >= 144));
        if !self.icons.iter().any(|i| big(&i)) {
            return Err(Why::NoIcon);
        }
        if self.shown_as() == Display::Browser {
            return Err(Why::AsPage);
        }
        Ok(())
    }

    /// The icon to draw at `want` pixels for `purpose`: the smallest at or above it, else the
    /// largest below it; a drawing that scales (`any`) when no size fits exactly. Square ones first.
    pub fn icon_for(&self, want: u32, purpose: Purpose) -> Option<&Icon> {
        best_icon(&self.icons, want, purpose)
    }

    /// Whether `url` is the app's own (within its scope): it stays in the app's window.
    pub fn owns(&self, url: &Url) -> bool {
        within_scope(url, &self.scope)
    }
}

/// The icon of `icons` to draw at `want` pixels (see [`Manifest::icon_for`]).
pub fn best_icon(icons: &[Icon], want: u32, purpose: Purpose) -> Option<&Icon> {
    let mut best: Option<(&Icon, (u8, u32))> = None;
    for icon in icons.iter().filter(|i| i.purpose.contains(&purpose)) {
        for s in &icon.sizes {
            // the lower the better: exact; above (the least above); scaling; below (the largest)
            let rank = match *s {
                Size::Px(w, h) if w != h => continue,
                Size::Px(w, _) if w == want => (0, 0),
                Size::Px(w, _) if w > want => (1, w - want),
                Size::Any => (2, 0),
                Size::Px(w, _) => (3, want - w),
            };
            if best.is_none_or(|(_, r)| rank < r) {
                best = Some((icon, rank));
            }
        }
    }
    best.map(|(i, _)| i).or_else(|| icons.iter().find(|i| i.purpose.contains(&purpose)))
}

/// A secure context for installing: HTTPS, or the machine itself over HTTP (localhost,
/// 127.0.0.0/8, ::1, a name under .localhost), as browsers take it.
pub fn secure(url: &Url) -> bool {
    match url.scheme() {
        "https" => true,
        "http" => match url.host() {
            Some(url::Host::Domain(d)) => {
                let d = d.trim_end_matches('.').to_ascii_lowercase();
                d == "localhost" || d.ends_with(".localhost")
            }
            Some(url::Host::Ipv4(a)) => a.is_loopback(),
            Some(url::Host::Ipv6(a)) => a.is_loopback(),
            None => false,
        },
        _ => false,
    }
}

/// The specification's "within scope": the same origin, and the path starting with the scope's.
pub fn within_scope(url: &Url, scope: &Url) -> bool {
    url.origin() == scope.origin() && url.path().starts_with(scope.path())
}

/// The default scope: `start` without its query, fragment and last path segment.
fn default_scope(start: &Url) -> Url {
    let mut s = start.clone();
    s.set_query(None);
    s.set_fragment(None);
    let path = s.path().to_string();
    let cut = path.rfind('/').map_or(1, |i| i + 1);
    s.set_path(&path[..cut]);
    s
}

/// A text member: a string, trimmed, not empty, cut to [`MAX_NAME`] characters.
fn text(v: Option<&serde_json::Value>) -> Option<String> {
    let s = v?.as_str()?.trim();
    (!s.is_empty()).then(|| s.chars().take(MAX_NAME).collect())
}

/// The specification's "processing a manifest": `text` as fetched from `manifest_url`, for the
/// page at `document_url`. Text that is no JSON object (or too big) is taken as `{}`: every member
/// then has its default, as the specification says.
pub fn process(text_in: &str, manifest_url: &Url, document_url: &Url) -> Manifest {
    let json: serde_json::Map<String, serde_json::Value> = if text_in.len() > MAX_BYTES {
        Default::default()
    } else {
        // a byte order mark before the JSON is allowed (the text is UTF-8 decoded)
        match serde_json::from_str::<serde_json::Value>(text_in.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => Default::default(),
        }
    };
    let get = |k: &str| json.get(k);
    let mut document = document_url.clone();
    document.set_fragment(None);

    // start_url: of the document's origin, else the document
    let start_url = get("start_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| manifest_url.join(s.trim()).ok())
        .filter(|u| u.origin() == document.origin())
        .unwrap_or_else(|| document.clone());

    // id: start_url's origin with the path given; its fragment dropped
    let mut id = get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .and_then(|s| {
            let origin = Url::parse(&start_url.origin().ascii_serialization()).ok()?;
            origin.join(s).ok()
        })
        .filter(|u| u.origin() == start_url.origin())
        .unwrap_or_else(|| start_url.clone());
    id.set_fragment(None);

    // scope: of the document's origin, holding start_url; else start_url's folder
    let scope = get("scope")
        .and_then(|v| v.as_str())
        .and_then(|s| manifest_url.join(s).ok())
        .map(|mut u| {
            u.set_query(None);
            u.set_fragment(None);
            u
        })
        .filter(|u| u.origin() == document.origin() && within_scope(&start_url, u))
        .unwrap_or_else(|| default_scope(&start_url));

    let display = get("display").and_then(|v| v.as_str()).and_then(Display::of).filter(|d| !matches!(d, Display::WindowControlsOverlay | Display::Tabbed)).unwrap_or(Display::Browser);
    let display_override = get("display_override")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().and_then(Display::of)).take(10).collect())
        .unwrap_or_default();

    let icons = get("icons").map(|v| images(v, manifest_url)).unwrap_or_default();

    let shortcuts = get("shortcuts")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    let s = s.as_object()?;
                    let name = text(s.get("name"))?;
                    let url = manifest_url.join(s.get("url")?.as_str()?.trim()).ok().filter(|u| within_scope(u, &scope))?;
                    Some(Shortcut { name, short_name: text(s.get("short_name")), description: text(s.get("description")), url, icons: s.get("icons").map(|v| images(v, manifest_url)).unwrap_or_default() })
                })
                .take(MAX_SHORTCUTS)
                .collect()
        })
        .unwrap_or_default();

    let colour = |k: &str| get(k).and_then(|v| v.as_str()).and_then(color::parse);
    Manifest {
        id,
        start_url,
        scope,
        name: text(get("name")),
        short_name: text(get("short_name")),
        description: text(get("description")),
        display,
        display_override,
        icons,
        shortcuts,
        theme_color: colour("theme_color"),
        background_color: colour("background_color"),
        orientation: text(get("orientation")),
        lang: text(get("lang")),
        rtl: get("dir").and_then(|v| v.as_str()).is_some_and(|d| d.trim().eq_ignore_ascii_case("rtl")),
    }
}

/// The specification's "processing image resources": each with a `src` that resolves, its sizes,
/// type and purposes; one whose `purpose` names nothing known is left out.
fn images(v: &serde_json::Value, base: &Url) -> Vec<Icon> {
    let Some(list) = v.as_array() else { return Vec::new() };
    list.iter()
        .filter_map(|i| {
            let i = i.as_object()?;
            let src = base.join(i.get("src")?.as_str()?.trim()).ok()?;
            if !matches!(src.scheme(), "http" | "https" | "data") {
                return None;
            }
            let sizes = i.get("sizes").and_then(|v| v.as_str()).map(sizes).unwrap_or_default();
            let kind = i.get("type").and_then(|v| v.as_str()).map(|t| t.trim().to_ascii_lowercase()).unwrap_or_default();
            let purpose = match i.get("purpose").and_then(|v| v.as_str()).map(str::trim).filter(|p| !p.is_empty()) {
                None => vec![Purpose::Any],
                Some(p) => {
                    let mut v: Vec<Purpose> = Vec::new();
                    for w in p.split_ascii_whitespace() {
                        let one = match w.to_ascii_lowercase().as_str() {
                            "any" => Purpose::Any,
                            "monochrome" => Purpose::Monochrome,
                            "maskable" => Purpose::Maskable,
                            _ => continue,
                        };
                        if !v.contains(&one) {
                            v.push(one);
                        }
                    }
                    if v.is_empty() {
                        return None;
                    }
                    v
                }
            };
            Some(Icon { src, sizes, kind, purpose })
        })
        .take(MAX_ICONS)
        .collect()
}

/// HTML's `sizes`: `any`, or width `x` height (digits, no leading zero), separated by spaces.
fn sizes(s: &str) -> Vec<Size> {
    let digits = |d: &str| -> Option<u32> { (!d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) && !d.starts_with('0')).then(|| d.parse().ok()).flatten() };
    s.split_ascii_whitespace()
        .filter_map(|w| {
            if w.eq_ignore_ascii_case("any") {
                return Some(Size::Any);
            }
            let (a, b) = w.split_once(['x', 'X'])?;
            Some(Size::Px(digits(a)?, digits(b)?))
        })
        .take(32)
        .collect()
}

#[cfg(test)]
mod tests;
