# phai-css-style: notice

**phai-css-style** is Phai's copy of **Stylo**, the CSS style engine of the Servo project, with
Phai's changes. It is not written by Phai: it is Servo's (and Mozilla's) work, under the
Mozilla Public License 2.0, and stays so. Every file keeps its own licence header; the full
MPL 2.0 text is in `LICENSE` (copied from Servo's own `LICENSE`).

## Where it comes from

- Repository: https://github.com/servo/stylo
- Commit: `9ff55800b10ca9ba9174b81b175a53bf7cf50369` (the revision Servo's `Cargo.lock` names; taken
  from the local cargo cache on 2026-12-04, nothing downloaded for this copy)
- Left out of the copy: `.github/` (Stylo's own CI) and `.cargo-ok` (a cargo cache marker). Every
  other file is as it is at that commit, plus the changes below.

## Licences inside

| Crate (folder) | Package | Licence |
|---|---|---|
| style | `stylo` (lib `style`) | MPL-2.0 |
| selectors | `selectors` | MPL-2.0 |
| style_derive | `stylo_derive` | MPL-2.0 |
| style_traits | `stylo_traits` | MPL-2.0 |
| stylo_atoms | `stylo_atoms` | MPL-2.0 |
| stylo_dom | `stylo_dom` | MPL-2.0 |
| stylo_static_prefs | `stylo_static_prefs` | MPL-2.0 |
| to_shmem, to_shmem_derive | `to_shmem`, `to_shmem_derive` | MPL-2.0 |
| servo_arc | `servo_arc` | MIT OR Apache-2.0 (`servo_arc/LICENSE-*`) |
| malloc_size_of | `stylo_malloc_size_of` | MIT OR Apache-2.0 (`malloc_size_of/LICENSE-*`) |

`style/properties/vendored_python/` holds the Mako and toml Python wheels Stylo's build script uses
to write the property code (both MIT, as Stylo ships them).

## The package names stay Stylo's

The folder is `crates/phai-css-style`, but the Cargo packages keep Stylo's names (`stylo`,
`selectors`...) and the library stays `style`. Cargo's `[patch]` replaces a dependency only with a
package of the same name (tried 2026-12-06: a patch renamed with `package = "..."` is reported
"not used in the crate graph"), and Servo asks for `stylo` from Stylo's git repository; keeping the
names lets Servo build on it with no line of Servo changed. Phai Browser's `Cargo.toml` points
`[patch."https://github.com/servo/stylo"]` here.

## Phai's changes

Made in Phai Browser (2026-12-04 onward), each kept as a patch in `patches/stylo/` of the
phai-browser repository (the record, and what is offered back to Stylo). From 0009 on, a change
is made here directly and committed; a patch for Stylo is written from the commit's diff when it
is offered back.

| Patch | What |
|---|---|
| 0001 flow-start-flow-end | CSS Box Alignment's `flow-start` / `flow-end`; `flex-start` / `flex-end` compute to them (css-align-3). |
| 0002 counter-style-rules-and-full-counter-range | `@counter-style` rules parsed in Servo's build too; counters keep -2147483648. |
| 0003 containment-for-servo | `content-visibility`, `contain-intrinsic-size` for Servo; `contain` and `content-visibility` rebuild boxes. |
| 0004 break-and-column-properties-for-servo | `break-*`, `page-break-*`, `column-fill`, `column-rule` for Servo; `column`, `avoid-column`, `recto`, `verso`. |
| 0005 orthogonal-flows-in-grid-and-flex | Orthogonal writing modes kept for grid containers and grid/flex items. |
| 0006 orthogonal-flows-everywhere-but-tables | Orthogonal writing modes kept everywhere but inside tables. |
| 0007 text-combine-upright-digits-and-table-cells | `text-combine-upright: digits <integer>`; table cells keep their own writing mode. |
| 0008 webkit-scrollbar-pseudo-elements | `::-webkit-scrollbar`, `-thumb`, `-track` as lazy pseudo-elements, with `:hover` / `:active` after them. |
| 0009 display-mode | The `display-mode` media feature for Servo (W3C Web App Manifest), from the preference `dom.manifest.display-mode` (Phai Browser's installed apps; 2026-12-12). |
| (Cargo.toml) | `style/Cargo.toml`'s description says it is phai-css-style; nothing else in the manifests changed. |

`patches/stylo/README.md` in phai-browser says each change in full.
