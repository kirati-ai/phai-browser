# Phai Browser: how it is kept safe (the plan, from now)

The owner (2026-12-07), on "safe as Chrome, in the future": "ไม่ใช่อนาคต เราต้องวางแผนตั้งแต่ตอนนี้นะ".
So safety is planned now and built step by step beside everything else. Each step below is
small enough to finish, has a test that shows it, and is written into this file when done.
Chrome is the model: the same walls, in the same places.

## The walls Chrome has, and where Phai Browser stands (2026-12-07)

| Wall | What it stops | Chrome | Phai Browser today |
|---|---|---|---|
| A process per site | one site's crash or hang takes down only its tabs | yes | **no**: everything in one process |
| Sandbox around each site's process | a page that breaks the JavaScript engine still cannot read files, start programs or watch other windows | yes (Windows, Linux, macOS) | **no** |
| Site isolation (Spectre) | one site reading another's memory through the CPU's speculation | every site, iframes too | **no** (one process) |
| Cross-origin isolation (COOP, COEP, CORP) | timers precise enough for Spectre given only to pages that asked to be isolated; `SharedArrayBuffer` only there | yes | **no**: Servo has none of it, so `SharedArrayBuffer` and `Atomics` are not defined at all (Test262: 850 runs) |
| Opaque Response Blocking (ORB) | a page pulling another site's JSON or HTML into its own process as an "image" or "script" | yes | not yet checked |
| The browser process trusts nothing a site's process says | a broken site process asking for another site's cookies or files | yes | not yet (one process) |
| A separate GPU process | a graphics driver crash, or a page attacking it | yes | no |
| Signed updates | a fake update | yes | phai-update: to be checked |
| Memory safety | most of Chrome's real attacks (use after free) | C++, with hardening | **Rust** for Servo's own parts and Phai's: a large head start. SpiderMonkey (the JavaScript engine) and some media libraries are C++ and stay the main surface |

## What Servo already gives (read in `servo/`, 2026-12-07)

- **Multiprocess mode** (`Opts::multiprocess`, Cargo feature `multiprocess`, on by default in
  the `servo` crate). The constellation gives each site's pages an event loop of its own, keyed
  by the registered domain (`get_event_loop_for_new_pipeline` in
  `components/constellation/constellation.rs`), and in multiprocess mode each event loop is a
  process (`spawn_multiprocess` in `components/constellation/sandboxing.rs`). So the shape of
  site isolation, iframes included, is there.
- **Sandbox**: only on macOS and Linux, through the `gaol` crate (`content_process_sandbox_profile`).
  **On Windows the content process is started with no sandbox at all.**
- Phai Browser does not use any of it yet: `page.rs` starts Servo with default `Opts`, and
  `main.rs` has no entry for a content process (`servo::run_content_process`), which a child
  process started from the same exe needs.

## The steps (ส1 to ส7)

The order matters: `SharedArrayBuffer` must not come before site isolation (that is how Chrome
and Firefox do it after Spectre), and the sandbox needs the processes first.

### ส1. A process per site (Windows and Phai Desktop)
- `main.rs`: the content-process entry (the child runs `servo::run_content_process(token)` and
  nothing of the window). `page.rs`: `opts.multiprocess = true`.
