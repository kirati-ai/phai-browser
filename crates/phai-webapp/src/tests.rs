//! The specification's cases, member by member, and what a hostile or broken manifest may hold.

use super::*;

fn u(s: &str) -> Url {
    Url::parse(s).unwrap()
}

const DOC: &str = "https://app.example/shop/index.html?x=1#top";
const MAN: &str = "https://app.example/shop/manifest.json";

fn p(json: &str) -> Manifest {
    process(json, &u(MAN), &u(DOC))
}

#[test]
fn nothing_given_gives_every_default() {
    for text in ["", "{}", "[]", "null", "\"x\"", "{not json", "42"] {
        let m = p(text);
        assert_eq!(m.start_url, u("https://app.example/shop/index.html?x=1"), "{text:?}: the document, without its fragment");
        assert_eq!(m.id, m.start_url);
        assert_eq!(m.scope, u("https://app.example/shop/"));
        assert_eq!(m.display, Display::Browser);
        assert!(m.name.is_none() && m.icons.is_empty() && m.shortcuts.is_empty() && m.theme_color.is_none());
        assert_eq!(m.installable(&u(DOC)), Err(Why::NoName));
    }
    // a byte order mark is not an error
    assert_eq!(p("\u{feff}{\"name\":\"A\"}").name.as_deref(), Some("A"));
}

