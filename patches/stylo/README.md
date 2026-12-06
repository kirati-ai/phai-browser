# Changes to Stylo (now phai-css-style)

**Since 2026-12-06 Phai's Stylo is in git as `crates/phai-css-style`** (the owner: "เปลี่ยนเป็น
phai-css-style", "ทำทั้งสองอย่าง"): Stylo at rev 9ff55800b10ca9ba9174b81b175a53bf7cf50369 as it came
(one commit), then 0001-0008 below applied (the next commit), used through
`[patch."https://github.com/servo/stylo"]` in the root Cargo.toml. Its `NOTICE.md` says where it comes
from and lists these changes; its `LICENSE` is MPL 2.0.

These patches are **kept as the record, and retired as the way to work**: no new patch is added here.
A new change to Stylo is made in `crates/phai-css-style` and committed; to offer changes back to
Stylo, take `git diff` of `crates/phai-css-style` against the commit that brought it in ("Stylo at
9ff5580 as it came"). `servo-deps/stylo` (the copy these patches were applied to, not in git) is no
longer used.

Before 2026-12-06: Stylo (Servo's style engine, MPL 2.0) came from Servo's git dependency
(`https://github.com/servo/stylo`, rev 9ff55800b10ca9ba9174b81b175a53bf7cf50369). To change it, the
checkout from the local cargo cache (`CARGO_HOME/git/checkouts/stylo-*/9ff5580`) was copied to
`servo-deps/stylo` (not in git) and used through `[patch."https://github.com/servo/stylo"]`, with
the changes kept here to apply to a fresh copy (`git apply` from inside it).

| Patch | What |
|---|---|
| 0001-flow-start-flow-end.patch | CSS Box Alignment's `flow-start` and `flow-end` (css-align-3), and `flex-start` / `flex-end` computing to them, as the Web Platform Tests and Chrome have it (`getComputedStyle` says `flow-start`). `AlignFlags::FLEX_START` now means flow-start, so layout is unchanged; the words as written are kept as `FLEX_START_KEYWORD` / `FLEX_END_KEYWORD`, specified values only, which compute to them (hand-written `ToComputedValue` for `AlignFlags`, `ContentDistribution`, `SelfAlignment`, `ItemPlacement`, and `JustifyItems`: Stylo's derive copies a non-generic type as it is). css-align 71.3 % to 74.0 %, css-flexbox 81.1 % to 82.1 % (2026-12-05). |
| 0002-counter-style-rules-and-full-counter-range.patch | `@counter-style` rules parsed in Servo too (only Gecko's build did), under the counters switch `layout.css.counters.enabled`; the Stylist already keeps them, layout reads them (patches/servo/0006). And `counter-reset`/`counter-set`/`counter-increment` keep -2147483648: Stylo turned it into -2147483647 because `i32::MIN` marks `reversed()` with no value, which only matters for a reversed counter (Chrome shows -2147483648). |
| 0003-containment-for-servo.patch | `content-visibility` and `contain-intrinsic-size` (and its longhands) for Servo too, under `layout.css.contain.enabled` (only Gecko's build had them); `contain` and `content-visibility` rebuild boxes when they change; `content-visibility` animates discretely (Gecko's own animation code is not in Servo's build); `content-visibility: auto` gives `contain-intrinsic-size` its `auto` in Servo too. |
| 0004-break-and-column-properties-for-servo.patch | `break-before`, `break-after`, `break-inside`, `page-break-*`, `column-fill` and `column-rule` for Servo (only Gecko's build had them), under `layout.css.columns.enabled`; `break-before`/`break-after` gain `column`, `avoid-column`, `avoid-page`, `recto`, `verso` (css-break-3), and `BreakBetween::forces_column_break()`. |
| 0005-orthogonal-flows-in-grid-and-flex.patch | Where a box may have a writing mode orthogonal to its parent's, for Servo: only a grid container and the items of a grid or flex container, which layout handles (patches/servo/0011, and Servo's flex layout); anywhere else a box keeps its parent's writing mode, as Servo's stylesheet made every box but the root and the body do before (block and inline layout do not know orthogonal flows yet). `adjust_for_orthogonal_flows` in style_adjuster.rs. |
| 0006-orthogonal-flows-everywhere-but-tables.patch | 0005 opened orthogonal writing modes only to grid and flex; with patches/servo/0013 block layout lays them out too, so a box keeps its parent's writing mode only inside a table (rows, cells, columns, caption, what a table or row holds directly), and writing modes that are not orthogonal (`sideways-lr` in `vertical-rl`) are always kept. |
| 0007-text-combine-upright-digits-and-table-cells.patch | `text-combine-upright: digits <integer [2,4]>?` (a `calc()` of integers as written; `digits` alone is `digits 2`), serialized `digits N`. And table cells may keep their own writing mode (orthogonal cells, patches/servo/0017); rows, row groups, columns and captions still take the table's. |
| 0008-webkit-scrollbar-pseudo-elements.patch | `::-webkit-scrollbar`, `::-webkit-scrollbar-thumb` and `::-webkit-scrollbar-track` parsed as lazy pseudo-elements in Servo (they never make boxes; layout computes them for the root element to tell an embedder how to draw the viewport's scrollbar, patches/servo/0019), so pages styled for Blink and WebKit keep their scrollbar colours. And `:hover` / `:active` after them: lazy pseudo-element matching takes the rules whose user-action states follow the pseudo-element, and only those, while `stylist::PSEUDO_ELEMENT_USER_ACTION` is set (`MatchingContext::pseudo_element_user_action`); without it such rules never match, as before. |
