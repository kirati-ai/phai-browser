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
