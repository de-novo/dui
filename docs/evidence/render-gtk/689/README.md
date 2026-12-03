# PR 689 GTK shared-layout evidence

Part of #684. These runs compare the legacy GTK constraint-layout path (`gtk main`) with the new explicit shared-layout path (`gtk shared`): `dui layout-boxes` computes a `dui-layout` tree with the Pango measurer, and `gtk_capture.py --layout-tree` paints widgets at those boxes.

The measurements were produced on Boat VM `bx_peqxrqyh` with GTK/Xvfb. To match the macOS Chrome oracle's font environment, the VM user fontconfig installation contained the Apple system/San Francisco and Apple SD Gothic Neo fonts already present on the macOS host, plus aliases for `-apple-system`/`BlinkMacSystemFont`. Font binaries are environment inputs and are not committed. Pango measurement disabled hint metrics and rounded glyph positions so CSS-pixel fractional advances survived.

## Real models: GTK vs Chrome oracle

`within 2px` requires x, y, width and height all to be within 2px. `before` is the legacy GTK path on the same expanded model; `after` is shared-layout mode.

| model | viewport | before | after | render-web vs Chrome | evidence |
|---|---:|---:|---:|---:|---|
| Obora login (`mock:LoginPage.bag-object`) | 390×844 | 4/25 = 16.0% | **25/25 = 100.0%** | 23/25 = 92.0% | [side-by-side](real/obora-login-390/side-by-side.png) |
| Obora login (`mock:LoginPage.bag-object`) | 1440×920 | 0/25 = 0.0% | **25/25 = 100.0%** | 23/25 = 92.0% | [side-by-side](real/obora-login-1440/side-by-side.png) |
| dui site `index.html#document` | 1440×920 | 0/187 = 0.0% | 2/187 = 1.1% (4/187 within 4px) | 22/187 = 11.8% | [side-by-side](real/site-index-1440/side-by-side.png) |

Each real directory contains the web render, legacy GTK render, shared GTK render, exported bounds, precomputed layout boxes, machine comparisons and unresolved/unrenderable reports.

Obora therefore exceeds the phase target of at least 90% within 2px at both widths. The direct shared-GTK/render-web comparison is also included as `gtk-after-vs-web.json`. It is diagnostic rather than a pass gate: render-web itself differs from Chrome mainly in the absolutely positioned SVG icon (`svg` node 38 and `path` node 39), while shared GTK matches the Chrome oracle for those nodes. Shared GTK additionally exports invisible zero-size `option` nodes for consistency with the web node inventory.

## Site root causes

The site comparison is evidence, not a pass gate. The dominant remaining root causes in `real/site-index-1440/gtk-after-vs-chrome.json` are:

1. block text leaves such as headings shrink to measured content width instead of participating in a complete CSS inline/block formatting context (for example `h2` nodes 127, 215, 433 and 496);
2. that width and line-box error propagates into document height and y positions (`main` node 55 is 784.8px too tall), so most descendants are classified as inherited drift;
3. browser UA details for unstyled controls and the incomplete inline formatting context remain outside the current narrow shared-layout implementation;
4. the expanded site model still has many unresolved or unrenderable paint declarations (108 unresolved and 203 unrenderable report entries), although the largest geometry errors above remain measurable independently of paint.

## Synthetic expanded-model fixtures

The strict node-inventory comparison against render-web passes for every schema-catchup fixture. All compared nodes are within 2px and the web/GTK id sets are identical.

| fixture | result | matched |
|---|---:|---:|
| `layered-fills-1440` | pass | 1/1 |
| `layered-fills-390` | pass | 1/1 |
| `long-text-wrap-390` | pass | 1/1 |
| `maxwidth-form-controls-390` | pass | 5/5 |
| `placeholder-dark-390` | pass | 2/2 |
| `placeholder-light-390` | pass | 2/2 |
| `secondary-alignment-390` | pass | 7/7 |
| `svg-elements-1440` | pass | 5/5 |
| `svg-elements-390` | pass | 5/5 |
| `unresolved-cascade-marker-390` | pass | 3/3 |

The fixture JSON files in `adapters/render-gtk/fixtures/schema-catchup` predate strict schema-v1 requirements. For the CLI layout run only, they were copied to scratch and mechanically schema-migrated (`fixture` style syntax to `class`, required locations/component metadata/files array, and the current fill-layer length shape). No semantic style, text, node id, size or viewport value changed. GTK and render-web consumed the same migrated copy.

## Checks

- `cargo test -q -p dui-layout`: pass, 2 tests.
- `cargo test -q -p dui-layout -p dui` on the Boat VM: pass.
- `cargo clippy -q -p dui-layout -p dui --all-targets`: exit 0; the output contains pre-existing warnings outside the touched files.
- `xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py`: pass, 14/14.
- Python compile check for `gtk_capture.py`, `gtk_expanded.py`, and `pango_measurer.py`: pass.
- `npm run lint`: pass.
- `npm run format:check`: pass.
- `node scripts/check-crate-deps.mts`: pass.
- `npm run test:compare-geometry`: pass.
- `python3 adapters/render-gtk/tools/check.py`: reaches validation and then fails before rendering with the pre-existing column inventory mismatch `missing 10, extra 0`. This branch does not change the schema, validator, fixtures, or `rules/render/gtk.json`; the mismatch is reproducible from the main-branch inventory inputs and is left for a separate column-maintenance change.
