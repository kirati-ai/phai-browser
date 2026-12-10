# AGENTS.md: Phai Browser, for AI agents and contributors

Read this first, before changing anything in this repository. It says what Phai Browser is, how to
build and test it, the rules of this repository, and the rules that hold in every Phai repository.
`HANDOFF.md` (its last section) says where the work stands now.

## What Phai Browser is

**Phai Browser** (เบราว์เซอร์ของไผ่) is Phai's web browser: Phai's own shell (Rust, designed with Phai
Studio, Thai first, water-drop emerald glass) on the **Servo** engine (Rust, MPL 2.0, with
SpiderMonkey for JavaScript), then Phai's own parts piece by piece (phai-os `docs/blueprint.md` 2.8,
milestones บ1-บ4; decisions 25-26). It is also **Phai Web Runtime** (`crates/phai-web-runtime`), the
engine that Phai Studio's web control uses. There is no "open with Firefox" button: Servo is the
engine.

Milestones:
- **บ1** (0.1.x, this release line): a Phai shell on Servo (window, tabs, address bar, bookmarks,
  downloads, all Thai, compact and clean as Chrome is, light by default, themes to choose); it opens
  Phai ERP and the guide; at least half of the list of Thai sites (`docs/sites.md`) open.
- **บ2**: Thai in the engine (phai-os `crates/phai-font`: caret stops, Thai word breaks), offered back
  to Servo.
- **บ3-บ4**: Phai's own parts replace the engine's piece by piece (phai-os blueprint 2.8).

