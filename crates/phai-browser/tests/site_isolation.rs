//! ส5 (docs/security.md): the browser's guard in front of a site's process (Servo's
//! constellation, site_lock.rs) and Opaque Response Blocking (Servo's net, orb.rs), tested
//! here because Servo's own crates cannot be tested from this workspace.

use net::orb::{ByHeaders, ByPrefix, by_body, by_headers, by_prefix};
use net_traits::mime_classifier::MimeClassifier;
use net_traits::response::Response;
use net_traits::{CookieSource, CoreResourceMsg};
use servo_base::generic_channel;
use servo_base::id::HistoryStateId;
use servo_constellation::site_lock::{SiteLock, Verdict, check_resource_message, check_web_storage};
use servo_url::{Host, ServoUrl};
use storage_traits::webstorage_thread::WebStorageThreadMsg;
// the public suffix list, as the browser reads it
use servo_default_resources as _;

mod site_lock {
    use super::*;



    fn url(text: &str) -> ServoUrl {
        ServoUrl::parse(text).unwrap()
    }

    fn site(text: &str) -> SiteLock {
        SiteLock::for_page(&url(text), false)
    }

    #[test]
    fn a_site_is_its_registered_domain() {
        let lock = site("https://www.example.com/");
        assert!(lock.allows_url(&url("https://mail.example.com/")));
        assert!(lock.allows_url(&url("http://example.com:8080/")));
        assert!(!lock.allows_url(&url("https://example.org/")));
        assert!(!lock.allows_url(&url("https://example.com.evil.test/")));
        assert!(lock.allows_url(&url("data:text/html,x")), "opaque: owns nothing");
        let ip = site("http://127.0.0.1:8000/");
        assert!(ip.allows_url(&url("http://127.0.0.1:9000/")));
        assert!(!ip.allows_url(&url("http://127.0.0.2/")));
        assert_eq!(SiteLock::for_page(&url("https://a.test/"), true), SiteLock::Opaque(Some(Host::Domain("a.test".into()))));
        assert!(!SiteLock::Opaque(None).allows_url(&url("https://a.test/")));
    }

    #[test]
    fn another_sites_cookie_is_refused() {
        let lock = site("https://a.test/");
        let (sender, receiver) = generic_channel::channel().unwrap();
        let message = CoreResourceMsg::GetCookiesForUrl(url("https://b.test/"), sender, CookieSource::NonHTTP);
        assert!(matches!(check_resource_message(&lock, message), Verdict::Refuse));
        assert!(receiver.recv().unwrap().is_empty(), "answered empty, never left waiting");

        let (sender, _receiver) = generic_channel::channel().unwrap();
        let own = CoreResourceMsg::GetCookiesForUrl(url("https://www.a.test/"), sender, CookieSource::NonHTTP);
        assert!(matches!(check_resource_message(&lock, own), Verdict::Forward(_)));

        let (sender, receiver) = generic_channel::channel().unwrap();
        let http_only = CoreResourceMsg::GetCookiesForUrl(url("https://a.test/"), sender, CookieSource::HTTP);
        assert!(matches!(check_resource_message(&lock, http_only), Verdict::Refuse));
        assert!(receiver.recv().unwrap().is_empty());

        let (sender, receiver) = generic_channel::channel().unwrap();
        let text = CoreResourceMsg::GetCookieStringForUrl(url("https://b.test/"), sender, CookieSource::NonHTTP);
        assert!(matches!(check_resource_message(&lock, text), Verdict::Refuse));
        assert_eq!(receiver.recv().unwrap(), None);
    }

    #[test]
    fn the_browsers_own_messages_are_refused() {
        let lock = site("https://a.test/");
        let (sender, _r) = generic_channel::channel().unwrap();
        assert!(matches!(check_resource_message(&lock, CoreResourceMsg::DeleteCookies(None, Some(sender))), Verdict::Refuse));
        let (sender, _r) = generic_channel::channel().unwrap();
        assert!(matches!(check_resource_message(&lock, CoreResourceMsg::ListCookies(sender)), Verdict::Refuse));
        assert!(matches!(check_resource_message(&lock, CoreResourceMsg::ClearCache(None)), Verdict::Refuse));
        let (sender, _r) = generic_channel::channel().unwrap();
        assert!(matches!(check_resource_message(&lock, CoreResourceMsg::DeleteCookiesForSites(vec!["b.test".into()], sender)), Verdict::Refuse));
    }

    #[test]
    fn history_states_belong_to_their_site() {
        let a = site("https://a.test/");
        let b = site("https://b.test/");
        servo_base::id::PipelineNamespace::install(servo_base::id::TEST_NAMESPACE);
        let id = HistoryStateId::new();
        assert!(matches!(check_resource_message(&a, CoreResourceMsg::SetHistoryState(id, vec![1])), Verdict::Forward(_)));
        assert!(matches!(check_resource_message(&b, CoreResourceMsg::SetHistoryState(id, vec![2])), Verdict::Refuse));
        let (sender, receiver) = generic_channel::channel().unwrap();
        assert!(matches!(check_resource_message(&b, CoreResourceMsg::GetHistoryState(id, sender)), Verdict::Refuse));
        assert_eq!(receiver.recv().unwrap(), None);
        match check_resource_message(&b, CoreResourceMsg::RemoveHistoryStates(vec![id])) {
            Verdict::Forward(CoreResourceMsg::RemoveHistoryStates(ids)) => assert!(ids.is_empty()),
            _ => panic!("removing is forwarded with only the process's own states"),
        }
        let (sender, _receiver) = generic_channel::channel().unwrap();
        assert!(matches!(check_resource_message(&a, CoreResourceMsg::GetHistoryState(id, sender)), Verdict::Forward(_)));
    }

