# Web apps in Phai Browser (installing a site as an app)

The owner, 2026-12-12: "อยากให้มี ปุ่ม ติดตั้ง app แบบนี้ ที่เป็น wpa ใน browser หน่อย ... ทุก os เลย" (the picture:
Chrome's "Open in app" chip on a site that is installed). A site that is a Progressive Web App can be installed from
Phai Browser. It then has its own window, its own Start menu entry and its own taskbar button, on every system.

## What a person sees

- **The install chip.** It sits at the end of the address box, left of ☆, when the shown site can be installed. A click
  opens "ติดตั้งแอปนี้?": the app's icon, its name (which can be changed), and the site. Then ติดตั้ง / ยกเลิก.
- **Installing.** The app is kept in the profile, given to the system, and opened in its own window, as Chrome does.
- **"เปิดในแอป".** On a page of an installed app (inside its scope), the chip reads "เปิดในแอป". A click moves the page to
  the app's window and closes its tab.
- **The ⋮ menu.** It has "ติดตั้งเว็บนี้เป็นแอป…" (it says why when the site cannot be installed) and "แอปของฉัน".
- **แอปของฉัน (`phai://apps`).** Every app installed, each with เปิด and ถอนการติดตั้ง.
- **Private windows** show no chips and install nothing.

## The app's window (`phai-browser --app KEY [URL]`)

- The form is `crates/phai-browser/src/app.phf`, designed in Studio; Studio writes `app_ui.rs`.
- It is Phai Browser's window in app mode (`Browser::as_app`): no tabs, no address box, no bookmarks bar.
- **The title row** is in the app's `theme_color` (the theme's frame colour; a dark colour switches to the dark theme so
  the words stay readable). It shows the app's icon and name, the window's buttons, and ⋮.
- **Back and reload** show for `minimal-ui`. For `standalone` and `fullscreen` they show only once the page has left the
  app's scope, so there is always a way back. The title then shows the site's address too, as Chrome does.
- **⋮ menu:**
  - เปิดในเบราว์เซอร์ไผ่
  - คัดลอกที่อยู่
  - ซูม
  - พิมพ์
  - ค้นหาในหน้า
  - เกี่ยวกับแอปนี้
  - ถอนการติดตั้ง ‹ชื่อ›…
- **Taskbar.** On Windows its windows are their own program: AppUserModelID `Phai.WebApp.KEY`, set before the first
  window. Elsewhere `Phai.WebApp.KEY` is the window's app id (Wayland).
- **New tabs.** A new tab (Ctrl+T) opens the browser, because an app's window has no tabs.
- **The browser's session** ("Where I left off") is never written by an app's window.

## Finding and checking the manifest (webapps.rs, `crates/phai-webapp`)

1. **The page is asked** for its first `<link rel="manifest">` (rel tokens, case-insensitive), once it has loaded, once
   per address. When the address changes (`pushState` too), it is asked again.
2. **The browser fetches the manifest itself** (`download::get`):
   - without the person's cookies;
   - CORS from the page's origin when the manifest is on another origin;
   - redirects only to http and https, at most 10;
   - 20 s at most, 1 MiB at most.

   A page's script therefore cannot hand the browser a manifest of its own making.
3. **`phai_webapp::process`** follows the W3C Web App Manifest's processing steps:
   - start_url is of the document's origin; id is resolved against it;
   - scope contains start_url;
   - display and display_override;
   - icons with their purpose and sizes;
   - shortcuts within the scope;
   - colours as CSS colours.

   It keeps at most 100 icons, 20 shortcuts and names of 300 characters. Broken or hostile JSON never panics (tests).