- **What if** (each written and tested in the same change):
  - a site's process crashes: its tabs show a Thai "หน้านี้หยุดทำงาน" page with โหลดใหม่, the
    window and other tabs go on (Chrome's "Aw, Snap!");
  - it hangs: after a time, ask "รอต่อ / ปิดหน้านี้" and kill only that process;
  - hundreds of tabs: a limit on processes by memory (Chrome shares a process between tabs of
    the same site beyond a limit, never between sites);
  - the process cannot start (low memory, antivirus): fall back to one process and say so, not crash;
  - a process left behind when the window closes: every child killed with the window (a Windows
    job object; on Linux `PR_SET_PDEATHSIG`);
  - Test262, WPT and the Thai sites list (`docs/sites.md`) give the same results as in one process.
- **Done when**: Task Manager shows one process per site; killing one by hand leaves the others
  working; the measured memory per extra site is written here.
- **Written (2026-12-07)**, phai-browser: `processes.rs` (the child's entry, first thing in
  `main`; the child ends with the browser: on Windows it waits on an inherited handle to the
  browser's process, on Linux `PR_SET_PDEATHSIG` and a check of `getppid()`; a job object was not
  used, since it would also end the new windows and the updater the browser starts); Stylo's
  switches set in each site's process as in the browser's (`page::style_switches`); `hard_fail`
  off (Servo's default ends the whole program when one page fails; only the test runners keep
  it); the crash page `places::crashed_page` (Thai, the address and reason put in as text, one
  page for every tab); the hang question (`Page::unanswering`: a question every 2 s, none
  answered in 15 s while nothing is heard: "รอ / ปิดหน้านี้"); `PHAI_ONE_PROCESS=1` for one
  process. Servo (patches/servo/0023): a child that cannot start or never connects gives its
  content back to run in the browser's process (a dead child: this once; a child alive that
  never connects in 20 s: every later one too), never a panic; a site's process that ends with
  its pages open shows the crash page at once (Servo waited for the next message to fail); a
  site's process ended at the embedder's word (`WebView::end_process`).
- **Tested (2026-12-07, Windows 11)**: a page with frames of two sites runs in four processes
  (the browser 210-260 MB; example.com about 39 MB; th.wikipedia.org about 89 MB; the `file:`
  page about 37 MB), all ended with the window; a site's process killed by hand (`taskkill /F`):
  its tab shows "หน้านี้หยุดทำงาน", the browser goes on; a page that loops for ever: "หน้านี้ไม่
  ตอบสนอง" after 15 s, "ปิดหน้านี้" ends its process and shows the crash page; the window closed
  with the page still looping leaves no process. Found on the way and fixed: Servo's
  `frame-ancestors` panicked on an opaque origin (a frame in a `file:` page), which in one process
  would have ended the whole browser.
- **Done the same day (patches/servo/0024)**: a limit on processes, worked out from the memory
  as Chrome does (half the RAM at about 80 MB a site process, from 4 to 80;
  `processes::limit`, `PHAI_PROCESS_LIMIT=N` to try): beyond it a site's new tab goes into the
  process that site already has, never another site's (tried with the limit at 1: two tabs of
  example.com, two processes; without, three). A frame whose process fails shows the crash page
  in that frame only (Chrome's "sad frame"; tried: the Wikipedia frame killed, the page and its
  example.com frame go on). Servo's crash page in Thai first.
- WPT in this mode: see the end of this step's record in HANDOFF (the same parts, one process
  and a process per site, test by test).

