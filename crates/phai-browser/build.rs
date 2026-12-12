//! Phai Browser's icon and version information in phai-browser.exe on Windows (what Explorer, the
//! taskbar, the Start menu and Windows' list of apps show): a resource script compiled by LLVM's
//! llvm-rc (on PATH with tools/build.ps1, as Servo's build needs LLVM anyway) and linked in.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/phai-browser.ico");
    // how many changes Phai made to the engine (patches/<part>/*.patch), for the About page
    for part in ["servo", "stylo", "webrender"] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patches").join(part);
        println!("cargo:rerun-if-changed={}", dir.display());
        let n = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "patch")).count();
        println!("cargo:rustc-env=PHAI_PATCHES_{}={n}", part.to_uppercase());
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/phai-browser.ico");
    let ico = ico.canonicalize().unwrap_or(ico).to_string_lossy().replace(r"\\?\", "").replace('\\', "/");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let v: Vec<&str> = version.split('.').collect();
    let n = |i: usize| v.get(i).and_then(|x| x.parse::<u16>().ok()).unwrap_or(0);
    let rc = format!(
        "1 ICON \"{ico}\"\n\
1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904B0\"\n  BEGIN\n\
   VALUE \"ProductName\", \"Phai Browser\"\n   VALUE \"FileDescription\", \"เบราว์เซอร์ไผ่ · Phai Browser\"\n   VALUE \"CompanyName\", \"Monrak Net\"\n\
   VALUE \"LegalCopyright\", \"Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun) - MIT License; Servo: MPL 2.0\"\n\
   VALUE \"OriginalFilename\", \"phai-browser.exe\"\n   VALUE \"ProductVersion\", \"{version}\"\n   VALUE \"FileVersion\", \"{version}\"\n  END\n END\n\
 BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n",
        a = n(0),
        b = n(1),
        c = n(2)
    );
    // the script is UTF-8 (the description is Thai first): llvm-rc reads it so with /C 65001
    let script = out.join("phai-browser.rc");
    let res = out.join("phai-browser.res");
    std::fs::write(&script, rc).unwrap();
    match std::process::Command::new("llvm-rc").args(["/C", "65001"]).arg("/fo").arg(&res).arg(&script).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        other => println!("cargo:warning=no icon in phai-browser.exe (llvm-rc: {other:?}); LLVM's bin on PATH gives one"),
    }
}
