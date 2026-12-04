//! Passwords as Chrome keeps them: a sign-in seen on a page is offered to be kept; kept, it is
//! filled in the next time that site's sign-in page opens. They are kept in the profile's
//! `passwords.dat`, sealed by Windows for this person on this computer (DPAPI's
//! CryptProtectData, as Chrome keeps its own on Windows): another person, or the file taken to
//! another computer, cannot read it. Elsewhere (Phai Desktop) nothing is kept until it has a
//! sealed store of its own.

use std::path::Path;

/// A sign-in kept: the site (scheme, host and port: `https://accounts.example.com`), the name and
/// the password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Login {
    pub origin: String,
    pub user: String,
    pub pass: String,
}

/// What a page's script says of a sign-in (`console.log` of `__phai_pw__{...}`).
pub const MARK: &str = "__phai_pw__";

/// Put into every page (not a private window's): a sign-in told to Phai Browser as it is sent
/// (the form sent, Enter in the password box, its button clicked).
pub const WATCH_JS: &str = r#"(function () {
  if (window.__phaiPw) return; window.__phaiPw = 1;
  function grab(root) {
    root = root || document;
    var p = root.querySelector && root.querySelector('input[type=password]');
    if (!p || !p.value) return;
    var ins = Array.prototype.slice.call(root.querySelectorAll('input')), i = ins.indexOf(p), u = '';
    for (var k = i - 1; k >= 0; k--) {
      var t = (ins[k].type || 'text').toLowerCase();
      if ((t === 'text' || t === 'email' || t === 'tel') && ins[k].value) { u = ins[k].value; break; }
    }
    console.log('__phai_pw__' + JSON.stringify({ o: location.origin, u: u, p: p.value }));
  }
  document.addEventListener('submit', function (e) { grab(e.target); }, true);
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Enter' && e.target && e.target.type === 'password') grab(e.target.form);
  }, true);
  document.addEventListener('click', function (e) {
    var b = e.target && e.target.closest && e.target.closest('button,input[type=submit]');
    if (b) grab(b.form || document);
  }, true);
})();"#;

/// Fills a kept sign-in into the page (its password box empty), as typed: (name, password).
pub const FILL_JS: &str = r#"(function (u, p) {
  var pw = document.querySelector('input[type=password]');
  if (!pw || pw.value) return '';
  var ins = Array.prototype.slice.call(document.querySelectorAll('input')), i = ins.indexOf(pw);
  function put(el, v) {
    el.focus(); el.value = v;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  for (var k = i - 1; k >= 0; k--) {
    var t = (ins[k].type || 'text').toLowerCase();
    if (t === 'text' || t === 'email' || t === 'tel') { if (u && !ins[k].value) put(ins[k], u); break; }
  }
  put(pw, p); pw.blur();
  return 'filled';
})"#;

/// A sign-in from a page's message (`__phai_pw__{"o":..,"u":..,"p":..}`).
pub fn from_message(msg: &str) -> Option<Login> {
    let v: serde_json::Value = serde_json::from_str(msg.strip_prefix(MARK)?).ok()?;
    let login = Login { origin: v["o"].as_str()?.to_string(), user: v["u"].as_str().unwrap_or("").to_string(), pass: v["p"].as_str()?.to_string() };
    (login.origin.starts_with("http") && !login.pass.is_empty()).then_some(login)
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// The kept sign-ins as text (a line each: site, name, password, by tabs).
pub fn to_text(all: &[Login]) -> String {
    all.iter().map(|l| format!("{}\t{}\t{}\n", clean(&l.origin), clean(&l.user), clean(&l.pass))).collect()
}

/// The kept sign-ins from their text.
pub fn from_text(text: &str) -> Vec<Login> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            Some(Login { origin: f.next()?.to_string(), user: f.next()?.to_string(), pass: f.next()?.to_string() })
        })
        .collect()
}

/// The sign-ins kept in `dir` (none when there are none, or they cannot be unsealed here).
pub fn load(dir: &Path) -> Vec<Login> {
    std::fs::read(dir.join("passwords.dat")).ok().and_then(|sealed| unseal(&sealed)).map(|t| from_text(&String::from_utf8_lossy(&t))).unwrap_or_default()
}

/// Keeps `all` in `dir`, sealed.
pub fn save(dir: &Path, all: &[Login]) -> std::io::Result<()> {
    let sealed = seal(to_text(all).as_bytes()).ok_or_else(|| std::io::Error::other("this computer cannot seal passwords"))?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("passwords.dat"), sealed)
}

#[cfg(windows)]
mod dpapi {
    //! Windows' Data Protection API (dpapi.h): bytes sealed for the person signed in to Windows.
    use std::ffi::c_void;

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(input: *const Blob, name: *const u16, entropy: *const Blob, reserved: *mut c_void, prompt: *mut c_void, flags: u32, out: *mut Blob) -> i32;
        fn CryptUnprotectData(input: *const Blob, name: *mut *mut u16, entropy: *const Blob, reserved: *mut c_void, prompt: *mut c_void, flags: u32, out: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h: *mut c_void) -> *mut c_void;
    }

    /// CRYPTPROTECT_UI_FORBIDDEN: never asks anything.
    const QUIET: u32 = 0x1;

    pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
        let input = Blob { len: plain.len() as u32, data: plain.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        unsafe {
            if CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), QUIET, &mut out) == 0 {
                return None;
            }
            let v = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
            LocalFree(out.data as *mut c_void);
            Some(v)
        }
    }

    pub fn unseal(sealed: &[u8]) -> Option<Vec<u8>> {
        let input = Blob { len: sealed.len() as u32, data: sealed.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        unsafe {
            if CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), QUIET, &mut out) == 0 {
                return None;
            }
            let v = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
            LocalFree(out.data as *mut c_void);
            Some(v)
        }
    }
}

#[cfg(windows)]
use dpapi::{seal, unseal};

#[cfg(not(windows))]
fn seal(_: &[u8]) -> Option<Vec<u8>> {
    None
}
#[cfg(not(windows))]
fn unseal(_: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_is_read_kept_sealed_and_read_back() {
        let l = from_message(r#"__phai_pw__{"o":"https://phai-erp.monrak.net","u":"rung","p":"ไผ่\t123"}"#).unwrap();
        assert_eq!((l.origin.as_str(), l.user.as_str()), ("https://phai-erp.monrak.net", "rung"));
        assert!(from_message(r#"__phai_pw__{"o":"file://","u":"","p":"x"}"#).is_none(), "only web sites");
        assert!(from_message("hello").is_none());
        let all = vec![l.clone(), Login { origin: "https://a.example".into(), user: String::new(), pass: "p".into() }];
        let back = from_text(&to_text(&all));
        assert_eq!(back[0].pass, "ไผ่ 123", "a tab in a password becomes a space in the file");
        assert_eq!(back[1].user, "");
        #[cfg(windows)]
        {
            let dir = std::env::temp_dir().join(format!("phai-browser-pw-{}", std::process::id()));
            save(&dir, &all).unwrap();
            let raw = std::fs::read(dir.join("passwords.dat")).unwrap();
            assert!(!String::from_utf8_lossy(&raw).contains("rung"), "sealed, not readable as it is");
            assert_eq!(load(&dir).len(), 2);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