### ส2. The sandbox on Linux and Phai OS (see "On Linux and Phai OS" below)
- Not written again: phai-os already walls a program in with Landlock and namespaces
  (`phai-os/crates/phai-win`: `landlock.rs`, `wall.rs`, `ns.rs`, tested on the VM for สะพานไผ่).
  That code is lifted into `phai-box`, one crate of Phai OS's for every Phai program that runs what it does
  not trust (สะพานไผ่'s boxes, the browser's site processes, Studio's `browser` control), and
  grows there: seccomp-bpf, a network namespace, a PID namespace, cgroup limits.
- **Done when**: on Phai Desktop (and on any Linux with these kernel features), a site's process
  cannot open `/etc/passwd` or the person's files, cannot connect anywhere, cannot start a program,
  cannot see other processes; Test262 and WPT unchanged; tested on the Alpine VM.
- **Written and tested (2026-12-07)**: `phai-os/crates/phai-box`. phai-win's Landlock and
  namespaces were lifted into it, and phai-win now uses them from there. It adds:
  - Landlock ABI 4's TCP rule (no TCP at all) and ABI 6's signal scope;
  - a process walling itself in (`Wall::restrict_self`, `ns::alone`: user, network and IPC
    namespaces);
  - seccomp-bpf (`seccomp`: ptrace, mounts, namespaces, modules, keys, bpf, io_uring, the new
    mount calls, execve, and internet sockets refused; x32 calls refused; another architecture
    killed);
  - `Profile::site`, and `enter`, which puts the walls up in order and reports which stand.

  `phai-box-try` on the Alpine VM (kernel 6.18, Landlock ABI 7), as root and as `nobody`: refused
  `/etc/passwd`, `/etc/shadow`, the home folder, the list of processes, `/proc/1`, writing `/tmp`,
  connecting out and to 127.0.0.1:22, starting `/bin/true`, signalling and tracing process 1;
  still allowed its own `/proc/self`, the system's libraries and `/dev/null`. Phai Browser's site
  process calls it first thing (`processes::wall_in`); that runs on Linux only once Servo builds
  for musl (ว7).

### ส3. The sandbox on Windows
- From Microsoft's documentation: a restricted token at low integrity (or an AppContainer), a
  job object (no new processes, no desktop handles), its own desktop, no access to the user's
  files. Never Chromium's code (BSD, but Phai writes its own from the specifications).
- **Done when**: as ส2, on Windows.
- **The first part, written and tested (2026-12-07)**: phai-box's `windows.rs`, which a site's
  process puts up around itself at its start:
  - a job object of its own: no process started from it, no clipboard, no other programs'
    windows or atoms, its memory capped at half the RAM, so a page that eats memory is stopped
    alone;
  - mitigation policies: no extension points, strict handle checks, no DLLs from the network or
    of low integrity.

  `phai-box-try.exe`: starting `cmd.exe` and reading the clipboard refused.
- **The second part, written and tested (2026-12-09)**: each site's process is started in an
  AppContainer of the browser's own, `phai.browser.site` (phai-box's `container.rs`, from
  Microsoft's documentation of AppContainer isolation, `SECURITY_CAPABILITIES` and
  `UpdateProcThreadAttribute`), with no capabilities:
  - none of the person's files: only what is given to the container by name, the program and
    the libraries beside it (read and run), its folder (to pass through, never to list);
    Windows' own files and fonts are readable to every container;
  - no network (fetching is the browser's), not even this machine's ports;
  - no other process: its own process and thread objects are given to the person and the
    system only, so no other site's process (same container) can open it;
  - no programs (`PROCESS_CREATION_CHILD_PROCESS_RESTRICTED`, and the job object inside);
  - only the handles given to it (the browser's own, to end with it; the standard ones);
  - low integrity, so it writes nothing above it.

  Servo had no sandbox on Windows: it now asks the embedder to start a content process
  (patches/servo/0025). Its channels (ipc-channel) were changed so a contained child can use
  them (patches/ipc-channel/0001): the browser's pipes allow the system, the person and the
  container at low integrity; a child that may not put handles into the browser leaves them in
  its own process and the browser takes them; inside the container a child's own pipes are made
  in its namespace (`LOCAL\`). Two sites' processes may not open each other, so the handles one
  sends the other go through the browser as a broker: every sender that keeps handles for its
  receiver (a site's process, and the browser too, since a receiving end it made may since have
  gone to a site) offers them under a random ticket only the message carries, without waiting;
  the receiver redeems it, and the broker moves exactly those handles, only between processes of
  this container or out of the browser into one, never into the browser or any other program; a
  receiver that holds them already forgets the offer. Offers are capped and dropped with the
  process that made them.

  `phai-box-try.exe` (it starts itself in the container): the person's folder, Documents,
  Desktop and a file of theirs, the program's folder listed, the person's temporary folder and
  `C:\Users\Public` written, a port on this machine and 1.1.1.1:80 connected, the parent opened
  to put handles in or read its memory, `cmd.exe` and the clipboard: all refused; Windows' fonts
  and its own program read. The same tries from a real site's process of the browser:
  `PHAI_BOX_TRY=1`. Not done: a desktop of its own (the job object already keeps it from other
  programs' windows and the clipboard).

### ส4. Cross-origin isolation, then `SharedArrayBuffer`
- In Servo: read `Cross-Origin-Opener-Policy`, `Cross-Origin-Embedder-Policy` and
  `Cross-Origin-Resource-Policy` (HTML and Fetch specifications), give a page
  `crossOriginIsolated`, and only then turn on SpiderMonkey's shared memory for its realm;
  `SharedArrayBuffer` across `postMessage` to workers.
- Only after ส1 (a page isolated in its own process).
- **Done when**: Test262's `Atomics` and `SharedArrayBuffer` (and `$262.agent` in the runner) pass
  on the runner's isolated pages (the runner's local server already sends COOP and COEP);
  WPT `html/cross-origin-*` and `fetch/cross-origin-resource-policy` measured here.
- **Where it stands (2026-12-09, patches/servo/0026)**: COEP (credentialless too) and COOP read;
  `crossOriginIsolated` on windows and workers; shared memory only in an isolated realm (a
  frame of its parent's origin, `about:blank` and `blob:` ones too, and dedicated workers
  inherit it); a `SharedArrayBuffer` between an isolated dedicated worker and its owner,
  kept in this process, never sent out of it; `Atomics.wait` in dedicated workers.
  - Test262 (runner's `$262.agent` on workers): `SharedArrayBuffer` 208/208, `Atomics`
    544/764. The whole Test262 101,701/103,400 (was 100,715 on 2026-12-07): none worse,
    986 better.
  - What is missing there: immutable ArrayBuffers (16 runs) are not in this SpiderMonkey.
    `Atomics.waitAsync` is on since 2026-12-10 (patches/servo/0032, below): `Atomics` 740/764,
    `waitAsync` 202/202.
  - WPT here: html/cross-origin-embedder-policy 48/344 subtests, cross-origin-opener-policy
    1/174, fetch/cross-origin-resource-policy 12/48. Low because the WPT server here has no
    second host, no HTTPS and no Python handlers, which most of them need (`did not load`).
  - **Next for ส4**:
    - ~~The glue's delayed dispatch, then `waitAsync` back on.~~ Done 2026-12-10 without
      rebuilding mozjs_sys: the delayed dispatch is Servo's (`runtime/delayed_dispatch.rs`, one
      timer thread), and a runtime that ends runs every task it accepted as "shutting down", so
      a worker closed while its waits are pending no longer hangs the page that joins it.
    - A `SharedArrayBuffer` through `MessagePort` and to same-origin frames in this process
      (refused today with a DataCloneError).
    - wptserve's hosts and HTTPS in the WPT runner, so COOP, COEP and CORP can be measured.
      Servo's existing CORP check now sees the document's COEP, which 0026 reads.

### ส5. Site isolation made strict
- A process that has shown site A never shows site B (a "locked" process).
- Opaque Response Blocking in Servo's network part (Fetch specification).
- The browser process checks every request from a site's process: cookies, storage, files,
  `postMessage` targets only for the site it is locked to.
- **Done when**: WPT's ORB tests, and a test where a content process asks for another site's
  cookie and is refused.
- **Where it stands (2026-12-09, patches/servo/0028)**:
  - Locked processes: each site's process is locked to the site it was made for (its registered
    domain), a sandboxed or `data:` page's to "opaque"; a page never goes into a process of
    another lock, sharing beyond the process limit included.
  - The browser's guards (Servo's `constellation/site_lock.rs`), a thread for each of a site's
    process's channels:
    - network: its own site's cookies only, never HttpOnly ones (WebDriver aside); fetches only
      for its own origins (a navigation from another origin only for a document of its site);
      its own blobs and history states; nothing only the browser sends (all cookies, the cache,
      shutting down). A "client" origin, which made net panic, is refused.
    - storage: Web Storage, IndexedDB and Cache Storage of its origins only, and only bottles
      it was given. Every bottle gets the storage part's own handle put back in it: before, a
      process could hand IndexedDB a handle of its own and answer with a database path of its
      choosing, in the browser.
    - messages to the browser: only from its own pages; `postMessage`, BroadcastChannel,
      storage events and service-worker messages only from its origins.
  - Opaque Response Blocking (Servo's `net/orb.rs`, whatwg/fetch#1442), in main fetch.
  - Measured: `cargo test --release -p phai-browser --test site_isolation`, 8 passed, among
    them a process locked to a.test asking for b.test's cookies (refused, answered empty), for
    its HttpOnly cookies, for b.test's localStorage, and another site's history state. WPT
    fetch/orb 112/151 subtests, run with WPT's own wptserve (`tools/wptserve.py`: a second
    host, pipes, Python handlers; no HTTPS). webstorage with the guards 1,261/1,290 and in one
    process 1,263/1,291 (the one difference flaky: 3 of 3 alone). css-writing-modes guarded
    963 / one process 964 of 1,258, timeouts 3 each (the one difference the flaky
    `progress-...-rtl`). html/cross-origin-embedder-policy on wptserve 34/246 either way; no
    refusal and no panic in any of these runs. A frame building its parent's window proxy asks
    about the frame tree in its parent's name: such questions (they change nothing) are let
    through for any page; before, the guard dropped them and the frame's process panicked.
  - What is missing:
    - ORB's last step parses the body as JavaScript; net has no JavaScript parser, so plain
      text that is no JSON, markup or binary ("hello, world!") gets through. And then
      `<audio>`/`<video>` on it never end in Servo, which stops WPT's known-mime-type test
      (33 subtests not run).
    - The fetch's network partition key and the frame tree are not checked against the
      process (a process could ask for another top-level site's cache partition).
    - Service and shared workers' own processes have no guard yet (they are not site-locked
      event loops).
    - WPT's `window.open` tests do not load in the runner (the same in one process).

### ส6. What a page may reach outside itself
- Files only through the browser's own dialogs (uploads, downloads); the clipboard only on a
  person's gesture; camera, microphone, location and notifications asked in Thai, remembered per
  site, shown in the address box, and taken back in settings (Chrome's site settings).
- A separate GPU process when Phai Desktop's display allows it.
- **Written (2026-12-09, patches/servo/0029; phai-browser `permissions.rs`)**:
  - **Files of this machine only for `file:` pages.** Servo let any web page load a local file
    (`<img src=file:...>`, `<script>`, `fetch()`, a frame, a link). Now: net refuses a `file:`
    URL to a request whose origin is not a file page's (`main_fetch`; "Not allowed to load local
    resource", as Chrome); the constellation refuses a navigation to one from a page whose process
    is not of `file:` pages (a link does nothing, a frame or `window.open` gets about:blank);
    `file:` pages get a lock of their own (`SiteLock::Files`), the only processes whose fetches
    of files the guard lets through, whatever origin a message claims. Uploads stay as they were:
    files the person chose in the browser's own picker, read by the browser.
  - **The channel to the window guarded.** A site's process spoke to the browser's window
    (titles, the clipboard, permission questions, dialogs, file pickers) naming any tab. Now each
    message must name a tab where the process has a page (`check_embedder_message`, the pages
    kept with their tab), a picker or a location watch one of its own pages, a permission an
    origin of its site; what only the browser sends (the devtools server's) is refused;
    questions refused are answered no.
  - **The clipboard only on a person's act.** The browser keeps when the person last pressed a
    key, clicked or touched in each tab, and asked it to paste (Ctrl+V, Shift+Insert, a paste
    chosen): a page reads the clipboard once for each paste, within 5 s, and writes it only
    within 5 s of an act in its tab (HTML's transient activation as Chrome times it). In one
    process and in many (it is checked in the browser's handling, `servo.rs`).
  - **Permissions asked in Thai, kept per site.** A request carries the asking page's origin
    (Servo sent none); the window asks one question at a time for the tab shown ("127.0.0.1:8765
    ต้องการ / แสดงการแจ้งเตือน", ไม่อนุญาต / อนุญาตครั้งนี้ / อนุญาตทุกครั้ง; a frame of another
    site is named with the page it is on), keeps the decision in the profile's
    `permissions.txt` (a private window in memory), and answers `permissions.query()` from it
    (a new `QueryPermission` message, so a page knows before asking). The site holding a
    decision shows a key in the address box in the globe's place; a click lists them, each to
    take back; the settings page has "การอนุญาตของเว็บไซต์" with every site's. A game controller
    and keeping the screen on are given unasked, as Chrome gives them; an opaque origin is
    refused, never kept. `navigator.permissions` and `Notification` are on; a page's
    notification shows in the window for 8 s, only for a site allowed.
  - **What if**: a page asks again and again (at most 32 waiting a tab, the rest refused; one
    decided meanwhile answered unasked); the tab goes elsewhere or another is shown (the
    question goes, refused, not kept); the file is broken or huge (bad lines skipped, at most
    10,000 read); the decision is taken back while the page is open (it takes effect at its
    next question, or reload).
  - **Measured**: tests/site_isolation.rs 11 passed (3 new: a web page's process may not read a
    file, the window hears a process only of its own tabs, the clipboard only after Ctrl+V or a
    paste chosen, once); permissions.rs 4 passed. In the window: a page on 127.0.0.1 asking for
    notifications was asked in Thai, "อนุญาตทุกครั้ง" kept it, the next load's `query()` said
    granted with no question, the key showed and took it back. A web page's `<img>`, `fetch()`
    and frame of a `file:` URL: refused in one process and in many (the image's error event
    fires in both); the browser's own pages load their pictures. css-writing-modes on the same
    build: one process 963, a process per site 962 of 1,258, 3 timeouts each, no refusal (the one
    difference, svg-aliasing-002, passes 3 of 3 alone).
  - **Found on the way (ส1)**: a site whose process cannot start (past the process limit) ran in
    the browser's process, whose script thread panicked: the browser's own hang monitor was
    started only in one-process mode. It is started always now; with `PHAI_PROCESS_LIMIT=1` a
    page and a frame of a second site both show.
  - **Not yet**: location (Servo asks the embedder for positions; Windows' location service is
    to be read), camera and microphone (Servo's WebRTC is off), notifications outside the
    window (Windows' toasts; on Phai Desktop phai-display's), `navigator.clipboard` (off, as
    reading it needs its own question).

### ส7. Updates and the rest
- Updates signed and checked before running (phai-update); HTTPS first (a warning before an
  `http:` page with a form); safe-browsing lists kept on the machine (no service that sees what the
  person visits), as the owner's offline rule asks.
- The fuzzing of Phai's own parts (the CSS changes, the counters, the runner's server), run before
  each release.
- **Written (2026-12-09)**:
  - **Updates signed by their maker.** GitHub's (or the site's) SHA-256 says only that the file
    is the one the server has. Now Studio's phai-update has `download_signed`: `<setup>.sig`
    beside the setup, the hex of an ed25519 signature (RFC 8032, phai-os's phai-crypto) over a
    line naming the file and every byte of it; the browser keeps its maker's public key
    (`UPDATE_KEYS` in browser.rs, room for the next one) and installs nothing else. The name
    carries the version and the name is signed, so an older signed setup cannot pass for a newer
    tag; curl takes https only, redirects too. The maker signs with
    `cargo run -p phai-update --example sign -- <seed> <setup.exe>`; the secret is kept outside
    git (`%USERPROFILE%\.phai\keys\phai-browser-update.seed`), and the tool refuses a seed of one
    byte repeated (a random source that failed). Every Studio program can take it.
  - **HTTPS first, and a warning before a form goes unencrypted.** What is typed without a scheme
    goes to https (as before). An `http:` page off this machine shows a warning in the globe's
    place, whose list says the connection is not secure. A form sent to such an address (Servo now
    tells the embedder a navigation is a form's: `LoadData::form_submission`,
    `NavigationRequest::form_submission`) waits for the person: "แบบฟอร์มนี้ไม่ปลอดภัย", ส่งต่อ /
    กลับไป, going back the default (Enter and Escape). "Send" holds for that site (host and port)
    until the window closes, never kept. This machine's addresses (localhost, 127.0.0.0/8, ::1,
    `.localhost`) are secure, as HTML has them.
  - **Sites known to harm, checked on this machine** (`safelist.rs`): lists of plain text (a host,
    a hosts-file line, `*.domain`), from the profile's `blocked-sites.txt` and `blocked\*.txt` and
    the program's `blocked\*.txt`; a host or any domain above it listed. A navigation there is
    refused, and an address reached another way (a redirect, history, the address box) is caught as
    it changes: the tab shows "เว็บไซต์นี้อันตราย" (red, Thai), "กลับไปที่ปลอดภัย" to the new tab
    page, and under "รายละเอียด" a way on for that site until the window closes. The settings have
    "เว็บไซต์อันตราย": how many sites from which lists, read again on a click. No list is shipped yet:
    which lists Phai gives (and Phai Server hands out) is the owner's choice.
  - **Fuzzing**: phai-os's phai-fuzz is a library too (`main_with`: its runner and mutator, the
    readers a program's own; its own readers behind the `readers` feature, on by default), and
    `phai-browser --fuzz all [--minutes M]` runs the browser's: the permissions file, the site
    lists, the address box, Markdown, history and bookmarks, the update answers and signatures,
    download names, stylesheets through Phai's Stylo (the counters, `@counter-style`, containment,
    breaks, vertical text, `::-webkit-scrollbar`), the WPT runner's server.
- **Measured (2026-12-09)**:
  - Signatures: phai-update's tests 6 passed (a setup passes only with its maker's signature; a
    byte changed, another version's name, another maker, no key, a cut signature all refused; a
    release whose file name lacks its version refused before downloading).
  - The form: a page on http://192.168.56.1 (a LAN address, so not "this machine"): the warning
    in the address box, the question in Thai, nothing sent until "ส่งต่อ", then one POST.
  - The lists: `bad.example` listed; a script sending the tab to `login.bad.example` and the
    address typed at start both show the red page; "กลับไปที่ปลอดภัย" and "ไปต่อ" do what they say.
  - Fuzzing, 2 minutes a target: 8 targets about 18 million inputs, nothing found. **The WPT
    runner's server: 32 findings**, all fixed (`wpt::file_under`): a path with `..\` served
    `C:\Windows\win.ini` (the path was split on `/` only), `%` near the end of a path cut a
    character in two (a panic), and a path starting with `\` was opened as a network share and
    hung. Now a path is split on both slashes and refused with `..`, device names (CON, NUL,
    COM1...), a part ending in a dot or space, control characters or `: * ? " < > |`. All 32 found
    inputs pass again, then 5 minutes more: 4 million inputs, nothing found.
  - Tests: the shell's 28; tests/site_isolation.rs 11 (one of them waited forever in one process:
    a refused fetch is answered twice and the test read neither; the test reads them now).
  - WPT css-writing-modes, a process per site: 964 of 1,258 (ส6: 963 one process, 962 per site),
    3 timeouts as before; nothing worse (two flaky tests passed); the flexbox `unreachable` panic
    seen in ส6's run too (Servo's layout, not these walls).
- **The lists fetched (2026-12-09, the owner: "โหลดเลย")**: each copy of the browser downloads
  Phishing.Database's active domains (Mitchell Krog and its contributors, MIT; 11 MB, 387,654
  sites) into the profile's `blocked` folder once a day, the whole list, https only, compressed
  on the way; a download replaces the list kept only when it gives at least 1,000 sites and half
  the old count. URLhaus (malware) has needed a free Auth-Key since 21 October 2026, which only
  the owner can ask for: added when there is one. Such lists name a whole service when one of its
  people's pages deceives (on 2026-12-09: `docs.google.com`, `sites.google.com`,
  `cloudflare-ipfs.com`), so a fetched list never blocks a big service (`OWNED`: the name and
  every name below) or a shared platform's own name (`PLATFORMS`: a person's name below it still
  is); the person's own list is taken as written. 121 of its names were Thai public bodies' and
  companies' own sites broken into (`.go.th`, `.ac.th`, `.or.th`...): a public body's site
  (`SOFT`) gets "เว็บไซต์นี้อาจถูกเจาะ", amber, with "ไปต่ออย่างระวัง" at once. Measured: read in
  0.5-1.4 s on its own thread, kept as 64-bit hashes in about 3 MB (strings would be about
  30 MB), 100,000 looks in 0.06-0.16 s; in the window: downloaded at first start, not again
  within the day, `soft-test.go.th` the amber page, `red-test.example` the red one, Google Docs
  opened as ever; the settings show the list, its date, "ดาวน์โหลดตอนนี้" and the 9 names left out.
