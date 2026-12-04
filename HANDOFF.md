# Phai Browser: HANDOFF

## 2026-12-04: started

The owner allowed the downloads and asked for it to be carried to done ("อนุญาติ โหลดเลย และจัดการ
ต่อให้จบ"). Started from phai-os's session (Remote Control could not start a session of its own).
- `git init`; CLAUDE.md; `phai-browser.phj` and its line in `D:\Project.Rust\Phai.phw`.
- Servo's source: `git clone --depth 1 https://github.com/servo/servo.git servo` (ignored by git).
- This computer: Visual Studio 2022 and a newer one ("18"), Rust (rustup, stable and nightly),
  Python, git; no LLVM in Program Files. Disk: D: 58 GB free, C: 57 GB.

### Next, in this order
1. Read Servo's own build notes (servo/README.md, `docs/`), its `rust-toolchain.toml`, and what
   `./mach bootstrap` would install on Windows (LLVM/clang, GStreamer, uv); install what it needs.
2. Build `servoshell` and open phai-erp.monrak.net; write the numbers (build time, size, memory).
3. The shell: a crate here using Servo as a library (libservo's embedding API), its window and
   tabs as Phai Studio forms (`platform = "phai"`), all Thai; "เปิดด้วย Firefox".
4. `docs/sites.md`: the Thai sites to try; tried, each with what happened.
5. Phai Desktop: Servo on Alpine (musl) - what builds, what does not.

## 2026-12-04, 10:10: Servo builds and opens pages

- `mach bootstrap`: uv's Python had to live in a folder of its own (`UV_PYTHON_INSTALL_DIR =
  D:\Tools\uv-python`; uv 0.13.12 failed to link its minor version under AppData). It installed
  Rust 1.99.1 (Servo's toolchain file), moztools, GStreamer 1.22.8 MSVC, LLVM 23.1.7 (Program
  Files), cargo-binstall, nextest, taplo, cargo-deny, crown.
- `mach build --release`: needs `C:\Program Files\LLVM\bin` on PATH (lld-link.exe). 46 min 2 s;
  servoshell.exe 151 MB (GStreamer and the MSVC runtime beside it).
- `servoshell --headless --output=shots/NAME.png --window-size 1280x800 URL` writes the page (it
  does not exit after writing: `timeout` ends it). Phai ERP: drawn right. Thairath: Thai drawn with
  its marks, one headline broken inside a word (บ2's work). docs/sites.md lists the rest to try.
- Next: try the rest of docs/sites.md; then the shell (a crate using Servo as a library), its
  window and tabs as Phai Studio forms, all Thai, "เปิดด้วย Firefox"; then Phai Desktop.

