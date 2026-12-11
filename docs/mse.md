# Media Source Extensions (MSE) in Phai Browser's Servo

Why: YouTube's pages open (2026-12-11, docs/sites.md) but a video does not play: "เบราว์เซอร์ของคุณเล่นวิดีโอนี้ไม่ได้".
YouTube (and most video sites: Facebook, TikTok's web, Thai news sites' players) feed their videos through MSE:
the page fetches pieces of the video itself and appends them to a `SourceBuffer` of a `MediaSource` that a
`<video>` plays. Servo has none of it (`HTMLMediaElement.webidl`: `MediaStream /*or MediaSource */ or Blob`;
htmlmediaelement.rs "TODO Step 7.3 ... MediaSource").

Written from the specification (W3C Media Source Extensions, https://w3c.github.io/media-source/), measured by
WPT's `media-source/` tests against Chrome on this machine, as the other engine work here. Kept as patches to
Servo in `patches/servo/` (to be offered back), as every change to `servo/`.

## What is here already

- Servo's media is GStreamer (`components/media/backends/gstreamer/player.rs`: `playbin3` with Servo's own
  `servosrc`, an appsrc fed by the page's fetch), turned on since 2026-12-10 (`media-gstreamer`).
- The installer carries the parts MSE needs: `gstapp` (appsrc, appsink), `gstmatroska` (WebM), `gstisomp4` (MP4),
  `gstvpx` and `gstdav1d` (VP9, AV1), `gstopus`, `gstopenh264` and `gstlibav` (H.264, AAC), the parsers.
  YouTube offers VP9 + Opus in WebM to a browser that says it can play them, so free codecs are enough.

## Steps

**ม1. The objects (script).** WebIDL and DOM: `MediaSource` (readyState, duration, `sourceopen` /
`sourceended` / `sourceclose`, `addSourceBuffer`, `removeSourceBuffer`, `endOfStream`, `setLiveSeekableRange`,
static `isTypeSupported` answered from GStreamer's registry for the codecs above), `SourceBuffer` (mode,
updating, buffered, timestampOffset, appendWindow, `appendBuffer`, `abort`, `remove`, the update events),
`SourceBufferList`; `URL.createObjectURL(mediaSource)` and the media element's attach / detach (the spec's
"attaching to a media element"). Done when: WPT's `media-source/` tests of the objects and their events pass as
far as Chrome's do, with the appends themselves still to come.

**ม2. Appending (parsing).** Each `SourceBuffer` its own small pipeline: appsrc -> parsebin (matroskademux or
qtdemux) -> an appsink per track, giving the init segment's tracks and the coded frames with their times; the
spec's coded frame processing (presentation and decode times, groups, `timestampOffset`, the append window),
buffered ranges, coded frame removal, and the eviction before `QuotaExceededError` (a limit a buffer, as Chrome's
150 MB of video, 12 MB of audio). Done when: the append and buffered tests of WPT pass as far as Chrome's.

**ม3. Playing.** `servosrc` in an MSE mode with one stream a track (video and audio), the frames of the
SourceBuffers pushed in as the element plays; seeking within what is buffered and waiting at a gap
(`waiting`, readyState), `endOfStream` as the media's end, duration changes. Done when: a WebM VP9 + Opus file
cut into pieces plays and seeks through a page of ours, and the playback tests of WPT pass as far as Chrome's.

**ม4. YouTube.** A video plays with sound, seeks, changes quality, runs 10 minutes without memory growing
(buffers evicted), the next video plays; Thai captions shown. Then the other sites that use MSE.

## Where it stands (2026-12-11)

