//! Makes Phai Browser's icon, `assets/phai-browser.ico`: Phai's `web` globe (phai-os
//! assets/icons/web.svg, drawn by phai-icon) in white on a green glass tile, at 256, 48, 32 and
//! 16 pixels; the .ico holds each as a PNG (the ICO format's PNG entries, Windows Vista onward).
//!
//!   cargo run --release -p phai-browser --example make_icon   (with tools/build.ps1's environment)

fn tile(size: usize, globe: &phai_icon::Icon) -> phai_icon::draw::Image {
    let s = size as f32;
    let r = s * 0.22; // the corner's radius
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            // inside the rounded square, with half a pixel of soft edge
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (r - fx).max(fx - (s - r)).max(0.0);
            let dy = (r - fy).max(fy - (s - r)).max(0.0);
            let d = (dx * dx + dy * dy).sqrt() - r;
            let a = (0.5 - d).clamp(0.0, 1.0);
            // green glass: lighter at the top, a light rim along the top edge
            let t = fy / s;
            let (mut cr, mut cg, mut cb) = (16.0 + 30.0 * (1.0 - t), 120.0 + 70.0 * (1.0 - t), 80.0 + 40.0 * (1.0 - t));
            if fy < s * 0.5 {
                let shine = (1.0 - fy / (s * 0.5)) * 0.18;
                cr += (255.0 - cr) * shine;
                cg += (255.0 - cg) * shine;
                cb += (255.0 - cb) * shine;
            }
            let i = (y * size + x) * 4;
            rgba[i..i + 4].copy_from_slice(&[cr as u8, cg as u8, cb as u8, (a * 255.0) as u8]);
        }
    }
    // the globe, 64% of the tile, white
    let g = (size as f32 * 0.64).round() as usize;
    let off = (size - g) / 2;
    let img = phai_icon::draw::draw(globe, g, g, (255, 255, 255));
    for y in 0..g {
        for x in 0..g {
            let a = img.rgba[(y * g + x) * 4 + 3] as f32 / 255.0;
            let i = ((y + off) * size + x + off) * 4;
            for c in 0..3 {
                rgba[i + c] = (rgba[i + c] as f32 * (1.0 - a) + 255.0 * a) as u8;
            }
        }
    }
    phai_icon::draw::Image { width: size, height: size, rgba }
}

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let svg = std::fs::read_to_string(root.join("../phai-os/assets/icons/web.svg")).expect("phai-os's web.svg");
    let globe = phai_icon::read(&svg, phai_icon::Kind::Icon).unwrap_or_else(|p| panic!("web.svg: {p:?}"));
    let sizes = [256usize, 48, 32, 16];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| phai_icon::png::encode(&tile(s, &globe))).collect();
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
