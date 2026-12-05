//! Makes Phai Browser's icon, `assets/phai-browser.ico`, from its logo `assets/phai-browser-logo.svg`
//! (a green globe in lines with three red bamboo leaves from its middle, the owner's choice of
//! 2026-12-05), drawn by Phai Studio's phai-icon (a program's logo: gradients, `defs` and `use`)
//! at 256, 48, 32, 24 and 16 pixels; the .ico holds each as a PNG (the ICO format's PNG entries,
//! Windows Vista onward).
//!
//!   cargo run --release -p phai-browser --example make_icon   (with tools/build.ps1's environment)

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let svg = std::fs::read_to_string(root.join("assets/phai-browser-logo.svg")).expect("assets/phai-browser-logo.svg");
    let logo = phai_icon::read(&svg, phai_icon::Kind::Logo).unwrap_or_else(|p| panic!("the logo: {p:?}"));
    let sizes = [256usize, 48, 32, 24, 16];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| phai_icon::png::encode(&phai_icon::draw::draw(&logo, s, s, (0, 0, 0)))).collect();
    // ICONDIR, then an ICONDIRENTRY each, then the PNGs
    let mut ico = vec![0, 0, 1, 0];
    ico.extend((sizes.len() as u16).to_le_bytes());
    let mut at = 6 + 16 * sizes.len();
    for (s, png) in sizes.iter().zip(&pngs) {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        ico.extend([b, b, 0, 0]);
        ico.extend(1u16.to_le_bytes()); // planes
        ico.extend(32u16.to_le_bytes()); // bits
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    for png in &pngs {
        ico.extend(png);
    }
    let out = root.join("assets/phai-browser.ico");
    std::fs::write(&out, &ico).expect("writing the icon");
    std::fs::write(root.join("assets/phai-browser-256.png"), &pngs[0]).expect("writing the picture");
    println!("{}: {} bytes", out.display(), ico.len());
}