- ม1-ม3 done and tried in the window (tests/mse: `play.html` with `?one=1`, `?mp4=1`, `?seek=N`, `?replay=1`,
  `?sound=1`; `plain.html` the same file without MSE; `controls.html` the engine's own controls). The parsing is
  Phai's own crate, not GStreamer's demuxers as ม2 first said: frames are kept by the SourceBuffer, as the spec's
  track buffers are, and pushed to the player from there.
- ม4 YouTube: a video plays with sound and captions to its end, the next one starts; seek; quality changed while
  playing (VP9 244 at 480p to 302 at 720p60); Big Buck Bunny's 10 min 34 s at 720p60 played whole in real time.
  Memory (both processes): 789 MB at the start, at most 1.1 GB, 950 MB on the next video. YouTube kept everything
  it fetched (buffered 0 to 515 s), under the 150 MB a video buffer: eviction is tested in the crate (an hour of
  appends under a 2 MB quota), not yet seen on YouTube (a longer or 1080p video will reach it).
- WPT `media-source/` (98 files, `--wpt ... media-source/ 3`, then `--wpt-chrome` for our failures): 114 of 326
  subtests at first (33 files never loaded: the element delayed the load event for ever), **329 of 500** now. What
  made the difference, each in Chrome's way and checked against it:
  - attach: the element stops delaying the load event, networkState LOADING;
  - HAVE_METADATA (loadedmetadata, tracks, size) from the initialization segments, not from the player's first frames;
  - readyState follows the buffered ranges at the current position (none: HAVE_METADATA; not 0.15 s ahead:
    HAVE_CURRENT_DATA; ended or 10 s ahead: HAVE_ENOUGH_DATA; else HAVE_FUTURE_DATA), after appends, removals,
    seeks, the end of the stream and as playback goes: `waiting` when a seek or playback reaches no data, `canplay`
    and `canplaythrough` when it comes (Servo's `waiting` was never fired: its error check was inverted, fixed);
  - the duration: an InvalidStateError only below the highest presentation start, raised to the highest end inside
    the last frames; endOfStream with nothing buffered gives 0; `Number.MAX_VALUE` no longer panics GStreamer;
  - types as the registry says (a `codecs` parameter naming well formed codecs that the format carries; the WPT
    list is a test in the crate); a codec no one knows in an initialization segment is an append error;
  - broken bytes are append errors: an MP4 top-level box of no known type, a WebM element past the end of its
    Cluster (WPT's own files, overwritten as the test does, are tests in the crate);
  - the MP4 edit list (`elst`): leading empty edits move the track forward, the first edit's media time back
    (WPT's test.mp4 starts its video at 0.095 s);
  - eviction keeps the range that plays now and the one after a gap: QuotaExceededError instead of throwing away
    what was just appended; `abort()` during `remove()` throws; the dedicated media source failure detaches the
    MediaSource (sourceclose); `SourceBuffer.buffered` is the same object while the ranges hold.
- MSE in dedicated workers (2026-12-11): `MediaSource`, `SourceBuffer`, `SourceBufferList` and `TimeRanges` are
  exposed in dedicated workers (`MediaSource.canConstructInDedicatedWorker` is true); `MediaSource.handle` gives a
  `MediaSourceHandle` that the worker posts (transfers) to the window, whose `<video>` takes it as `srcObject`
  (also a `MediaSource` itself now, as the spec allows). The two threads never touch each other's objects: a
  `CrossLink` (`script/dom/media/mediasourcehandle.rs`) holds what each side writes for the other (the
  MediaSource its duration, state, buffered and seekable; the element its position, error and player) and queues
  tasks on the other's thread (sourceopen and the player's need/enough/seek on the worker; durationchange,
  metadata, readyState and errors on the element, dropped if the element was attached again since). The worker
  pushes frames into the element's player directly (the player is `Send`). A handle transfers once, never after
  it was a `srcObject`, and only to a window or a dedicated worker (a shared or service worker gets
  `messageerror`); one element attaches it. The link holds the MediaSource only from the handle's transfer on, and
  the MediaSource holds the link weakly: when no handle or element holds it, both go. A handle in a message that is
  never read stays in the process's in-flight table (one key each; a key read in another process is not found
  there, and the message is a `messageerror`). WPT `dedicated-worker/`: every test passes but the service worker's
  two (Servo has no service workers): 72 of 74 subtests (Chrome, run the same way: 62; it misses one handle
  transfer, ten of play-terminate and the play test). All of `media-source/`: **397 of 508**.
  On the way, MessagePort: starting a port (setting `onmessage`) delivered the messages waiting for it at once,
  before the next line of the script ran, so `onmessageerror` set after `onmessage` never saw its event: now a
  task delivers them, in order (patches/servo/0038; WPT `webmessaging/` fails only what Servo's own list expects).
  Left where Chrome passes and we do not: `audio/mpeg` and `audio/aac` byte streams (MP3 and ADTS, about 10), Opus and FLAC in MP4 for `isTypeSupported`
  (4), `activeSourceBuffers` following the selected tracks (2), seeks beyond a lowered duration (3).
  Chrome fails them too: ManagedMediaSource, `appendEncodedChunks`, the frame-exact tests (they need
  `createMediaElementSource`), `video/mp4` without codecs for the abort tests.
- Not yet: 1080p and above (AV1 has only the Intel GPU's decoder,
  `d3d11av1dec`; no `dav1d` in Servo's GStreamer); Thai captions on a Thai video; other sites with MSE.
- `PHAI_MSE_DEBUG=1`: every append (bytes, frames, ranges), removal, what each track is given, seeks, ends.
- `--window ... --eval JS` (Phai Browser's test window): a script's answer printed, as used above to read
  `<video>` and YouTube's `getStatsForNerds()`.

## How it is built (2026-12-11)

- **`crates/phai-media-source`** (Phai's own, in git, tested on its own: `cargo test -p phai-media-source`):
  - `webm.rs`: the WebM byte stream (EBML, RFC 8794 / Matroska RFC 9559): EBML header, Segment, Info,
    Tracks, Clusters of known or unknown size, SimpleBlock and BlockGroup, the three lacings; a frame's
    length from BlockDuration, DefaultDuration or the next frame of its track (estimated at a Cluster's end).
  - `mp4.rs`: the ISO BMFF byte stream (14496-12/14/15): `moov` (tkhd, mdhd, hdlr, stsd with avcC, hvcC,
    vpcC, av1C, esds, dOps as an OpusHead, dfLa; trex), `moof` + `mdat` (tfhd, tfdt, trun with every
    flag), boxes not needed dropped as they come.
  - `buffer.rs`: a SourceBuffer's track buffers (a B-tree by decode time), the spec's init segment checks,
    coded frame processing (timestampOffset, sequence mode, the append window, overlaps and the frames
    that need them), removal to the next key frame, eviction (before now first, then furthest after,
    150 MB video / 12 MB audio as Chrome's), buffered ranges and their intersection.
  - Tests: 23 of the spec's cases, broken bytes (5,000 mutated streams: an error, never a panic), an hour
    of appends kept under its quota, and files from GStreamer's own muxers (tests/mse, made on this
    machine) appended in pieces of 17 bytes to the whole.
- **Servo** (patch `patches/servo/0037-media-source-extensions.patch`):
  - script: `MediaSource`, `SourceBuffer`, `SourceBufferList` (WebIDL from the spec), `URL.createObjectURL`
    of a MediaSource (a blob: URL of its own, kept until revoked), the media element's attach and detach,
    its duration, `buffered` and `seekable` from the MediaSource.
  - media: `StreamType::MediaSource`; the player's `set_source_tracks`, `push_source_frames`,
    `end_source_track`, `set_source_duration`; events `SourceNeedData`, `SourceEnoughData`, `SourceSeek`.
  - GStreamer: `servomsesrc` (mse_source.rs), an `appsrc` a track with the track's caps, in playbin3
    (`servomse://`); a seek flushes each appsrc, the script pushes again from the key frame at or before
    the seek's time; frames pushed before the script heard of the seek are dropped by their serial.

## What if

- A page appends faster than it plays, or for hours: eviction keeps each buffer under its limit; nothing grows
  without bound. An append over the limit with nothing to evict: `QuotaExceededError`, as the spec says.
- A codec the machine cannot decode: `isTypeSupported` says false, so the page chooses another (never a promise
  it cannot keep).
- A page removes the SourceBuffer, the MediaSource, or the element while appending: the pipelines stopped and
  dropped at once (no thread left running), the events the spec gives.
- Broken bytes (a fuzzed segment): the append ends with an error (`decode` error on the element), never a panic;
  the parsers are fuzzed (phai-fuzz, security.md ส7).
- Many tabs with video: each content process has its own pipelines (a process a site, ส1); a tab in the
  background keeps its buffers but decodes nothing.
- Encrypted media (EME, Widevine) is not part of this: it is a paid licence, outside Phai's rule of free parts;
  YouTube's ordinary videos need none.
