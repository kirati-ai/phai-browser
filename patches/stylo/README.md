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
| 0002-counter-style-rules-and-full-counter-range.patch | `@counter-style` rules parsed in Servo too (only Gecko's build did), under the counters switch `layout.css.counters.enabled`; the Stylist already keeps them, layout reads them (patches/servo/0006). And `counter-reset`/`counter-set`/`counter-increment` keep -2147483648: Stylo turned it into -2147483647 because `i32::MIN` marks `reversed()` with no value, which only matters for a reversed counter (Chrome shows -2147483648). |
| 0003-containment-for-servo.patch | `content-visibility` and `contain-intrinsic-size` (and its longhands) for Servo too, under `layout.css.contain.enabled` (only Gecko's build had them); `contain` and `content-visibility` rebuild boxes when they change; `content-visibility` animates discretely (Gecko's own animation code is not in Servo's build); `content-visibility: auto` gives `contain-intrinsic-size` its `auto` in Servo too. |
| 0004-break-and-column-properties-for-servo.patch | `break-before`, `break-after`, `break-inside`, `page-break-*`, `column-fill` and `column-rule` for Servo (only Gecko's build had them), under `layout.css.columns.enabled`; `break-before`/`break-after` gain `column`, `avoid-column`, `avoid-page`, `recto`, `verso` (css-break-3), and `BreakBetween::forces_column_break()`. |
| 0005-orthogonal-flows-in-grid-and-flex.patch | Where a box may have a writing mode orthogonal to its parent's, for Servo: only a grid container and the items of a grid or flex container, which layout handles (patches/servo/0011, and Servo's flex layout); anywhere else a box keeps its parent's writing mode, as Servo's stylesheet made every box but the root and the body do before (block and inline layout do not know orthogonal flows yet). `adjust_for_orthogonal_flows` in style_adjuster.rs. |
