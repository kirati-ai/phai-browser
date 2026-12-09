//! Phai Browser's own readers fuzzed (docs/security.md ส7), through phai-os's phai-fuzz (its
//! mutator and runner): `phai-browser --fuzz all [--minutes M] [--only a,b]`, `--fuzz list`,
//! `--fuzz run NAME`, `--fuzz replay NAME FILE`. Each reader takes what came from outside (a file
//! of the profile, a page, a server's answer, a person's typing, a list of sites, a stylesheet) and
//! may refuse it, but must not panic, hang or run out of memory. Run before each release.

use phai_fuzz::Target;

fn t(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The runner's server's folder: a page and a test made once, for every input.
fn wpt_root() -> &'static std::path::Path {
    static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("phai-browser-fuzz-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("css/a"));
        let _ = std::fs::write(dir.join("css/a/t.html"), "<!doctype html><title>t</title>");
        let _ = std::fs::write(dir.join("css/a/t.any.js"), "// META: script=/resources/x.js\ntest(()=>{})");
        dir
    })
}

pub fn all() -> Vec<Target> {
    vec![
        // a profile's permissions.txt (permissions.rs): read, written and read again the same
        Target {
            name: "permissions-file",
            text: true,
            seeds: || vec![t("http://127.0.0.1:8765\tnotifications\tallow\nhttps://th.wikipedia.org\tgeolocation\tblock\n"), t("# x\n\t\t\n")],
            run: |b| {
                let kept = crate::permissions::parse(&text(b));
                let again = crate::permissions::parse(&crate::permissions::unparse(&kept));
                assert_eq!(kept.len(), again.len(), "written and read again, the same decisions");
            },
        },
        // a list of sites known to harm (safelist.rs), line by line
        Target {
            name: "safelist",
            text: true,
            seeds: || vec![t("bad.example\n0.0.0.0 ads.bad.example # x\n*.scam.co.th\n127.0.0.1 localhost\n")],
            run: |b| {
                for line in text(b).lines() {
                    if let Some(site) = crate::safelist::site_of_line(line) {
                        assert!(site.contains('.') && !site.contains(char::is_whitespace), "{site:?}");
                    }
                }
            },
        },
        // what a person types in the address box (page.rs), with and without a search engine
        Target {
            name: "address",
            text: true,
            seeds: || vec![t("th.wikipedia.org"), t("D:\\docs\\a.md"), t("ไผ่ คือ อะไร"), t("http://[::1]:80/a?b#c"), t("\\\\server\\share")],
            run: |b| {
                let typed = text(b);
                for engine in [None, Some("google"), Some("duckduckgo")] {
                    if let Some(u) = crate::page::address_with(&typed, engine) {
                        let _ = crate::page::insecure(&u);
                        let _ = crate::safelist::listed(&u);
                    }
                }
            },
        },
        // a Markdown file shown as a page (markdown.rs)
        Target {
            name: "markdown",
            text: true,
            seeds: || vec![t("# หัวข้อ\n\n- ก\n  - ข\n\n| a | b |\n|---|:-:|\n| 1 | 2 |\n\n```rust\nfn x() {}\n```\n> quote **หนา** [a](b.md) ![i](p.png)\n"), t("<script>x</script> *a* _b_ `c` ~~d~~")],
            run: |b| {
                let html = crate::markdown::page(&text(b), "file:///C:/a.md", "a");
                assert!(!html.contains("<script>x"), "a page's script never comes through");
            },
        },
        // history and bookmarks files (places.rs)
        Target {
            name: "places-file",
            text: true,
            seeds: || vec![t("1700000000\thttps://phai-erp.monrak.net/\tPhai ERP\n12\thttps://a/\t\n")],
            run: |b| {
                let _ = crate::places::parse(&text(b));
            },
        },
        // a release as GitHub or a site answers, and a setup's signature (Studio's phai-update)
        Target {
            name: "update-answer",
            text: true,
            seeds: || {
                vec![
                    t(r#"{"tag_name":"v1.0.1","assets":[{"name":"Phai-Browser-1.0.1-setup.exe","browser_download_url":"https://github.com/kirati-ai/phai-browser/releases/download/v1.0.1/Phai-Browser-1.0.1-setup.exe","digest":"sha256:00"}]}"#),
                    t(r#"{"version":"1.0.1","file":"X-1.0.1-setup.exe","url":"https://x.example/files/X-1.0.1-setup.exe","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}"#),
                    t(&"ab".repeat(64)),
                ]
            },
            run: |b| {
                let s = text(b);
                let _ = phai_update::release_of(&s, "kirati-ai/phai-browser");
                let _ = phai_update::site_release_of(&s, "https://x.example/");
                let _ = phai_update::is_newer(&s, "1.0.0");
                assert!(!phai_update::signed_by("X-1.0.1-setup.exe", b, &s, &[[1u8; 32]]), "nothing passes for a key no one holds");
                let _ = phai_update::key_of_hex(&s);
            },
        },
        // a downloaded file's name from its address (download.rs)
        Target {
            name: "download-name",
            text: true,
            seeds: || vec![t("https://example.org/a/%E0%B8%A3%E0%B8%B2%E0%B8%A2%E0%B8%87%E0%B8%B2%E0%B8%99.PDF?x=1"), t("https://example.org/a%3Ab%7C.zip"), t("https://x/CON.txt")],
            run: |b| {
                if let Ok(u) = url::Url::parse(&text(b)) {
                    let _ = crate::download::is_file(&u);
                    let name = crate::download::name_for(&u, &std::env::temp_dir().join("phai-browser-fuzz-none"));
                    assert!(!name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']), "a name Windows takes: {name:?}");
                }
            },
        },
        // stylesheets through Phai's Stylo (phai-css-style: counters, @counter-style, containment,
        // breaks, orthogonal flows, text-combine-upright, ::-webkit-scrollbar)
        Target {
            name: "css",
            text: true,
            seeds: || {
                vec![
                    t("@counter-style thai-x { system: numeric; symbols: '๐' '๑' '๒' '๓' '๔' '๕' '๖' '๗' '๘' '๙'; range: 1 infinite; pad: 3 '๐'; prefix: '('; suffix: ') '; negative: '-'; fallback: decimal; speak-as: auto }\nol { list-style: thai-x; counter-reset: a 2 b; counter-increment: a -1; counter-set: b 5 }\nli::marker { content: counter(a, thai) '.' counters(b, '-', lower-roman) }"),
                    t("div { contain: strict; content-visibility: auto; break-inside: avoid; column-count: 3; column-span: all; writing-mode: vertical-rl; text-combine-upright: digits 3; text-orientation: mixed; flow: x }"),
                    t("::-webkit-scrollbar { width: 8px } ::-webkit-scrollbar-thumb:hover { background: red } @supports (contain: paint) { @media (min-width: 1px) { a { color: red } } }"),
                ]
            },
            run: |b| {
                use style::context::QuirksMode;
                use style::media_queries::MediaList;
                use style::servo_arc::Arc;
                use style::shared_lock::SharedRwLock;
                use style::stylesheets::{AllowImportRules, Origin, Stylesheet};
                let lock = SharedRwLock::new();
                let url = url::Url::parse("https://example.org/a.css").expect("an address");
                let media = Arc::new(lock.wrap(MediaList::empty()));
                let _ = Stylesheet::from_str(&text(b), url.into(), Origin::Author, media, lock, None, None, QuirksMode::NoQuirks, AllowImportRules::Yes);
            },
        },
        // the WPT runner's server (wpt.rs): what a test page asks of it
        Target {
            name: "wpt-server",
            text: true,
            seeds: || vec![t("/css/a/t.html"), t("/css/a/t.any.html?x=1"), t("/resources/testharnessreport.js"), t("/../../Windows/win.ini"), t("/css/%2e%2e/%2e%2e/x")],
            run: |b| {
                let target = text(b);
                let (code, _, body, _) = crate::wpt::respond(wpt_root(), 8000, &target);
                // never a file from outside the folder
                if code == 200 && (target.contains("..") || target.to_ascii_lowercase().contains("%2e")) {
                    assert!(!String::from_utf8_lossy(&body).contains("[fonts]"), "a file outside the folder served for {target:?}");
                }
            },
        },
    ]
}
