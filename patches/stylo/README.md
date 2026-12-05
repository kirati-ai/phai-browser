# Changes to Stylo

Stylo (Servo's style engine, MPL 2.0) comes from Servo's git dependency
(`https://github.com/servo/stylo`, rev 9ff55800b10ca9ba9174b81b175a53bf7cf50369). To change it, the
checkout from the local cargo cache (`CARGO_HOME/git/checkouts/stylo-*/9ff5580`) is copied to
`servo-deps/stylo` (not in git) and used through `[patch."https://github.com/servo/stylo"]` in the
root Cargo.toml (root `exclude` names `servo-deps`, so Stylo's own workspace is used). The changes
are kept here, to apply to a fresh copy (`git apply` from inside it) and to offer back to Stylo.

| Patch | What |
|---|---|
| 0001-flow-start-flow-end.patch | CSS Box Alignment's `flow-start` and `flow-end` (css-align-3), and `flex-start` / `flex-end` computing to them, as the Web Platform Tests and Chrome have it (`getComputedStyle` says `flow-start`). `AlignFlags::FLEX_START` now means flow-start, so layout is unchanged; the words as written are kept as `FLEX_START_KEYWORD` / `FLEX_END_KEYWORD`, specified values only, which compute to them (hand-written `ToComputedValue` for `AlignFlags`, `ContentDistribution`, `SelfAlignment`, `ItemPlacement`, and `JustifyItems`: Stylo's derive copies a non-generic type as it is). css-align 71.3 % to 74.0 %, css-flexbox 81.1 % to 82.1 % (2026-12-05). |