Where it runs: Windows first (to build and try Servo), then Phai Desktop (Alpine, musl, Wayland:
phai-os's phai-display).

## Servo, Stylo and WebRender: dependencies, never Phai's code

- Servo is a dependency, never copied into Phai's own code (MPL 2.0 stays in its files). Its source
  is in `servo/` (a shallow clone, ignored by git).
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
  `patches/ipc-channel/` holds the changes to ipc-channel (pipes a sandboxed child may open).

## Build

Needs Rust (as `rust-toolchain.toml` says), LLVM (`C:\Program Files\LLVM`) and Servo's source, built,
in `servo/` (clone and build it as Servo's guide says, then apply `patches/servo` in order; the
first build takes about 40 minutes).

```powershell
.\tools\build.ps1
```

or Phai Studio's Build: Cargo.toml's `[workspace.metadata.phai.build]` holds exactly the same values
as `tools/build.ps1` (LLVM and GStreamer on PATH, `LIBCLANG_PATH`, `PYTHON3`, Servo's own target
folder `servo/target`), so what Servo built is reused and a build after a change takes under a
minute. Any other spelling of those values makes Servo's build scripts build much of Servo again.

- **Always build from this folder. Never run Cargo inside `servo/`**: its own `.cargo/config.toml`
  rebuilds all of Servo.
- The installer (build `phai-setup` in phai-studio first):
  `cargo run --release -p phai-browser --example make_installer` gives
  `dist/PhaiBrowser-<version>-setup.exe` and its `THIRD-PARTY-NOTICES.txt`. It carries Servo, ANGLE,
  GStreamer and the Visual C++ runtime; the notices are made from the files actually packed, and the
  build stops if a part's licence cannot be found.

## Test

```powershell
cargo test --release -p phai-browser
```

- Without a window: `phai-browser --window out.png <URL> <seconds> [--tab URL] [--click X,Y]
  [--rclick X,Y] [--type words] [--key enter|escape|tab|f12|ctrl+t|ctrl+f|ctrl+shift+s|end]` draws
  the whole window to a picture after each step in order.
- Runners: `--test262 SUITE OUT.jsonl`, `--test262-chrome SUITE OUT.jsonl` (the same suite in the
  installed Chrome, through the DevTools protocol), `--wpt ROOT OUT.jsonl css/ 4`,
  `--wpt-chrome ROOT OURS.jsonl OUT.jsonl 2`, `--fuzz all [--minutes M]` (9 fuzz targets),
  `--picture URL OUT.ppm W H S`, `--bench`; `--profile NAME`, `--private`.
- Environment: `PHAI_BROWSER_HOME=<folder>` (a separate folder, so a test never touches a person's
  data), `PHAI_NO_UPDATE=1`, `PHAI_SCALE=1.5`, `PHAI_ONE_PROCESS=1`, `PHAI_NO_BOX=1` (no sandbox,
  e.g. to attach a debugger).
- Phai's own tests in Test262's form are in `tests/test262-host`; site isolation in
  `crates/phai-browser/tests/site_isolation.rs`. Results against Chrome, and the cause of every
  failure left, are in `docs/conformance.md`: every number there is measured on one machine with one
  runner and one rule of judging, and a new number is written down the same way.

## Layout

| Where | What it is |
|---|---|
| `crates/phai-browser/src/browser.phf` | The window (a Phai Studio form): tabs, toolbar, the ⋮ menu, the find bar |
| `browser_ui.rs` | Written by Phai Studio from `browser.phf`. **Never edit it by hand** (`phai-studio --gen`) |
| `browser.css` | The window's theme sheet, named by `browser.phf` (`THEME_CSS`): how it looks, never colours (the person's theme gives those) |
| `browser.rs` | What the buttons, menus and keys do, and updates |
| `page.rs` | Servo: tabs, drawing pages, what a page asks to show |
| `places.rs` | History, bookmarks, settings, profiles and the browser's own pages |
| `processes.rs`, `permissions.rs` | A process per site and its sandbox; permissions per site |
| `safelist.rs` | The dangerous-site list, checked on this machine |
| `passwords.rs`, `download.rs` | Saved passwords (Windows DPAPI) and downloads |
| `markdown.rs`, `markdown_inline.rs` | The reading page for `.md` files (CommonMark, GFM tables; Phai's own parser) |
| `conformance.rs`, `wpt.rs`, `chrome.rs`, `fuzz.rs` | Test262, WPT, the comparison with Chrome, fuzzing |
| `crates/phai-browser/pages/` | The browser's own pages (see below) |
| `crates/phai-web-runtime` | Phai Web Runtime for Studio's web control |
| `crates/phai-css-style` | Phai's Stylo (MPL 2.0) |
| `patches/` | Phai's changes to Servo, Stylo, WebRender and ipc-channel (a README in each) |
| `docs/` | `design.md` (look and behaviour), `security.md`, `conformance.md`, `sites.md`, `releases/` |
| `phai-browser.phj` | The Phai Studio project file |

Shared parts live in the sibling repositories: phai-studio (`phai-surface`: forms, menus, dialogs,
themes, the tab bar, `phai_surface::page`; `phai-update`; `phai-icon`) and phai-os (`phai-app`: the
window on Windows and Phai Desktop; `phai-box`: the sandbox; `phai-fuzz`).

## How it looks and behaves (`docs/design.md`)

Read `docs/design.md` before changing the window. In short: Chrome is the model; when in doubt, do
what Chrome does, and check it against Chrome before saying it is done.

- **Small letters**: address and find box 9 pt (12 px, `font_size = 9` in browser.phf), tab titles
  12 px, menus 12 px (browser.css), dialogs: title 14 px, words and buttons 13 px. Never larger without
  the maintainers' agreement. No bold in the toolbar or the tabs; only a dialog's title is bold. The
  toolbar has icons only.
- **Compact and clean**: tab row 36 px, toolbar 42 px, buttons 30-34 px, no status line (a chip shows
  only when there is something to say). The address box is a grey pill with the site icon and ☆; when
  clicked, white with a one-pixel ring and all its words chosen; it shows no `https://` and no
  `www.`. A thin line under the toolbar, a one-pixel edge round the window. Light theme by default;
  dark and Phai's emerald in ⋮ > ธีม.
- **Behaviour as Chrome's**: Phai's new tab page (shortcuts as Chrome's, at most 10,
  `shortcuts.txt`); a new window opens blank; ⋮'s zoom − + keeps the menu open; logins stay across
  starts; a private window keeps nothing; updates are looked for quietly at start (GitHub Releases of
  kirati-ai/phai-browser, SHA-256 and ed25519 signature checked).
- **The browser's own pages are files of the project, never markup in the Rust**:
  `crates/phai-browser/pages/` (`shell.html` for the lists, settings and about; `newtab.html`,
  `profiles.html`, `crashed.html`, `blocked.html`, `console.html`; one `pages.css`), filled by
  places.rs and browser.rs with words and rows through Studio's `phai_surface::page`. Their colours
  are the window's theme (`Theme::page_css`: the standard's `--canvas`, `--surface`, `--accent`...),
  so `pages.css` has none of its own but the warning pages' red and amber. Their icons are Phai's set
  (phai-os `assets/icons`) drawn by Studio's phai-icon as pictures in the colour wanted. To change how
  a page looks, change its file.