4. **Installable** (Chrome's rule):
   - a secure page: https, or localhost, 127/8, ::1 or *.localhost;
   - a name or short_name;
   - an icon with purpose `any` of at least 144 px (or `sizes="any"`) that decodes;
   - shown as something other than `browser`.
5. **The icon** is fetched (without cookies, 4 MiB at most). The best for 192 px is tried first, then the others from the
   largest, at most 4. It must be a PNG of at most 4096 a side. An SVG-only icon cannot be read yet: such a site is not
   installable until Studio's phai-icon reads any SVG.
6. **Bounds.**
   - The answers of the last 64 addresses are kept (switching back to a tab asks nothing).
   - At most 4 manifests are fetched at once; pages changed fast wait their turn.
   - An answer for an address no longer shown is dropped.

## What is kept, and what the system is given

- **The profile.** `apps/<key>/` in the profile folder. `key` is a 64-bit FNV-1a hash of the manifest's id, in hex, so the
  same app installed again lands in the same place. It holds:
  - `app.json`: id, manifest and document addresses, the name given, the entry's name, the program file;
  - `manifest.json`: the manifest as fetched, read again by each version;
  - `icon.png`, and `icon.ico` on Windows.

  `app.json` is written whole, then renamed into place.
- **The system** is told through Studio's `phai_ui::programs`, its lowest layer:
  - **Windows:** a shortcut in this user's Start menu, named by the app's name, with its icon and AppUserModelID; and a
    Settings > Apps entry (HKCU) whose Uninstall runs `phai-browser --uninstall-app KEY`. No administrator is needed.
  - **Linux and Phai OS:** `~/.local/share/applications/Phai.WebApp.KEY.desktop` with the icon's PNG, and StartupWMClass
    matching the window's app id.
  - **macOS** waits for Studio's backend there. **Phones** install through Studio's own PWA install bar.
- **Names.** Two apps of one name each keep their own shortcut: the second is named "name (site)". The entry's name is
  kept in `app.json`, so uninstalling finds the right file.
- **Moving the browser.** If Phai Browser's file moves (a new install elsewhere), each app's entry is made again pointing
  to the new file as the browser starts (`follow_exe`).
- **Uninstalling** (from the app's ⋮, แอปของฉัน, or Settings > Apps) takes the entry away first, then the app's folder.
  The site's own data (cookies, storage) stays, as it is the browser's.

## The site's own install button, and `display-mode`

Sites that draw their own "install" button (Studio's PWA install bar too) listen for `beforeinstallprompt`, keep the
event, and call its `prompt()` from a click. Servo had none of it: patches/servo/0040 adds `BeforeInstallPromptEvent`,
`onbeforeinstallprompt` and `onappinstalled`, as Chrome has them.
- `apps_step` fires `beforeinstallprompt` once per load of a page whose manifest passed and whose site is not installed
  (not in a private window). The address box's chip stays either way: `preventDefault()` does not hide it.
- `prompt()` works only on the browser's own event and only from the person's click (`NotAllowedError` otherwise);
  it opens the same install dialog as the chip, and only for the page's own origin while the page is still the one that
  was checked. Install: `prompt()` and `userChoice` give `{outcome: "accepted", platform: "web"}`, then `appinstalled`.
  Cancel, a closed dialog, a page that moved on, a second dialog already open: `"dismissed"`. A second `prompt()` asks
  nothing and gives the same answer.
- `@media (display-mode: ...)` and `matchMedia` (patches/servo/0039, Phai's Stylo NOTICE 0009): `browser` in the
  browser; in an app's window, which is a process of its own, the manifest's `display` (`minimal-ui`, `fullscreen`,
  otherwise `standalone`).

## Tried (2026-12-12)

A small PWA was served on 127.0.0.1:8765, with a Thai name, a 192 px PNG icon, `standalone` and theme `#0f6b52`.
Everything below was checked in pictures of the window and in the files:
- The chip showed. A click opened the dialog with the icon, the name and `127.0.0.1`. Installing wrote the app, its .ico,
  `ร้านไผ่ทดลอง.lnk` in the Start menu and the Settings entry, and opened the app's window.
- The app window: a green title row with the icon and name, and the ⋮ menu. A link out of scope showed
  "ร้านไผ่ทดลอง · example.com" and ←; ← came back with the address and ← hidden again.
- The browser showed "เปิดในแอป" on the app's cart page.
- แอปของฉัน listed it; ถอนการติดตั้ง removed the folder, the shortcut and the registry entry.
- The site's own button (a page `own.html` that keeps `beforeinstallprompt` and shows its button): the event came,
  trusted, with `platforms` `["web"]`; a `BeforeInstallPromptEvent` the page made itself got `NotAllowedError` from
  `prompt()`. A click on the page's button opened our install dialog. Cancel: `prompt()` and `userChoice` gave
  `dismissed`, nothing was installed. Install: `accepted`, then `appinstalled`, and the app's window opened. Once
  installed the browser fired no `beforeinstallprompt` and showed "เปิดในแอป".
- `display-mode`: in the browser `browser` true and `standalone` false; in the app's window `standalone` true (`matchMedia`, which goes through
  the same Stylo media query as `@media`).

Tests:
- `phai-webapp`: 11.
- `phai-browser` webapps and download: 5. The whole of `phai-browser`: 48.
- Studio `phai-ui` programs and taskbar: 8.
- Studio `phai-surface`: 282.

## Next

- A popup an app opens is sent to the browser when it is outside the app's scope. A sign-in popup that needs
  `window.opener` should become a popup window of the app's own: Studio's windows need a second window per process for
  that.
- The jump list from the manifest's `shortcuts` (Studio's `taskbar::set_jump_list` per app id).
- The manifest checked again when the app opens, at most once a day (Chrome's update check): icon and colours follow the
  site; the person's name stays.
- An SVG icon, once Studio's phai-icon reads any SVG.
- Service workers (offline apps), after the ส5 worker guard (docs/security.md).
