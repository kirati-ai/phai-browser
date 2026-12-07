# phai-browser: read this first

**Phai Browser** (เบราว์เซอร์ของไผ่) is Phai's web browser: Phai's own shell (Rust, designed with Phai
Studio, Thai first, water-drop emerald glass) on the Servo engine (Rust, MPL 2.0), with Firefox as
the fallback (its button taken away 2026-12-04, the owner: "ฉันไม่อยากได้ ปุ่ม เปิดด้วย firefox"), then Phai's own parts piece by piece (blueprint phai-os docs/blueprint.md
2.8, milestones บ1-บ4; decisions 25-26). Read `D:\Project.Rust\CLAUDE.md` first: the owner (เจ้านาย,
answer in Thai), the standing rules, the garden.

- Servo is a dependency, never copied into Phai's own code (MPL 2.0 stays in its files). Its source
  is in `servo/` (a shallow clone, ignored by git), downloaded on 2026-12-04 at the owner's word
  ("อนุญาติ โหลดเลย และจัดการต่อให้จบ").
- Changes to Servo itself are made in `servo/` and kept as patches in `patches/servo/` (with a line
  in its README), since `servo/` is not in git; they are to be offered back to Servo.
- **phai-css-style** is Phai's Stylo (Servo's style engine, MPL 2.0, Servo's and Mozilla's work, never
  called Phai's): in git at `crates/phai-css-style`, its own Cargo workspace, patched in by
  `[patch."https://github.com/servo/stylo"]`. Its packages keep Stylo's names (`stylo`, lib `style`):
  `[patch]` replaces only a package of the same name, so Servo builds on it unchanged. Change it there
  and commit; every file keeps its MPL header, and each change gets a line in its `NOTICE.md`.
  `patches/stylo/` is the record of the changes before it came into git (0001-0008).
- WebRender (from crates.io) is changed in a copy, `servo-deps/webrender` (not in git), used through
  `[patch.crates-io]` in Cargo.toml; its changes are kept in `patches/webrender/` (README there).
- บ1 done when: a Phai shell on Servo (window, tabs, address bar, bookmarks, downloads, all Thai,
  compact and clean as Chrome is, light by default, themes to choose); it opens Phai ERP and the guide; at least half of the
  list of Thai sites (`docs/sites.md`) open.
- บ2: Thai in the engine (phai-os `crates/phai-font`: caret stops, Thai word breaks), offered back
  to Servo.
- Where it runs: Windows first (to build and try Servo), then Phai Desktop (Alpine, musl, Wayland:
  phai-os's phai-display).
- Build with `tools/build.ps1` or Phai Studio's Build (Cargo.toml `[workspace.metadata.phai.build]`), always
  from this folder: never run Cargo inside `servo/` (its own `.cargo/config.toml` rebuilds all of Servo).
- **How it looks and behaves: `docs/design.md`** (small letters, compact, Chrome as the model). Read it
  before changing the window.
- **How it is kept safe: `docs/security.md`** (the owner, 2026-12-07: "ไม่ใช่อนาคต เราต้องวางแผนตั้งแต่ตอนนี้นะ"):
  a process per site, the sandbox, site isolation, cross-origin isolation, steps ส1-ส7 in that
  order. A change that touches what a page can reach is checked against it.
- Commit locally; push only when the owner says. HANDOFF.md, last section: where things stand.

## Think ahead: "what if..." (every Phai repository, same as D:\Project.Rust\CLAUDE.md)

- **Think ahead: "what if..."** (the owner, 2026-12-06: "เราจะรอให้เกิดขึ้นก่อนไม่ได้ เราจะต้องสมมติฐานก่อนว่า ถ้า...").
  And 2026-12-06: "ต้องสมมติฐาน เหตุการณ์ที่จะเกิดขึ้น มีได้กี่ทาง รับได้มากน้อยแค่ไหน และเขียน code ออกมารองรับ".
  Before writing, list every way it can go (a script or a late stylesheet changes it, it is removed,
  nested, zoomed, off screen, right-to-left, in an iframe, under fast or odd input) and how much it
  must bear (thousands of items, huge pages, long sessions that only add, fast repeats): no work that
  grows as the square of the count, nothing that keeps growing without being cleared. Write the code
  for each, in the same change, and test those that can be tested. A gap nobody has seen yet is
  still a gap: never leave a known one as "rare".

