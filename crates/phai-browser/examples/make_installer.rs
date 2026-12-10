//! Makes Phai Browser's setup program for Windows, `dist/PhaiBrowser-<version>-setup.exe`: Phai
//! Studio's phai-setup (built in ../phai-studio: `cargo build --release -p phai-setup`) with Phai
//! Browser's icon put on it, and packed onto it (phai-pack):
//! - phai-browser.exe (tools/build.ps1 first);
//! - Visual C++'s runtime (msvcp140, vcruntime140, vcruntime140_1: Microsoft's, made to be carried
//!   beside a program);
//! - ANGLE's libEGL.dll and libGLESv2.dll, which Servo's drawing loads on Windows;
//! - THIRD-PARTY-NOTICES.txt: every part's licence and where its source is (installer/notices.rs);
//! - GStreamer for sound and video, exactly the files Servo's own packaging carries: the libraries
//!   in servo/python/servo/gstreamer.py and the plugins in
//!   servo/components/servo/gstreamer_plugin_lists (common and windows), read from them here.
//! The setup installs for the one person (no administrator), with Start menu and desktop
//! shortcuts, an entry in Windows' list of apps with an uninstaller, and Phai Browser registered
//! as a browser (Settings > Default apps).
//!
//!   cargo run --release -p phai-browser --example make_installer   (tools/build.ps1's environment)
//!
//! With `-- runtime`: **Phai Web Runtime**'s setup instead, `dist/PhaiWebRuntime-<version>-setup.exe`
//! (Phai Studio's plan ว5, docs/webview.md there): phai-web-runtime.exe (tools/build-runtime.ps1
//! first) with the same libraries, installed once for every Phai program into
//! `%LOCALAPPDATA%\Phai\WebRuntime` (where phai-webview looks), no shortcuts, its own entry in the
//! list of apps. A program's setup made by Phai Studio's Publish can carry it and install it first.

use std::path::{Path, PathBuf};

include!("../src/kinds.rs");

// THIRD-PARTY-NOTICES.txt, made from what is packed (examples/installer/notices.rs)
#[path = "installer/notices.rs"]
mod notices;

/// The quoted names in the list that starts at `start` in `text` (up to its `]`).
fn quoted_list(text: &str, start: &str) -> Vec<String> {
    let Some(i) = text.find(start) else { return Vec::new() };
    let body = &text[i + start.len()..];
    let body = &body[..body.find(']').unwrap_or(body.len())];
    body.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && !l.starts_with("//"))
        .flat_map(|l| l.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>())
        .collect()
}