    #[test]
    fn web_storage_of_another_site_is_refused() {
        let lock = site("https://a.test/");
        let webview = servo_base::id::TEST_WEBVIEW_ID;
        let (sender, _r) = generic_channel::channel().unwrap();
        let other = WebStorageThreadMsg::GetItem(sender, storage_traits::webstorage_thread::WebStorageType::Local, webview, url("https://b.test/").origin(), "k".into());
        assert!(!check_web_storage(&lock, &other));
        let (sender, _r) = generic_channel::channel().unwrap();
        let own = WebStorageThreadMsg::GetItem(sender, storage_traits::webstorage_thread::WebStorageType::Local, webview, url("https://a.test/").origin(), "k".into());
        assert!(check_web_storage(&lock, &own));
    }

}

mod opaque_response_blocking {
    use super::*;



    fn response(content_type: Option<&str>, status: u16, nosniff: bool) -> Response {
        let mut response = Response::new(servo_url::ServoUrl::parse("https://b.test/x").unwrap(), net_traits::ResourceFetchTiming::new(net_traits::ResourceTimingType::None));
        if let Some(content_type) = content_type {
            response.headers.insert(http::header::CONTENT_TYPE, content_type.parse().unwrap());
        }
        if nosniff {
            response.headers.insert(http::header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
        }
        response.status = net_traits::http_status::HttpStatus::new_raw(status, vec![]);
        response
    }

    #[test]
    fn by_its_headers() {
        assert_eq!(by_headers(&response(Some("text/javascript"), 200, false)), ByHeaders::Allow);
        assert_eq!(by_headers(&response(Some("text/css"), 200, true)), ByHeaders::Allow);
        assert_eq!(by_headers(&response(Some("application/pdf"), 200, false)), ByHeaders::Block);
        assert_eq!(by_headers(&response(Some("text/html"), 200, true)), ByHeaders::Block);
        assert_eq!(by_headers(&response(Some("text/plain"), 200, true)), ByHeaders::Block);
        assert_eq!(by_headers(&response(Some("application/json"), 206, false)), ByHeaders::Block);
        assert_eq!(by_headers(&response(Some("image/png"), 200, false)), ByHeaders::Sniff);
        assert_eq!(by_headers(&response(Some("video/mp4"), 206, false)), ByHeaders::Block, "206 without Content-Range from 0");
    }

    #[test]
    fn by_its_body() {
        let json = response(Some("application/json"), 200, false);
        assert!(!by_body(&json, br#"{ "hello": "world" }"#));
        assert!(!by_body(&json, b"{}"));
        assert!(!by_body(&json, "[\"\u{4f60}\u{597d}\"]".as_bytes()));
        assert!(!by_body(&json, b")]}'\n{\"a\":1}"));
        assert!(by_body(&json, b"\"use strict\";\nfunction fn() { return 42; }"));
        let html = response(Some("text/html"), 200, false);
        assert!(!by_body(&html, b"  <!DOCTYPE html><p>x"));
        assert!(!by_body(&html, b"<?xml version=\"1.0\"?><a/>"));
        let utf16 = response(Some("application/json; charset=utf-16"), 200, false);
        let script: Vec<u8> = "var a = 1;".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(by_body(&utf16, &script));
        let font = response(Some("font/ttf"), 200, false);
        assert!(!by_body(&font, &[0, 1, 0, 0, 0, 14, 0, 128, 0, 3, 0, 96, 79, 83, 47, 50]), "a font is no script");
        let latin1 = response(Some("application/json"), 200, false);
        assert!(by_body(&latin1, &[b"var s = 'caf".as_slice(), &[0xe9], b"';"].concat()), "a script in windows-1252 is let through");
        let unlabelled: Vec<u8> = "var a = 1;".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(by_body(&latin1, &unlabelled), "UTF-16 without mark or label is no binary file");
    }

    #[test]
    fn by_its_first_bytes() {
        let classifier = MimeClassifier::default();
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
        assert_eq!(by_prefix(&classifier, &response(Some("text/html"), 200, false), png), ByPrefix::Allow);
        assert_eq!(by_prefix(&classifier, &response(Some("image/png"), 200, false), b"not an image"), ByPrefix::Block);
        assert_eq!(by_prefix(&classifier, &response(Some("text/plain"), 404, false), b"x"), ByPrefix::Block);
        assert_eq!(by_prefix(&classifier, &response(Some("image/png"), 500, false), png), ByPrefix::Block, "an error is blocked even as an image");
        assert_eq!(by_prefix(&classifier, &response(None, 200, false), b"x"), ByPrefix::Allow);
        assert_eq!(by_prefix(&classifier, &response(Some("application/json"), 200, false), b"{}"), ByPrefix::Body);
    }

}
