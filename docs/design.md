# Phai Browser: how it looks and behaves (read before changing the window)

The owner's words, kept here so no one has to be told twice. Chrome is the model ("ดูตัวอย่าง chrome
เป็นหลัก"): when in doubt, do what Chrome does, and check it against Chrome before saying it is done.

## Letters: small ("font size ให้เล็กๆ บอกแล้ว", 2026-12-04)

Small, as Chrome's. Never larger than these without the owner's word:

| Where | Size |
|---|---|
| Address box, find box | 9 pt (12 px): `font_size = 9` in browser.phf |
| Tab titles | 12 px (phai-surface tabs.rs) |
| Menus (⋮, a page's `<select>`, right-click) | 13 px words, 12 px shortcut keys (menu.rs) |
| Dialogs (alert, confirm, prompt, the browser's questions) | title 14 px, words and buttons 13 px, its line 10 pt (dialog.rs) |
| Status chip (bottom left) | 12 px |
| Toolbar | icons only, no words |

No bold anywhere in the toolbar or the tabs ("toolbar ไม่เอา bold"); only a dialog's title is bold.
Dark words on the light theme are drawn with thinned edges (phai-display), or they read bold.

## Compact and clean ("compact พวกใหญ่ๆ เอาออกไปให้หมด และ clean")

- Tab row 36 px, toolbar 42 px; buttons 30-34 px; no status line (a chip shows only when there is
  something to say: a link's address, loading, a download, a short note).
- The address box is a grey pill with the site icon and ☆ inside it; clicked: white with a one-pixel
  ring ("เส้นขอบ address bar มันหนาไป ขอบางๆ"), all its words chosen (a solid band, white letters).
- It shows no `https://` and no `www.`.
- A thin line under the toolbar; a one-pixel edge round the window ("form ต้องมีกรอบเล็กๆ").
- Light theme by default ("สีเขียวดำ มันมืดไป"); dark and Phai's emerald to choose in ⋮ > ธีม.

## Behaviour as Chrome's

- New tab: Phai's new tab page (2026-12-06, the owner: "เพิ่ม short ได้ ... การจัดการกับ short cut คือยังไง"):
  the logo, a round box to search or type an address, and shortcuts as Chrome's (the sites most
  visited until the person changes them; + เพิ่มทางลัด; ⋮ on a tile to edit or remove it; at most
  10; `shortcuts.txt`). The address box is empty on it. A new window: blank (`about:blank`).
- ⋮ menu: zoom − + keeps it open; everything else closes it.
- Enter in the address box goes; Ctrl+C/X/V/A work in it and in the page.
- The pointer: a hand on links, an I-beam on text (the page's CSS `cursor`).
- Logins stay across starts (Servo's profile in `~/.local/share/phai-browser/profile`); a private
  window keeps nothing.
- A page's `<select>`, right-click menu, alert/confirm/prompt, file upload and new-tab links work.
- Updates: looked for quietly at start (GitHub Releases of kirati-ai/phai-browser, SHA-256 checked);
  a newer one lights ⋮ and puts "อัปเดต" first in its menu.

## Everything through Phai Studio

The window is `crates/phai-browser/src/browser.phf` (Studio writes `browser_ui.rs`: never by hand;
`phai-studio.exe --gen` after a change). What Studio cannot do yet is made in phai-studio (and
phai-os's phai-app) first, with tests, then used here; all Phai repositories may be changed directly.

## The browser's own pages ("ทำหน้าตาให้มันทันสมัยหน่อย", 2026-12-06)

As Chrome's own pages in 2026 (Material 3): a bar with the logo, the page's name and a round search
box that filters as one types; a column on the left with icons (history, bookmarks, downloads,
settings; the settings' sections), the one shown lit as an emerald pill; contents in rounded cards
(16 px) with soft shadows; rows of 52 px with the site's icon, title, short address and time; the
history in cards by day (วันนี้, เมื่อวาน, then dates). They follow the theme (light, dark, Phai).
The address box shows them as `phai://settings`, `phai://history`... Site icons are kept per host
in the profile's `icons/` (PNG for the pages, R G B A for the bookmarks bar and the tabs).

Since 2026-12-10 (0.1.2) these pages are files of the project, never markup in the Rust:
`crates/phai-browser/pages/` (`shell.html` for the lists, settings and about; `newtab.html`,
`profiles.html`, `crashed.html`, `blocked.html`, `console.html`; one `pages.css`), filled by
places.rs and browser.rs with words and rows through Studio's `phai_surface::page`. Their colours
are the window's theme (`Theme::page_css`: the standard's `--canvas`, `--surface`, `--accent`...),
so `pages.css` has none of its own but the warning pages' red and amber; their icons are Phai's set
(phai-os `assets/icons`) drawn by Studio's phai-icon as pictures in the colour wanted (Servo does not
size or colour an inline SVG from the page's CSS). To change how a page looks, change its file.

The new tab (the owner, 2026-12-10: "ล้ำๆ icon 3D", more than the one word "Phai"): the logo in 3D
floating over a soft glow, "Phai **Browser**", a line of what it is, the search box, the shortcuts,
and four guards in glossy spheres with this computer's own numbers (each site in its own box; the
dangerous-site list's count; signed updates; data kept here), each a link to the settings.
