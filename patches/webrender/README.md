# Changes to WebRender

WebRender (Servo's renderer, MPL 2.0) comes from crates.io. To change it, the crate is copied
from the local cargo cache into `servo-deps/webrender` (not in git) and used through
`[patch.crates-io]` in the root Cargo.toml; the changes are kept here, to apply to a fresh copy
(`git apply` from inside it) and to offer back to WebRender.

To set it up again: copy `webrender-0.70.1` from the cargo registry cache to
`servo-deps/webrender`, then apply the patches in order.

| Patch | What |
|---|---|
| 0001-backdrops-share-passes.patch | Backdrop filters side by side share passes. Each `backdrop-filter` split its parent surface into a task before and after it, and the next backdrop read the part after, so N cards made one long chain of passes (monrak.net: 325 colour passes a frame, 17 ms of the renderer's processor time; the graphics card itself 3 ms). Now the parent remembers what it drew since its last split (`note_drawn`, after each primitive is prepared, not a backdrop's own filter chain); a backdrop whose resolve area (as `handle_resolve` works it out) has nothing drawn on it since reads the tasks from before that split, and the parent is not split again. The pixels read are the same; backdrops that do overlap what was drawn still split. Measured on a page of 300 glass cards (no script): 325 passes to 59, the renderer's processor time 17 ms to 3.4 ms, scrolling 47 to 62 frames a second; monrak.net 22 to 33-38 (the page is not the same length each time, so each run scrolls through a different part). (surface.rs, command_buffer.rs, prepare.rs) |
| 0002-tilted-pictures-at-screen-scale.patch | A picture with perspective (a card tilted a few degrees under the pointer) was drawn at a scale of 1 (WebRender: "we can't determine reasonable scale factors for transforms with perspective"), so on a 200 % screen its text was drawn at half the pixels and stretched, soft. Now the scale of the 2D part of its transform to the world, never less than before: about the screen's own for a small tilt. (picture.rs) Seen on monrak.net's cards on hover, 2026-12-05. |
