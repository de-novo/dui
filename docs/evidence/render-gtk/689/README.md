# PR 689 GTK shared-layout evidence

Part of #684. These runs compare the legacy GTK constraint-layout path (`gtk main`) with the explicit shared-layout path (`gtk shared`): `dui layout-boxes` computes a `dui-layout` tree with the Pango measurer, and `gtk_capture.py --layout-tree` paints widgets at those boxes.

The measurements were produced on Boat VM `bx_yrdque7d` with GTK/Xvfb at code head `3426dfdb7db167d9c7103aeefdb3ea6a53c5d75a`. To approximate the macOS Chrome oracle's font environment, the VM user fontconfig installation contained Apple system/San Francisco, Menlo, Apple SD Gothic Neo and Pretendard font inputs, plus aliases for `-apple-system`/`BlinkMacSystemFont`. Font binaries are environment inputs and are not committed. Pango measurement disables hint metrics and preserves fractional CSS-pixel advances.

## Real models: GTK vs Chrome oracle

`within 2px` requires x, y, width and height all to be within 2px. `before` is the legacy GTK path on the same expanded model; `after` is shared-layout mode.

| model | viewport | before | after | render-web vs Chrome | evidence |
|---|---:|---:|---:|---:|---|
| Obora login (`mock:LoginPage.bag-object`) | 390×844 | 4/25 = 16.0% | **25/25 = 100.0%** | 23/25 = 92.0% | [side-by-side](real/obora-login-390/side-by-side.png) |
| Obora login (`mock:LoginPage.bag-object`) | 1440×920 | 0/25 = 0.0% | **25/25 = 100.0%** | 23/25 = 92.0% | [side-by-side](real/obora-login-1440/side-by-side.png) |
| dui site `index.html#document` | 1440×920 | 0/187 = 0.0% | 8/187 = 4.3% (11/187 within 4px) | 22/187 = 11.8% | [side-by-side](real/site-index-1440/side-by-side.png) |

Each real directory contains the web render, legacy GTK render, shared GTK render, exported bounds, precomputed layout boxes, machine comparisons and unresolved/unrenderable reports.

Obora exceeds the phase target of at least 90% within 2px at both widths. The direct shared-GTK/render-web comparison is included as `gtk-after-vs-web.json`. It is diagnostic rather than a pass gate: render-web itself differs from Chrome mainly in the absolutely positioned SVG icon (`svg` node 38 and `path` node 39), while shared GTK matches the Chrome oracle for those nodes. Shared GTK additionally exports invisible zero-size `option` nodes for consistency with the web node inventory.

## Site root causes

The site comparison is evidence, not a pass gate. The dominant remaining root causes in `real/site-index-1440/gtk-after-vs-chrome.json` are:

1. block text leaves such as headings shrink to measured content width instead of participating in a complete CSS inline/block formatting context (for example `h2` nodes 127, 215, 433 and 496);
2. width and line-box error propagates into document height and y positions (`main` node 55 is 784.8px too tall), so most descendants are classified as inherited drift;
3. browser UA details for unstyled controls and the incomplete inline formatting context remain outside the current narrow shared-layout implementation;
4. the expanded site model still has unresolved or unrenderable paint declarations (108 unresolved and 203 unrenderable report entries), although the largest geometry errors above remain measurable independently of paint.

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

The SVG fixture is a direct regression check for the shared-layout integration: the shared layout retains the SVG child boxes while applying the SVG root's intrinsic dimensions, and `gtk_capture.py` then derives circle/path/line paint bounds in the SVG coordinate system. Both widths match render-web exactly.

## Checks

- `cargo test -p dui-layout -p dui`: pass.
- `cargo clippy -p dui-layout -p dui --all-targets`: pass without new warnings in the touched files.
- `cargo fmt --check`: pass.
- `node scripts/check-crate-deps.mts`: pass.
- `npm run lint`: pass.
- `npm run format:check`: pass.
- `npm run test:compare-geometry`: pass.
- Spike font-measurer gate on macOS: pass for all ten page/width pairs, including Obora 25/25 within 2px at both 390×844 and 1440×920 and no renderer-missing nodes.
- `xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py` on the Boat VM: pass, 14/14.
- `python3 adapters/render-gtk/tools/check.py --no-render` reaches validation and then fails before rendering with the pre-existing column inventory mismatch `missing 16, extra 0`. The same command and failure were reproduced on `main`; this branch does not change the schema, validator, fixtures, or `rules/render/gtk.json`, so the inventory mismatch is left for a separate column-maintenance change.
