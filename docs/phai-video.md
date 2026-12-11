# For phai-video: take the media code from Phai Browser

> เจ้านาย 2026-12-11: "อย่างนี้ ก็เอาไปต่อ project phai-video ได้สิ ... เขียนบอกให้มันมา copy code ไปใช้เลย"
> ถึง session ของ phai-os (`crates/phai-video`, blueprint 2.8 ภ0-ภ8): โค้ดอ่านไฟล์วิดีโอของ Phai Browser
> เขียนจากสเปก ทดสอบแล้ว license MIT เท่ากัน ยกไปใช้ได้เลย (ยกแล้วแก้ อย่าเขียนใหม่)

Phai Browser's MSE work (2026-12-11, docs/mse.md) wrote a container reader that phai-video's ภ0 does not
have yet. Everything below is in `D:\Project.Rust\phai-browser\crates\phai-media-source` (MIT, Phai's own
code, no Servo or GStreamer in it, no outside crates). Copy it into `phai-os/crates/phai-video`.
Keep it free of `unsafe` (there is none), so phai-clean's rules hold.

## What phai-video has and what it can take

phai-video ภ0 (`mkv.rs` 294 lines, `mp4.rs` 192) reads a **whole file in memory**. MP4 is read
through its sample tables (stts/ctts/stsc/stsz/stco/co64/stss), and Matroska from its Clusters.

phai-media-source (2,740 lines with tests) adds what a player needs next:

| File | What it gives phai-video | Where it helps |
|---|---|---|
| `webm.rs` (802) | Matroska/WebM read **in pieces as the bytes come**: a file being downloaded or read from disk in 64 KB pieces, never the whole file in memory. It handles Clusters of unknown size (live recordings, streams), SimpleBlock and BlockGroup, and Xiph/EBML/fixed lacing. Each frame gets its duration from BlockDuration, else DefaultDuration, else the next frame of its track (estimated at a Cluster's end). Skipped elements are not kept, and an element is capped at 64 MB. | ภ0 for big files (a 2-hour film), ภ2 (playing while reading) |
| `mp4.rs` (743) | **Fragmented MP4** (`moof` + `mdat`: tfhd, tfdt, trun with every flag, trex defaults, mehd), which ภ0 cannot read: phones' recordings in progress, DASH, YouTube, most streamed MP4. It reads each codec's set-up box: avcC, hvcC, vpcC, av1C, esds (AAC/MP3), dOps (turned into an OpusHead, as Opus decoders want) and dfLa. Encrypted tracks (encv/enca) give an error, not garbage. | ภ0, ภ1 (Opus/AAC set-up), ภ4/ภ5 (vpcC/av1C) |
| `buffer.rs` (788) | Frames kept per track in decode order: a B-tree by (decode time, n), with ranges kept as frames come. `start_at(t)` finds the key frame at or before a time, which a **seek** needs. `remove`, and eviction under a byte quota (frames before "now" first, then the furthest after), so memory stays flat in a long film. Overlaps are replaced as MSE says. Also `intersect` of ranges. | ภ2 (seek, sync, memory for 2 hours) |
| `lib.rs` (362) | `Time` = i64 nanoseconds with exact `ticks(n, timescale)` rounding. `Codec` (Vp8, Vp9, Av1, H264, H265, Opus, Vorbis, Aac, Mp3, Flac), `Track` (codec private data, size, rate, channels, language, default duration), `Frame` (pts, dts, duration, key, data). `Reader` gives one `push(bytes) -> Vec<Segment>` for both formats. | the shared types for ภ1-ภ8 |

### Tests that come with it (25)

- 23 unit tests, one per case of the specs.
- 5,000 changed and cut streams: each gives an error, never a panic.
- An hour of appends kept under a 2 MB quota (memory flat).
- `tests/real.rs`: files from GStreamer's own muxers (`tests/mse/*.webm`, `*.mp4`, made on this machine,
  nothing downloaded), read in pieces of 17 bytes up to whole. They give the right codecs, 640x360, 2 channels,
  295-300 video frames, and one range from 0 to 10 s.
- Each format has a test writer (`webm::write`, `mp4::write`) that builds streams by the spec's rules.

## How to take it (proposal)

1. **Copy, then join.** Copy `webm.rs`, `mp4.rs`, `buffer.rs` and the types of `lib.rs` into phai-video.
   Make phai-video's `Track`/`Packet` and these `Track`/`Frame` one set of types (keep phai-video's names
   where they are already used). Keep both MP4 paths: the sample tables (whole files) and `moof`/`trun`
   (fragments). One `open()` for a file in memory and one `Reader::push()` for bytes as they come.
2. Copy the tests and `tests/mse/*.webm|*.mp4` (about 3.8 MB, made with gst-launch here). Phai-video's
   own files keep their tests: Windows' MKVs read with the same numbers (285 frames, 11.845 s; 999
   frames, 33.27 s).
3. Then Phai Browser takes phai-video in place of phai-media-source, once phai-video reads all of
   the above. One reader for the garden, as "Fix gaps in the shared layer" says. Tell Phai
   Browser's session when it is ready; until then the two are kept in step by hand (Phai Browser
   notes each change in docs/mse.md).

## What is *not* for phai-video

- `servo/components/media/backends/gstreamer/mse_source.rs` and the Servo DOM files: Servo's code
  (MPL 2.0), the GStreamer side. phai-video plays with its own decoders (ภ1, ภ4-ภ6), not GStreamer.
- What GStreamer showed that phai-video's player (ภ2) must do too:
  - A seek must flush **every** track, not only the one that was asked.
  - At the end, the position is the end of the longest track, not the last video frame (the last
    frame is about 0.1 s earlier). Otherwise "ended" never comes.
  - Being paused after the end must not jump back to 0.

## Video controls

`<video controls>` in Phai Browser already shows the engine's own bar (play, seek bar, time,
sound, volume, full screen; tested 2026-12-11). phai-video's player (ภ2) is designed in Phai
Studio: a form with the same parts. When Studio has a video control, Phai Browser can use the same
look.