## How it is kept safe (`docs/security.md`)

A process per site, the sandbox (AppContainer and job objects on Windows, Landlock and namespaces on
Linux and Phai OS), strict site isolation with ORB, cross-origin isolation before
`SharedArrayBuffer`, files, clipboard and devices only by the person's act or permission, signed
updates, held `http:` forms, a dangerous-site list checked locally, fuzzing: steps ส1-ส7, done in that
order. **A change that touches what a page can reach is checked against `docs/security.md`.**

## Rules of this repository

- Everything on screen comes out of Phai Studio: the window is `browser.phf` (Studio writes
  `browser_ui.rs`; run `phai-studio --gen` after a change), its look is `browser.css`, the browser's
  pages are the files in `pages/`. What Studio cannot do yet is made in phai-studio (and phai-os's
  phai-app) first, with tests, then used here.
- Commit locally. Pushing and releasing are decided by the maintainers.
- Get the maintainers' agreement before downloading anything from outside (crates, toolchains,
  packages, data).
- Other people may be working in this and the sibling repositories at the same time: `git add`
  files by name, never `-A`, and leave alone files someone else has changed and not committed. Heavy
  disk work (scanning or copying whole folders, e.g. over `target/`) slows others down: avoid it or
  arrange it.
- Write down what you did in `HANDOFF.md`, so the next person or agent can carry on.

## Phai: what it is and the rules in every Phai repository

Phai (ไผ่, bamboo) is digital bamboo, given as วิทยาทาน: free to use, to learn from and to build on,
Thai first. It is made to be ready when people look for a way out of paid lock-in and cloud services:
it works offline, keeps data on the user's machine, runs on old hardware, and depends on no service
that could vanish (Phai AI is to be a local AI). Phai builds its own operating system, database
engine, tools to make programs, and the programs themselves; apart from the Linux kernel, everything
is Rust, written from specifications, as clean as possible, and made through Phai Studio. No new C#
or .NET work.

### Phai Studio is the heart and the eldest

- Every Phai program with windows is a **Phai Studio project**: `Cargo.toml` (Studio's settings under
  `[package.metadata.phai]` / `[workspace.metadata.phai]`), the forms `*.phf` that Studio designs,
  beside each its `*_ui.rs`, which **Studio writes: never edit `*_ui.rs` by hand**; change the `.phf`
  and write the program's code in the form's own `.rs`. Each project has its `<name>.phj` beside
  Cargo.toml, and the workspace `Phai.phw` lists them all. Studio's docs: phai-studio's `docs/`
  (`phaiform.md` for the form format, `web.md` for web apps).
- **No screen is written in a project's code.** Every window, bar, panel, dialog and icon is designed
  in Studio and drawn by Studio's crates (phai-ui, phai-surface); a project's code gives the data and
  answers the events, never lays out or paints a screen (no places, sizes and colours of a screen in
  its code).
- **What an AI can build by hand, Studio must be able to make**: when something is built by hand (a
  look, icons, pages, a screen), the next step is to make Studio able to make it.