#[test]
fn start_url_is_of_the_documents_origin() {
    assert_eq!(p(r#"{"start_url":"app?home"}"#).start_url, u("https://app.example/shop/app?home"), "resolved against the manifest");
    assert_eq!(p(r#"{"start_url":"/"}"#).start_url, u("https://app.example/"));
    for other in [r#"{"start_url":"https://evil.example/"}"#, r#"{"start_url":"http://app.example/"}"#, r#"{"start_url":5}"#, r#"{"start_url":""}"#, r#"{"start_url":"https://[bad"}"#] {
        assert_eq!(p(other).start_url, u("https://app.example/shop/index.html?x=1"), "{other}");
    }
    // a manifest on another server (a CDN): start_url still must be the document's origin
    let m = process(r#"{"start_url":"/"}"#, &u("https://cdn.example/m.json"), &u(DOC));
    assert_eq!(m.start_url, u("https://app.example/shop/index.html?x=1"));
    let m = process(r#"{"start_url":"https://app.example/go"}"#, &u("https://cdn.example/m.json"), &u(DOC));
    assert_eq!(m.start_url, u("https://app.example/go"));
}

#[test]
fn id_is_a_path_on_start_urls_origin() {
    assert_eq!(p(r#"{"start_url":"/a?b","id":"mail"}"#).id, u("https://app.example/mail"));
    assert_eq!(p(r#"{"start_url":"/a","id":"/x/y#frag"}"#).id, u("https://app.example/x/y"), "fragment dropped");
    assert_eq!(p(r#"{"start_url":"/a","id":"https://evil.example/x"}"#).id, u("https://app.example/a"), "another origin: start_url");
    assert_eq!(p(r#"{"start_url":"/a#b","id":""}"#).id, u("https://app.example/a"));
    assert_eq!(p(r#"{"start_url":"/a","id":7}"#).id, u("https://app.example/a"));
}

#[test]
fn scope_holds_start_url() {
    assert_eq!(p(r#"{"start_url":"/shop/a/b.html"}"#).scope, u("https://app.example/shop/a/"));
    assert_eq!(p(r#"{"start_url":"/shop/a/"}"#).scope, u("https://app.example/shop/a/"));
    assert_eq!(p(r#"{"start_url":"/","scope":"/"}"#).scope, u("https://app.example/"));
    assert_eq!(p(r#"{"start_url":"/shop/x","scope":"/shop/?q#f"}"#).scope, u("https://app.example/shop/"), "query and fragment dropped");
    // start_url outside the scope given, or another origin: the default
    assert_eq!(p(r#"{"start_url":"/other/x","scope":"/shop/"}"#).scope, u("https://app.example/other/"));
    assert_eq!(p(r#"{"start_url":"/shop/x","scope":"https://evil.example/"}"#).scope, u("https://app.example/shop/"));
    let m = p(r#"{"start_url":"/shop/x","scope":"/shop"}"#);
    assert!(m.owns(&u("https://app.example/shop/y")) && m.owns(&u("https://app.example/shopping")), "a prefix of the path, as the specification says");
    assert!(!m.owns(&u("https://app.example/")) && !m.owns(&u("http://app.example/shop/x")) && !m.owns(&u("https://evil.example/shop/x")));
}

#[test]
fn display_and_its_override() {
    assert_eq!(p(r#"{"display":"standalone"}"#).display, Display::Standalone);
    assert_eq!(p(r#"{"display":" MINIMAL-UI "}"#).display, Display::MinimalUi);
    assert_eq!(p(r#"{"display":"window-controls-overlay"}"#).display, Display::Browser, "only in display_override");
    assert_eq!(p(r#"{"display":"kiosk"}"#).display, Display::Browser);
    let m = p(r#"{"display":"browser","display_override":["tabbed","bogus","window-controls-overlay","standalone"]}"#);
    assert_eq!(m.display_override, vec![Display::Tabbed, Display::WindowControlsOverlay, Display::Standalone]);
    assert_eq!(m.shown_as(), Display::WindowControlsOverlay, "tabbed is passed over");
}

#[test]
fn icons_as_image_resources() {
    let m = p(r#"{"icons":[
        {"src":"i/192.png","sizes":"192x192","type":"Image/PNG"},
        {"src":"/512.png","sizes":"512X512 1024x1024","purpose":"maskable any"},
        {"src":"s.svg","sizes":"any","purpose":"monochrome"},
        {"src":"bad.png","purpose":"bogus"},
        {"src":"https://cdn.example/x.png","sizes":"064x64 0x0 12x 48x48"},
        {"sizes":"48x48"},
        {"src":5},
        {"src":"javascript:alert(1)"},
        {"src":"file:///etc/passwd"},
        "not an object"
    ]}"#);
    assert_eq!(m.icons.len(), 4, "{:?}", m.icons);
    assert_eq!(m.icons[0].src, u("https://app.example/shop/i/192.png"));
    assert_eq!(m.icons[0].kind, "image/png");
    assert_eq!(m.icons[0].purpose, vec![Purpose::Any]);
    assert_eq!(m.icons[1].sizes, vec![Size::Px(512, 512), Size::Px(1024, 1024)]);
    assert_eq!(m.icons[1].purpose, vec![Purpose::Maskable, Purpose::Any]);
    assert_eq!(m.icons[2].sizes, vec![Size::Any]);
    assert_eq!(m.icons[3].src, u("https://cdn.example/x.png"), "another server: allowed");
    assert_eq!(m.icons[3].sizes, vec![Size::Px(48, 48)], "a leading zero, zero and a half size are not sizes");
    // the one to draw
    assert_eq!(m.icon_for(192, Purpose::Any).unwrap().src.path(), "/shop/i/192.png");
    assert_eq!(m.icon_for(256, Purpose::Any).unwrap().src.path(), "/512.png", "the least above");
    assert_eq!(m.icon_for(2048, Purpose::Any).unwrap().src.path(), "/512.png", "the largest below (1024 of it)");
    assert_eq!(m.icon_for(16, Purpose::Monochrome).unwrap().src.path(), "/shop/s.svg");
    assert!(m.icon_for(16, Purpose::Maskable).is_some());
    // a thousand icons: a hundred kept
    let many = format!("{{\"icons\":[{}]}}", vec![r#"{"src":"a.png","sizes":"192x192"}"#; 1000].join(","));
    assert_eq!(p(&many).icons.len(), MAX_ICONS);
}

#[test]
fn names_colours_and_the_rest() {
    let m = p(r##"{"name":"  ร้านไผ่  ","short_name":"","description":7,"theme_color":"#0a7","background_color":"nonsense","dir":"RTL","lang":"th","orientation":"portrait"}"##);
    assert_eq!(m.name.as_deref(), Some("ร้านไผ่"));
    assert_eq!(m.short_name, None, "empty is not a name");
    assert_eq!(m.description, None);
    assert_eq!(m.theme_color, Some([0, 0xaa, 0x77]));
    assert_eq!(m.background_color, None);
    assert!(m.rtl);
    assert_eq!((m.lang.as_deref(), m.orientation.as_deref()), (Some("th"), Some("portrait")));
    assert_eq!(m.title(), "ร้านไผ่");
    assert_eq!(p("{}").title(), "app.example");
    let long = format!("{{\"name\":\"{}\"}}", "ก".repeat(5000));
    assert_eq!(p(&long).name.unwrap().chars().count(), MAX_NAME);
}

#[test]
fn shortcuts_stay_in_scope() {
    let m = p(r#"{"start_url":"/shop/","shortcuts":[
        {"name":"ตะกร้า","url":"cart","icons":[{"src":"c.png","sizes":"96x96"}]},
        {"name":"","url":"x"},
        {"name":"ออก","url":"/elsewhere"},
        {"name":"ไกล","url":"https://evil.example/shop/"},
        {"url":"y"},
        {"name":"ค้นหา","short_name":"หา","url":"find?q"}
    ]}"#);
    let names: Vec<_> = m.shortcuts.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["ตะกร้า", "ค้นหา"]);
    assert_eq!(m.shortcuts[0].url, u("https://app.example/shop/cart"));
    assert_eq!(m.shortcuts[0].icons.len(), 1);
    assert_eq!(m.shortcuts[1].short_name.as_deref(), Some("หา"));
    let many = format!("{{\"start_url\":\"/\",\"scope\":\"/\",\"shortcuts\":[{}]}}", vec![r#"{"name":"a","url":"/a"}"#; 500].join(","));
    assert_eq!(p(&many).shortcuts.len(), MAX_SHORTCUTS);
}

#[test]
fn what_can_be_installed() {
    let ok = r#"{"name":"A","display":"standalone","icons":[{"src":"a.png","sizes":"192x192"}]}"#;
    assert_eq!(p(ok).installable(&u(DOC)), Ok(()));
    assert_eq!(p(r#"{"short_name":"A","display":"minimal-ui","icons":[{"src":"a.svg","sizes":"any"}]}"#).installable(&u(DOC)), Ok(()));
    assert_eq!(p(r#"{"name":"A","display":"standalone","icons":[{"src":"a.png","sizes":"96x96"}]}"#).installable(&u(DOC)), Err(Why::NoIcon));
    assert_eq!(p(r#"{"name":"A","display":"standalone","icons":[{"src":"a.png","sizes":"192x192","purpose":"maskable"}]}"#).installable(&u(DOC)), Err(Why::NoIcon), "an icon for any use is needed");
    assert_eq!(p(r#"{"name":"A","icons":[{"src":"a.png","sizes":"192x192"}]}"#).installable(&u(DOC)), Err(Why::AsPage));
    assert_eq!(p(r#"{"name":"A","display":"browser","display_override":["standalone"],"icons":[{"src":"a.png","sizes":"192x192"}]}"#).installable(&u(DOC)), Ok(()));
    // where the page is
    let doc = |s: &str| process(ok, &u(s), &u(s)).installable(&u(s));
    assert_eq!(doc("http://app.example/"), Err(Why::NotSecure));
    for here in ["http://localhost:8080/", "http://127.0.0.1/", "http://127.5.5.5/", "http://[::1]/", "http://phai.localhost/", "https://example.org/"] {
        assert_eq!(doc(here), Ok(()), "{here}");
    }
    for no in ["http://192.168.1.10/", "file:///C:/a.html", "data:text/html,x", "http://localhost.example/"] {
        assert_eq!(doc(no), Err(Why::NotSecure), "{no}");
    }
}

#[test]
fn broken_and_hostile_manifests_never_panic() {
    // every cut of a real manifest, and each byte changed to each kind of trouble
    let real = r##"{"name":"ไผ่","short_name":"ไผ่","id":"/?a","start_url":"./?src=pwa","scope":"./","display":"standalone","display_override":["window-controls-overlay"],"theme_color":"hsl(160 100% 33%)","background_color":"#fff","icons":[{"src":"icon-192.png","sizes":"192x192","type":"image/png"},{"src":"icon-512.png","sizes":"512x512","purpose":"any maskable"}],"shortcuts":[{"name":"ใหม่","url":"./new","icons":[{"src":"n.png","sizes":"96x96"}]}]}"##;
    assert_eq!(p(real).installable(&u(DOC)), Ok(()));
    for cut in 0..real.len() {
        if real.is_char_boundary(cut) {
            let _ = p(&real[..cut]);
        }
    }
    let bytes = real.as_bytes();
    for i in 0..bytes.len() {
        for b in [b'"', b'{', b']', b'\\', b'0', b' ', 0xff] {
            let mut v = bytes.to_vec();
            v[i] = b;
            let _ = p(&String::from_utf8_lossy(&v));
        }
    }
    // deep nesting, huge numbers, a text over the limit
    let _ = p(&format!("{}{}", "[".repeat(10_000), "]".repeat(10_000)));
    let _ = p(r#"{"icons":[{"src":"a","sizes":"99999999999x99999999999"}],"start_url":1e999}"#);
    assert_eq!(p(&format!("{{\"name\":\"{}\"}}", "a".repeat(MAX_BYTES))).name, None, "over the limit: none read");
}
