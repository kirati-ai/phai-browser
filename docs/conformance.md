# What Phai Browser supports, measured

The owner (2026-12-05): Phai Browser must be able to say which JavaScript and which CSS it
supports. Each number here is measured by running the standard's own test suite inside Phai
Browser, and is written down with its date and versions, as the standing rules ask.

## JavaScript (ECMAScript): Test262

- Suite: TC39's Test262 at `b0f0d097` (2026-12-04), in `servo-deps/test262` (not in git).
- Engine: SpiderMonkey 153.8 (`mozjs_sys 153.8.0`), Firefox 153's, in Servo.
- Run: `phai-browser --test262 servo-deps/test262 OUT.jsonl`
  (crates/phai-browser/src/conformance.rs): each test in a fresh realm (an iframe), strict and
  non-strict as its flags say, 103,400 runs of 53,828 files, about 15 minutes.
- Measured 2026-12-05 (Phai Browser at 2574f32 and the runner fix after it):

| part | passed | % |
|---|---|---|
| ECMAScript, published standard (ECMA-262) | 89,518 / 92,266 | **97.0 %** |
| Internationalisation (ECMA-402, `intl402`) | 3,342 / 3,352 | **99.7 %** |
| Proposals not yet in the standard (stage 3, `staging`) | 6,839 / 7,782 | 87.9 % |

What the standard's failures are:

| cause | runs | whose |
|---|---|---|
| `SharedArrayBuffer` and `Atomics` not defined | about 750 | browser security: they exist only in a cross-origin-isolated page (COOP and COEP headers), as in Chrome and Firefox; the runner's pages are not isolated |
| a module importing another file (`Module fetching failed`) | about 580 | the runner: module files are not loaded from `file:` in a test's frame yet |
| `$262.agent` (several agents sharing memory) | about 220 | the runner: not offered |
| the rest (Iterator helpers, DataView and TypedArray corners, `global-code`, ...) | about 1,000 | the engine or Servo: to look into |

Without the first three (the browser's policy and the runner), the published standard passes
about 97.9 %. Weakest areas: `built-ins/Atomics` and `SharedArrayBuffer` (0 %, the policy
above), `language/module-code` (35.8 %, the runner), `built-ins/Iterator` (82.1 %),
`language/global-code` (73.3 %), `built-ins/DataView` (91.8 %).

## CSS, HTML and the DOM: Web Platform Tests

Next: the same for CSS (by module, as the CSS Snapshot lists them), HTML and the DOM, with the
Web Platform Tests in `servo/tests/wpt` (Servo's own list of known failures is in
`servo/tests/wpt/meta`).
