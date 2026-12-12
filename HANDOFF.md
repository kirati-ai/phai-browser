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

## 2026-12-04, 10:40: eight of twelve Thai sites; the shell's design

- docs/sites.md: 8 of 12 open well (more than half, as บ1 asks); YouTube, Shopee, gov.go.th and
  Sanook not yet (the shell sends them to Firefox in one click).
- **The shell's design (chosen; the owner corrects):** the browser is a **phai-app program**
  (phai-os `crates/phai-app`): its toolbar (back, forward, reload, the address box, เปิดด้วย Firefox),
  its tabs and its status line are a Phai Studio form (`platform = "phai"`), drawn by phai-surface.
  Each page is drawn by Servo with its `SoftwareRenderingContext`
  (servo/components/shared/paint/rendering_context.rs) and read back with `read_to_image`; the shell
  paints those pixels into its form's `page` panel (`Painter::image`) and sends the pointer and
  keys to Servo's `WebView`. So it runs on Phai Desktop's own compositor without OpenGL, and the
  same form shows in Studio. Servo's own servoshell (ports/servoshell) is the reference for the
  embedding calls; none of its code is copied.
- The hard part is Phai Desktop itself: Servo supports glibc Linux; Phai Desktop is Alpine (musl).
  Building there needs a VM or machine with much more memory than Alpine-Phai's 1.5 GB (Servo's
  release link alone wants several GB), and Alpine's packages of GStreamer, fontconfig, freetype,
  harfbuzz, and mozjs built with clang.

### Next, in this order
1. `crates/phai-browser`: a phai-app program with `browser.phf` (Studio) and Servo as a library
   (path dependency on `servo/components/servo`), software rendering; on Windows `--picture
   OUT.png URL` draws the whole window (the form and the page), to prove the pieces together.
