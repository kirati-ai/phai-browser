# Real Windows input for tests

Scripts that send Windows' own input to a running Phai Browser built here (`servo\target\...`), never to the
installed copy: they pick the window by the exe's path and stop if it is not in front.

- `touch.ps1 swipe|pinch|hold [OUT.png]`: a finger through InjectTouchInput (works without a touch screen):
  a swipe up, two fingers drawn apart, or a long press on the address box; OUT.png is the window afterwards.
- `endsession.ps1`: WM_QUERYENDSESSION and WM_ENDSESSION as Windows sends them at shutdown; says whether the
  window agreed, how long it took and whether the process ended (its tabs are then in `settings.txt`).

Start the build first, e.g. with its own profile:
`$env:PHAI_BROWSER_HOME='C:\temp\phai-test'; Start-Process servo\target\release\phai-browser.exe https://example.com/`

Phai Studio's session will lift these into phai-ui's tests (phai-studio docs/phai-ui-merge.md, ม4).