#[cfg(windows)]
mod icon {
    //! The setup program's icon made Phai Browser's: Windows' BeginUpdateResource / UpdateResource
    //! (winbase.h), the icon group (GRPICONDIR) pointing at the .ico's images (RT_ICON).
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn BeginUpdateResourceW(file: *const u16, delete_existing: i32) -> isize;
        fn UpdateResourceW(h: isize, kind: usize, name: usize, lang: u16, data: *const c_void, size: u32) -> i32;
        fn EndUpdateResourceW(h: isize, discard: i32) -> i32;
        fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
        fn FreeLibrary(h: isize) -> i32;
        fn EnumResourceNamesW(module: isize, kind: usize, f: extern "system" fn(isize, usize, usize, isize) -> i32, param: isize) -> i32;
        fn EnumResourceLanguagesW(module: isize, kind: usize, name: usize, f: extern "system" fn(isize, usize, usize, u16, isize) -> i32, param: isize) -> i32;
    }
    const RT_ICON: usize = 3;
    const RT_GROUP_ICON: usize = 14;

    extern "system" fn first_name(_: isize, _: usize, name: usize, param: isize) -> i32 {
        unsafe { *(param as *mut usize) = name };
        0
    }
    extern "system" fn first_lang(_: isize, _: usize, _: usize, lang: u16, param: isize) -> i32 {
        unsafe { *(param as *mut u16) = lang };
        0
    }

    fn wide(p: &std::path::Path) -> Vec<u16> {
        p.to_string_lossy().encode_utf16().chain([0]).collect()
    }

    /// Puts `ico` (an .ico file's bytes) on the program at `exe` as its icon.
    pub fn set(exe: &std::path::Path, ico: &[u8]) -> Result<(), String> {
        let w = wide(exe);
        // the program's own icon group: its name and language, so the new one takes its place
        let (mut name, mut lang) = (1usize, 0u16);
        unsafe {
            let m = LoadLibraryExW(w.as_ptr(), 0, 0x2); // LOAD_LIBRARY_AS_DATAFILE
            if m != 0 {
                EnumResourceNamesW(m, RT_GROUP_ICON, first_name, &mut name as *mut usize as isize);
                EnumResourceLanguagesW(m, RT_GROUP_ICON, name, first_lang, &mut lang as *mut u16 as isize);
                FreeLibrary(m);
            }
        }
        if name > 0xFFFF {
            name = 1; // a named group: ours goes in as 1
        }
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let mut group = vec![0u8, 0, 1, 0];
        group.extend((count as u16).to_le_bytes());
        unsafe {
            let h = BeginUpdateResourceW(w.as_ptr(), 0);
            if h == 0 {
                return Err("BeginUpdateResource".into());
            }
            for i in 0..count {
                let e = &ico[6 + 16 * i..6 + 16 * (i + 1)];
                let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
                let at = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
                let id = 100 + i;
                UpdateResourceW(h, RT_ICON, id, lang, ico[at..at + size].as_ptr() as *const c_void, size as u32);
                // GRPICONDIRENTRY: the ICONDIRENTRY's first 12 bytes, then the image's id
                group.extend(&e[..12]);
                group.extend((id as u16).to_le_bytes());
            }
            UpdateResourceW(h, RT_GROUP_ICON, name, lang, group.as_ptr() as *const c_void, group.len() as u32);
            if EndUpdateResourceW(h, 0) == 0 {
                return Err("EndUpdateResource".into());
            }
        }
        Ok(())
    }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the repository");
    let servo = root.join("servo");
    let release = servo.join("target/release");
    let gst = servo.join("target/dependencies/gstreamer/1.0/msvc_x86_64");
    let runtime = std::env::args().any(|a| a == "runtime");
    let version = if runtime { "0.1.0" } else { env!("CARGO_PKG_VERSION") };
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |name: &str, from: PathBuf| {
        let data = std::fs::read(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
        files.push((name.to_string(), data));
    };
    let exe = if runtime { "phai-web-runtime.exe" } else { "phai-browser.exe" };
    add(exe, release.join(exe));
    let system = PathBuf::from(std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32");
    for dll in ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"] {
        add(dll, system.join(dll));
    }
    for dll in ["libEGL.dll", "libGLESv2.dll"] {
        add(dll, release.join(dll));
    }
    let py = std::fs::read_to_string(servo.join("python/servo/gstreamer.py")).expect("Servo's gstreamer.py");
    let mut libs = quoted_list(&py, "GSTREAMER_WIN_DEPENDENCY_LIBS = [");
    libs.extend(quoted_list(&py, "GSTREAMER_BASE_LIBS = [").iter().map(|l| format!("{l}-1.0-0.dll")));
    assert!(libs.len() > 20, "Servo's list of GStreamer libraries: {libs:?}");
    for dll in &libs {
        add(dll, gst.join("bin").join(dll));
    }
    let lists = servo.join("components/servo/gstreamer_plugin_lists");
    let mut plugins = Vec::new();
    for f in ["common.rs.in", "windows.rs.in"] {
        // the list itself starts on a line of its own (the comments above it mention [&str])
        plugins.extend(quoted_list(&std::fs::read_to_string(lists.join(f)).expect("a plugin list"), "\n["));
    }
    assert!(plugins.len() > 10, "Servo's list of GStreamer plugins: {plugins:?}");
    for p in &plugins {
        add(&format!("{p}.dll"), gst.join("lib/gstreamer-1.0").join(format!("{p}.dll")));
    }
    // every part's licence, installed beside the program and kept in dist/ with the setup
    let notice = notices::make(&root, if runtime { "phai-web-runtime" } else { "phai-browser" }, version, &gst);
    files.push(("THIRD-PARTY-NOTICES.txt".to_string(), notice.clone().into_bytes()));
    let size: usize = files.iter().map(|f| f.1.len()).sum();
    println!("{} files, {} MB: the program, Visual C++'s runtime, ANGLE, {} GStreamer libraries and {} plugins", files.len(), size >> 20, libs.len(), plugins.len());

    let m = if runtime {
        phai_pack::Manifest {
            name: "Phai Web Runtime".into(),
            version: version.into(),
            publisher: "Monrak Net".into(),
            exe: exe.into(),
            folder: "Phai\\WebRuntime".into(),
            component: true,
            ..Default::default()
        }
    } else { phai_pack::Manifest {
        name: "Phai Browser".into(),
        // the name people see, Thai first (the install folder and Windows' key stay "Phai Browser")
        title: "เบราว์เซอร์ไผ่ · Phai Browser".into(),
        version: version.into(),
        publisher: "Monrak Net".into(),
        exe: "phai-browser.exe".into(),
        desktop: true,
        all_users: false,
        files: vec![],
        file_types: vec![],
        browser: true,
        // each kind asked in the setup, a box for each (src/kinds.rs, the settings' list too)
        opens: KINDS.iter().map(|(ext, th, _, on)| phai_pack::Opens { ext: ext.to_string(), description: th.to_string(), on: *on }).collect(),
        ..Default::default()
    } };
    let dist = root.join("dist");
    std::fs::create_dir_all(&dist).expect("dist");
    // the setup program with Phai Browser's icon, then the files packed onto it
    let stub_file = dist.join("phai-setup-stub.exe");
    std::fs::copy(root.join("../phai-studio/target/release/phai-setup.exe"), &stub_file).expect("phai-setup.exe (cargo build --release -p phai-setup in phai-studio)");
    #[cfg(windows)]
    icon::set(&stub_file, &std::fs::read(root.join("assets/phai-browser.ico")).expect("assets/phai-browser.ico")).expect("the setup's icon");
    let stub = std::fs::read(&stub_file).expect("the stub");
    let _ = std::fs::remove_file(&stub_file);
    let setup = phai_pack::pack(&stub, &m, &files);
    let out = dist.join(if runtime { format!("PhaiWebRuntime-{version}-setup.exe") } else { format!("PhaiBrowser-{version}-setup.exe") });
    std::fs::write(&out, &setup).expect("the setup program");
    let notice_out = dist.join(if runtime { format!("PhaiWebRuntime-{version}-THIRD-PARTY-NOTICES.txt") } else { format!("PhaiBrowser-{version}-THIRD-PARTY-NOTICES.txt") });
    std::fs::write(&notice_out, &notice).expect("the notices");
    println!("{}: {} KB", notice_out.display().to_string().trim_start_matches(r"\\?\"), notice.len() >> 10);
    println!("{}: {} MB", out.display().to_string().trim_start_matches(r"\\?\"), setup.len() >> 20);
}

#[cfg(test)]
mod tests {
    #[test]
    fn lists_are_read_as_servo_writes_them() {
        let py = "X = [\n    # a group\n    \"gstbase\",\n    \"gstapp\",\n]\nY = 1";
        assert_eq!(super::quoted_list(py, "X = ["), ["gstbase", "gstapp"]);
        // the comment above the list mentions [&'static str]: the list starts on its own line
        let rs = "// as a [&'static str] \"not\"\n[\n// gst-plugins-bad\n\"gstwasapi\"\n]";
        assert_eq!(super::quoted_list(rs, "\n["), ["gstwasapi"]);
    }
}