2. Tabs, history, bookmarks (a file in the person's home), downloads (to ดาวน์โหลด), all Thai.
3. "เปิดด้วย Firefox": the current address to `firefox` (Phai Desktop's).
4. Servo for Alpine (musl): a build VM with 8 GB or more; what builds, what does not.
5. บ2: phai-font's Thai word breaks in Servo's line breaking (offered to Servo).

## 2026-12-04, 11:40: Phai's own program drives Servo (step 1 of the shell)

- `crates/phai-browser` (MIT): `page.rs` drives Servo as a library: ServoBuilder, a WebView with
  a `SoftwareRenderingContext`, `spin_event_loop`, `paint`, `read_to_image` -> RGBA pixels.
  `phai-browser --picture URL OUT.ppm [W H SECONDS]` writes them. Phai ERP: 1280 x 800, drawn the
  same as servoshell drew it (shots/phai-browser-erp.png), 18 s to the last frame of 15 s asked.
- Built by `tools/build.ps1` (LLVM and GStreamer on PATH, Servo's target folder shared): 35 min the
  first time (Servo's crates again with this workspace's features), then only phai-browser.
  The workspace keeps Servo's Cargo.lock and rust-toolchain.toml (1.99.1).
- surfman warns that `declare_surfman!()` is not in the crate (it picks the GPU on Windows):
  harmless for software rendering; add it when the window comes.
- Next: step 2 of "Next, in this order" above: the shell as a phai-app program (Studio form:
  toolbar, address box, tabs), painting these pixels and sending input to the WebView.


## 2026-12-04, 11:50: the shell's window: a Studio form with Servo's page in it (step 2)

- `crates/phai-browser/src/browser.phf` (Phai Studio, `platform = "phai"`): ย้อน, ไปข้างหน้า, โหลดใหม่
  (Phai's icons back, forward (new, phai-os 2a77ecc), restart), the address box, "เปิดด้วย Firefox",
  the panel `page`, the status line. `browser_ui.rs` is written by `phai-studio --gen src`.
- `browser.rs`: a phai-app `Program`. Servo's pixels painted into `page`; the page follows the
  window's size; the address box shows where the page is (unless it is being typed in); Enter
  goes there (`page::address`: a URL, a name with a dot as https, anything else searched);
  the title or "กำลังเปิด…" in the status line; keys go to the page when the address box does
  not have them; the pointer (phai-app's new `Program::pointer`: moves, buttons, the wheel) goes
  to Servo as its input events.
- `page.rs`: `Page` keeps Servo open (load, back, forward, reload, resize, the delegate's
  address, title and loading).
- Evidence on Windows: `phai-browser --window shots/phai-browser-window.png https://phai-erp.monrak.net/ 20`
  (the form and the page, 22 s), and `--click 1030,81` on "ภาษาไทย": the page turned Thai, the
  address box shows `?lang=th`, the title in the status line is Thai (shots/phai-browser-click.png).
  `cargo test --release -p phai-browser` (with tools/build.ps1's environment): 1 passed.
- On Phai Desktop, `phai-browser [URL]` opens the window (phai_app::run); it needs Servo built
  for musl first (step 4 below).
- Next, in this order: tabs; history and bookmarks (a file in the person's home); downloads to
  ดาวน์โหลด; Servo for Alpine (musl) on a build VM with 8 GB or more; บ2 Thai word breaks.

## 2026-12-04, 12:10: tabs; Thai addresses readable

- Up to six tabs: `tab0`..`tab5` in browser.phf are `nav` buttons (the pill slides to the tab
  shown), with ใหม่ (`add`) and ปิดแท็บ (`close`). One Servo, one rendering context, a web view
  per tab: the one shown is shown, focused and painted (`page.rs`: new_tab, show, close, tabs).
  A tab's name is its title cut to 16 letters, never inside a Thai letter (test).
- The address box shows a Thai address as Thai (`page::readable`: escaped bytes beyond ASCII as
  letters; %20 and the like stay), and it reads back as the same address (test).
- Found here and fixed in Studio (phai-studio, phai-surface `edit.rs`): a long address ran past its
  box over the Firefox button; a single-line text box now scrolls to the caret and draws only what fits.
- `--window ... --tab URL --click X,Y` drive it as a person would (a click goes to a control first,
  as phai-app does): Phai ERP, then th.wikipedia.org in a second tab, then a click on the first tab
  shows Phai ERP again (shots/phai-browser-tabs.png, -tabs-back.png).
- Seen: Wikipedia's small icons (CSS mask images) are black squares in Servo: Servo's, for บ2's list.
- Next: history and bookmarks (a file in the person's home), downloads to ดาวน์โหลด, Servo for
  Alpine (musl), บ2.

## 2026-12-04, 12:20: bookmarks and history

- `places.rs`: `~/.local/share/phai-browser/history.txt` and `bookmarks.txt` (USERPROFILE on
  Windows), one place a line (`seconds<TAB>address<TAB>title`). A page that finishes loading goes
  into the history once; ที่คั่นหน้า (the new icon `bookmark`, phai-os 013096e) keeps the page
  shown ("คั่นหน้านี้แล้ว", or "หน้านี้คั่นไว้แล้ว").
- ประวัติ (icon `clock`): Phai Browser's own page, Thai HTML written to `page-places.html` in
  the same folder and drawn by Servo, so its links open as any link: the bookmarks, then the
  history, newest first, each address once, with Thai dates (4 ธ.ค. 2569 12.13, Thai time).
- Evidence: `--window shots/phai-browser-places.png https://phai-erp.monrak.net/ 12 --tab
  https://th.wikipedia.org/ --click 846,26 --click 890,26` (every `--click` in turn): the page
  lists Wikipedia under ที่คั่นหน้า and both sites under ประวัติ. Tests: 5 pass (places to the
  file and back, the page's order and escaping, Thai dates including a leap day).
- Next: downloads to ดาวน์โหลด, Servo for Alpine (musl), บ2.

## 2026-12-04, 12:25: downloads to ดาวน์โหลด

- Servo has no downloads. `download.rs`: an address whose name ends as a file (.zip .iso .exe .msi
  .deb .apk .pdf .docx .xlsx .odt .phu ... ; media stays with Servo) is held back from Servo in
  `request_navigation` and fetched here; one reached through a redirect (a button that counts its
  downloads) is caught when the tab's address becomes it, and the tab steps back. Fetched with the
  HTTPS pieces Servo itself uses (hyper, hyper-rustls, rustls with aws-lc-rs, webpki-roots: all
  already in Servo's lock, nothing new downloaded), redirects followed, written as NAME.part
  and renamed when whole (its length checked). The name is the address's last part read as
  letters (Thai stays Thai), never one already there (`ชื่อ (2).pdf`). The folder: XDG_DOWNLOAD_DIR,
  else `ดาวน์โหลด` in the home. The status line: กำลังดาวน์โหลด NAME · 45%, then ดาวน์โหลดแล้ว: ดาวน์โหลด/NAME.
- Evidence: Phai ERP's "Download zip" (download.php redirects to the zip) with HOME in a scratch
  folder: phai-erp-1.0.0-fa7b6e1.zip, 3,918,018 bytes, 773 entries, every CRC right (Python's
  zipfile), the tab back on Phai ERP (shots/phai-browser-download.png). Tests: 7 pass. (Each try
  counts on the site's download counter.)
- Not yet: a download named by Content-Disposition on an address with no file ending (Servo would
  show "Unknown content type"); a list of downloads; opening the file from the status line.

## 2026-12-04, 12:30: บ2 (Thai word breaks): Servo already breaks Thai between words

- Servo's line breaking is ICU4X's `LineSegmenter::new_auto` (components/layout/flow/inline/
  line_breaker.rs, icu_segmenter 2.1.2), which carries a Thai model. A paragraph without spaces
  at 260 px (`--picture` of a data: page, shots/thai-breaks.png) broke as
  ภาษาไทยเขียนติดกันโดยไม่ | เว้นวรรคระหว่างคำ โปรแกรมจึง | ต้องรู้ว่าคำแต่ละคำเริ่มและจบตรง | ไหนเพื่อตัดบรรทัดให้ถูกต้อง | สวยงามอ่านง่าย:
  every break between words ("ตรง|ไหน" is two dictionary words). So บ2 is no change to Servo
  for now; what is left is comparing it with phai-font's breaks on a long Thai text, and offering
  Servo phai-font's dictionary only where they differ for the worse.

## 2026-12-04, 14:20: Phai Browser installs on Windows, as Chrome does (the owner: "ต้องทำติดตั้งเหมือนๆ chrome เลย")

- **A real Windows window**: phai-app got a Win32 window (phai-os d724d01, 86ae742: the same form,
  springs, text boxes, pointer, wheel and keys; tick every loop, or a loading page never loaded).
  phai-browser is a window program (no console; `--window`/`--picture` take the parent's console);
  the window's title is the page's. Seen: Phai ERP opened, a click on ภาษาไทย turned it Thai.
- **Its icon**: `examples/make_icon.rs` draws Phai's `web` globe in white on a green glass tile
  (phai-icon) at 256/48/32/16 into `assets/phai-browser.ico`; `build.rs` puts it and the version
  information in the exe with LLVM's llvm-rc (no new crate).
- **The installer**: `examples/make_installer.rs` → `dist/PhaiBrowser-<version>-setup.exe`, **99 MB**
  (Chrome's offline installer is about 110-130 MB). Studio's phai-setup with Phai Browser's icon put
  on it (UpdateResource), and packed onto it: phai-browser.exe, Visual C++'s runtime, ANGLE's
  libEGL/libGLESv2, and GStreamer exactly as Servo's own packaging lists it (50 libraries, 36
  plugins, read from servo/python/servo/gstreamer.py and gstreamer_plugin_lists). Installed: 93
  files, 284 MB, for the one person in %LOCALAPPDATA%\Programs\Phai Browser (no administrator),
  Start menu and desktop shortcuts, Windows' list of apps with an uninstaller, and registered as a
  browser (phai-setup's new `browser=1`, phai-studio 47a90bd: Settings > Default apps offers it).
- Evidence: a quiet install (`/S /D=... /NOSHORTCUTS /NOREG`) into a scratch folder took 2.3 s; the
  installed copy, run with only Windows' own PATH, opened Thai Wikipedia; `uninstall.exe /uninstall
  /S` took the folder away. The shortcuts, apps entry and browser registration have phai-setup's
  unit tests; the full install on a person's Windows is the owner's to try.
- From Git Bash, MSYS turns `/S` into a path: run the setup with MSYS_NO_PATHCONV=1 (or from
  PowerShell/cmd).
- Not yet: the window is not DPI-aware (Windows scales it, a little soft on 125-150 %); signing the
  exe (Windows SmartScreen warns about an unsigned download); updates; YouTube's sound on Windows
  not tried.
- 2026-12-04, 14:30: installed in full on the owner's Windows (the owner: "ติดตั้งเลย"): 1.5 s; the
  Start menu and desktop shortcuts, "Phai Browser 0.1.0 / Monrak Net" in the apps list with its
  uninstaller, RegisteredApplications and StartMenuInternet (http, https -> PhaiBrowserHTML), and
  opened from the Start menu shortcut: Thai Wikipedia, from %LOCALAPPDATA%\Programs\Phai Browser.

## 2026-12-04, 16:10: tabs as Chrome has them (the owner: "tab page ไม่สวยว่ะ ทำให้เหมือนๆ tab ของ chrome")

- Made in Studio first (phai-studio a80f7fe, 35ab551): phai-surface's `Tabs` kind, a row of tabs as
  a web browser has them (icon, title, ×; the tab shown in the bar's colour, round top corners,
  its foot flaring into a panel of class `bar`; thin lines between the others; a soft light under
  the pointer; + after the last; the middle button closes), `Live::tabs`, `Form::tab_hit`;
  phai-form maps a Phai form's `tabs` to it, with `image` as the tabs' icon. phai-app sends clicks
  on it to `Program::tab` (phai-os a7258f6, tested).
- browser.phf laid out as Chrome is: the tabs at the very top, the bar (back, forward, reload,
  address, bookmark, history, Firefox) under them in the shown tab's colour, the page under that.
  The six nav buttons and the new/close buttons are gone.
- Seen in the real Windows window: + opened a tab, an address typed with the keyboard loaded in
  it, a click on the first tab showed it again, the other tab lit under the pointer.

## 2026-12-04, 16:40: no title bar; flat toolbar buttons (the owner: "ต้อง hide title bar ด้วย", "ปุ่มคลิก เอาเม้าส์ over แล้วค่อยแสดงขอบ")

- phai-app's frameless window (phai-os 403aa67): no Windows title bar; the tabs are the top row;
  phai-app draws minimize / maximize (restore when maximized) / close in the top-right corner
  (a panel of Studio's new class `frame` under them), close red under the pointer; the empty part
  of the tab row (past the +) moves the window, double-click maximizes, the edges resize, Snap works.
  Asked through WM_NCHITTEST in the real window: empty tab row 2 (caption), a tab 1, close 1, the
  top-left corner 13 (resize). Maximize and restore by clicks: IsZoomed true, then false.
- The toolbar's buttons are Studio's new `flat` class (phai-studio 994d0bf): bare icons and words,
  a soft light and rim only under the pointer; the + of the tab row likewise.
- Not seen live: the hover lights (the test window stays behind other windows, so the real cursor
  cannot reach it); both have unit tests (phai-surface, phai-app).

## 2026-12-04, 17:56: built again, a new installer (the owner: "build ใหม่แล้วทำ installer ใหม่เลย")

- `tools/build.ps1` then `make_installer`: only phai-browser compiled again (15.6 s; phai-app and
  phai-surface had nothing new since 16:14), the installer 0.5 min. `dist/PhaiBrowser-0.1.0-setup.exe`:
  99 MB, 92 files, 282 MB installed. Pushed to github.com/kirati-ai/phai-browser (main) at 17:52.
- Not yet: installing it over the copy in %LOCALAPPDATA%\Programs\Phai Browser (close Phai Browser
  first); the auto mode of the assistant's session would not let it start or look for the program.

## 2026-12-04, 18:40: compact and clean as Chrome; the ⋮ menu; themes; the pointer's shapes

The owner's list, in order: no "เปิดด้วย Firefox"; a click on the address chooses all of it; the
toolbar not bold; a ⋮ menu as Chrome's ("เอาทั้งหมดเลย ถ้าเป็นไปได้"); themes to choose, light by
default ("สีเขียวดำ มันมืดไป"); the pointer a hand on links (CSS's `cursor`); compact and clean,
Chrome as the model. Everything was made in Studio's crates first (the owner: "ถ้า ai ทำได้ phai
studio ก็ต้องทำได้เหมือนๆ กัน"):
- phai-studio 4b55365: phai-surface's `Theme` (LIGHT, DARK, PHAI), `Menu`/`MenuItem` (a Phai form's
  `[[menu]]` is written as `menu_main()`), `Cursor` (CSS's 35 keywords), class `address` (first
  click chooses all; Ctrl+A), panel class `field` (the grey pill), label class `float` (the status
  chip over the page, drawn by `draw_over` after the program's own drawing); no bold on flat
  buttons or tabs. Studio's docs/phaiform.md says so.
- phai-os e228c54: phai-app opens/closes menus, shows Windows' cursor for each CSS shape
  (WM_SETCURSOR), Ctrl+letter and F-keys, `Program::order` (full screen, minimize, close), the
  window in the form's theme.
- browser.phf: tabs 36 px, bar 42 px, the address a pill with the site icon and ☆ in it, ⋮ at the
  end; the clock button and the status line gone (history is in the menu; the status a chip only
  when there is something: a link's address, loading, a download). The menu: new tab/window/
  private window, history, downloads, bookmarks, clear history, zoom − 100% + and full screen,
  save page, theme (สว่าง มืด มรกต, kept in settings.txt), about, quit; Chrome's shortcuts (Ctrl+T,
  N, Shift+N, H, J, Shift+O, S, W, L, R, =, -, 0, F5, F6, F11). The address hides "https://".
- Evidence: phai-surface 19 tests, phai-form's surface tests 3, phai-app 9, phai-browser 6, all
  passed; build 21 s then 11 s; pictures shots/compact.png and shots/compact-menu.png (not in git).
- Not yet: find in page (Servo has no API for it), print, translate, passwords; the installer not
  made again; the menu and pointer shapes not yet tried by hand in the real window. The
  Wikipedia icons drawn as black squares are Servo's (CSS mask-image), not the shell's.
- Studio's own Build is slower for this project today: it changes RUSTFLAGS (Servo's whole build
  again) and does not know build.ps1's environment (LLVM, GStreamer, servo/target). Proposed:
  `[package.metadata.phai.build]` in Cargo.toml for a project's environment and target folder.
- Asked, not started: Google sign-in (the owner: "น่าจะมี sign ของ google ก็ดีนะ").

## 2026-12-04, 19:20: two languages; ☆ that works; the window's edge; builds through Studio

- Language (the owner: "มีเปลี่ยนภาษาไหม?"): ⋮ > ภาษา ไทย | English, kept in settings.txt (`lang`);
  the form's English from `text_en` / `label_en` in browser.phf (Studio, phai-studio 8946193); web
  sites asked for Thai (`Accept-Language: th-TH`, Servo's `intl_locale_override`; English: en-US),
  from the next start (Servo reads it once).
- ☆ (the owner: "bookmark ก็คลิกแล้ว ก็ทำงานด้วยนะ"): a click keeps the page, again takes it away
  (places::remove); lit emerald when the page shown is kept; a word in the corner for 2.5 s.
- The address box as Chrome's: the words chosen a solid band with white letters; "https://" and
  "www." hidden. A one-pixel edge round the window; dark words drawn thinner on the light theme
  (they read bold before): phai-os b5fac39.
- Built through Studio: Cargo.toml's `[workspace.metadata.phai.build]` (Servo's target, LLVM and
  GStreamer on the PATH, always Release, RUSTFLAGS left alone). Studio's exact command from the
  project folder: once 19.5 min (everything again, see below), then 43.8 s. tests: 6 passed.
- **Never run Cargo from inside `servo/`**: its `.cargo/config.toml` (linker lld-link) differs from
  the project's, and Servo is built all over again (it cost 20 minutes once today).
- Not yet: the download words, Thai dates and the places pages' own words in English; the
  installer made again; tried by hand: the menu, the pointer's shapes, the shortcuts, ☆, language.

## 2026-12-04, 20:30: as Chrome, item by item (the owner: "ทำทุกอย่างเหมือนที่มันกับฉัน")

Read docs/design.md first (the owner's rules: small letters, compact, Chrome the model). Done and
tried (off screen with `--window OUT.png URL SECONDS --click X,Y --type WORDS --key KEY`, run with
`PHAI_BROWSER_HOME=<a scratch folder>` so the owner's profile is not touched):
- logins kept (Servo `config_dir` = profile/; private and guest keep nothing)
- a page's `<select>` as a menu where it is, one click (Servo closes it as the select takes the focus:
  page.rs clicks again, `reopen`); right-click menu in Thai; alert/confirm/prompt as Studio's Dialog
  (closing with one open no longer hangs: `control` is dropped before Servo); file upload through
  Windows' Open dialog; target=_blank and window.open as new tabs; sites' icons on the tabs
- Enter in the address box; Ctrl+C/X/V in text boxes (Windows' clipboard) and in the page
- find in page (Ctrl+F, F3, Enter; yellow and orange marks, "2/4"); print (Ctrl+P: the page
  scrolled and captured, cut into A4, Windows' Print dialog: Microsoft Print to PDF makes a PDF)
- settings in a tab (page-settings.html; its links and forms come back as `?key=value`, taken in
  page.rs request_navigation); profiles and "Who's using Phai Browser?" (profiles/<name>, the first
  in the old folder; `--profile NAME`, picker on start-up when there are two or more)
- delete browsing data (asks; history, cookies, site data); updates looked for quietly (GitHub
  Releases of kirati-ai/phai-browser through phai-update's core; ⋮ lit, "อัปเดต" first in it)
- the installed copy in %LOCALAPPDATA%\Programs\Phai Browser has this build (the exe copied over).

Studio and phai-os gained: Dialog, float controls over the program's drawing, menus that stay open
for small buttons, tab pictures, edge(), smaller words, two languages (text_en/label_en),
clipboard, file picker, printing, Ctrl/F keys, cursors, themes.

Not yet, in this order: the window not DPI-aware (Windows scales it: letters soft at 125-150 %:
the next thing to do); bookmarks bar and import from Chrome; passwords; tab groups; translate
(Phai AI); DevTools; a release on GitHub (make_installer, then the owner publishes) so updates have
something to find.

## 2026-12-04, 20:45: the rest of Chrome's list (the owner: "ทำต่อให้เสร็จ")

All tried off screen (`--window ... --click/--rclick/--type/--key`, `PHAI_BROWSER_HOME` a scratch folder,
`PHAI_SCALE=1.5` for HiDPI), committed in each repository:
- sharp at 125-150 %: phai-app per-monitor DPI aware, Studio's `Scaled` painter, Servo at the
  screen's resolution (phai-studio 009201e, phai-os ae371cb)
- save the page as one picture (Ctrl+Shift+S) and print from the same capture: the page's drawing
  made as tall as the page for a moment (fixed headers once); the print dialog chooses pages
- bookmarks bar (Studio's panel class `chips`, phai-studio e87d38e), Ctrl+Shift+B, Chrome's
  bookmarks imported from every Chrome profile (settings > นำเข้า); menu rows 30 px
- passwords (passwords.rs): offered when a sign-in is sent, sealed with Windows' DPAPI in the
  profile's passwords.dat, filled when the site loads; Delete all in the settings
- tab groups (Studio's tabs: labels, colours, folding; phai-studio 1a15bed): a tab's right-button
  menu
- developer tools: F12 console tab (logs, run JavaScript), Servo's devtools server for Firefox's
  DevTools in the settings (off by default)
- our own pages' forms send themselves as links (a GET form's submit is not seen by
  request_navigation; links are)
- dist/PhaiBrowser-0.1.0-setup.exe made again (99 MB); the installed copy has this build.

Left: translate (waits for Phai AI); a release on GitHub so updates find it (the owner's to
publish: `gh release create v0.1.1 dist/PhaiBrowser-0.1.1-setup.exe` after the version is raised);
tried by hand on the owner's screen: printing to a printer, moving the window between screens of
different scales.

## 2026-12-04, 21:10: Markdown pages, no search engine at first, kinds of file asked one by one

- `.md` files open as pages to read (markdown.rs, markdown_inline.rs: our own CommonMark and GFM;
  raw HTML shown, never run); a Windows path typed or given opens its file (829db6f)
- the search engine is none until one is chosen (the owner: "set default search เป็น nothing")
- the kinds of file Phai Browser can open (src/kinds.rs: md, markdown, svg, txt, json, xml, png,
  jpg, jpeg, gif, webp) are one list for two places: the setup asks for each with a box
  (phai-pack's `Manifest::opens`, phai-setup's wizard; md and markdown ticked at first), and the
  settings' "ชนิดไฟล์ที่เปิดด้วย Phai Browser" offers or takes back each later (reg.exe, HKCU:
  the browser's Capabilities\FileAssociations and Classes\.ext\OpenWithProgids). Windows lets
  no program make itself the default: both open Settings > Default apps for Phai Browser, where
  the person chooses. Tried off screen: .webp offered and taken back, the registry back as it was.
- dist/PhaiBrowser-0.1.0-setup.exe made again with the boxes; the wizard with eleven boxes is
  not yet seen on screen.

## 2026-12-04, 21:50: monrak.net as Chrome shows it; the wheel glides

- Servo's switched-off features that sites take for granted turned on (page.rs): IntersectionObserver
  (monrak.net's story showed nothing: its cards fade in with it), FontFace, IndexedDB, execCommand,
  WebGL2, OffscreenCanvas, newer CSS. Not notifications, the clipboard, WebGPU.
- CSS `mask` drawn as clips in Servo (patches/servo/0001-mask-as-clips.patch, see its README): the
  gradient borders (monrak.net's "light running round the card") were wedges filling the card.
  Tried off screen on a test page (beam, gradient borders) and monrak.net#scale: as Chrome.
  The patch's unit test (clip.rs mask_tests) is written, not yet run (needs Servo's layout tests).
- the wheel glides (browser.rs Glide): 100 px a notch over about 150 ms, tested.

## 2026-12-04, 22:45: the page shown by the graphics card (the owner: "ของเราไม่มี buffer")

- Before: Servo drew off screen, every frame read back to the processor and drawn again with the
  whole window through GDI: about 14-18 frames a second while scrolling at 150 %.
- Now (gpu.rs): in the window Servo draws into a texture (OffscreenRenderingContext) copied on the
  card to its place in the window (WindowRenderingContext); phai-app's frame of the window (tabs,
  bar, menus, find bar) lies over it as a texture, see-through where the page is (Painter::clear in
  phai-surface, Canvas::clear and alpha-keeping `over` in phai-display), one present
  (Program::opened/present in phai-app). A frame of the page alone draws nothing else again.
- Measured in the real window (PHAI_AUTOSCROLL=4, a notch each 100 ms, at 200 %): th.wikipedia
  45 frames a second, Servo drawing 2.9 ms, laying down and presenting 1.6 ms. monrak.net 19 a
  second: Servo drawing 27-35 ms, the cost of its effects in WebRender (backdrop-filter blur on
  every card 12-18 ms; PHAI_PREFS_OFF=... finds such costs). Kept on, so it looks as in Chrome.
- Tried in the real window (PHAI_SHOT, PHAI_CLICKS): the ⋮ menu and the find bar over the page,
  a whole page saved as one picture (read back from the texture). PHAI_SOFTWARE=1 draws as before.
- Tests (`--window`, `--bench`) still draw off screen and read back.
- Seen, not mine: Wikipedia's icons are squares in Servo (mask-image: url(), image masks are not
  drawn; patches/servo 0001 draws only whole-box masks). Next for Servo.

## 2026-12-05, night: image masks in Servo (Wikipedia's icons were squares)

Done as planned, with two findings on the way (patches/servo/0002-image-masks.patch, its README):
- WebRender cannot put an image mask on single rectangles (it panics: prepare.rs "image-masks not
  expected on rect/quads"): the mask goes on the element's stacking context, its children keep
  the clip above it.
- WebRender reads a mask's red channel (ps_quad.glsl `output_color.rrrr`): the image cache makes a
  copy of the mask image with its alpha in every channel, once per image.
Tried: th.wikipedia.org off screen (☰, search, glasses, 文A, contents, bookmark, ⋮ as in Chrome),
monrak.net unchanged, the real window on the graphics card at 41 frames a second, nothing broken.
Not yet: repeated image masks (one tile), `url(#id)` (SVG `<mask>`), `mask-mode: luminance`.

## 2026-12-05, night: scrolling as fast as Chrome (the owner: "แก้ทั้ง 3 step")

Measured in the real window (PHAI_AUTOSCROLL=4, a notch each 100 ms, 200 %), the machine 20-30 %
busy with other programs, so numbers move by about ten:
- Step 1, done: Servo wakes the window as soon as it has a frame (phai_app::wake; was: the loop's
  next 16 ms). th.wikipedia 72 frames a second measured on a quiet machine (was 41).
- Step 2, done: the wheel scrolls at once in Servo's Paint, not after script (patches/servo/0003),
  unless a page has a wheel listener that may cancel it. A page whose script is busy 40 ms in
  every 50 (scratchpad busy.html): 64 frames a second, 32 when waiting for script. Frames are now
  shown no more often than the screen refreshes (phai_app::refresh_rate): without it, 440 a
  second. Now: busy page 57, th.wikipedia 48, monrak.net 22 (machine busy).
- Step 3, found, not done: monrak.net's cost is WebRender's backdrop-filter. WebRender's profiler
  (PHAI_WR_PROFILER=1 with PHAI_SHOT draws it into a picture) mid-scroll: GPU 3 ms; Renderer
  (processor) 12.8 ms, 134 draw calls, 41 colour passes, 297 MB render targets; the page's script
  rebuilding its display list each frame 7.3 ms + sending it 5.7 ms (its cards drift with the
  scrollbar). Cause in WebRender 0.70: a backdrop-filter makes its picture-cache slice atomic and
  works only on non-tiled surfaces (surface.rs register_resolve_source: "only supported for
  non-tiled surfaces"), so the whole viewport is drawn again every frame, and each card's backdrop
  is captured and blurred in passes one after another. Chrome captures only the area under each
  element. The fix: backdrop capture limited to the element's rect on a tiled slice, in WebRender
  (a crates.io dependency: a [patch.crates-io] copy would be needed) - a larger piece of work,
  to be planned with numbers before it starts. Second for monrak.net: Servo rebuilds and sends the
  display list when only a transform changes (Chrome animates transforms in its compositor).

## 2026-12-05: step 3, glass cards share passes (patches/webrender/0001)

- WebRender is now a local copy (servo-deps/webrender, [patch.crates-io]; patches/webrender/README).
- Each backdrop-filter used to split its parent surface, so N cards were a chain of N x 16 passes.
  Now a backdrop whose area nothing was drawn on since the last split reads the same tasks, and
  side-by-side cards share passes. Pixels read are the same; overlapping ones still split
  (tried: scratchpad blur2.html, two cards overlapping the row above show it in their blur).
- Measured (PHAI_AUTOSCROLL, PHAI_WR_PROFILER): 300 glass cards: passes 325 -> 59, renderer 17 ->
  3.4 ms, 47 -> 62 frames a second. monrak.net: 22 -> 33-38 with blur (34-51 without); the page
  is not the same length each run (it loads parts later), so runs scroll different parts.
- What is left on monrak.net: its script moves cards every frame (display list rebuilt and sent:
  about 7 + 2 ms), and Servo rebuilding the display list for a transform alone.

## 2026-12-05: soft text on monrak.net's cards (the owner: "ข้อความใน card เบลอ")

Found by drawing one card five ways at 200 % (normal, perspective(), a fractional translate,
will-change, backdrop-filter): only `transform: perspective(900px) rotateX(0deg)` was soft.
Servo gave it to WebRender as 3D, which draws such content into a picture scaled onto the screen.
patches/servo/0004: a transform that does not tilt the plane goes as 2D (transform-style flat);
tried: the same card sharp, a card tilted 35 degrees still tilted.

## 2026-12-05: the logo, and cards sharp on hover

- Logo (the owner chose it): a green globe in lines, three red bamboo leaves from its middle,
  no frame (assets/phai-browser-logo.svg; the eight colours tried: phai-browser-logo-colours.svg).
  The leaves drawn as bamboo's are, looked at first on Wikimedia Commons. The .ico (256, 48, 32,
  24, 16) is drawn from it by Phai Studio's phai-icon, which reads programs' logos now
  (Kind::Logo: gradients, defs/use, opacities; phai-os docs/icons.md 5).
- A card tilted under the pointer (3D, a few degrees) was soft: WebRender drew pictures with
  perspective at a scale of 1. patches/webrender/0002 draws them at the screen's scale.
- Next: smooth scrolling (monrak.net's `scroll-behavior: smooth`; Servo ignores the behaviour).

## 2026-12-05: smooth scrolling (the owner: monrak.net's menu jumps, Chrome glides)

patches/servo/0005: the viewport scrolls smoothly when `scroll-behavior: smooth` or script asks;
a test page logging scrollY every 50 ms after clicking an anchor: 3, 36, 97, 271 ... 3089 in
about 700 ms. Next (the owner): say which CSS / JavaScript Phai Browser supports, measured:
Test262 downloaded to servo-deps/test262 (the owner's yes), WPT is in servo/tests/wpt.

## 2026-12-05: what Phai Browser supports, measured (docs/conformance.md)

- JavaScript: Test262 inside Phai Browser (`--test262`): ECMA-262 97.0 %, Intl 99.7 %,
  proposals 87.9 %.
- CSS: the Web Platform Tests inside Phai Browser (`--wpt`, 4 processes). 29,511 of 34,185
  tests were run; the run was stopped at the owner's word. Results: the CSS Snapshot 2026's
  official CSS 74.2 %, all of css/ 57.8 %.
  - The results file is in the session scratchpad only (wpt-final.css.jsonl, not in git). To
    run again: `phai-browser --wpt servo/tests/wpt/tests OUT.jsonl css/ 4`, with the gstreamer
    folder on PATH and PHAI_BROWSER_HOME set.
- The runner's lessons (wpt.rs):
  - A WebRender panic ("Reference frame was marked as only having 2d scale") kills a part.
  - After a test that never settles, the engine answers script but finishes no page again: a
    whole hour of every test timing out.
  - The runner now starts a part again when it crashes, writes nothing for 3 minutes, or has a
    test time out (exit 4: a fresh engine from the next test).
  - It keeps the test list in OUT.tests (walking 34,000 files took 20 minutes on a busy disk)
    and goes on from where a stopped run ended.
  - The exit-4 restart was built but not yet tried in a run.
- Not run yet: the rest of css/ (4,674 tests: writing-modes 944, text 467, selectors 400,
  filter-effects 309, view-transitions 308...), html/, dom/.

### Plan: CSS to 100 % (proposed to the owner 2026-12-05: "เราจะแก้ไขยังไงให้ทำตาม css ได้ 100%")

No browser passes all of WPT, Chrome included. Goal in steps: the snapshot's official CSS to
100 % first (the claim "CSS 2026"), then the rest.

Failed tests, counted as wpt.fyi counts them (about 12,400 in all):

| module | failed |
|---|---|
| css-grid | 1,350 |
| css-break | 1,086 |
| css-overflow | 678 |
| css-gaps | 584 |
| CSS2 | 523 |
| css-anchor-position | 458 |
| css-text | 432 |
| css-multicol | 416 |
| css-masking | 385 |
| css-contain | 351 |

The first ten are more than half of all failures.

1. **Whose failure each is (1-2 days).**
   - Compare each failure with Servo's expectations (`servo/tests/wpt/meta/css/**.ini`). A test
     Servo passes but we fail is ours (the shell, the runner, our patches): fix those first.
     On css-flexbox, 170 of our 177 failures were Servo's.
   - Run the 4,674 tests not yet run, and html/ and dom/, with the new runner.
2. **Official CSS to 100 %.**
   - Order: the rest of CSS2 (523), multicol, contain, writing-modes (matters for Thai and Asian
     text), counter-styles (written straight from the spec; Thai numbering is in it),
     backgrounds, images, transforms.
   - Each fix made in servo/, kept in patches/servo/ (a line in its README) and offered back to
     Servo.
   - Re-run that module's tests after each fix and write the numbers in docs/conformance.md.
3. **What Servo has not built yet.**
   - css-grid in full; css-break (also printing, and PDF for Phai Office); anchor-position,
     view-transitions, scroll-snap, typed-om.
   - These are new features, not bug fixes; they can become Phai's own parts (blueprint บ3-บ4).
- **Measuring:** our runner. Chrome's results from wpt.fyi to compare against need a download:
  ask the owner first.

## 2026-12-05, evening: our CSS failures run in Chrome (the owner: "chrome ในเครื่องฉันก็มีนี่นา")

- `--wpt-chrome ROOT OURS.jsonl OUT.jsonl [TABS]` (chrome.rs): the tests Phai Browser did not
  pass are run in the Chrome installed here.
  - Chrome runs headless, with a profile of its own next to OUT, never the owner's.
  - It is driven by DevTools (tungstenite, png and base64 from Servo's lock: nothing downloaded).
  - The rules are the same as Phai Browser's: wpt.rs now has a `Tab` trait, made for Phai
    Browser's Page and for Chrome.
  - Speed: about 4-5 tests a second with 2 tabs.
- Stopped at the owner's word at 10,607 of 12,778 tests.
- Results: Chrome passes 6,428 of our failures (the real work) and fails 3,635 too. Fixing all
  6,428 would take css/ from 57.8 % to about 79.6 %. The table is in docs/conformance.md.
- **Files kept through a reboot:** `servo-deps/wpt-results/` (not in git):
  - `phai-css.jsonl` (our 29,511 results), `chrome-css.jsonl` (Chrome's 10,607)
  - `wptsum.py`, `compare.py`: `python compare.py phai-css.jsonl chrome-css.jsonl`
- **Going on:** the same command with the same OUT continues where it stopped; the tests
  already in OUT are skipped. Before running it:
  - Put the gstreamer folder on PATH: `servo\target\dependencies\gstreamer\1.0\msvc_x86_64\bin`.
  - Set PHAI_BROWSER_HOME to a test folder and PHAI_NO_UPDATE=1.

```
phai-browser --wpt-chrome servo\tests\wpt\tests servo-deps\wpt-results\phai-css.jsonl servo-deps\wpt-results\chrome-css.jsonl 2
```

- **Next** (proposed to the owner; not started):
  1. Run the rest in Chrome.
  2. Fix in the order that pays first: flexbox (252), contain (247), transforms (241) and
     counter-styles (167, Thai numbering) are nearly all ours, since Chrome passes them.
  3. Then css-break (686: printing, and PDF for Phai Office), then anchor-position, grid and
     typed-om.
  4. Each fix goes in servo/ as a patch in patches/servo/; re-run that module, ours and Chrome's.
- Not committed in other repositories and not pushed here: this commit and 95624ae, 8e7e2b1.
  phai-os has 40 unpushed commits, mostly other sessions': left alone.

## 2026-12-05, night: list numbers and CSS counters; flow-start (the owner: "อ่าน handoff แล้วทำต่อเลย")

- **The rest of our CSS failures run in Chrome** (2,481 more): all 13,088 now. Chrome passes
  7,856 of them; fixing those would take css/ from 57.8 % to about 84.5 % (docs/conformance.md).
  - `--wpt-chrome` gave Chrome a relative profile path: Chrome then opened the owner's own
    Chrome ("Opening in existing browser session") and nothing ran. The path is made absolute.
- **Servo had no list numbers at all**: every `<ol>` item showed "0.", Thai numbering never
  worked. Now (patches/servo/0006, Servo's layout):
  - `counters.rs`: CSS counters as css-lists-3 says, walked once per layout in tree order.
    A counter used with no counter in scope is made at the root, as Gecko and Blink do (the
    tests expect it; the spec's own text gives 1, 1 where they give 1, 2).
  - `counter_styles.rs`: CSS Counter Styles 3: the six systems and every predefined style
    (thai ๑ ๒ ๓, roman, Armenian, Georgian, Hebrew, kana, CJK longhand, Ethiopic), `symbols()`.
    The tables were checked against the values in the WPT tests.
  - `<ol start>`, `<ol reversed>`, `<li value>`: presentational hints in script's element.rs.
  - A page that changes its lists later (script) shows the right numbers: when counters change,
    the boxes whose numbers changed are built again (box construction reuses undamaged boxes).
  - Stylo's `layout.css.counters.enabled` is set by page.rs (Servo's prefs have no switch).
  - Measured: CSS2 lists 62.8 % to 98.1 %, CSS2 generated-content 71.2 % to 90.3 %, css-lists
    59.1 % to 79.5 %, css-counter-styles 8.4 % to 61.4 %. Nothing else in those modules worse,
    except the 9 below.
- **Stylo patched** (patches/stylo, new): `servo-deps/stylo` is a copy of the cargo git checkout,
  used through `[patch."https://github.com/servo/stylo"]`. First patch: `flow-start` /
  `flow-end` (css-align 71.3 % to 74.0 %, css-flexbox 81.1 % to 82.1 %).
  - Changing Stylo rebuilds nearly everything (25 minutes); layout alone takes 2.
- Test pages: lists of every kind, and one that changes them from script after load: right in
  both (pictures checked).
- Next (as it stood then): `@counter-style`; done in the section below.

## 2026-12-05, late night: @counter-style (the owner: "ทำต่อเลย")

- **`@counter-style` rules** drawn: counter_styles.rs reads them from the Stylist (the author's
  before the user agent's): every system, `extends` (a page may redefine a predefined name such
  as `thai`; a loop of extends is drawn as decimal), `prefix`, `suffix`, `negative`, `range`,
  `pad`, `fallback`. Stylo parsed `@counter-style` only in Gecko's build: now under the counters
  switch too (patches/stylo/0002).
- **`CSSCounterStyleRule`** (patches/servo/0007): `@counter-style` in CSSOM, every descriptor read
  and written. Without it, a page that read `cssRules` with an `@counter-style` in it would have
  hit Servo's `unimplemented!()`. When a style sheet changes and the page has counters, layout
  works the counters out again (a rule change restyles no element), so a setter shows at once.
- **CJK numbers past 9999** (the "extended range"): 万/亿 (萬/億) groups for Chinese and
  cjk-ideographic, Korean formal styles with groups apart by a space; Japanese and Korean
  hanja informal stay at 9999, as in Chrome.
- Stylo kept -2147483648 out of counters (its marker for `reversed()` with no value): now only
  for reversed counters (stylo/0002).
- Measured: css-counter-styles 8.4 % (before this day) to **89.2 %**, css-lists 59.1 % to 81.5 %;
  CSS2 lists 98.1 %, CSS2 generated-content 90.3 %, css-align 74.0 %, css-flexbox 82.1 %,
  css-pseudo 45.1 %, css-content unchanged: nothing worse except the ones below.
- Cost: a page of 20,000 list items with 30 items added at the top (each renumbers all) took
  2.55 s with counters and 2.56 s without (`PHAI_COUNTERS_OFF=1` switches them off).
- Still open:
  1. 4 css-lists tests (li-value-reversed-007/009 a/b and foo-counter-reversed-007/009 a/b): after
     a nested `<ol reversed>` placed directly in the list, the reference ignores the last item's
     `counter-set`; I could not square that with the spec's text, so nothing was guessed.
  2. counter-slot-order-scoping, list-item-definition.
  3. `calc()` with `em` inside a descriptor (descriptor-calc): `Integer::resolve()` has no font.
  4. `@counter-style` inside shadow trees (fallbacks-in-shadow-dom, override-in-shadow-dom): only
     the document's rules are read.
  5. Then on with the plan: css-contain (330 Chrome passes), transforms (241, mostly SVG).
- Not pushed.

## 2026-12-06: CSS Containment (the owner: "ไป css-contain ต่อ")

- Servo had no containment at all; Stylo read `contain` only behind a switch and
  `content-visibility` / `contain-intrinsic-size` only in Gecko's build. Now (patches/servo/0008,
  patches/stylo/0003, page.rs turns on `layout.css.contain.enabled`; `PHAI_CONTAIN_OFF=1` off):
  - layout and paint containment: independent formatting context, stacking context, containing
    block for absolute and fixed descendants; paint clips as `overflow: clip`; layout gives no
    baseline out;
  - size containment: content sizes of an empty box, or `contain-intrinsic-size`;
  - style containment: counters inside cannot change counters outside;
  - containment on `<html>`/`<body>` stops background, overflow and writing mode propagating;
  - `content-visibility: hidden`: laid out, not painted or hit; `auto` acts as always visible.
- A test page of every kind drawn as the spec says (picture checked).
- Measured: css-contain 35.0 % to **66.5 %**, css-sizing 66.5 % to 69.4 %, css-display 59.3 % to
  61.2 %; position, overflow, lists, flexbox: nothing worse (one flexbox abspos test failed once in
  a run and passes on its own: flaky).
- The patches are now checked to apply in order to a clean Servo and Stylo (a temporary git
  index, nothing written): all 8 Servo patches and 3 Stylo patches apply, and every file they
  touch comes out the same as the working copy. Patch 0006 as committed in c1b5821 had Windows
  line endings in its context.rs part and did not apply: fixed here.
- Still open in css-contain (Chrome passes them):
  1. `content-visibility: auto` skipping what is off screen, and its `contentvisibilityautostatechange`
     event and `checkVisibility()`;
  2. `contain-intrinsic-size: auto` (the last remembered size);
  3. size containment on replaced elements, grids and widgets;
  4. quotes under style containment (Servo does not count quote depth at all yet);
  5. the top layer (dialogs, popovers) inside `content-visibility`.
- Next in the plan: css-transforms (241 Chrome passes, mostly SVG), then css-break (904).
- Not pushed.

## 2026-12-06: css-transforms: inline SVG gets the page's CSS (the owner: "ไป css-transforms")

- Most of css-transforms' failures that Chrome passes were SVG. Servo draws an inline `<svg>` by
  serializing it and giving the markup to resvg, so **no page CSS ever reached inline SVG**: not
  `.icon { fill: ... }`, not `currentColor`, not a CSS `transform`. That also hits ordinary sites'
  icons, not only tests.
- Now (patches/servo/0009): the serialized copy carries each element's computed paint, stroke,
  opacity, visibility, `color`, `display: none`, and its CSS transform as one `matrix()` with
  the resolved `transform-origin` per `transform-box`. servo.css no longer hides `<svg>`'s
  children from Stylo (`svg > * { display: none }`), SVG elements take `transform-origin: 0 0`,
  and the `transform-origin` attribute is a presentation attribute. page.rs turns on Stylo's
  transform-box and SVG-property switches.
- A test page (a class fill and stroke, currentColor, a CSS rotate around its own centre with
  `transform-box: fill-box`, the attribute transform-origin) drawn right (picture checked).
- Measured: css-transforms 59.4 % to **68.9 %** (69 better), css-masking 34.7 % to 36.3 %,
  css-backgrounds 60.5 % to 61.1 %, css-ui 87.7 %.
- Worse, looked at one by one:
  - css-images: 4 object-fit tests with `<embed>`/`<object>`: Servo does not load either at all;
    they "passed" because the reference (an SVG background-image) was blank too, and now draws.
  - css-color/color-svg-visited: Servo has no `:visited`; now that `color` reaches the SVG, it
    shows (both sides drew black before).
  - css-transforms: svg-translate-multiple-002 and svg-external-styles-014 fail in the runner but
    test and reference come out pixel-identical with `--picture`: the runner's screenshot timing
    against SVG drawn after serialization; preserve3d-and-flattening-002 timed out.
  - css-masking/clip-path-shape-svg-view-box-rotated-shape: not looked into yet.
- Asked of Phai Studio (the owner: "จดไว้"): phai-studio docs/requests.md, "จาก phai-browser":
  web pages at run time drawn by Phai's own engine (`phai-web` on Servo with these patches)
  instead of Edge WebView2, and the counter-style numbers as a shared crate (commit 4314ee4 there).
- Open: `<embed>`/`<object>`; fill-box for path, g and text (no geometry yet: the viewport is
  used); a style change after the SVG was serialized does not serialize it again.
- All 9 Servo and 3 Stylo patches checked to apply in order to clean sources and to give the
  working copy.
- Not pushed.

## 2026-12-06, night: css-break: columns and fragmentation (the owner: "ไป css-break", then "ทำให้จบ ในคืนนี้เลย ... ไม่ต้องถาม")

- **Servo had no multi-column layout at all** (`columns` only made a block formatting context),
  and css-break's tests use columns as their fragmentainer. Now (patches/servo/0010,
  servo/components/layout/flow/multicol.rs; patches/stylo/0004):
  - the used column count and width (css-multicol-1's pseudo-algorithm);
  - the contents laid out once as a single column of that width, then the column breaks chosen:
    never inside a line, a border or padding, an unbreakable box (replaced, table, scroll
    container, `contain: size`, `break-inside: avoid`), forced by `break-before`/`break-after:
    column` (and page values);
  - the column height: the given one for `column-fill: auto`, else balanced (the lowest height at
    which everything fits in the columns without a column overflowing; with more forced breaks
    than columns, the tallest stretch between them);
  - boxes that cross a break (block, flex and grid boxes, and boxes whose overflow crosses it) are
    cut into pieces (`BoxFragment::fragment_piece`), `box-decoration-break: slice` and `clone`;
    absolutely positioned boxes inside are cut too and painted through new placeholders;
  - column rules (`column-rule`).
  - Stylo: `break-*`, `page-break-*`, `column-fill`, `column-rule` for Servo, and the `column`,
    `avoid-column`, `avoid-page`, `recto`, `verso` values (Stylo had only Gecko's page values).
  - This is the "slicing" technique (lay out once, cut, move): what early WebKit did for
    columns. It cannot make layout react to a break (an item that grows because its content was
    pushed down, margins truncated at a break, percentages of a fragmentainer).
- Measured: css-break 14.4 % to **33.8 %** (278 better), css-multicol 27.0 % to **45.0 %**
  (133 better); css-position unchanged. 30 + 27 worse, mostly tests that passed by accident with
  one column, and `column-span: all` (not done: such a container keeps a single column).
- Real sites (Pantip, Phai ERP, Thai Wikipedia) still open and draw right (pictures checked).
- css-grid, as asked during the night: 47.4 % of all, **71.6 %** without grid-lanes (masonry, a
  tentative spec Chrome fails too); Chrome passes 420 that we fail: alignment ~190, subgrid 75,
  layout-algorithm 36, abspos 36. Not started tonight.
- Still open in css-break (Chrome passes): out-of-flow in columns whose containing block is the
  multicol itself or outside it (~84), flexbox fragmentation where items must grow or move (~150),
  grid item fragmentation (25), widows/orphans (16: Stylo has no such properties), transforms
  (17), floats (14), tables (rows repeated, borders).
- While building, phai-os's `phai-input` did not build on Windows for a while (an unfinished
  `touchpad.rs` of the phai-os session); it built again later. Not touched.
- Not pushed.

## 2026-12-06: grid in vertical writing modes (the owner: "ไป grid")

- **`writing-mode` did nothing at all.** Two things kept it out: Stylo's switch for it was never
  set before the first stylesheets were read (page.rs now sets `layout.css.writing-mode.*` and
  `text-combine-upright` itself, as for counters; `PHAI_WRITING_MODE_OFF=1` to compare), and
  Servo's own stylesheet had `writing-mode: inherit !important` on every element but the root and
  the body ("until we support orthogonal flows"). Every measurement before today had no vertical
  writing in it.
- **Grid (patches/servo/0011):** Taffy knows only `horizontal-tb`, `ltr`, so it is given the grid
  in the container's logical frame (width = inline axis from inline-start, height = block axis
  from block-start, always `ltr`), and its results are turned back into physical geometry with the
  container's writing mode. `direction: rtl` goes the same way. Items whose writing mode is
  orthogonal to the grid's are sized in their own axes; a vertical grid inside a horizontal block
  takes its sizes swapped (block layout gives them in its own axes); abspos items' areas likewise.
  Taffy itself is not changed: it stays a dependency, not a fork.
- **Which boxes may change writing mode (patches/stylo/0005):** a grid container and the items of
  a grid or flex container; anywhere else a box keeps its parent's, as before. Measured both ways:

  | module | before | only grid/flex (chosen) | every box |
  |---|---|---|---|
  | css-grid | 47.8 % | 51.5 % | 51.5 % |
  | css-writing-modes | 35.9 % | 37.8 % | 45.3 % |
  | css-align | 71.3 % | 73.7 % | 83.4 % |
  | css-flexbox | 81.1 % | 82.3 % | 83.9 % |
  | CSS2 normal-flow | 98.3 % | 98.3 % | 98.3 % |

  "Every box" scores more, but a block of vertical text inside a horizontal page is then laid out
  wrongly (Servo's block and inline layout have no orthogonal flows: words stacked as lines),
  where before it was drawn horizontally and could be read. The next step for vertical writing is
  orthogonal flows in block layout (flow/mod.rs, positioned.rs: their TODOs), then open it to
  every box.
- css-grid without grid-lanes: 71.7 % to **77.6 %**. 31 worse: abspos items with an orthogonal
  writing mode (`orthogonal-positioned-grid-items-*`, which passed by accident when test and
  reference were both drawn horizontally; positioned.rs does not size orthogonal boxes), baseline
  alignment in vertical grids (orthogonal items have no baseline yet), a few subgrid and
  grid-lanes tests.
- **A crash on Thai Wikipedia's main page, older than today** (last night's build crashes too):
  WebRender panicked "image-masks not expected on rect/quads". Our patches/servo/0002 put an
  element's image mask on its stacking context, but what was painted inside took the stacking
  context's clip too, so every rectangle carried the image mask (WebRender's legacy path does not
  take them either: letting them through only moved the panic to batch.rs). Fixed in
  patches/servo/0012: the stacking context keeps the image mask apart (`image_mask_clip_id`),
  given only to the WebRender stacking context; what is inside keeps the clip above.
- Cargo.lock: phai-os's new crates (phai-dbus, phai-wifi, from its own session) came in with the
  build.
- Not pushed.

## 2026-12-06: Phai Web Runtime (from Phai Studio's session; the owner: "ทำหมดทุก ว เลยจัดมาา")

- `crates/phai-web-runtime`: Phai's web engine for every Phai program, a process of its own that a
  program talks to through stdin/stdout with Phai Studio's crate `phai-webview` (the wire: Studio's
  docs/webview.md; the plan: Studio's docs/plan-big-requests.md, ว3). Servo off screen
  (`SoftwareRenderingContext`), each new frame read back and sent as B G R A; `window.chrome.webview`
  (postMessage, message events) put into every page so pages made for WebView2 work; alert/confirm/
  prompt sent to the program and answered; `--profile NAME` keeps a program's cookies in
  `%LOCALAPPDATA%\Phai\WebRuntime\profiles\NAME`; `--page URL OUT.bmp` draws one page and ends.
- Build: `.\tools\build-runtime.ps1` (Servo built already: 9-11 s). `phai-web-runtime.exe` 117 MB.
- Checked 2026-12-06: a page with `list-style-type: thai`, `@counter-style ... extends thai` and
  upper-roman drawn right (๙. ๑๐. ๑๑., ๑) ๒)), its title and its postMessage("พร้อม") heard;
  the page's own load 1.0 s after the blank one.
- An address asked for before the first blank page has loaded waits for it (loaded sooner, Servo
  drops it): `Engine::pending`.
- Not yet: a `<select>`'s list, file pickers and context menus are let go (no program shows them
  yet); TrustHost is recorded, not acted on; Alpine (musl) as phai-browser's step 4.


## 2026-12-06: vertical text and orthogonal flows (the owner: "แนวตั้งใน block layout")

- **Vertical text was never drawn vertically.** In a vertical document Servo placed boxes and
  words right (layout is logical), but painted every glyph run horizontally. Now
  (patches/servo/0013):
  - text segments are split by orientation: `text-orientation: mixed` sets upright what Unicode's
    Vertical_Orientation calls U or Tu (UAX #50, from ICU, already a dependency), `upright` all,
    `sideways` and the sideways writing modes none;
  - upright text is shaped top to bottom by HarfRust: the font's vertical forms (、。 in the
    corner) and vertical advances;
  - sideways text (Latin, Thai...) is drawn with a font instance WebRender turns a quarter
    (TRANSPOSE + FLIP_X clockwise, FLIP_Y counter-clockwise for `sideways-lr`, as Gecko does), on
    whole pixels (subpixel positions left a faint edge: 61 tests);
  - underline, overline, line-through run down the line, on the line-under or line-over side.
- **Orthogonal flows** (a vertical box in a horizontal page, or the other way):
  - such a block is an independent formatting context (construct.rs);
  - `IndependentFormattingContext::layout_orthogonal`: inline size `fit-content` in the
    containing block's block size, or the viewport's when that is indefinite; block size from
    its contents; used for in-flow blocks (clearance applied, not yet moved beside floats),
    floats, atomic inlines, and intrinsic contributions (`outer_inline_content_sizes`);
  - grid no longer swaps axes itself (every parent now gives sizes in the box's own axes).
  - Stylo (patches/stylo/0006): every box may now take its own writing mode, except inside
    tables (table layout has no orthogonal flows).
- Measured (against this morning's commit):

  | module | before | now |
  |---|---|---|
  | css-writing-modes | 37.8 % | **65.2 %** (35.9 % this morning) |
  | css-align | 73.7 % | **83.1 %** |
  | css-flexbox | 82.3 % | **86.2 %** |
  | css-grid | 51.5 % | **53.3 %** (80.2 % without grid-lanes) |
  | CSS2 normal-flow | 98.3 % | 98.3 % |

- Still open: absolutely positioned boxes in orthogonal flows (positioned.rs, ~30 tests),
  orthogonal floats and blocks beside floats, `text-combine-upright` (drawn as normal upright
  text), Mongolian, baselines of orthogonal boxes, tables in vertical writing modes.
- Real sites: Pantip, Phai ERP, Thai Wikipedia and asahi.com open and draw right.
- Not pushed.

## 2026-12-06: absolutely positioned boxes in vertical writing (the owner: "absolute แนวตั้งต่อ")

- **Orthogonal abspos** (patches/servo/0014, positioned.rs): a box whose writing mode is
  orthogonal to its containing block's has its inline size solved in the containing block's
  block axis (`fit-content` in the inset-modified containing block, or stretched) and its block
  size, from its contents, in the inline axis; margins and position by the same axis solvers.
- **The bigger cause was a bidi bug older than vertical writing** (line.rs): in a line, an
  absolutely positioned box or a float took the bidi level of the text before it, so after
  left-to-right digits in a right-to-left line ("1 2 34" with `direction: rtl`) it was placed
  inside the digits' run, at the wrong end. It now takes the level of the text on both sides
  when they agree, else the paragraph's (UAX #9, N1). The tests had passed before only because
  Stylo kept their vertical box horizontal.
- css-writing-modes' abs-pos tests 59.3 % to 88.2 % (76 better, none worse).
- Measured:

  | module | before | now |
  |---|---|---|
  | css-writing-modes | 65.2 % | **72.9 %** (35.9 % this morning) |
  | css-grid | 53.3 % | **54.6 %** (82.6 % without grid-lanes) |
  | css-align | 83.1 % | **85.2 %** |
  | css-flexbox | 86.2 % | 86.3 % |
  | CSS2 normal-flow, abspos, positioning, bidi-text; css-position | | unchanged (css-position: one sticky-in-columns test worse, from the columns of patch 0010) |

- Real sites: Pantip, Phai ERP, Thai Wikipedia and Arabic Wikipedia (right to left) draw right.
- Phai Studio's session added `crates/phai-web-runtime` to this repository (commits e6f553d,
  2643ce8: Phai Web Runtime, the engine for Studio's programs); its uncommitted
  `crates/phai-browser/examples/make_installer.rs` is that session's, left as it is.
- Not pushed.

## 2026-12-06: floats in vertical writing (the owner: "ทำต่อเลย float แนวตั้ง")

- css-writing-modes then had only 49 tests Chrome passes and we fail; of the float tests failing,
  the ones that had passed by accident (Stylo kept their boxes horizontal) were orthogonal blocks
  beside floats, and 16 `sizing-orthog-prct-*` (percentage sizes of orthogonal boxes).
- patches/servo/0015: an orthogonal block among floats is placed at the first place it fits
  (`PlacementAmongFloats`, once, as its size does not depend on the space beside them), margins
  solved there; percentages of its inline size resolve against the initial containing block's
  size when the containing block's is indefinite (css-writing-modes 7.3).
- css-writing-modes 72.9 % to **74.5 %** (22 better; one `select` form test worse, not layout);
  the other eight suites unchanged. Real sites (Pantip, Phai ERP, Thai Wikipedia, asahi.com) right.
- Not pushed.

## 2026-12-06: text-combine-upright (the owner: "ทำต่อเลย text-combine-upright")

- patches/servo/0016: `text-combine-upright: all` in vertical lines: shaped as horizontal text
  but one unit of 1em in the line (no break inside, no letter or word spacing), drawn upright and
  centred, compressed to 1em by a scaling reference frame when wider (令和8年12月6日, "2026").
- Found on the way: the shaping queue batched upright and sideways text of one font together
  (shaped with the first one's direction; from 0013), fixed; and the pieces of a `content` value
  were separate texts (`'(' '2' ')'` became three combined units), now joined.
- css-writing-modes 74.5 % to **75.3 %** (the tcy reftests 21 of 37); grid, flexbox,
  normal-flow, css-text unchanged; CSS2 generated-content 90.3 %, css-lists 82.0 % (81.5 %),
  css-pseudo 46.0 % (45.1 %). `digits <n>` not done (Stylo does not parse it; Chrome neither).
- asahi.com drew without its logo and photos in three builds alike this afternoon (the site, after
  many loads), Pantip, Phai ERP and Thai Wikipedia right.
- Not pushed.

## 2026-12-06: what vertical writing had left (the owner: "แก้ที่ ที่ยังค้าง ให้หมดก่อนเลย")

- patches/servo/0017, patches/stylo/0007:
  - **orthogonal table cells**: a cell whose writing mode differs from the table's gives its column
    its laid-out block size, takes its own `fit-content` length along the row, is laid out across
    the column's width; its fragment is built in its own axes (Stylo lets cells keep their own
    writing mode; rows, columns, captions still take the table's). `vertical-align` in such cells
    is not done yet.
  - **baselines in vertical lines**: an inline-table or inline-block exports its central baseline;
    the line aligned the middle of its box instead (Servo's central formula is for text). Now it
    aligns the box's own baseline: inline-table-alignment and inline-block-alignment pass.
  - **`text-combine-upright: digits <n>`**: Stylo parses it (a `calc()` of integers as written;
    `calc(3 * 1.0)` is invalid) and layout combines runs of at most n ASCII digits. Compressed
    combined text is drawn at full size into an isolated surface, then scaled (no seams), with
    bounds as wide as the text (no clipped glyphs).
  - **vertical scripts** (Mongolian, Phags-pa) and the spaces between their words stay sideways
    under `text-orientation: upright`.
- Vertical tables as a whole (row-progression-*, table-column-order-*) lay out right; the tests
  still differ from their references in glyph edges only (the references are horizontal text
  drawn with subpixel antialiasing, ours turned glyphs drawn in grey).
- Measured: css-writing-modes 75.3 % to **76.8 %** (35.9 % this morning), css-tables 87.7 %
  (85.7 % in the full run), css-inline 31.9 % to 33.8 %; CSS2 linebox, grid, flexbox unchanged.
  One parsing test (`digits calc(4 / 2)`) fails by its own fault: two rules share one id.
- Still open: Mongolian lines sit 2-3 px off their reference (Servo's central-baseline formula
  with two fonts in one line); `vertical-align` in orthogonal cells; form controls' baselines in
  vertical lines.
- Real sites: Pantip, Phai ERP, Thai and Japanese Wikipedia right. Not pushed.

## 2026-12-06, afternoon: the program tried; own pages made modern; shortcuts; site icons

- Pushed to GitHub (the owner: "pushเลย"): main up to 4110c59.
- The owner tried the build. Found on the demo page: vertical paragraphs in a horizontal flex row
  were one line wide: patches/servo/0018 measures orthogonal flex items in their own axes. Still
  open there: a vertical flex item with no height is one character tall; a vertical grid inside a
  flex row has its box smaller than its tracks; the last word of a `sideways-lr` box can wrap out.
- "ทำหน้าตาให้มันทันสมัยหน่อย": the history, bookmarks, downloads, settings and about pages
  rewritten (places.rs `shell`, `list_page`, `settings_page`): Chrome's 2026 look in Phai's
  emerald, the three themes, a search box that filters, the history by day. The address box shows
  them as `phai://NAME` (browser.rs `own_page_name`).
- "favicon ก็ไม่แสดง": site icons now kept per host (`places::keep_icon`, from page.rs when a
  tab's icon comes) and shown in the bookmarks bar (it showed a globe for every one), the history,
  the shortcuts, and in tabs until a page gives its own. Phai's own pages use the logo
  (`icons/phai.png`, drawn by phai-icon, now a run-time dependency).
- "เพิ่ม short ได้ แล้ว การจัดการกับ short cut คือยังไง": a new tab page with shortcuts
  (`places::newtab_page`, `shortcuts.txt`): the most visited sites until the person changes them,
  + to add, ⋮ on a tile to edit or remove; its box searches or goes (`page-nav.html?go=`).
  All own pages' commands go through `page-nav.html?...` (page.rs takes any `page-*.html` of the
  profile's folder with a query; browser.rs `own_pages`).
- "เอา wiki ออกด้วย": the Thai Wikipedia bookmark taken out of the owner's bookmarks (kept in
  `bookmarks.txt.bak-2026-12-06` beside it). It can still appear among the shortcuts (from the
  history) until removed with ⋮.

- "ไม่แสดง favicon.ico" (monrak.net): its `monrak.ico` holds PNG pictures without alpha (RGB),
  which Servo's ICO reader refused; patches/servo/0019 reads the largest PNG in an ICO as a PNG.
- "ทำไมไม่มี scrollbar": Servo draws no scrollbars. The browser draws the page's own
  (browser.rs `scrollbars`, `paint_scrollbar`, `scrollbar_pointer`), as Chrome's on Windows 11:
  thin, wider with a faint track and arrows when the pointer is on it; the thumb drags, the track
  pages, the arrows scroll 40 px and repeat while held; a horizontal one for wide pages. Servo
  tells the scroll state (`WebView::root_scroll`, patches/servo/0019) and the bar scrolls it
  straight in the painter (`WebView::notify_scroll_event`), measured from what was asked last, so
  the thumb keeps up with the pointer.
- The page's own scrollbar look: `scrollbar-color` and `scrollbar-width` (Stylo had them behind
  `layout.css.scrollbar-styling.enabled`, now set), else `::-webkit-scrollbar`, `-thumb`,
  `-track` (new lazy pseudo-elements, patches/stylo/0008), read by layout from the root element
  and sent with the scroll tree (`ScrollTree::root_scrollbar`, `WebView::root_scrollbar`,
  patches/servo/0019). The page's own bar is drawn as Chrome draws it: its width, its colours, its
  thumb's corner, its track always, no arrows. The thumb hovered or held takes
  `::-webkit-scrollbar-thumb:hover` / `:active` (monrak.net's `--pink`, checked: #e4007f).
- "ทำ scrollbar ของกล่องในหน้าด้วย": boxes inside the page that scroll have their bars too, at
  their scrollport's edges (`WebView::scroll_boxes`), over the page's, clipped to the window; a
  bar scrolls its box only (`WebView::scroll_box_by`). Checked on a test page: a track click
  pages a vertical box and a horizontal one, the page stays. - "ทำสีแถบของแต่ละกล่องให้ตรงด้วย": each box has its own look, from its own element
  (`scrollbar-color`, `scrollbar-width`, `::-webkit-scrollbar` and its `:hover`), worked out by
  layout when the box is built. Checked: a green webkit box (and its hover #00c853), a blue
  `scrollbar-color` box, a `scrollbar-width: none` box without a bar, a plain one; monrak.net
  unchanged. A change of only the scrollbar rules, with no box rebuilt, is not seen until one is.
- "scroll mouse ช้ากว่า chrome": a wheel notch now goes as far as Chrome on Windows takes it, the
  lines Windows is set to (here 8) times 5 % of what is seen (percent-based scrolling); it was a
  fixed 100 px.

## 2026-12-06, evening: scrollbar "what if..." work (the owner: "พอก่อน เขียนไว้ใน handoff", then "อ่าน handoff แล้วทำต่อ", "ทำต่อให้จบเลย")

- New standing rule from the owner, now in D:\Project.Rust\CLAUDE.md, every repository's CLAUDE.md
  and the AGENTS.md copies (all committed in each repository): **Think ahead: "what if..."**:
  list every way it can go and how much it must bear, and write the code for each in the same
  change. This work is that rule applied to the scrollbars.
- Done, built and tried: patches/servo/0020 (README row), browser.rs and page.rs (`Scroller::Box`
  carries the frame; `bars_in` takes each box's state, no search per bar; `seen` clips each bar).
  Each "what if", and how it was checked (`tests/scrollbars/`, off screen with `--window`, a
  scratch `PHAI_BROWSER_HOME`):
  1. A script or a late stylesheet changes only the scrollbar rules: layout works the look out
     again whenever an element is restyled (`traversal.rs` -> `dom_traversal::note_scrollbar_look`);
     a look that changed (and only one that was there before, so a pruned look does not count as
     new at every hover) sets `LayoutContext::scrollbar_looks_changed`, which rebuilds the scroll
     tree, as no box is damaged. The scroll tree takes the looks from the layout's map after it is
     built (`layout_impl.rs`), not from the fragment tree, which only a relayout makes. Found by
     the test: before this the thumb stayed grey. whatif.html: the thumb turns red (#d50000)
     1.5 s after load.
  2. Boxes inside boxes scrolled out of view: `ScrollBox::seen`, worked out in one pass over the
     scroll tree (parents come before children: no walk up from every box). Checked: the outer box
     scrolled to its end, the inner box's bar went with it.
  3. Right-to-left boxes: `ScrollbarLook::left`, the bar on the left (and its arrows when hovered);
     the viewport's stays right. Checked, and a track click pages it.
  4. Iframes: every pipeline of the frame tree (`pipeline_to_root_viewport`), clipped by the
     iframe's box and by the parent's scroll boxes around it (`ScrollTree::seen_of`: an iframe in
     a box scrolled away shows no bar). Checked: the iframe's track click pages the iframe's
     document only; an iframe at the bottom of a box (`#holder`, new in whatif.html) gets its bar
     only once scrolled into view, cut at the box's edge.
  5. How much it bears: many.html (3000 boxes with their own look, one made and one dropped every
     50 ms): memory 332 -> 347 MB over a minute and flat; CPU 1.40 cores, the same as the page
     without the webkit look (1.48) and with `overflow: hidden` (1.46): the cost is Servo's
     relayout of 3000 boxes, not the bars.
  - The earlier checks again: colors.html (green webkit, blue scrollbar-color, none, plain),
    boxes.html (track clicks page each box, the page stays), monrak.net still #e7c3d6 on #fbf6f9.
  - All 20 patches apply to Servo's HEAD in order and give exactly the 67 changed files in `servo/`.
- `--window ... --wheel X,Y,NOTCHES` (main.rs): the wheel turned at a point, for such tests.
- Not handled yet, to weigh: a box's bar is drawn over the page, so content placed over a scroll
  box (a fixed header, a menu) would have the box's bar on top of it; Chrome draws it in the box's
  own paint order. Doing it right means Servo drawing the bars in its display list (then the
  hover look and the clipping come for free, and transformed boxes get their bars turned too:
  today a rotated scroll box's bar is drawn upright on its bounding box).

## 2026-12-06, night: Servo draws the scrollbars (the owner: "Do it next", on drawing the bars in Servo's display list)

What the section above left "not handled yet" is done: the browser no longer draws any scrollbar.
Servo draws them in its display list (patches/servo/0021, README row), and the browser only handles
the pointer. (Line 924's `scrollbars` / `paint_scrollbar` in browser.rs are gone.)

- **Where they are drawn** (`servo/components/layout/display_list/scrollbars.rs`, called from
  `paint_traversal.rs`):
  - A box's bars come in its own paint order: after the in-flow content of its stacking context
    or container, so a positioned box painted later covers them (a fixed header).
  - But they wait for the last positioned descendant the box scrolls, so its own
    `position: relative` items do not cover them, as in Chrome. That is `Positioned`: one walk
    up from each positioned child, not every scroller against every child.
  - A stacking context's own bars come at its end; the viewport's over everything.
  - They are drawn in the box's coordinates, so a rotated box has turned bars.
- **Without layout**:
  - Each thumb sits in a reference frame bound to a property key; the lit colours are colour keys.
  - `Paint` sends only the thumbs scrolled since the display list and the lit bar, always after
    a reset.
  - Found while testing: WebRender keeps *appended* values in a list until the next reset.
    Appending at every display list grew memory by about 4 MB/s on many.html.
- **The pointer** (browser.rs, the block after `type Scroller`):
  - `WebView::scrollbar_at` hit-tests: bars are tagged `(scroll id, 1|2)`.
  - Once a bar has been painted, every box, image and text after it pushes its own hit-test item,
    so what covers a bar takes the pointer there. Before this, Servo had hit-test items only for
    scroll boxes. A wheel over a fixed header now scrolls the page, not the box under it.
  - `Browser::bar` asks `scroll_boxes` only when a bar is under the pointer. The drag follows the
    bar through the box's transform (`Affine`, `ScrollBox::to_viewport`).
  - `WebView::light_scrollbar` lights one bar.
- **Page zoom**: Chrome's 14-unit bars keep their size on screen (`ViewportDetails::page_zoom`).
- **`color-scheme`**: dark bars as Chrome's rule says (`dark`, or `light dark` with the user's
  preference).
- **New test options in main.rs**: `--move X,Y` (a hover) and `--drag X1,Y1,X2,Y2`.
- **tests/scrollbars/over.html** (new) covers:
  - a fixed header over a box;
  - a rotated box;
  - dark and light-dark boxes;
  - a box of `position: relative` items;
  - a relative box of such items;
  - a dashed overlay with no background over a bar.
- **Tried (off screen, `--window`)**, all as Chrome does:
  - **over.html**:
    - Under the header a thumb shows only as the header's 7% see-through: (10,112,84) against
      (18,120,92) beside it.
    - A click on the header over a thumb: nothing lights, nothing scrolls. The overlay without a
      background behaves the same.
    - Wheel and track clicks page each box. The rotated box lights up turned; a click on its track
      pages it, and its thumb drags along the slant. The viewport and items thumbs drag.
    - The relative items stay under their box's thumb.
  - **whatif.html**: the late red look, RTL bar on the left, nested boxes, the iframe and the
    iframe at the bottom of a box all as in the section above.
  - **colors.html**: the green webkit thumb is #2e7d32, and #00c853 under the pointer.
  - **boxes.html**: track and arrow clicks (40 px). At 125% zoom the thumbs are the same pixels.
  - **monrak.net**: #e7c3d6 on #fbf6f9, #e4007f under the pointer.
  - **many.html** (3000 boxes, one made and one dropped every 50 ms), over three and a half
    minutes:
    - CPU about 1.37 cores, the same as the page with `overflow: hidden` (no bars).
    - Memory 378 → 441 MB with bars, 368 → 448 MB without.
    - That slow growth is Servo's relayout itself, not the bars. It is still to look into, apart
      from the bars. (The earlier "332 → 347 flat" was a one-minute window.)
- **All 21 patches** apply to Servo's HEAD in order and give exactly the 71 changed files in
  `servo/` (method: each file at HEAD, `git apply` 0001..0021 in a scratch repository, compare).

### Where things stand (2026-12-06, end of the day)

- **Pushed** to github kirati-ai/phai-browser at the owner's word ("push ได้เลย"):
  `4110c59..2ffed53`, the 7 commits from patches/servo/0018 to 0021. `main` here and on github
  are the same, apart from this HANDOFF note, which is committed locally only.
- **Scrollbars are done**. Servo draws every bar; the browser handles the pointer. Read the
  section just above before touching them:
  - Layout side: `servo/components/layout/display_list/scrollbars.rs` and `paint_traversal.rs`
    (`Positioned`, `settle_scrollers`).
  - Painter side: `paint/webview_renderer.rs` (`scrollbar_properties`, `light_scrollbar`) and
    `paint/painter.rs` (`add_dynamic_properties_to_transaction`, `scrollbar_at`).
  - Browser side: browser.rs, the block after `type Scroller`.
  - Rule for anyone sending WebRender property values: always after `reset_dynamic_properties`,
    never appended on their own (they pile up until the next reset).
- **To test scrollbars again**:
  - Build: `tools/build.ps1`, or cargo from this folder with the environment in the section
    "2026-12-06, evening".
  - Run: `PHAI_BROWSER_HOME=<scratch> PHAI_NO_UPDATE=1 servo/target/release/phai-browser.exe
    --window OUT.png URL SECONDS`, followed by `--click X,Y`, `--move X,Y`, `--wheel X,Y,N`,
    `--drag X1,Y1,X2,Y2` or `--key ctrl+=`.
  - The pages are in tests/scrollbars: over, whatif, colors, boxes, many.
  - Window coordinates: the page starts at y = 78; the viewport's bar is at x ≈ 1094.
- **Next, not started** (the owner said "Not now" to doing it at once): Servo's memory grows
  slowly when a page is laid out again and again, with or without bars. On many.html it went
  368 → 448 MB in three and a half minutes with `overflow: hidden`. Find what keeps growing
  (layout's caches, the fragment tree, WebRender's interning) and clear it, with a test that
  holds memory flat.
- **Still open from earlier sections**:
  - smooth scrolling (`scroll-behavior`);
  - the CSS suites (css-transforms, then css-break);
  - downloads to ดาวน์โหลด;
  - Servo for Alpine (musl);
  - บ2 (Thai in the engine).

## 2026-12-06, night: Stylo becomes phai-css-style, in git (the owner: "เปลี่ยนเป็น phai-css-style ได้ไหม", then "ทำทั้งสองอย่าง"; from Phai Studio's session)

- **`crates/phai-css-style`** is Phai's Stylo, in git. It came in as two commits:
  - **"Stylo at 9ff5580 as it came"**: Stylo's git tree at the revision Servo's lock names, taken
    from `servo-deps/stylo`, byte for byte.
    - Left out: `.github/` and `.cargo-ok`.
    - Added: `LICENSE` (MPL 2.0's text, Servo's own `LICENSE`).
  - **The next commit**: patches/stylo 0001-0008 applied, plus `NOTICE.md`.
    - Applying the patches to the first commit gives exactly these files (checked in a scratch copy).
    - `NOTICE.md` names the repository, the commit, the licence of each crate (servo_arc and
      malloc_size_of are MIT OR Apache-2.0), the vendored Python wheels and Phai's changes.
  - Every file keeps its own licence header. `.gitattributes` keeps the folder `-text` (LF, as
    Stylo has it), so diffs against Stylo stay clean.
  - The folder is Stylo's own Cargo workspace. The root `Cargo.toml` excludes it from ours and
    points `[patch."https://github.com/servo/stylo"]` at it.
- **The packages keep Stylo's names** (`stylo`, lib `style`, `selectors`...). Only the folder and
  the description say phai-css-style.
  - Cargo's `[patch]` replaces a dependency only with a package of the same name. Tried in a
    scratch crate: `url = { package = "phai-renamed", path = ... }` is reported "not used in the
    crate graph".
  - Servo asks for `stylo`, so keeping the names means no Servo source changes.
  - Renaming the package too would take one line in Servo's workspace `Cargo.toml`, as a
    patches/servo patch. That is the owner's call; it is not done.
- **How Stylo is changed now**: edit `crates/phai-css-style`, commit, and add a line to its
  `NOTICE.md`.
  - `patches/stylo/` is kept as the record of 0001-0008 and retired as the way to work (its README
    says so).
  - To offer changes back to Stylo: `git diff <the "as it came" commit> -- crates/phai-css-style`.
  - `servo-deps/stylo` is no longer used. It was left in place: ask the owner before deleting.
- **Built** with `tools/build.ps1`: 14 min 09 s, Stylo and everything above it. Then
  `tools/build-runtime.ps1`: 24 s. Both exit 0, with no "patch not used" warning.
  - Cargo.lock also gained `phai-theme`: Phai Studio's crates (phai-surface, phai-ui) now depend on it.
- **Tests, the old binary against the new one**, the same WPT runner (`--wpt ... 4`) on the modules
  Stylo's patches touch:

| module | tests | before | after |
|---|---|---|---|
| css-counter-styles | 272 | 89.2 % | 89.2 % |
| CSS2 lists | 156 | 98.1 % | 98.1 % |
| css-lists | 241 | 81.5 % | 81.5 % |
| css-align | 309 | 85.4 % | 85.4 % |
| css-contain | 540 | 68.0 % | 68.6 % |
| css-multicol | 570 | 45.3 % | 45.3 % |

  - css-contain's change is 4 tests that change from run to run on the same new binary, so it is
    timing, not Stylo:
    - content-visibility-025: fail, pass, fail.
    - contain-size-grid-004: 34, 32, 32 of 48.
    - content-visibility-022 and 064: passed in the full run, failed three times alone.
  - **tests/lists/thai.html** (new) shows Thai list numbers, `start`, an alphabetic
    `@counter-style` of Thai letters, `extends thai` with a prefix, and -2147483648.
    Its picture (`--window`) is the same pixels before and after.
  - So is tests/scrollbars/colors.html (stylo/0008).
- **For Phai Studio's phai-theme ("what does this sheet give this element")**: Stylo has no small
  call for this. Its API needs a DOM (`TElement`/`TNode` and `selectors::Element`), which is a
  large adapter, not small.
  - The small way is through the browser: a `--computed-style PAGE.html OUT.json` mode in
    phai-browser, beside `--wpt-part`.
  - It would load the page (the sheet plus elements marked `data-id`) and run
    `evaluate_javascript` (as page.rs does). That returns `getComputedStyle` of each marked
    element for the properties asked, as JSON.
  - Studio's tests would keep that JSON as expected values (fixtures), so Studio never builds
    Servo. Not built yet.
- **The garden check** (`phai-studio check Phai.phw`) at the start reported this repository's
  `crates/phai-browser/src/browser_ui.rs` as not what this Studio writes. Many other projects'
  forms were reported too, so Studio's generator has likely moved on. That is the browser
  session's (or Studio's) to regenerate; it was not touched here.

## 2026-12-06, late night: the garden check, the warnings, printing keeps the page's place

- **The garden check** reported `crates/phai-browser/src/browser_ui.rs` as not what this Studio
  writes. Regenerated with `phai-studio --gen crates/phai-browser`: Studio now also writes
  `THEME_CSS`, `OWN_CSS`, `sheet()` and `menu_named()` (19 lines, nothing removed).
  - It builds against `phai-studio/crates/phai-surface` (`sheet::layered`).
  - The check no longer names phai-browser.
  - What it still reports belongs to others:
    - 26 forms of phai-desk, phai-shop, admin, game, report, sample and webtest, each for its
      own session to regenerate;
    - 2 requests waiting in Studio. One is this repository's "web pages drawn by Phai's
      engine"; what is left of it is ว7, Servo on Phai Desktop (Alpine, musl).
- **Warnings**: phai-browser builds with none now.
  - `Page::last_down` was never called, so it was removed (the field stays, the click-again
    code reads it).
  - `Printing`'s `was`, `shots` and `next` were left over from capturing a screen at a time.
    They were replaced by `tab` and `url` (below).
  - The other warnings are Servo's and WebRender's own, for example `WebRenderImageHandlerType`
    in painter.rs, which is not in patch 0021. They are not ours to change.
- **Printing and "save page as picture" lost the page's place**.
  - The capture makes the page's drawing as tall as the page, which scrolls it to the top.
  - Scrolled to block 27, the page came back at block 1 after Ctrl+P.
  - Now `Page::scroll_back` (page.rs) puts it back where it was, as Chrome does, with
    `document.scrollingElement.scrollTop`, since a page's scripts may change `scrollTo`.
  - It does that frame by frame, once `innerHeight` is below the tall size again, for up to
    120 frames.
  - It does nothing if that tab has gone to another address meanwhile.
  - Tested on a 40-block page:
    - Ctrl+P: block 27 before and after, 6 A4 pages.
    - Ctrl+Shift+S: block 27 before and after; the picture saved, and removed from Downloads
      after the test.
- **The test mode's wait now draws the window** when a tick says something changed, at most
  every 100 ms, as the screen does. Drawing lays the window out, and without that the page
  stayed tall after a capture in `--window` tests.
  - tests/scrollbars/colors.html still gives #00c853 under the pointer.

## 2026-12-07: Test262 again, modules fixed, the safety plan

- **Test262, the whole suite**: 99,699 / 103,400 (96.4 %), exactly as on 2026-12-05 (Phai Browser at
  ec82e1f). Results now kept: `servo-deps/test262-results/` (not in git), one JSON line per run.
  docs/conformance.md "2026-12-07" has the table by folder and the list of what still fails and
  whose.
  - The full run took 97 minutes, not 15: reading the suite's 53,828 files took 39 minutes while
    another session was building and Defender scanned every `.js`. It is not stuck when the log
    is empty for a long time at the start.
- **The runner (conformance.rs) serves through a local HTTP server** on 127.0.0.1 (a port the
  system gives): `/suite/...` and `/batch/...`, nothing else.
  - It refuses `..` and other drives, sets aside `?query` and `#part`, and decodes `%xx`.
  - Modules are served as JavaScript and `.json` as JSON. Each connection has its own thread and
    one answer.
  - It sends COOP and COEP, ready for ส4.
  - Every run's frame has its test's folder as `<base>`.
  - Tests: `conformance::tests` (2).
- **Servo, patches/servo/0022**:
  - Top-level await: modules no longer fire a false error (SpiderMonkey's synchronous mode read a
    pending promise as undefined).
  - `import.source(...)` of a JavaScript module rejects with the engine's own SyntaxError instead
    of hanging.
  - module-code 216 → 574 / 602, dynamic-import 1,164 → 1,781 / 1,900, import 18 → 36 / 135,
    none worse.
- **phai-app gained `Key::PageUp` and `Key::PageDown`** (phai-os's session, for phai-files).
  - The browser's key `match` did not build.
  - Both now go to the page as Servo's keys, and `--key pageup|pagedown` exists for tests.
- **`page::tests::what_is_typed_becomes_an_address` failed**:
  - It expected DuckDuckGo, but since the owner set no search engine at first, typed words go
    nowhere.
  - It also read the real profile's settings.
  - Now `page::address_with(typed, engine)` takes the engine. The test covers none, each of the
    three engines, and an unknown one.
  - `cargo test --release -p phai-browser`: 14 passed.
- **Safety: docs/security.md** (the owner: "ไม่ใช่อนาคต เราต้องวางแผนตั้งแต่ตอนนี้นะ", and
  "เราต้องวางแผนที่จะใช้ใน linux ด้วย เช่น phai-os").
  - Chrome's walls against where Phai Browser stands. Steps ส1 (a process per site) to ส7.
  - The Linux and Phai OS part: **`phai-box`**, the name chosen by the owner, a crate of phai-os.
    It lifts phai-win's Landlock and namespaces and adds seccomp, network and PID namespaces and
    cgroup v2. It is for สะพานไผ่, the browser's site processes and Studio's `browser` control.
  - CLAUDE.md points at it.
- **Next**:
  - The full Test262 run with the fixes (running when this was written: results into
    `servo-deps/test262-results/2026-12-07-fixed.jsonl`). The rest of the list in
    docs/conformance.md, one by one.
  - Then ส1. Servo's `multiprocess` feature is already on by default. phai-browser's `main.rs`
    needs `--content-process TOKEN` → `servo::run_content_process(token)` before anything else,
    and `page.rs` `opts.multiprocess = true`. On Windows Servo's child process has no sandbox
    (`components/constellation/sandboxing.rs`).

## 2026-12-07, afternoon: Test262 with the fixes, ส1 a process per site

- **Test262, the whole suite with the fixes**: 100,715 / 103,400 (97.4 %), 1,016 more than in the
  morning, none worse test by test (docs/conformance.md; `2026-12-07-fixed.jsonl`).
- **ส1 written and tried** (docs/security.md ส1, patches/servo/0023):
  - `processes.rs`: `--content-process TOKEN` is the first thing in `main`. The child ends with
    the browser: on Windows it waits on an inherited handle to the browser's process; on Linux
    it uses `PR_SET_PDEATHSIG` and checks `getppid()`. `PHAI_ONE_PROCESS=1` runs everything in
    one process.
  - `page::style_switches()`: Stylo's switches are now set in every process. Before, a site's
    process would have read CSS without counters, `writing-mode` and the rest.
  - `opts.hard_fail` is off. Servo's default ended the whole browser when one page failed. The
    test runners keep it on (`page::STOP_ON_CRASH`).
  - The crash page `places::crashed_page` (Thai; the address and reason are in its query, put in
    as text). It is loaded after Servo's own crash page, which would otherwise replace it.
  - The hang question (`Page::unanswering`): a script of nothing is sent every 2 s; if none is
    answered within 15 s while nothing is heard from the page, "รอ / ปิดหน้านี้" is asked.
    "ปิดหน้านี้" calls `WebView::end_process`.
  - Servo (0023):
    - A child that cannot start, or never connects, runs in the browser's process instead of
      panicking.
    - A process that ends shows the crash page at once.
    - `EndContentProcess` is a new message (what `WebView::end_process` sends).
    - `frame-ancestors` no longer panics on an opaque origin.
  - Tried on Windows:
    - A page with frames of two sites runs in 4 processes; all end with the window.
    - A killed site process shows the crash page; the browser goes on.
    - A looping page gets the question after 15 s, and "ปิดหน้านี้" works.
  - `cargo test --release -p phai-browser`: 17 passed.
- **Next in ส1**:
  - A limit on processes for hundreds of tabs.
  - A "sad frame" for a frame's own process. Today a failed frame takes its whole tab to the
    crash page.
  - WPT and the sites list in this mode.
  - Then ส2 (phai-box).

## 2026-12-07, evening: ส1 finished, ส2 (phai-box) done, ส3's first part

- **ส1, the rest** (patches/servo/0024):
  - A limit on site processes from the memory (`processes::limit`: half the RAM at about 80 MB a
    process, from 4 to 80; `PHAI_PROCESS_LIMIT=N`). Beyond it, a site's new tab joins the
    process that site already has, never another site's. Tried: with the limit at 1, two
    example.com tabs make 2 processes; without a limit, 3.
  - A frame whose process fails shows the crash page in that frame only, sent through its
    parent's document (`NavigateIframe`). Tried: the Wikipedia frame killed; the page and the
    example.com frame went on.
  - Servo's crash page is in Thai first.
- **ส2: `phai-os/crates/phai-box`** (committed in phai-os as aa84e39, not pushed):
  - phai-win's Landlock and namespaces lifted into it; phai-win uses them from there.
  - New: Landlock's TCP and signal rules, a process walling itself in, seccomp-bpf,
    `Profile::site`, and `enter` with a report of which walls stand.
  - Tested on Alpine-Phai, as root and as `nobody`: every wall stands, nothing got through.
    Refused: `/etc/passwd`, the home folder, other processes, connecting anywhere, `/bin/true`,
    signalling and tracing process 1.
  - Phai Browser's site process calls it first thing (`processes::wall_in`). On Linux that runs
    only once Servo builds for musl (ว7).
- **ส3, the first part** (phai-box `windows.rs`): a job object (no programs, no clipboard, no
  other programs' windows, memory capped at half the RAM) and mitigation policies.
  `phai-box-try.exe`: starting `cmd.exe` and reading the clipboard were refused. `PHAI_NO_BOX=1`
  leaves the walls down.
- **Measured, test by test** (same build):
  - WPT, one process (`PHAI_ONE_PROCESS=1`) against a process per site: counter-styles 232/272,
    lists 162/241, writing-modes 888/1,258 in both; none worse, none better.
  - With the Windows walls up: counter-styles 232, lists 162, none worse; Test262
    dynamic-import 1,781/1,900, as before.
  - The two-site page with the walls: 4 processes, drawn the same.
  - `cargo test --release -p phai-browser`: 18 passed.
- **Next**:
  - ส3's second part: a restricted token at low integrity or an AppContainer, given when the
    child is made (Servo's `sandboxing.rs`, Windows branch), with Servo's named pipes opened to
    it. Then the person's files are walled as on Linux.
  - Then ส4 (COOP/COEP, `SharedArrayBuffer`), ส5, ส6 and ส7, in order (docs/security.md).

## 2026-12-09: Phai Studio's string tables (phai-os's session, the mother changing her children)

phai-studio f779bff: a Phai form's other languages are tables beside it (`browser.en.phs`, `key = words`; keys
`<id>.Text`, `menu.main.<id>`), built into `browser_ui.rs` (`set_language(&mut live, "en")`, `words("en")`). `text_en`
and `label_en` in browser.phf still give the English when no table does. `Live::english` (a table by id) is gone:
browser.rs now calls `set_language` and asks `live.english()` (30e0ab6). Built here (20 min, Servo cached); the
browser's own tests were not run. `phai-studio --words en crates/phai-browser/src/browser.phf` writes a whole table.

## 2026-12-09: ส3 finished, each site's process in an AppContainer (Windows)

- **The walls** (phai-os `crates/phai-box/src/container.rs`, committed there as 669f419): every site's
  process starts in one AppContainer, `phai.browser.site`, with no capabilities
  (`processes::contained`, through Servo's new spawner hook, patches/servo/0025). It is given
  only the program and the libraries beside it (read and run; its folder passed through,
  never listed). No network, no programs, no clipboard, low integrity; its process and thread
  objects are kept to the person and the system, so one site's process cannot open another's.
  `PHAI_NO_BOX=1` starts them as before.
- **ipc-channel** (servo-deps/ipc-channel, `[patch.crates-io]`; patches/ipc-channel/0001, README there):
  - Pipes take `IPC_CHANNEL_PIPE_SDDL`. Inside the container a child's own pipes are under `LOCAL\`.
  - A sender that may not put handles into its receiver leaves them in its own process.
  - **A handle broker in the browser** (`broker.rs`, `IPC_CHANNEL_BROKER`):
    - Every sender that leaves handles in its own process offers them under a random ticket it
      puts in the message, without waiting. This includes the browser, whose pipes' receiving
      ends may have gone to a site.
    - A contained receiver redeems the ticket: the broker moves exactly those handles, only
      within the container or out of the browser into it. A receiver that has them already
      forgets the ticket.
    - Guessed tickets and oversized requests are refused. The broker caps the offers it keeps
      and drops a child's when it disconnects.
    - Tried with a probe (scratchpad `ipcprobe`): up, down, child to child, and through a
      receiver sent on.
  - **A crash fixed that was there without the walls too**: `ReceiverSet got notification for a
    receiver it doesn't know about`. It hit the browser's ResourceManager about one run in
    four on a page with a `data:` frame. A sender ending during a re-read gives a second "broken
    pipe" notice for a reader already gone. Late notices are now passed over, and notices are
    keyed by the entry's never-reused id. That page: 24 runs, walled and not, no panic, frame
    drawn.
  - `IPC_CHANNEL_BROKER_TRACE=1` logs offers, redeems, forgets and moves on stderr.
- **Measured** (same build): WPT css-writing-modes, walled 887 / not walled 889 of 1,258. Run
  one by one, the two that differed are flaky either way: `svg-aliasing-001` passed 2 of 3
  walled, and `progress-...-rtl` failed 3 of 3 without the walls. Timeouts are 3, down from 4
  walled before and 10 in one process. Earlier this week: counter-styles 232 and lists 162,
  the same walled; Test262 dynamic-import 1,781/1,900 walled.
  `PHAI_BOX_TRY=1`: every try from a real site's process refused.
- **Next**: ส4 is written (patches/servo/0026, `crossOriginIsolated`, COEP credentialless,
  shared memory only in an isolated realm, a dedicated worker inherits it). The Test262 runner
  has `$262.agent` on workers (conformance.rs, not committed yet). Still to measure: Test262
  `SharedArrayBuffer`/`Atomics`, and WPT `html/cross-origin-*` and
  `fetch/cross-origin-resource-policy`. Still open: a `SharedArrayBuffer` sent to a worker by
  `postMessage`, and two COEP headers (must count as none).

## 2026-12-09: ส4, cross-origin isolation and shared memory

- Servo, `patches/servo/0026-cross-origin-isolation.patch` (README there): COEP `require-corp`
  and `credentialless`, COOP read (a header sent twice gives no policy); `crossOriginIsolated`
  on windows and workers; `SharedArrayBuffer` only in an isolated realm. A frame of its
  parent's origin, `about:blank` and `blob:` frames take the parent's isolation; dedicated
  workers inherit it. A `SharedArrayBuffer` posted between an isolated dedicated worker and its
  owner is kept in this process (a map of kept buffers, released when the message is dropped),
  never serialised out. `Atomics.wait` allowed in dedicated workers (`JS_SetFutexCanWait`).
  `Atomics.waitAsync` is off (`Prefs_atomics_wait_async_ = false`): with a timeout it needs a
  delayed dispatch the mozjs glue does not give, and it ended the process.
- `patches/servo/0027-multiprocess-what-ifs-2.patch`: the memory profiler takes a late or
  doubled register and an early unregister without a panic; removing an iframe whose process
  is gone no longer panics (both seen in WPT runs with a process per site).
- `crates/phai-browser/src/conformance.rs`: Test262's `$262.agent` on Blob workers, with a
  shared Int32Array for counts, a lock and reports; atomicsHelper's `safeBroadcast` replaced
  for the host.
- Numbers: Test262 `SharedArrayBuffer` 208/208, `Atomics` 544/764 (waitAsync 204 and
  immutable ArrayBuffers 16 are the rest); the whole Test262 101,701/103,400
  (`servo-deps/test262-results/2026-12-09-s4.jsonl`; 2026-12-07 100,715): none worse, 986
  better. WPT html/cross-origin-embedder-policy 48/344 subtests, cross-origin-opener-policy
  1/174, fetch/cross-origin-resource-policy 12/48 (the WPT server here has no second host,
  HTTPS or Python handlers); no panics. `cargo test --release -p phai-browser`: 18 passed.
- Next for ส4 (docs/security.md): mozjs glue's delayed dispatch then waitAsync on (rebuilds
  mozjs_sys); SAB through MessagePort and to same-origin frames; wptserve's hosts and HTTPS.
  Then ส5.

## 2026-12-09: ส5, strict site isolation and Opaque Response Blocking

- Servo, `patches/servo/0028-strict-site-isolation-and-orb.patch` (README there; made against
  the files with 0001-0027 applied, checked to give back the current files):
  - each event loop locked to a site (`constellation/site_lock.rs`, `SiteLock`): a page goes
    only into a process of its own lock; sandboxed and `data:` pages are "opaque".
  - guard threads in the browser in front of each site's process's network, storage and
    constellation channels (`guard_resource_threads`, `guard_storage_threads`,
    `guard_script_sender`, set in `EventLoop::spawn_in_process`): cookies, fetch origins,
    blobs, history states, Web Storage, IndexedDB, Cache Storage, storage bottles, page ids,
    `postMessage`/BroadcastChannel/storage-event origins. Refusals are logged at error level
    ("Refused for a process locked to ...").
  - Opaque Response Blocking (`net/orb.rs`, hooked in `fetch/methods.rs` main fetch).
- Tests here: `crates/phai-browser/tests/site_isolation.rs` (Servo's crates cannot be tested
  from this workspace, so their tests live here; dev-dependencies are Servo's path crates,
  nothing downloaded): 8 passed, among them another site's cookie refused.
- WPT with WPT's own server: `python tools/wptserve.py`, then `PHAI_WPT_BASE=http://localhost:8000/`
  and `HOST_FILE=servo-deps/wpt-hosts` for `--wpt` (our testharnessreport.js mounted over the
  suite's; no HTTPS: the certificates need the `cryptography` package).
- Numbers: fetch/orb 112/151 subtests; webstorage guarded 1,261/1,290, one process 1,263/1,291
  (flaky); css-writing-modes guarded 963, one process 964 of 1,258, timeouts 3 each;
  html/cross-origin-embedder-policy (wptserve) 34/246 either way; no refusals, no panics.
- Next (docs/security.md, ส5 "What is missing"): ORB's JavaScript step (net has no parser;
  plain text gets through), the network partition key and frame tree against the process,
  guards for service and shared workers' processes, and the runner's `window.open` tests.
  Then ส6.

## 2026-12-09: ส6, what a page may reach outside itself

- Servo, `patches/servo/0029-what-a-page-may-reach.patch` (README there; made against the files
  with 0001-0028 applied, checked to give back the current files):
  - files of this machine only for `file:` pages: net (`main_fetch`), the constellation (a web
    page's navigation to `file:`), and `SiteLock::Files` for the guard;
  - the channel from a site's process to the window guarded (`check_embedder_message`): its own
    tabs, pages and origins only;
  - the clipboard only on a person's act (`site_lock::person_input`, checked in `servo.rs`);
  - permission requests carry the origin; `QueryPermission` answers `permissions.query()` from
    what the browser kept;
  - the browser's hang monitor started always (a site past the process limit no longer panics).
- phai-browser: `permissions.rs` (decisions per origin in `permissions.txt`; a private window in
  memory), the Thai question in `browser.rs` (`ask_permission`), the key in the address box
  (`site_kept` in browser.phf, a flat button over the globe, written by Studio), its list
  (`site_info`), the settings section "การอนุญาตของเว็บไซต์" (`places::site_rows`), notifications
  shown in the window for allowed sites; `dom_permissions_enabled` and `dom_notification_enabled`
  on (page.rs).
- Tests: tests/site_isolation.rs 11 passed (3 new), the shell's 22 (permissions.rs 4 new).
  Window runs (`--window` with `--profile s6test`): the question, "อนุญาตทุกครั้ง" kept, query
  granted next time, the key, taking it back. css-writing-modes same build: one process 963, per
  site 962 (flaky one), 3 timeouts each.
- Disk: D: was full (20 KB) during this work; old hashed test executables in
  `servo/target/release/deps` (`phai_browser-*.exe/pdb`, `site_isolation-*`) were removed (2 GB,
  rebuilt by the next `cargo test`). Something else on D: is filling it.
- Next: location (Windows' location service), camera and microphone (Servo's WebRTC off),
  notifications as Windows toasts, `navigator.clipboard` with its own question; then ส7.

## 2026-12-09: ส7, updates signed, forms over http, harmful sites, fuzzing

- **Updates signed by their maker** (Studio's phai-update, committed there by this session):
  `download_signed` fetches `<setup>.sig` (hex ed25519 over `PHAISETUP1\n` + file name + "\n" +
  every byte) and installs nothing it cannot check; the file name must carry the version (no
  going back to an older signed setup); curl https only. The browser's key is `UPDATE_KEYS` in
  browser.rs. **The secret key**: `%USERPROFILE%\.phai\keys\phai-browser-update.seed`, outside git;
  the owner keeps a copy elsewhere (paper or USB). Sign a release:
  `cargo run -p phai-update --example sign -- <seed> <setup.exe>` (in phai-studio), and put the
  `.sig` beside the setup in the release. A release without it is not installed.
- **Forms over http**: Servo `patches/servo/0030` (a navigation says it is a form's). An `http:`
  page off this machine shows `site_insecure` (browser.phf, a warning over the globe); a form sent
  to such an address waits for "ส่งต่อ" / "กลับไป" (`ask_form`, `page::HeldForms`: a held request
  dropped unanswered is denied, never let through). "ส่งต่อ" holds per host:port until the window
  closes.
- **Harmful sites** (`safelist.rs`): plain-text lists, `blocked-sites.txt` and `blocked\*.txt`
  in the profile and beside the program; read on a thread at start (`generation()` makes every
  tab look again when they arrive); the red page `phai://blocked` (places.rs); settings section
  "เว็บไซต์อันตราย". No list ships yet: which lists, and Phai Server handing them out, is the
  owner's choice.
- **Fuzzing**: phai-os's phai-fuzz is a library too (committed there by this session; its own
  readers behind the `readers` feature). `phai-browser --fuzz all [--minutes M] [--only a,b]
  [--out DIR]` (fuzz.rs, 9 targets). It found the WPT runner's server serving files outside its
  folder (`..\`), panicking on `%` and hanging on `\share` paths: fixed in `wpt::file_under`.
- Numbers: docs/security.md ส7 "Measured". Tests: the shell's 28, site_isolation 11 (its
  file-pages test hung in one process since ส6: a refused fetch answers twice into a channel
  of one; the test now reads them).
- WPT css-writing-modes per site, same as ส6's: 964 of 1,258 (ส6 963 / 962), 3 timeouts.
- Next (docs/security.md ส7 "What is missing"): which lists ship, HSTS kept, mixed content
  checked, the fuzz run as a step of a release build.

## 2026-12-09, later: the dangerous-site list fetched by the browser itself

- The owner (asked which lists): "โหลดเลย" (each machine downloads, rather than asking a service
  per site). `safelist::FEEDS`: Phishing.Database's active domains (MIT), into the profile's
  `blocked\phishing-database.txt`, once a day (`safelist::keep` on a thread from start; curl
  https only, `--compressed`; kept only if it gives 1,000+ sites and half the old count).
  Settings: its source, count, date and "ดาวน์โหลดตอนนี้" (`do=safelist_fetch`).
- Found in it: `docs.google.com`, `sites.google.com` (would have blocked Google Docs for all).
  Fetched lists now skip big services (`OWNED`) and shared platforms' own names (`PLATFORMS`);
  Thai public bodies' sites broken into get a soft amber warning (`SOFT`, `k=soft` on the page).
- Sites kept as 64-bit hashes: 387,654 sites in about 3 MB, read in about 1 s.
- URLhaus needs a free Auth-Key since 2026-10-21: the owner's to ask for (auth.abuse.ch), then
  one line in `FEEDS` with the key.
- Tests: the shell's 31 (3 new); `a_real_list` (ignored; `PHAI_SAFELIST=<file>`) measures a real
  list. Next: Thai scam sites (a report button, Phai's own list), Phai Server handing lists out.

## 2026-12-09, night: Test262 again, every failure by cause, document.all

- The whole Test262 after ส5-ส7: 101,701 / 103,400, the same as after ส4 test by test.
- **`document.all`** (the owner: "ทำ document.all ให้ด้วยเลย"): Servo had none.
  `patches/servo/0031` (README there): HTMLAllCollection with [[Call]] and [[IsHTMLDDA]]
  (SpiderMonkey's proxy class with `JSCLASS_EMULATES_UNDEFINED`, no change to mozjs). WPT
  htmlallcollection.html 41/41.
- The Test262 runner (conformance.rs) had three faults of its own: `$262.evalScript`'s errors
  counted as the test's, metadata of CR-only files not read, module tests run inline (their
  fixtures' cycles broken). Fixed; the folders touched run again: 94 better, none worse:
  **101,795 / 103,400 (98.45 %)** (`servo-deps/test262-results/2026-12-09-document-all.jsonl`).
- Every failure by cause: docs/conformance.md "2026-12-09". In short: 987 are proposals
  SpiderMonkey 153 lacks, 202 `waitAsync` (off), about 340 SpiderMonkey's own differences
  (completion values 94, assignment order 76, legacy RegExp 52...), 35 tail calls, 14 the
  WindowProxy global, 28 `$262.gc` and 2 our checkout's CRLF (servo-deps/test262 was checked out
  with autocrlf: to check out again with LF when the disk is quiet).
- Next: `$262.gc` for test pages; the checkout with LF; SpiderMonkey's completion values and
  assignment order, to fix in mozjs and offer back, or with a newer mozjs (the owner's word to
  download).

## 2026-12-10: Tabs gets a colour for each tab (Phai Studio's change, from phai-office's ปล้องไผ่ session)

- Studio's `phai_surface::Tabs` has a new field, `colors` (each tab's own colour, for a spreadsheet's tab
  colour). browser.rs's one `Tabs { .. }` literal now ends with `..Default::default()`, so new fields of
  `Tabs` never break the build here again. Nothing else changed: the browser's tabs have no colour.
- Checked: `cargo test --release --offline -p phai-browser --bins`: 32 pass, 2 ignored. The release exe was
  not rebuilt, because phai-browser.exe was running (two processes, left alone); the crate compiled.

## 2026-12-10: against Chrome; Atomics.waitAsync on

- The owner: "วัดกับ chrome", then "หาความต่างและก็แก้ไข". Test262 in Chrome 158 on this machine
  (`phai-browser --test262-chrome SUITE OUT`, conformance.rs `test262_chrome`, the same batches and
  judging): **Chrome 101,694; Phai 101,997 / 103,400 (98.64 %)**, 202 better than 2026-12-09,
  none worse (`servo-deps/test262-results/2026-12-10-waitasync.jsonl`).
- `Atomics.waitAsync` on: `patches/servo/0032` (Servo's `script/runtime/delayed_dispatch.rs` gives
  SpiderMonkey its delayed dispatch; no change to mozjs). waitAsync 202/202 (Chrome 102). It also
  fixes a hang already in Servo: a task handed over while a worker ended hung the page's thread.
- Edge tests in `tests/test262-host/` (README there): 8/8. The runner binds `$262.agent.setTimeout`.
- `patches/servo/0031`'s header fixed (`a/new31/` was left in a path).
- Left against Chrome: 342 runs, all inside SpiderMonkey (docs/conformance.md "2026-12-10").
  Next, on the owner's word to download: SpiderMonkey from source or a newer mozjs.

## 2026-12-10: 0.1.1 ready to publish (the owner: "ทำ 0.1.1 ต่อเลย")

- **Version 0.1.1** (crates/phai-browser/Cargo.toml). `dist/PhaiBrowser-0.1.1-setup.exe` (106 MB, 93 files
  packed, 292 MB installed), signed: `dist/PhaiBrowser-0.1.1-setup.exe.sig` (Studio's `sign` example with
  the key outside git; the public key matches `UPDATE_KEYS`). Phai Web Runtime stays 0.1.0.
- **Third-party notices**, made by make_installer from what is packed (`examples/installer/notices.rs`),
  installed as `THIRD-PARTY-NOTICES.txt` and kept as `dist/PhaiBrowser-0.1.1-THIRD-PARTY-NOTICES.txt`
  (931 KB): Servo, Stylo, WebRender and SpiderMonkey (MPL-2.0; Servo's commit; Phai's changes in this
  public repository's `patches/` and `crates/phai-css-style`), SpiderMonkey's own third-party parts,
  ANGLE (mozangle, found through `servo/Cargo.lock`), Visual C++'s runtime, GStreamer 1.22.8 and the 22
  libraries under it (their licence folders; LGPL, unchanged, source at gstreamer.freedesktop.org; no
  GPL-only part is carried), and the 634 Rust crates built into the program (`cargo metadata`, normal
  dependencies on Windows), each licence text once. A shipped part without its licence stops the build.
- **A hang found and fixed** (Servo `patches/servo/0033`): the installed copy, closed on Thai Wikipedia,
  never ended (3 of 3; the 2026-12-05 build, one process, did). lldb (LLVM's, with Python 3.14's DLL on
  PATH; an AppContainer process cannot be attached, `PHAI_NO_BOX=1` can) showed the site's layout blocked
  in `WriteFile` to a pipe the main process no longer read, and the main process waiting for that site.
  Servo's own TODO in `handle_exit` asked for a timer: now a content process not ended 3 s into the
  shutdown is ended and its pages taken as exited. 8 of 8 runs end; the forced end was seen (a print,
  taken out) on Wikipedia every time and never on example.com. Why layout still writes at shutdown is
  not found yet.
- **Tried**: installed quietly into a scratch folder, run with only Windows' PATH: Thai Wikipedia drawn
  right and closed in 21 s with a 15 s wait, example.com 19 s, no process left; the uninstaller took
  both trial folders away. Tests: 32 + 3 (the installer's, 2 new) + 11 site isolation.
- **Release notes**: `docs/releases/0.1.1.md` (Thai first, English), with the command to publish. The
  owner publishes: `gh release create v0.1.1` with the setup, its `.sig` and the notices (the update
  check needs the names as they are).
- **Published** (the owner: "Push and release"): main pushed (184ec46), release
  https://github.com/kirati-ai/phai-browser/releases/tag/v0.1.1 with the setup, its `.sig` and the
  notices. Checked: `releases/latest` gives v0.1.1, not a draft, one `-setup.exe` whose GitHub digest
  is the local file's SHA-256 (9e472def...), and the `.sig` downloaded is byte for byte ours. The copy
  installed on the owner's Windows (built 2026-12-05, before signed updates) will offer it.

## 2026-12-10: 0.1.2, the browser's own pages out of the code and through Studio; a new tab (monrak.net's session, at the owner's word)

The owner: "ไปตรวจงานของ phai-browser ให้หน่อยนะ มันออกแบบ ผิดหลักของ phai studio หรือป่าว ช่วยมันแก้ไข และ push release
เป็น 0.1.2 ได้เลย", then "หน้าตาแบบ ล้ำๆ icon 3D ... คำว่า phai กลางหน้าจอ คำเดียว ช่วยคิดคำอื่นเพิ่ม".

- **The review, against "no screen written in a project's code"** (D:\Project.Rust\CLAUDE.md, 2026-12-08). The window is
  right: browser.phf, `browser_ui.rs` as Studio writes it (the garden check passes), menus and dialogs Studio's
  phai-surface controls given data. **Wrong:** every page of the browser's own (new tab, settings, history, bookmarks,
  downloads, profiles, about, crash, danger, console) was HTML and CSS written in places.rs and browser.rs, with each
  theme's colours copied into the CSS and the icons as SVG paths in the code.
- **Fixed, the mother first** (children change the mother): phai-studio dafa202, c5b8fa2 - `phai_surface::page` (a
  program's own pages as files of its project: `{name}`, `<template data-each|if|unless>`, escaped, nested, comments
  left alone, `problems`/`wanted` for tests) and `Theme::page_css()` (the window's theme as the standard's variables).
  Here: `crates/phai-browser/pages/*.html` + `pages.css` (standard variable names only, no theme colours), filled by
  places.rs / browser.rs; icons from Phai's set (phai-os `assets/icons`) drawn by phai-icon into `icons/ui-*.png`
  (Servo does not size or colour inline SVG from CSS: seen, the first try came out small, dark, in the corner).
  docs/design.md says how the pages are made now.
- **The new tab**: the logo in 3D (224 px from phai-icon, floating, a soft glow), "Phai Browser", "เบราว์เซอร์ของไผ่ ·
  ปลอดภัย เป็นส่วนตัว ภาษาไทยมาก่อน", the search box, shortcuts, four guards in glossy spheres (แต่ละเว็บแยกกล่อง;
  กันเว็บอันตราย with the list's real count, 387,656 that day; อัปเดตที่มีลายเซ็น; ข้อมูลอยู่ในเครื่องคุณ), a footer with
  the version. docs/images/newtab.png is Servo's own picture of it (`--window ... about:blank 8 --key ctrl+t`).
- **Checked**: phai-surface 260 pass; here `cargo test --release -p phai-browser --bins` 33 pass, 2 ignored (new:
  `own_pages_are_files_filled_whole`: every page file well formed, every name filled, the theme in, each icon drawn);
  the window drawn by Servo in a scratch profile: new tab (light), settings and history (dark) right.
- **0.1.2**: version raised; `dist/PhaiBrowser-0.1.2-setup.exe` (106 MB, 93 files), `.sig` with the update key
  (public key = `UPDATE_KEYS`), notices; docs/releases/0.1.2.md. **Not tried this time**: installing the setup (a
  trial install and uninstall registers and unregisters the browser in Windows, which would touch the copy
  installed on this machine); the program inside is the build pictured above, packed as 0.1.1 was.
- **Left, smaller** (not screens laid out in code, but noted): menus' widths (240, 260) and dialogs' `top` (+6) set in
  browser.rs; find-in-page's mark colours (#ff9632, #ffff00, as Chrome's) in its script; the words of menus and
  pages chosen in code (`w(th, en)`), where Studio's string tables (`browser.en.phs`) could hold them.
- **Published** (the owner: "push release เป้น 0.1.2 ได้เลย"): main pushed (0681854), release
  https://github.com/kirati-ai/phai-browser/releases/tag/v0.1.2 with the setup, its `.sig` and the notices. Checked:
  `releases/latest` gives v0.1.2, not a draft; the setup's GitHub digest is the local SHA-256 (19afdb3c...); the `.sig`
  downloaded is byte for byte ours. phai-studio's dafa202 and c5b8fa2 (which this build needs) are committed there,
  not pushed: that is the owner's word.

## 2026-12-10 (afternoon): README pictures, menus at 12 px, the About page

- README's five pictures taken again from the 0.1.2 window (7d95f14, pushed): new tab, ⋮ menu, settings, dark, emerald.
  phai-erp.png and monrak-net.png are still the older ones.
- **Menus at 12 px** (1bbebcd; the owner: "ใช้ 12px เลย ในเมนู"): Phai Browser's first theme sheet,
  `crates/phai-browser/src/browser.css` (`menu { font-size: 12px; }`), named by browser.phf's `theme`; Studio wrote
  browser_ui.rs (`--gen`); browser.rs sets `live.css = browser_ui::sheet()`. Colours stay the chosen theme's. The
  owner asked why the menu is not Phai OS's: the same Studio menu, its look from each project's CSS (phai-os's
  desktop.css: square, frosted, 12 px). README's menu.png still shows the old 13 px.
- **About page made anew** (cb22d73; "ให้มีอะไรเยอะๆ"): `pages/about.html` filled by `places::about(en, version,
  newer)`: hero, version and a newer one if found, buttons (check `page-nav.html?do=update`, release notes, source),
  four live numbers (safelist sites; Phai's engine patches counted by build.rs into PHAI_PATCHES_*; history;
  bookmarks), eight spheres of what is inside, twelve keys (each checked in browser.rs), Phai's family with logos
  (`assets/family`, copied from monrak-site; phai-sql.svg's `<title>` dropped, phai-icon refuses text; a logo that
  cannot be drawn shows its first letter), licences. The shell's old about card removed.
- phai-os 6066f47 (phai-office's session) added `Key::CtrlF`; browser.rs passes it by as the F keys.
- Not pushed: 1bbebcd, cb22d73 (the owner's word).
- Names in Thai and English for every program: a draft at D:\Project.Rust\phai-names.md, the owner deciding.

## 2026-12-10: the new logo, a clock with the computer's time (0.1.3, installed here, not released)
- The owner saw the three red leaves as a clock's hands: so the logo is a clock. Leaves sized as
  hands (hour short and broad, minute long and broad enough to stand out over the equator at 3 and
  9, second longest and slender), set at 10:10 (the leaves' weight on the globe's middle); the ring
  thicker (16) and the inner lines thinner (3.5); ring and lines lit from the upper left, shaded on
  the lower right, soft shadows under them. The old logo is gone (assets/phai-browser-logo.svg,
  .ico and 256 png made again by examples/make_icon.rs).
- The soft shadows needed phai-icon to blur: added in Studio (be58d80, `filter` of one feGaussianBlur).
- New tab and About: the logo is a live clock (pages/clock.js): the globe (the logo without
  `<g id="hands">`) and one leaf picture three times, turned by CSS to this computer's time each
  second, the second leaf springing a little; every angle read from Date each time; stands at
  10:10 without the script; a quarter second at 60 a second while the leaf moves, else once a
  second, nothing while hidden; prefers-reduced-motion: no spring. The globe no longer floats.
- Servo gap found: an inline SVG changed by script (setAttribute on a <use>) is not drawn again,
  and SMIL animation does not play; so the leaves are separate <img>s turned by CSS. Worth fixing
  in Servo (patches/servo) later.
- The globe takes the theme's greens (icons/phai-globe-<theme>.svg; lighter on dark and emerald);
  the pin is var(--accent); the red leaves stay.
- The new tab in both languages (the owner: "หน้า start ให้มีภาษาไทยและอังกฤษ"): Thai first, the
  English smaller under it (tagline, search hint, the four spheres, the foot); the heading,
  window title, menu's About row and foot show เบราว์เซอร์ไผ่ · Phai Browser in English too.
- Version 0.1.3 (0.1.2 is published and its setup was left alone). The setup made again with
  Studio's phai-setup rebuilt: the one used before predated phai-pack's title (37d04a3), so the
  list of apps said "Phai Browser"; now เบราว์เซอร์ไผ่ · Phai Browser. Installed on this computer:
  the exe the same as the build (SHA-256 F12225B5...). Not signed, not released, not pushed.
- 34 + 11 tests pass.
- The first window opens the new tab with its clock (browser.rs start_urls/newtab_url), not
  about:blank: the owner opened the installed 0.1.3 and saw a blank page (the clock showed only
  on a tab opened with +). Restore and a chosen home page still win; nothing left or chosen is the
  new tab. Installed again here (SHA-256 646E59F1...).

## 2026-12-10 (evening): the clock's hands, the version, the site lock from the new tab, the error page

- The owner: "ภาษาอังกฤษ มีเวอร์ชั่นด้วย และเข็มนาทีไม่สมส่วน และมีเส้นอะไรขาวๆ". The new tab shows "Phai
  Browser 0.1.3" under เบราว์เซอร์ไผ่; the minute leaf is 0.62 across (the logo too), the second leaf 0.42
  and plain red (`icons/phai-leaf-plain.svg`, the leaf without its pale midrib, which showed as a white line
  when slender). Icon remade.
- **Going from the new tab to any site was "refused by the site lock"** (github.com, phai-sql.monrak.net):
  the navigation from a `file:` page is fetched in the new site's process with the file page as its client,
  and the guard refused a process speaking as a file page. `patches/servo/0034`: a navigation to the
  process's own site's document passes; still never a file, never another site's (tests/site_isolation.rs).
- The owner: "ถ้า lock ก็ให้แสดงเหมือนๆ กับหน้าแรก", "เปิดแล้วไม่เจอ หรือ error ต่างๆ แสดง logo ทันที":
  `patches/servo/0035`, Servo's error page as Phai Browser's: the logo (inside the page), Thai first and
  English, the reason in words with the network's words under them, try again, go back; light and dark.
  The logo there is the still one (a site's process may not read the clock's files).
- Then (the owner's picture at a large zoom): "เส้นขาวๆ", the hour leaf too fat, the minute leaf to be broader than
  the second. **The white line was our own CSS**: the console's `.m{padding:3px 12px;border-bottom:1px solid}`
  reached the clock's minute hand (class `m`): padded to a stub, its bottom border a pale line, hardly seen
  at 100 %, plain at 250 % (found by taking the page's 165 rules away a part at a time, then one at a
  time). The hands' classes are now `hour`, `minute`, `second`, the console's rules are under `.console`,
  and a test fails if any rule of pages.css reaches a class of the clock from outside `.clock`/`.mark`.
  Each hand is now its own SVG at its own proportions (`icons/phai-hand-h.svg`, `-m`, `-s`, no
  `preserveAspectRatio="none"`, no pale veins), placed by pages.css as the logo places it (a test checks
  the CSS against the logo's scales). The logo: hour 0.44 x 0.74, minute 0.64 x 0.60, second 0.68 x 0.34.
- **Ctrl with the mouse wheel** zooms the page a step a notch, as Chrome (Chrome's steps, `ZOOMS`); a
  touchpad's pinch (many small turns) adds up to whole notches (`zoom_steps`, tested), at most 8 steps
  at once; never the engine's own pinch. Not tried by hand here (the screenshot mode cannot hold Ctrl).
- The owner, in the dark theme: the new tab stayed light ("ทำให้พื้นด้านหลังเปลี่ยนสีตาม theme ไม่ได้เหรอ?").
  The own pages take the theme's colours when written; changing the theme (menu or settings) or the
  language now writes each own page open in any tab again (`Browser::own_pages_anew`, `own_page_now`:
  new tab, settings, profiles, history, bookmarks, downloads, About) and reloads those tabs
  (`Page::reload_where`). The console, warning and crash pages keep what they show. Tried by the
  owner from the menu (to the emerald theme: the new tab followed at once, 20:04): "มันว๊าวมากๆ".
- The owner: "ถ้ามีขีดสีขาว กลางใบไผ่จะ perfect": the hands keep the leaf's white midrib (not the side veins).
- The owner: "แต่มันต้องคอยสักระยะนึง ถ้าเร็วกว่านี้จะได้ไหม". Measured (a page sets the time, the new tab shows
  how long until its last script ran and until its load): **1,400 ms** to its last script, 1,406 to load.
  The cause: `<script src="icons/phai-clock.js">` stopped the page's reading until it came, and it came
  after every picture of the page (no clock script: 144 ms). The script is now inside the pages (`{clock}`
  from `page_values`, a test that nothing in it ends the `<script>` early): **62-166 ms** to the last
  script, 364-532 ms with every picture.
- The owner: Ctrl with the wheel "ให้แสดงเลข % ด้วย": each zoom step (the wheel, Ctrl and +, -, 0) says the
  size in the corner note for 2.5 s ("ขนาดหน้า 110%" / "Zoom 110%"), as Chrome's zoom bubble; with the menu
  open its zoom row shows it instead. And "ทำไมทำได้ ไปเขียนบอก phai studio": the four lessons of these
  pages are in Studio's docs/web.md (Studio f5a3d37; its web pages already keep all four).
- The owner: "% เอาไว้มุมขวาบน คนจะค้นชินกัน". The size is said in a chip of its own top right under the
  toolbar (browser.phf `zoom_note`, anchored right top, written by Studio's --gen), 2.5 s after each step;
  while the find bar is open (it is in that corner) the corner below says it instead. Seen with
  `--key ctrl+= --key ctrl+=`: "Zoom 125%" top right.

## 2026-12-10: Windows' functions, batch 1, and a maximized window

The owner asked whether every Windows function is answered ("function ต่างๆ บน windows ... ตอบรับหมดไหม"): not
yet. Batch 1 is done; batches 2 (files dropped in, Snap layouts, following Windows' dark mode, media keys) and 3
(touch screen, Narrator, jump list and taskbar progress, Windows' notifications) are next.
- phai-app (phai-os): `Program::app_command` (WM_APPCOMMAND: the mouse's side buttons, a keyboard's browser keys;
  others stay Windows'), the sideways wheel (WM_MOUSEHWHEEL) through `wheel_with`, Ctrl+Tab as `Key::Ctrl('\t')`.
  Written in Studio's docs/phaiform.md, as the owner asked ("ถ้าเกี่ยวข้องกับ studio ก้ต้องไปบอกมันด้วย").
- The browser: side buttons back and forward; Alt+Left/Right, Alt+Home; Ctrl+Tab and Ctrl+Shift+Tab round;
  Ctrl+1-8 and Ctrl+9 the last; Ctrl+Shift+T the closed tab again (25 kept, own pages written anew);
  Ctrl+D the bookmark star.
- Esc to stop a page loading: Servo's WebView has no stop yet (left to Windows as a command).
- `maximized = true` in browser.phf (the owner: "เปิดหน้าต่างครั้งแรก ให้ maximized เลย").
- Checked: 38 + 11 tests and phai-app's 30; in the window Ctrl+Tab, Ctrl+W then Ctrl+Shift+T (example.com and the
  new tab came back); installed, the window IsZoomed true, WM_APPCOMMAND back answered 1. Once, the first run
  after a build, a reopened new tab showed no pictures; three runs later it did not happen again.
- phai-app's part went into phai-os in its session's commit 9f120e4 ("Names checked whole...", 20:37), which took
  crates/phai-app/src/lib.rs and win.rs while they were uncommitted here; nothing of it is left to commit.
  Studio's docs: phai-studio 4e332f3.

## 2026-12-10: Windows' functions, batch 2, and sound and video at last

- **Found: Phai Browser played no sound and no video.** Servo was built without its `media-gstreamer`
  feature, so its media was the dummy backend (a `<audio>` showed 00:00 / 00:00), while the installer
  already carried GStreamer's 50 libraries and 36 plugins. `crates/phai-browser/Cargo.toml` now asks
  for the feature; nothing downloaded (the crates were in Cargo's cache, built --offline). Seen: a WAV of
  60 s plays (01:00, position moving) in the build and in the installed copy. YouTube not tried yet.
- Files dragged from File Explorer: on the page the first opens in the tab shown, the rest in tabs of
  their own; on the tab bar each in a new tab; at most 20 at once. Seen with `--drop X,Y,PATH`.
- Snap layouts: the maximise button answers WM_NCHITTEST with HTMAXBUTTON (9); scanned on the installed
  window: close 1, maximise 9, minimise 1, tab bar 2. The flyout itself is the owner's to see by hovering.
- Theme "ตามระบบ / System" (settings page and ⋮ > Theme): Windows' light or dark, followed when it changes;
  the default stays light. The pages take what the window was told (places::tell_system_dark), never a
  reading of their own. Seen with `--dark 1`: the window and the new tab dark together.
- Media keys go to the tab playing, else the one paused last (Servo's media session: Play, Pause,
  Next, Previous). Seen with `--command playpause`: playing to paused at 00:02.
- phai-app (phai-os): Program::takes_files / files_dropped, system_dark and phai_app::system_dark(),
  AppCommand's media keys, HTMAXBUTTON. Written in Studio's docs/phaiform.md.
- The screenshot mode has `--drop X,Y,PATH`, `--command back|forward|playpause|play|pause`, `--dark 0|1`.
- Tests: browser 39 + 11, phai-app 30.

## 2026-12-10: searching with no engine chosen

The owner typed "phai-browser" in the new tab's box and nothing happened ("อ้าว ค้นหาไม่ได้หรือ?"): no engine
is chosen at first (the owner's decision: nothing asked of anyone), and all that showed was a 2.5 s note in
the corner. Now the words open a page of Phai's own (`phai://search`, places::search_page): the engines to ask,
one click each (this once, or kept as the setting from now on), and what this computer's history and
bookmarks have of them (every word, at most 50, one pass, found without asking anyone). Nothing leaves the
machine until a button is pressed. Seen: the page with GitHub's page found here; DuckDuckGo kept (settings.txt
search=duckduckgo) and its results opened. Test words_with_no_engine_get_a_page_of_their_own (Thai, & and
markup carried as words; 20,000 history rows). 40 + 11 tests pass.
- The owner, 2026-12-10: "ลูกโลกหน้า url เป็นไปตาม favicon". The address box's globe (browser.phf `site`, a
  picture) now shows the shown tab's own icon through Studio's `live.images` (the same 16 x 16 the tab draws);
  none yet or not 16 x 16: the globe. The warning (insecure) and the key (kept permissions) still take its
  place first. Seen with a local page with its own icon: the tab and the address box the same.

## 2026-12-10: right-click in the address box, the taskbar (batch 3, part 1)

- The owner: "คลิกขวาก็ไม่ได้ ใน ช่อง url", "มันต้องได้ ทุกอย่าง ทุก ฟังก์ชั่นใน windows". No Studio text box had a
  right-click menu. phai-app now gives every `edit`/`textarea` Windows' own (cut, copy, paste, delete, select all,
  with their keys; off when they can do nothing; a password never cut or copied), done as those keys through the
  window's key path. The browser adds Chrome's "วางแล้วไป / Paste and go" (or "วางแล้วค้นหา" for words) after
  Paste. Seen in the window. Undo: done 2026-12-11 (below); copying the whole address gives
  the address as shown (example.com/), not Chrome's full https://example.com/.
- The taskbar (phai-app taskbar.rs, raw COM): downloads' progress on the button (together; a moving bar while
  a size is unknown); a site's notification (allowed) is Windows' own when the window is not in front, a click
  brings the window and that site's tab forward; the jump list "หน้าต่างใหม่ / หน้าต่างส่วนตัวใหม่" written once
  as the first window opens. Seen: Windows' CustomDestinations file written at the install's first start with
  "New window", "New private window" and --private (the owner's browser is in English). The progress and a
  real notification are the owner's to see (a download; a site allowed to notify, the window behind another).
- Tests are run with exactly build.ps1's environment (a different spelling of the GStreamer path made Servo's
  build scripts build much of Servo again).

## 2026-12-10: touch screens (batch 3, part 2); every event of the system asked of Studio

- phai-app `touch.rs` + WM_POINTER (phai-os): a tap clicks, a finger moved scrolls and flings on when let go
  moving, a long press (0.6 s) is the right button, two fingers zoom; a pen and the mouse go on as the mouse.
  The browser reads Ctrl through `phai_app::mods()` too, so a pinch zooms the page. Tried on the real window
  with Windows' InjectTouchInput (scratchpad touch.ps1: it checks the test window is in front first): a swipe
  of 400 px scrolled the long page to line 41 (the fling), a pinch made the page larger, a long press on the
  address box opened its menu. 6 tests in touch.rs. Not installed in this step (the owner's window was open).
- The owner asked why Windows' events do not all arrive: phai-app turns each system message into events by
  hand and grew as gaps were found. The owner: "เขียนไปบอก phai studio ... ทำให้ได้ event ให้ครบๆ ทั้งหมด ทั้ง
  linux และ windows": written in phai-studio docs/requests.md (8cc0583): a list of every Windows message and
  Wayland protocol, each done or not, then do them all.
- Narrator (screen readers): needs UI Automation from phai-app (WM_GETOBJECT); the accesskit crates would
  need a download: waiting for the owner's word, then the plan.

## 2026-12-10: every event of the system, Windows' part (phai-app)

- `phai-os/crates/phai-app/docs/events.md`: every event Windows and Wayland give, each done (and what a program
  sees), to do, or not, with the order of what is left. Asked in phai-studio docs/requests.md; the owner: "ถ้าแก้แล้ว
  ก็ push เองเลย".
- Done on Windows: shutting down or signing out saves first (tried: WM_ENDSESSION sent to the window, its tabs in
  settings.txt and the process ended within 102 ms); focus back redraws; a window left on no screen comes back;
  an IME (Chinese, Japanese, Korean) opens at the text box (not tried: no IME installed here).
- Pushed: phai-browser. phai-studio and phai-os have other sessions' commits waiting too; the push of those was
  stopped by the permission check, for the owner to push.

## 2026-12-10: the bookmarks bar only while the address box is in use

- The owner: "ฉันอยากจะซ่อนเมื่อไม่คลิก addressbar ถ้าคลิก ค่อยแสดง". Settings, row แถบที่คั่นหน้า: a third choice
  "เมื่อคลิกช่อง url / When the address box is clicked" (setting `bookmarks_bar=focus`). The bar comes when the
  address box has the keyboard and goes when it leaves; it stays while the pointer is on it, so a bookmark can be
  clicked. Seen in the window: hidden at first, shown after a click on the address box, gone after a click on the
  page, and a click on a bookmark opened it. Ctrl+Shift+B still turns it plainly on or off.
- Still unlike Chrome (told the owner): the bar on the new tab page while hidden, a right-click menu on the bar,
  a tick on the ☰ menu's row.
- Then (the owner: "ขอแบบเลื่อนๆ ลงมา", "ให้มัน smooth สวยๆ", "ไม่ต้อง enter ก็ได้ แค่ over ก็แสดง"): the bar
  slides out and back (200 ms, ease-out cubic, by the clock), and comes when the pointer rests on the address box
  (120 ms; passing by does nothing) as well as on a click; it goes 350 ms after the pointer has left the address
  box, the bar and the gap between them. The choice is now "เมื่อชี้หรือคลิกช่อง url / With the address box".
  Measured with a frame log on the real window: 3-4 frames a slide at first (each frame 20-45 ms: the page
  picture was being scaled to its shorter place); now the picture is copied at its own size and clipped
  (p.clip), the page laid out again only when the bar stops, and phai-app's loop waits only what is left of 16 ms
  (phai-os): 7-8 frames a slide, frames 5-22 ms. Still: the buffer reads the whole page picture (18 MB at this
  screen) for changes each frame; a cheaper check would make every page move smoother (for phai-ui's merge).

## 2026-12-10: bookmarks in folders, as Chrome keeps them; phai-ui in place of phai-app

- The owner: "favorite ควรจะจัดการได้เหมือนๆ chrome คือมี folder และ list", "มันจะย้ายได้ ด้วยนะ เอาทุก function เลย".
- `src/marks.rs`: bookmarks with folders in bookmarks.txt, one a line `when\turl\ttitle\tparent\tid` (a folder's url
  `folder:`; roots "" the bar, `other` Other bookmarks). A file of the old three fields reads as the bar, in order.
  Saved through a `.new` file and a rename. Add, folder, edit, remove (a folder with all inside), move (never a
  folder into itself or one inside it), Chrome's import keeping its folders. 5 tests (5000 bookmarks stay quick).
- The bar: folders as chips with the folder icon; a click opens its list, folders inside open beside their rows as
  the pointer passes (Studio's Menu::sub; phai-ui's windows do not ask `Menu::point` on a move yet, so the browser
  calls it itself in `pointer`: Studio could do it for every program), "open all" (in tabs, a new window, a private
  window; at most 50). A middle click on a folder opens all of it. Menus are capped (40 rows a folder, 400 in all,
  side menus 6 deep; past it "see all in the manager").
- Right-click on the bar (Chrome's menu): open / new tab / new window / private window, edit, delete, move to, add
  page, add folder, bookmark manager, show the bar. The page's control lies under the bar in the form, so the bar is
  found by its own place (`context`), and its chips' places are kept from `paint` (chips::places).
- ☆ / Ctrl+D: kept at once on the bar, then a list under the star to choose its folder, edit, remove, the manager.
- The manager (`pages/bookmarks.html`, Ctrl+Shift+O, ☰ ที่คั่นหน้า): the folders as a tree, the folder's list,
  path, search over all, + bookmark, + folder, open all, import from Chrome; drag a row between rows to reorder or
  onto a folder (in the list or the tree) to move into it; ⋮ menu (open in tab/window/private, edit or rename,
  delete, move to); keys Delete, Enter, F2, ↑ ↓, Alt+↑ ↓ to move; one step of undo (a note with เลิกทำ for 10 s,
  Ctrl+Z). What it does goes back as `page-nav.html?bm=...` (browser.rs `bm_asked`).
  Tried in the window (`--window`): drag into a folder, drag to reorder, edit with Enter, Delete of a folder with
  what is in it, undo bringing the file back as it was, tree, search, the bar's menus and side menus, the star.
- phai-surface (Studio): a chip with a picture was 4 px narrower than its words and icon need, so every name on the
  bar was cut ("Phai E..."): fixed in chips.rs, its test checks the words fit.
- The window's test mode takes `--key delete`, `up`, `down`.
- phai-app is gone from the browser (the owner: "เขาจะเลิกใช้ phai-app แล้ว ให้ใช้ phai-ui แทน"): Cargo.toml takes
  phai-ui with `drawn`, the code names `phai_ui::drawn::` (phai-studio docs/phai-ui-merge.md ม5).
- **Thai drawn wrong, found here, fixed (2026-12-11, patches/servo/0036):** "เลิกทำ" showed "เลิกท่" when ำ was the last
  letter of a line (a block, a button, a wrapped line). Not the font and not the shaping: ำ is shaped as two glyphs,
  ํ (counted as the character) and า (counted as none), and Servo's slicer (fonts/glyph.rs) counted า as the line's
  trailing white space, which the line's end trims. A glyph of no character now goes with the one before it. Tried
  in the window at 11-30 px, in every alignment, pre-wrap, after tone marks; the manager's undo note reads เลิกทำ.
  Its test is in glyph.rs for Servo's own tree (this workspace cannot run Servo's crate tests).
- Dragging chips on the bar itself: done the next day (below).

## 2026-12-11: chips dragged on the bookmarks bar (Studio made able to)

- The owner chose it from the list of what is left ("ลากชิปบนแถบ"). Studio first (children changing the mother,
  phai-studio's HANDOFF of the same day): `phai_surface::chips` drags (ChipDrag, ChipDrop, `Chip::holds`), phai-ui
  holds a pressed chip and tells `Program::chip_moved`; a click on a chip is now told when it is let go (Chrome's
  bar opens a bookmark on the button's release too), the middle button still at once.
- The browser (browser.rs `chip_moved`): a bookmark or folder dragged before another, to the end, or into a folder
  (folders' chips `holds`); found by the ids the bar was filled with and their places in the file as it is now (another
  window may have changed it), never into itself (marks::move_to refuses a folder into one inside it); kept with one step
  of undo, as the manager's moves.
- main.rs `--hold X1,Y1,X2,Y2[,go]`: a drag through the window's controls as a person's (held: the picture shows it).
- Tried with a profile of its own (PHAI_BROWSER_HOME in the scratchpad; Example, a folder งาน, วิกิพีเดีย, ไทยรัฐ): held,
  the accent line between วิกิพีเดีย and ไทยรัฐ, the folder lit with its line under it; let go: Example after วิกิพีเดีย,
  ไทยรัฐ into งาน (its parent f1 in bookmarks.txt), Example to the end; a press that shook 2 px opened nothing new; let go
  on the page: nothing changed. Tests: browser 45 (2 ignored), phai-surface 269, phai-ui drawn 39.
- Still unlike Chrome: a chip dragged off the bar onto the page or into another window (Chrome opens it there), and a
  link or a tab dragged onto the bar to keep it; Ctrl+Z after a drag on the bar (Chrome has it only in the manager too).

## 2026-12-11: undo in the address box (Studio made able to)

- The owner: "ทำ Undo ในช่องพิมพ์ต่อเลย". Done in Studio for every text box (phai-studio 6c25950: `phai_surface::undo`,
  phai-ui's `form_key` and the right-click menu); nothing in the browser's code changed.
- Tried in the window (`--click 400,57 --type "phai browser" --key ctrl+z`): the address box went back to "phai" (the word
  after the space a step), Ctrl+Y brought "phai browser" back; right-click: เลิกทำ on, ทำซ้ำ off (nothing forward), the
  rows drawn whole (ำ at their end). A page's address shown after going there lets the steps go (Studio's rule: never back
  over the program's words). Browser tests 45 pass.

## 2026-12-11: YouTube and Shopee looked at again (the owner: "ทำ YouTube กับ Shopee ให้เปิดได้ต่อเลย")

- Tried in the window with a fresh profile (docs/sites.md, 2026-12-11 table): YouTube's home and search now open and
  are drawn right; a video says the browser cannot play it: Servo has no Media Source Extensions. The plan is
  docs/mse.md (ม1 the objects, ม2 appending, ม3 playing, ม4 YouTube), from the spec, measured by WPT against Chrome.
- Shopee sends this browser to its traffic check's page (`verify/traffic/error`): its script probes Firefox's
  automation (`chrome://juggler/content/Helper.js` loaded in a worker, blocked here as mixed content) because Servo's
  user agent says Firefox 153. Not a page drawn wrong; making its check take us would mean dressing the browser up
  for one company's bot check, not a gap in the engine: told the owner, nothing changed.
- Sanook now opens (Thai, pictures); gov.go.th's name does not resolve at all today (curl too). 10 of 12 open.

## 2026-12-11: Media Source Extensions; YouTube's videos play (the owner: "เริ่ม เลย หมดทุก ย")

- docs/mse.md "Where it stands" has it all. ม1-ม3: `MediaSource`, `SourceBuffer`, `SourceBufferList` in Servo
  (patches/servo/0037), the byte streams, coded frame processing and eviction in `crates/phai-media-source`
  (Phai's own, MIT, 25 tests), fed to GStreamer by `servomsesrc`. Tried with tests/mse's pages (WebM two buffers or
  one, fragmented MP4 H.264/AAC: play, seek, end, play again).
- Found on the way, in Servo for every `<video>`: `ended` never came (the last frame is before the duration), and
  after it the position jumped to 0 (GstPlay seeks back when paused at its end); `update_media_state` paused a playing
  player each time it ran (YouTube stopped at 4-7 s). All fixed in 0037. A seek reaching one pad of the MSE source
  goes to every track (decodebin3 sends it to one).
- ม4: YouTube plays (sound, captions, seek, 480p to 720p60, a 10-minute video whole, the next video). Memory 789 MB to
  at most 1.1 GB over 10 minutes (both processes), YouTube keeping what it fetched under the 150 MB quota.
- main.rs: `--eval JS` in the test window prints a script's answer (browser.rs `Browser::ask`).
- docs/phai-video.md: for phai-os's `phai-video` (the owner: "เขียนบอกให้มันมา copy code ไปใช้เลย"): what of
  phai-media-source it can take and how. `<video controls>` already has the engine's bar (play, seek, time, sound,
  volume, full screen).
- Next: WPT `media-source/` against Chrome; a gap in the buffer (`waiting`); AV1/1080p (no dav1d: asks for a
  download); Thai captions; other MSE sites; emoji in a tab's title drawn as boxes.

## 2026-12-11: WPT media-source against Chrome (the owner: "Run WPT next")

- 114 of 326 subtests at first, 329 of 500 now (more files run to their end, so more subtests are counted). Each fix
  was checked against Chrome's result for the same file (`--wpt-chrome`); the list is in docs/mse.md "Where it
  stands". In Servo (patches/servo/0037, regenerated): attach stops delaying the load event; HAVE_METADATA from the
  initialization segments; readyState follows the buffered ranges (`waiting`, `canplay`, `canplaythrough`); Servo's
  `waiting` check was inverted (never fired, for every `<video>`); duration rules; failure detaches the MediaSource;
  `abort()` during `remove()`; the same `buffered` object; GStreamer no longer panics on a huge duration or seek.
  In crates/phai-media-source (now 25 + 5 tests, the last ones on WPT's own files when servo/ is there): types as
  the registry says, unknown codecs and broken bytes are errors, the MP4 edit list, eviction keeps what plays.
- Tried again after: tests/mse (two buffers, MP4, seek, replay) and YouTube (Big Buck Bunny 720p60, seek to 300 s)
  play as before.
- Next where Chrome passes: MSE in workers, `audio/mpeg` and ADTS byte streams, `activeSourceBuffers` by selected
  track, Opus/FLAC in MP4, seeking past a lowered duration.

## 2026-12-11: MSE in dedicated workers (the owner: "MSE in workers")

- A worker makes the MediaSource and appends; the window's `<video>` plays it: `MediaSource.handle` posted to the
  window and set as `srcObject`. How the two threads meet (the `CrossLink`), what a handle may and may not do, and
  what is kept and freed: docs/mse.md "Where it stands". Servo: patches/servo/0037 regenerated (now also
  `mediasourcehandle.rs`, `MediaSourceHandle.webidl`, the transferable's place in structured clone, `TimeRanges` and
  the media element's `srcObject` taking a MediaSource or a handle); `SourceBuffer`, `SourceBufferList` and
  `TimeRanges` take a GlobalScope, not a Window.
- patches/servo/0038 (new, to offer back): a MessagePort's waiting messages are delivered by a task when it starts,
  not at once inside `onmessage = ...`; and `messageerror` clears the exception a failed deserialization left. Found
  by WPT's handle-to-a-shared-worker test (Servo's shared workers run in their own process).
- WPT `media-source/`: 329 to **397 of 508**; `dedicated-worker/` 72 of 74 (the two left need service workers, which
  Servo does not have; Chrome run the same way passes 62). `webmessaging/`: only the failures Servo's own meta expects, and those of our runner
  (`.sub.` files, cross-origin hosts).
- Tried again after: tests/mse (two buffers, MP4, seek) and YouTube (Big Buck Bunny, 45 s at 720p, rs4) play as
  before.
- Next where Chrome passes: `audio/mpeg` and ADTS byte streams, `activeSourceBuffers` by selected track, Opus/FLAC
  in MP4, seeking past a lowered duration.

## 2026-12-12: web apps installed from a site (the owner: "ปุ่ม ติดตั้ง app แบบนี้ ที่เป็น wpa ใน browser หน่อย ... ทุก os เลย", "ทำไปเรื่อยๆ ทุก step เลย")

What was done, how it works and how it was tried: docs/webapps.md. In short:
- `crates/phai-webapp` (new, MIT): the W3C Web App Manifest processed from its specification (start_url, id, scope,
  display, icons, shortcuts, colours as CSS colours, limits) and Chrome's installability. 11 tests, hostile input included.
- `download::get`: a fetch into memory without cookies, with CORS for another origin, caps, 20 s.
- `webapps.rs`: each shown page's `<link rel=manifest>` found, fetched and checked on a thread (64 answers kept, 4 at once),
  its icon decoded (PNG); the apps installed kept in `apps/<key>/`; given to the system through Studio's new
  `phai_ui::programs`: the Start menu with AppUserModelID and Settings > Apps on Windows, a .desktop file on Linux and
  Phai OS; `follow_exe` remakes the entries when the browser's file moves.
- browser.phf: the install chip and "เปิดในแอป" at the end of the address box (Studio's `Live::end_room` keeps their room);
  "แอปของฉัน" and "ติดตั้งเว็บนี้เป็นแอป…" in ⋮. The install dialog shows the app's icon (Studio's `Dialog::picture`).
- app.phf (new, designed in Studio): the app's own window (`--app KEY [URL]`, `--uninstall-app KEY`); `--as-app KEY` in
  `--window` for tests. Pages it opens outside its scope go to the browser.
- Studio (children changing the mother, committed there by name): `Live::end_room`, `Dialog::picture`, `phai_ui::programs`,
  `taskbar::make_shortcut` / `set_app_id`.
- Tried with a local PWA: install, Start menu entry, Settings entry, app window, out of scope and back, "เปิดในแอป",
  แอปของฉัน, uninstall from the page and from Settings' command (all clean afterwards). Tests: phai-browser 48,
  phai-webapp 11, Studio phai-surface 282, phai-ui programs/taskbar 8.
- Next (docs/webapps.md): sign-in popups as windows of
  the app; the jump list from `shortcuts`; the manifest checked again daily; SVG icons; service workers after ส5.


## 2026-12-12: a site's own install button, and `display-mode` (the owner: "ทำต่อเลย beforeinstallprompt ด้วย")

- Servo (patches/servo/0040, to offer back): `BeforeInstallPromptEvent` (`platforms`, `userChoice`, `prompt()`) and the
  window's `onbeforeinstallprompt` / `onappinstalled`. The embedder fires them with `WebView::notify_install_event`;
  `prompt()` (the browser's own event only, from a click only) reaches `WebViewDelegate::request_install` with an
  `InstallRequest` answered `Accepted` / `Dismissed` (dropped: dismissed). The site lock lets it through for the
  webview's own origin only.
- Servo (0039) and Phai's Stylo (NOTICE 0009): CSS's `display-mode` from the preference `dom_manifest_display_mode`;
  page.rs's `DISPLAY_MODE` is set by `--app` (and `--as-app` in `--window`) from the manifest's `display`.
- Phai Browser: `apps_step` fires `beforeinstallprompt` once per load of an installable page not yet installed (not in a
  private window); the page's `prompt()` opens the same install dialog as the chip (its own origin, the page still the
  one checked, no other dialog open), Install answers `accepted` and fires `appinstalled`; every other way out is
  `dismissed`.
- Tried (docs/webapps.md "Tried"): the event trusted with `["web"]`, a page-made event refused, Cancel `dismissed`,
  Install `accepted` + `appinstalled` + the app's window, no event once installed, `display-mode: standalone` true in the
  app's window and `browser` in the browser. The test app uninstalled afterwards.

## 2026-12-12: sign-in that did nothing, the wheel, 0.1.3 (the owner: "ปุ่ม login คลิกแล้ว ไม่มีอะไรเกิดขึ้น", "scrollbar ที่ลูกกลิ้งยังอยู่ เกือบ 2 เท่า", "Make 0.1.3")

- **Redirects after a page's navigation** (patches/servo/0041): YouTube's Sign in (a link to accounts.google.com that
  Google redirects) did nothing, as did any page-started navigation answered by a redirect (google.com, http to https).
  The site lock (0028) refused the navigation's second step, `FetchRedirect`, because YouTube started it. Now: a
  redirect to a document of the process's own site passes; one to another site gives the page up
  (`NavigationRedirectedToSite`) and the constellation starts the navigation again in the new site's process, asked of
  the embedder (safelist) as any navigation is; 303 and POST 301/302 become GET; at most 20 redirects in all
  (`LoadData::redirects`). Tried with scratchpad/redir/serve.py (127.0.0.1 and localhost are two sites): same site,
  across sites, POST across sites, a ping-pong (stops), and YouTube's Sign in reaching Google's page.
- **The wheel** (browser.rs `LINE_PX`): a notch was Windows' lines × 5 % of the page seen (Chromium's percent-based
  scrolling, not Chrome's default); now lines × 100/3 px times the screen's scale, as Chrome. This computer is set to 8
  lines (WheelScrollLines), so 266 px a notch here, at 100 % and 150 %; Chrome scrolls the same.
- **0.1.3**: release notes docs/releases/0.1.3.md; the installer made again with these fixes, signed, published.
