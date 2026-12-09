# What Phai Browser supports, measured

The owner (2026-12-05): Phai Browser must be able to say which JavaScript and which CSS it
supports. Each number here is measured by running the standard's own test suite inside Phai
Browser, and is written down with its date and versions, as the standing rules ask.

## JavaScript (ECMAScript): Test262

- Suite: TC39's Test262 at `b0f0d097` (2026-12-04), in `servo-deps/test262` (not in git).
- Engine: SpiderMonkey 153.8 (`mozjs_sys 153.8.0`), Firefox 153's, in Servo.
- Run: `phai-browser --test262 servo-deps/test262 OUT.jsonl [PATH-FILTER]`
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

### 2026-12-07: measured again, the runner and Servo fixed

- **Phai Browser at ec82e1f** (before today's fixes), the same suite: **99,699 / 103,400 runs
  (96.4 %)**, exactly the number passed on 2026-12-05, so nothing has gone backwards. Results kept
  this time, one line per run: `servo-deps/test262-results/2026-12-07.jsonl` (not in git), so the
  next run is compared test by test.
- Counted by folder, which is how it is counted from now on (the 2026-12-05 table split the parts
  another way, so its three rows are not comparable with these, only the total):

| part (folder) | passed | % |
|---|---|---|
| `test/` without `intl402` and `staging` (the published standard and stage 3 proposals) | 90,162 / 93,791 | 96.1 % |
| `test/intl402` | 6,804 / 6,818 | 99.8 % |
| `test/staging` | 2,733 / 2,791 | 97.9 % |

- What failed in the first part, by cause: `SharedArrayBuffer` and `Atomics` not defined 850
  (Servo has no cross-origin isolation: docs/security.md ส4), `$262.agent` 224 (needs ส4 too),
  module loading 599 (the runner), timeouts 2, the rest 1,954 (the engine: below).
- **Fixed the same day:**
  - The runner (conformance.rs) serves the suite and its pages from a local HTTP server of its
    own on 127.0.0.1 (a browser loads modules only from an origin, never from `file:`), with
    COOP and COEP sent for ส4, and every run's frame has its test's folder as its `<base>`
    (a script's `import()` is found from there).
  - Servo, patches/servo/0022: a module that awaits at its top level no longer reports
    "uncaught exception: undefined" (every one did: 232 runs), and `import.source(...)` of a
    JavaScript module is rejected with a SyntaxError instead of never settling (52 runs hung).
  - `language/module-code` 216 to 574 of 602, `language/expressions/dynamic-import` 1,164 to
    1,781 of 1,900, `language/import` 18 to 36 of 135; none worse, test by test.
- **The whole suite again with the fixes** (52 minutes; `2026-12-07-fixed.jsonl`): **100,715 /
  103,400 (97.4 %)**, 1,016 more than in the morning and **none worse, test by test**
  (dynamic-import +617, top-level-await +243, module namespaces +30, import attributes +17).

| part (folder) | passed | % |
|---|---|---|
| `test/` without `intl402` and `staging` | 91,172 / 93,791 | 97.2 % |
| `test/intl402` | 6,804 / 6,818 | 99.8 % |
| `test/staging` | 2,739 / 2,791 | 98.1 % |

- What still fails in the first part, by folder: `SharedArrayBuffer`/`Atomics`/`$262.agent` 1,196,
  `built-ins/Iterator` 270, `language/expressions` 232, `built-ins/Promise` 178,
  `language/statements` 151, `built-ins/ShadowRealm` 124, `language/import` 99, `annexB/built-ins`
  70, `built-ins/ArrayBuffer` 54, `annexB/language` 35, `built-ins/DataView` 34, `built-ins/Error`
  34, `language/module-code` 28, `language/global-code` 20, `built-ins/TypedArray` 18.
- **Still failing, and whose** (the list to fix):

| what | runs | whose | the way |
|---|---|---|---|
| `SharedArrayBuffer`, `Atomics`, `$262.agent` | about 1,070 | Servo | docs/security.md ส4 (after ส1) |
| `import defer`, `import source` syntax, Iterator `chunks`/`windows`/`includes`/`join`, `ShadowRealm`, `Promise.allKeyed`, `AbstractModuleSource` | about 900 | SpiderMonkey 153 (proposals it does not have yet) | a newer mozjs, when the owner says to download it |
| Iterator `drop`/`take` RangeError order | 12 | SpiderMonkey (a recent change to the standard) | a newer mozjs |
| `global-code`, DataView/TypedArray corners, `annexB` and the rest | to be listed one by one after the full run with the fixes | the engine or Servo | each looked at, Servo's fixed in patches/servo |

### 2026-12-09: the whole suite again, every failure by cause, `document.all`

- **Phai Browser at e49a34f** (after security steps ส5-ส7), the same suite, 31 minutes:
  **101,701 / 103,400 (98.4 %)**, the same as after ส4 test by test (none worse, none better).
  `servo-deps/test262-results/2026-12-09-s7.jsonl`.
- **Fixed the same day** (`2026-12-09-document-all.jsonl`, the folders touched run again: 6,883
  runs, **94 better, none worse**): **101,795 / 103,400 (98.45 %)**.
  - Servo, `patches/servo/0031`: **`document.all`** (HTMLAllCollection) did not exist. It is now
    as HTML says: every element by index, by id and by the name of "all"-named elements, one
    element or a collection; `document.all("x")` callable; and [[IsHTMLDDA]], so it is falsy,
    `typeof` gives "undefined" and `== undefined` holds (SpiderMonkey's proxy class with
    `JSCLASS_EMULATES_UNDEFINED`). The runner's `$262.IsHTMLDDA` is `document.all`, so annexB's
    tests of it ran on nothing before: +52. WPT
    `html/infrastructure/common-dom-interfaces/collections/htmlallcollection.html` **41/41**.
    Old pages test `if (document.all)` to tell old Internet Explorer apart, and use
    `document.all.x` or `document.all("x")`: now as in every browser.
  - The runner (conformance.rs), three of its own faults:
    - `$262.evalScript`'s SyntaxError, which the test expects and catches, was also caught by the
      frame's error listener and counted as the test's failure (global-code, +16);
    - a test file written with CR alone between lines had its metadata not read, so its harness
      file was missing (`Function.prototype.toString`, +2);
    - a module test was run as inline text, so a fixture that imports the test back loaded a
      second copy and the cycle it tests never happened (module-code, +8); now it is loaded by
      its address, which the server ends with the line that says it ran.

**Every run still failing (1,605), by cause:**

| cause | runs | whose | the way |
|---|---:|---|---|
| proposals SpiderMonkey 153 does not have: `import defer` 211, `Promise.allKeyed` 174, Iterator chunking 146, immutable ArrayBuffer 131, ShadowRealm 124, `Iterator.prototype.includes` 80, decorators 42, `Error.prototype.stack` accessor 34, `Iterator.prototype.join` 32, source phase imports 13 | 987 | SpiderMonkey (not yet in Firefox 153) | a newer mozjs, when the owner says to download it |
| `Atomics.waitAsync` | ~~202~~ 0 | Phai's choice (ส4) | **on since 2026-12-10** (below): Servo gives the delayed dispatch itself, `patches/servo/0032` |
| completion values (what `eval` gives back after `switch`, `if`, loops, `try`, ...: `cptn-*`) | 94 | SpiderMonkey | its own long-standing difference; offered upstream if fixed here |
| order of evaluation in assignments (`x op= y` and `x++` read the reference before the value; PutValue on a binding deleted meanwhile) | 76 | SpiderMonkey | as above |
| legacy RegExp statics (`RegExp.$1`... as the annexB proposal describes them) | 52 | SpiderMonkey (it keeps its own older form) | a newer mozjs |
| proper tail calls | 35 | every engine but Safari's | none plans them |
| `$262.gc` (tests that need a garbage collection) | 28 | the runner | offer `JS_GC` to test pages only |
| time zones and Temporal limits (ICU data names, ZonedDateTime's range) | 24 | SpiderMonkey and its ICU data | a newer mozjs |
| the global is a WindowProxy, which cannot be made non-extensible (`Object.preventExtensions(this)`) | 14 | the browser, by HTML's rules | stays: a browser's global must not be, as in Chrome and Firefox |
| Iterator helpers' argument order, resizable ArrayBuffer and DataView corners, `Function.prototype.caller`/`arguments` accessors, class static member order, the rest | 91 | SpiderMonkey | to look at one by one |
| `Function.prototype.toString` LF test | 2 | **our checkout**: `servo-deps/test262` was checked out with `core.autocrlf=true`, so its "LF" file holds CRLF | check the suite out again with LF (53,828 files rewritten: done when the disk is quiet) |

So, of 1,605 runs: **1,189 are features or choices** (proposals not in this SpiderMonkey,
`waitAsync` off, tail calls, a browser's global), **about 340 are SpiderMonkey's differences in
features it has**, about 30 the runner's (`$262.gc`, the checkout), and none Servo's or Phai's
code left that is known. Without the proposals and `waitAsync`, the rest of the suite passes
**99.6 %** (101,795 of 102,211).

### 2026-12-10: against Chrome, and `Atomics.waitAsync` on

The same suite run in **Chrome 158** on this machine (headless, through DevTools: `phai-browser
--test262-chrome SUITE OUT`; the same batches, harness, prelude and judging as ours;
`2026-12-09-chrome.jsonl`, 82 minutes): **Chrome 101,694 / 103,400 (98.35 %)**.

- **Phai Browser now: 101,997 / 103,400 (98.64 %)** (`2026-12-10-waitasync.jsonl`, the whole
  suite): **202 better, none worse** than 2026-12-09, all of them `Atomics.waitAsync`.
- Test by test: **645 runs pass in Phai and fail in Chrome** (expressions 276, Atomics, Error
  36, intl402...), **342 pass in Chrome and fail in Phai**.
- **What was fixed:**
  - `Atomics.waitAsync` was off (ส4): with a timeout, SpiderMonkey asks the embedder to run a
    task later, mozjs's glue had no such callback, and it ended the process. Servo now gives it
    (`patches/servo/0032`, `script/runtime/delayed_dispatch.rs`): one thread holds the waiting
    tasks by time and hands each to the page's event loop when due; a runtime that ends first
    runs its waiting tasks as "shutting down", so SpiderMonkey frees them. **waitAsync 202/202,
    Atomics 740/764; Chrome waitAsync 102/202.**
  - The same work found a hang in Servo that was there already: a task SpiderMonkey hands over
    while a worker ends was refused after the glue had taken it, so SpiderMonkey's shutdown
    waited for it forever and the page's thread with it (Servo joins the worker). Now refused
    before it is taken, and the ones accepted but not yet run are run as "shutting down".
  - Edge tests of our own in `tests/test262-host/` (Test262's format): 1,000 waits on a worker
    that is terminated, 5,000 timed waits in order, notify before the timeout, a worker closed
    with its page, a timeout that fires in a worker: **8/8**.
  - The runner: Test262's `atomicsHelper.js` does `$262.agent.setTimeout = setTimeout`, which a
    browser refuses ("Illegal invocation") when called unbound; the host now binds it, as
    INTERPRETING.md allows (Chrome's count above is with this fix).
- **What Chrome passes and we do not (342), every one inside SpiderMonkey:**

| cause | runs | the way |
|---|---:|---|
| `Iterator.prototype.includes` 80, `.join` 32, Iterator helpers' order 12 | 124 | features SpiderMonkey 153 lacks: a newer mozjs |
| completion values (`switch`, `for-in`, `if`, `for`, `for-of`, `try`, `while`, `do-while`) | 92 | SpiderMonkey's long-standing difference: fix in its source and offer back |
| order in assignments (`op=`, `++`/`--`, logical assignment) | 81 | as above |
| Temporal (ZonedDateTime, Duration) | 16 | SpiderMonkey's Temporal and its ICU data: a newer mozjs |
| computed names and static order in classes | 10 | as completion values |
| `Promise.try`, `Symbol.asyncDispose`, legacy RegExp, the rest | 19 | a newer mozjs, or one by one |

So nothing Servo's or Phai's is left against Chrome. To go further needs SpiderMonkey itself:
built from source (`MOZJS_FROM_SOURCE`, which downloads its toolchain) or a newer mozjs, on the
owner's word.

## CSS: Web Platform Tests

- Suite: the Web Platform Tests in `servo/tests/wpt/tests` (Servo's copy; Servo's own list of
  known failures is in `servo/tests/wpt/meta`).
- Run: `phai-browser --wpt servo/tests/wpt/tests OUT.jsonl css/ 4`
  (crates/phai-browser/src/wpt.rs), 4 processes, reftests drawn at 800 x 600.
- A test's score is counted as wpt.fyi counts it: a reftest passes or fails; a testharness test
  scores the share of its subtests that pass.
- Measured 2026-12-05. There are 34,185 tests in `css/`. **29,511 were run (86 %)**; the run was
  stopped at the owner's word ("เอาเท่าที่ได้ มาก่อน ไม่ต้องเทสต่อแล้ว").
  - The 4,674 not run are the ends of some modules: writing-modes 944, text 467, selectors 400,
    filter-effects 309, view-transitions 308, ui 272, transforms 227, cssom 214, sizing 209,
    cssom-view 188 and smaller ones.
  - 365 timed out, counted as failures.
  - About 1,100 tests had timed out one after another after a stuck test left the engine unable
    to finish any page. They were taken out and are not counted (the runner now starts a fresh
    engine after any test that times out).

By the groups of the CSS Snapshot 2026 (W3C Note, 22 June 2026):

| group | passed | tests run |
|---|---|---|
| official (the CSS of 2026) | **74.2 %** | 14,591 |
| reliable Candidate Recommendations | 45.6 % | 2,814 |
| fairly stable | 40.8 % | 4,629 |
| rough interoperability | 61.1 % | 2,184 |
| all of `css/`, the snapshot's and the rest | 57.8 % | 29,511 |

By module:

- **Strong:** CSS2 (CSS 2.2) 91.7 % of 6,317, css-variables 96 %, css-nesting 94 %, css-ui 88 %,
  css-tables 86 %, css-color 86 %, css-logical 84 %, css-flexbox 81 %, compositing 78 %,
  css-align 71 %, css-text 69 %, WOFF2 98 %.
- **Middle:**
  - css-sizing 67 %, css-position 68 %, css-fonts 66 %, css-values 62 %, css-cascade 61 %,
    css-backgrounds 61 %, css-transforms 59 %
  - css-images 53 %, css-grid 47 % (2,568 tests), css-animations 45 %
- **Weak:**
  - writing-modes 35 %, css-contain 35 %, css-masking 35 %, css-overflow 30 %, css-multicol 27 %
  - css-break (fragmentation, printing) 14 %, css-scroll-snap 14 %, css-shapes 12 %,
    css-anchor-position 11 %, css-counter-styles 8 %, motion 6 %, css-typed-om 2 %,
    view-transitions 1 %
  - Most of these are features Servo has not built yet; they are not faults of the shell.

### Against Chrome (the same tests, the same rules)

The tests Phai Browser did not pass were run in Chrome 158 (installed on this machine,
headless, a profile of its own): `phai-browser --wpt-chrome ROOT OURS.jsonl OUT.jsonl 2`
(chrome.rs, through wpt.rs's own rules). Measured 2026-12-05.
- All 13,088 such tests were run (10,607 first, the other 2,481 on the evening of 2026-12-05).
- Of the 12,424 failures asked about (counted as wpt.fyi counts them), Chrome passes **7,856**:
  that is the work to do. Chrome fails **4,568** as well: tentative specifications, new features
  no browser ships yet, or tests that need what only WPT's own runner gives.
- If every test Chrome passes were fixed, Phai Browser's css/ would go from 57.8 % to about
  **84.5 %**.

| module | we fail | Chrome passes (to fix) | Chrome fails too |
|---|---|---|---|
| css-break | 1,086 | 904 | 182 |
| css-grid | 1,350 | 420 | 930 (891 of them grid-lanes, masonry: tentative) |
| css-anchor-position | 458 | 406 | 52 |
| css-gaps | 584 | 382 | 202 |
| css-contain | 351 | 330 | 21 |
| css-multicol | 416 | 310 | 105 |
| CSS2 | 523 | 263 | 260 |
| css-typed-om | 272 | 253 | 19 |
| css-flexbox | 268 | 252 | 16 |
| css-transforms | 276 | 241 | 20 |
| css-overflow | 678 | 226 | 452 |
| css-counter-styles | 249 | 225 | 24 |
| css-masking | 385 | 204 | 179 |
| css-conditional | 239 | 201 | 38 |
| css-backgrounds | 255 | 194 | 61 |
| css-text | 432 | 190 | 242 |
| css-shapes | 257 | 172 | 85 |
| css-sizing | 210 | 168 | 42 |

The results files are in `servo-deps/wpt-results/` (not in git): `phai-css.jsonl` and
`chrome-css.jsonl`, with `wptsum.py` (by module and snapshot group) and `compare.py` (the table
above).

### Fixed since the full run

Each fix is re-measured on its modules (the same runner, the same rules) against the full run.

| date | fix | module | before | after |
|---|---|---|---|---|
| 2026-12-06 | Orthogonal table cells, central baselines of atomics in vertical lines, `text-combine-upright: digits`, vertical scripts (patches/servo/0017, stylo/0007) | css-writing-modes | 75.3 % | 76.8 % |
| | | css-tables | 85.7 % | 87.7 % |
| | | css-inline | 31.9 % | 33.8 % |
| 2026-12-06 | `text-combine-upright` (patches/servo/0016) | css-writing-modes | 74.5 % | 75.3 % |
| 2026-12-06 | Orthogonal blocks beside floats; their percentages against the initial containing block (patches/servo/0015) | css-writing-modes | 72.9 % | 74.5 % |
| 2026-12-06 | Absolutely positioned boxes in orthogonal flows; abspos and floats take neutral bidi levels in a line (patches/servo/0014) | css-writing-modes | 65.2 % | 72.9 % |
| | | css-grid | 53.3 % (80.2 % without grid-lanes) | 54.6 % (82.6 %) |
| | | css-align | 83.1 % | 85.2 % |
| 2026-12-06 | Vertical text (upright and sideways glyphs, vertical shaping) and orthogonal flows in block layout (patches/servo/0013, stylo/0006) | css-writing-modes | 37.8 % | 65.2 % |
| | | css-align | 73.7 % | 83.1 % |
| | | css-flexbox | 82.3 % | 86.2 % |
| | | css-grid | 51.5 % (77.6 % without grid-lanes) | 53.3 % (80.2 %) |
| 2026-12-06 | Grid in vertical writing modes, `writing-mode` parsed again, orthogonal grid and flex items (patches/servo/0011, stylo/0005) | css-grid | 47.8 % | 51.5 % |
| | | css-grid without grid-lanes | 71.7 % | 77.6 % |
| | | css-writing-modes | 35.9 % | 37.8 % |
| | | css-align | 71.3 % | 73.7 % |
| | | css-flexbox | 81.1 % | 82.3 % |
| 2026-12-05 | CSS counters, list numbers, `@counter-style` and its CSSOM (patches/servo/0006, 0007; stylo/0002) | CSS2 lists | 62.8 % | 98.1 % |
| | | CSS2 generated-content | 71.2 % | 90.3 % |
| | | css-lists | 59.1 % | 81.5 % |
| | | css-counter-styles | 8.4 % | 89.2 % |
| | | css-pseudo | 42.4 % | 45.1 % |
| 2026-12-06 (night) | Multi-column layout and column fragmentation (patches/servo/0010, stylo/0004) | css-break | 14.4 % | 33.8 % |
| | | css-multicol | 27.0 % | 45.0 % |
| 2026-12-06 | Inline SVG drawn with the page's CSS (patches/servo/0009) | css-transforms | 59.4 % | 68.9 % |
| | | css-masking | 34.7 % | 36.3 % |
| | | css-backgrounds | 60.5 % | 61.1 % |
| 2026-12-06 | CSS Containment: `contain`, `content-visibility`, `contain-intrinsic-size` (patches/servo/0008, stylo/0003) | css-contain | 35.0 % | 66.5 % |
| | | css-sizing | 66.5 % | 69.4 % |
| | | css-display | 59.3 % | 61.2 % |
| 2026-12-05 | `flow-start` / `flow-end` (patches/stylo/0001) | css-align | 71.3 % | 74.0 % |
| | | css-flexbox | 81.1 % | 82.1 % |

## HTML and the DOM

Not run yet: the same runner with `html/` and `dom/`.
