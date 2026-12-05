# PR 704 GTK control-appearance evidence

Part of #702. These runs compare the legacy GTK constraint-layout path (`gtk before`) with the shared-layout path (`gtk after`) after the control-appearance change. `dui layout-boxes` computes the `dui-layout` tree with the Pango measurer, and `gtk_capture.py --layout-tree` paints widgets at those boxes.

The measurements were produced on Boat VM `bx_8e6f95gz` with GTK/Xvfb at renderer source head `3537acc7aba7ba28758d6d59856257b7ca96ee45`. The VM font environment is the same fontconfig approximation used for the PR 689 geometry evidence: Apple system/San Francisco, Menlo, Apple SD Gothic Neo and Pretendard inputs, plus aliases for `-apple-system`/`BlinkMacSystemFont`. Font binaries are environment inputs and are not committed. Pango measurement disables hint metrics and preserves fractional CSS-pixel advances.

The real Obora inputs are the proven 27-element bag-object expanded models used for the shared-layout evidence, not freshly regenerated extractor output. Their SHA-256 hashes are `ca535aa84bc6f38ecac4b7828ef5110afed9a4eee3d801b02a67a3c9126f30f3` (390×844) and `d437140c9bc6906a92531b1f776eadc0bddc375259d10fd81cb671246d20038f` (1440×920). Using the same expanded input before and after isolates this renderer change from unrelated extraction drift.

## Control-appearance rule under test

GTK uses a native control only for `appearance: auto`, or the compatible `button`, `textfield` or `menulist` keyword, when no winning author box styling is present. Winning author background/fill, padding, border or radius styling, and `appearance: none`, select the neutral CSS-box path. The CSS-box path paints one box for the control and keeps the control's accessible role, label, sensitivity and focusability. Text painted inside that control receives text paint properties only, not a second copy of the control's background, border or padding.

The screenshots include the evidence harness's diagnostic orange bounds and node badges. The auto fixture intentionally keeps platform chrome: its render-web/GTK visual treatment is not expected to be pixel-identical, although their element boxes must match. The styled fixtures are expected to paint the same neutral CSS box shape without an additional native inner pill.

## Real models: GTK vs Chrome oracle

`within 2px` requires x, y, width and height all to be within 2px. `before` is the legacy GTK path on the same expanded model; `after` is shared-layout mode with this branch.

| model | viewport | before | after | render-web vs Chrome | evidence |
|---|---:|---:|---:|---:|---|
| Obora login (`mock:LoginPage.bag-object`) | 390×844 | 4/25 = 16.0% | **25/25 = 100.0%** | 22/25 = 88.0% | [side-by-side](real/obora-login-390/side-by-side.png) |
| Obora login (`mock:LoginPage.bag-object`) | 1440×920 | 0/25 = 0.0% | **25/25 = 100.0%** | 22/25 = 88.0% | [side-by-side](real/obora-login-1440/side-by-side.png) |

Both widths preserve the PR 689 geometry result at **25/25 within 2px** after the control-appearance change. The before/after PNGs also show the issue-702 paint change: the legacy native path draws an inner pill/frame inside the styled Google and verification buttons, while the shared after path paints one rounded CSS box for each control. Direct shared-GTK/render-web comparisons are included as `gtk-after-vs-web.json` and remain diagnostic because render-web itself is 22/25 within 2px of Chrome in this font/environment pair.

Each real directory contains the web render, legacy GTK render, shared GTK render, exported bounds, precomputed layout boxes, machine comparisons and unresolved/unrenderable reports.

## Synthetic expanded-model fixtures

The strict node-inventory comparison against render-web passes for all ten pre-existing schema-catchup fixture/viewport cases and all four new control-appearance fixtures. All compared nodes are within 2px and the web/GTK id sets are identical.

| fixture | result | matched |
|---|---:|---:|
| `layered-fills-390` | pass | 1/1 |
| `layered-fills-1440` | pass | 1/1 |
| `long-text-wrap-390` | pass | 1/1 |
| `maxwidth-form-controls-390` | pass | 5/5 |
| `placeholder-dark-390` | pass | 2/2 |
| `placeholder-light-390` | pass | 2/2 |
| `secondary-alignment-390` | pass | 7/7 |
| `svg-elements-390` | pass | 5/5 |
| `svg-elements-1440` | pass | 5/5 |
| `unresolved-cascade-marker-390` | pass | 3/3 |
| `control-appearance-button-auto-390` | pass | 2/2 |
| `control-appearance-button-styled-390` | pass | 2/2 |
| `control-appearance-input-styled-390` | pass | 2/2 |
| `control-appearance-select-styled-390` | pass | 3/3 |

The new fixtures are:

- `control-appearance-button-auto-390`: unstyled `appearance: auto` button, so GTK keeps native button chrome;
- `control-appearance-button-styled-390`: author-styled button, so GTK paints the CSS box with no native inner frame;
- `control-appearance-input-styled-390`: author-styled input, so GTK paints the CSS box while keeping text-box semantics;
- `control-appearance-select-styled-390`: author-styled select, so GTK paints the CSS box while keeping combo-box semantics.

The fixture JSON files in `adapters/render-gtk/fixtures/schema-catchup` are schema-v1-shaped expanded-model fixtures. Legacy pre-existing fixtures were copied to scratch and mechanically schema-migrated only for the CLI layout run (`fixture` style syntax to `class`, required locations/component metadata/files array, and the current fill-layer length shape). No semantic style, text, node id, size or viewport value changed. GTK and render-web consumed the same migrated copy.

## Machine summaries

- Root machine summary: [summary.json](summary.json)
- Synthetic fixture summary: [synthetic/summary.json](synthetic/summary.json)
- 390×844 real comparison: [gtk-after-vs-chrome.json](real/obora-login-390/gtk-after-vs-chrome.json)
- 1440×920 real comparison: [gtk-after-vs-chrome.json](real/obora-login-1440/gtk-after-vs-chrome.json)

## Checks

- `xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py` on the Boat VM: pass, 15/15.
- Python compile check for `adapters/render-gtk/tools/gtk_expanded.py` and `adapters/render-gtk/tools/check_expanded.py`: pass.
- Source-model schema validation of all four new control-appearance fixtures: pass.
- `npm run lint`: pass.
- `npm run format:check`: pass.
- `npm run test:compare-geometry`: pass, 5/5.