- **What is missing**: Thai scam sites (no open Thai list is known: Phai's own, from a "report
  this site" button, would be next), Phai Server handing the lists to the office's machines;
  HSTS kept between runs; mixed content (an https page's `http:` pictures and scripts) is
  Servo's, not checked here yet; the fuzzing before each release is a step of `tools/build.ps1`'s
  release to add.

## On Linux and Phai OS

Phai Browser's home is Phai Desktop (Alpine, musl, Wayland, x86_64 and aarch64, old machines
too), and the same engine runs Studio's `browser` control and web apps there (phai-studio
docs/requests.md, from phai-browser). So the walls are planned for Linux from the start, not
carried over from Windows afterwards.

**What already exists in phai-os, to grow from (not to write again):**

| Part | Where | What it does |
|---|---|---|
| Landlock | `phai-win/src/landlock.rs`, `wall.rs` | a list of folders a program may read or write, handed to the kernel; made before `fork`, only two system calls in the child |
| User and mount namespaces | `phai-win/src/ns.rs` | a `/tmp` of the box's own, no root needed |
| Signed updates | `phai-update` (ed25519 over every byte, `phai-crypto`) | ส7's updates: to use, not to write |
| Fuzzing | `phai-fuzz` | ส7's fuzzing of Phai's own parts |

