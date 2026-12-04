//! `phai-browser`: Phai Browser (blueprint phai-os 2.8, บ1). This first piece proves Servo as a
//! library inside Phai's own program: `phai-browser --picture URL OUT.ppm [WIDTH HEIGHT
//! SECONDS]` opens the page with Servo's software rendering and writes what it drew.
//! The shell's window (a phai-app program with a Phai Studio form) follows (HANDOFF).

mod page;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("--picture") || args.len() < 3 {
        eprintln!("usage: phai-browser --picture URL OUT.ppm [WIDTH HEIGHT SECONDS]");
        std::process::exit(2);
    }
    let num = |i: usize, d: u32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h, s) = (num(3, 1280), num(4, 800), num(5, 15) as u64);
    match page::picture(&args[1], w, h, s) {
        Ok(p) => {
            // PPM (Netpbm P6): the smallest picture file there is, written without a library
            let mut out = format!("P6\n{} {}\n255\n", p.width, p.height).into_bytes();
            out.extend(p.rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]));
            if let Err(e) = std::fs::write(&args[2], out) {
                eprintln!("phai-browser: {}: {e}", args[2]);
                std::process::exit(1);
            }
            println!("phai-browser: {} x {} from {}", p.width, p.height, args[1]);
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("phai-browser: {e}");
            std::process::exit(1);
        }
    }
}
