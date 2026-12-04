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

- New tab and new window: blank (`about:blank`, named แท็บใหม่).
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