**The shared crate: `phai-box`, in phai-os** (the owner chose the name, 2026-12-07: "ใช้ชื่อ phai-box ได้เลย"): what
phai-win does today, lifted (no rewriting) and grown, for every program that runs what it does
not trust. Each program gives its own list; the crate says the same things the same way:

| Wall | Kernel feature (from its own documentation) | A site's process gets |
|---|---|---|
| Files | Landlock (`landlock.rst`) | nothing of the person's; read only its own libraries; fonts come from the browser process (Servo's system font service already lives there) |
| System calls | seccomp-bpf (`seccomp_filter.rst`) | only what a content process needs; `execve`, `ptrace`, `mount`, raw sockets refused |
| Network | network namespace (`network_namespaces(7)`) | none: fetching is the browser process's (Servo's network part already lives there) |
| Processes | PID namespace (`pid_namespaces(7)`) | sees only itself |
| Memory and CPU | cgroup v2 (`cgroup-v2.rst`) | a limit per site: a page that eats memory is stopped alone, and its tab says so (ส1's "หน้านี้หยุดทำงาน") |
| Screen and input | none at all | only the browser process speaks Wayland (phai-display) and opens `/dev/dri`; a site's process draws nothing itself |
| Privileges | `PR_SET_NO_NEW_PRIVS` | can never gain any |

**What Phai OS's kernel and boot must give** (phai-os's part, checked on the VM before ส2 starts,
and written into phai-os's kernel settings so every install has them): Landlock in the list of
security modules (`/sys/kernel/security/lsm`), user namespaces for ordinary users, seccomp filters,
cgroup v2. On a Linux without one of these (not Phai OS), the browser says which wall is missing in
its settings page, and never pretends.

**What if, on Linux:**
- an old machine with 2 GB: a process per site costs memory; the limit on processes follows the
  memory there is (measured on the VM with 2 GB, written here), never sharing a process between
  two sites;
- aarch64: the same system call numbers where the kernel's generic table has them (phai-win
  already relies on this), checked on aarch64 under QEMU;
- a kernel too old for Landlock (before 5.13) or with it switched off: the other walls still hold,
  and the settings page shows what is missing;
- the browser process dies: every site process dies with it (`PR_SET_PDEATHSIG`), none left behind;
- Servo's own `gaol` sandbox (Linux, macOS): read as a reference, not used, so one crate does it for
  all of Phai.

**Before any of this on Phai Desktop:** Servo built for Alpine (musl) and its multiprocess mode
working there (its IPC over Unix sockets and shared memory): the same step as Studio's request ว7.

## How each step is measured

Every step writes its numbers here: processes and memory per site, Test262 and WPT before and
after, and the test that shows the wall holds. "Safe" is never claimed without that test.