- **Projects may improve Studio** (and Studio may change the projects built through it): when a
  project needs what Studio lacks, its contributor makes Studio able to do it, in the phai-studio
  repository, with Studio's tests passing, lifting the project's own code into Studio's crate and
  modifying it rather than writing it anew; then uses it here. Commit in phai-studio only the files
  changed, write it in Studio's HANDOFF, and mark the request done in phai-studio's
  `docs/requests.md`. Only what cannot be done there is written as a request in `docs/requests.md`.
- **Grow existing controls; never make a look-alike.** Read first what a control already does (the
  guide, `docs/phaiform.md`, Studio's HANDOFF), use it, add only what is missing.
- **A control's properties and methods are the same everywhere; its look is each project's CSS.** What
  changes behaviour or what code calls (Text, Enabled, Checked, Click) is a property or method for
  every project; colour, see-through, corners, shadow (a Class names a look) belong in the theme CSS.
  A look the theme cannot say yet is added to Studio's theme system once, for everyone. Every theme
  speaks the same names (kinds such as `button`, `edit`, `menu`; classes such as `primary`, `flat`,
  `card`; variables such as `--accent`), so any theme fits any program.
- **The garden check**: at the start of work and before committing, run Studio's check of the whole
  workspace, `phai-studio check Phai.phw` (phai-studio's `target\debug\phai-studio.exe`; build Studio
  first if it is missing). It exits with 1 when it sees something: a project beside the workspace not
  in it, a project missing or without its `.phj`, a form whose `_ui.rs` is not what this Studio writes
  (open it in Studio and save, or `phai-studio --gen <folder>`, build, commit), or requests waiting.

### Standing rules

- **Claims need evidence.** "Works" means run where it will run, with the numbers written down, on
  the final code.
- **Think ahead: "what if..."** Before writing, list every way it can go (a script or a late
  stylesheet changes it, it is removed, nested, zoomed, off screen, right-to-left, in an iframe, under
  fast or odd input) and how much it must bear (thousands of items, huge pages, long sessions that
  only add, fast repeats): no work that grows as the square of the count, nothing that keeps growing
  without being cleared. Write the code for each, in the same change, and test those that can be
  tested. A gap nobody has seen yet is still a gap: never leave a known one as "rare".
- **Phai's own engines are written from specifications**, phase by phase, each with a test that
  checks it against the spec or a reference program. Not wrappers. **Never copy GPL code** into
  Phai's code.
- **Fix gaps in the shared layer.** When a product needs something its foundation lacks (Phai
  Studio's crates, phai-sql), fix it there with tests, so every project gains.
- **Thai is drawn right or not at all**, and Thai comes first for people; Linux console text is
  English.
- **Free software only** as targets and parts; skip paid-only things.
- **Phai Studio's licence is PolyForm Perimeter 1.0.1** (its runtime libraries are MIT): never call
  Studio "open source". Website copy never names other products to compare.

### The public Phai repositories

| Repository | What it is |
|---|---|
| kirati-ai/phai-os | **Phai OS** (Alpine + Rust): Phai Server and Phai Desktop |
| kirati-ai/phai-sql | **phai-sql**: Phai's database engine (SQLite files, SQLCipher encryption, a MySQL server) |
| kirati-ai/phai-dbstudio | **Phai Database Studio**: design and look into phai-sql, MySQL and PostgreSQL (made with Studio) |
| kirati-ai/phai-desk | **Phai Desk**: remote support and IT assets (Rust agent; console made with Studio) |
| kirati-ai/phai-studio | **Phai Studio**: design programs in Rust (phai-ui, phai-form, phai-data, phai-surface...) |
| kirati-ai/phai-browser | **Phai Browser**: this repository |
| phai-erp.monrak.net | **Phai ERP**: Thai ERP on the web (PHP), MIT |

## Licence

Phai Browser: MIT (Monrak Net). Servo, Stylo (`crates/phai-css-style`), WebRender and SpiderMonkey:
MPL 2.0, used as dependencies; Phai's changes in `patches/` keep MPL 2.0 as the files they change.
GStreamer and FFmpeg shipped in the installer: LGPL, unmodified, no GPL parts. The full list is the
installed `THIRD-PARTY-NOTICES.txt`.
