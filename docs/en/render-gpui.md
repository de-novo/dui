# GPUI renderer

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> Status: dui 0.4 G3 experimental implementation for the cell-proof column (472 of 4842 cells have official-renderer proof; 4370 remain unsupported) and the shipped GPUI WebAssembly viewer (`dui.sh/demo/`, `dui open`).
>
> Shipped viewer role (decided 2026-12-18; shipped 2026-12-20): this adapter builds the single-threaded GPUI WebAssembly viewer used by `dui.sh/demo/` and `dui open` (and shares `dui-layout` multi-root model painting with `dui desktop` in `apps/desktop`). Release binaries (`DUI_EMBED_GPUI_WASM=1`) embed the GPUI WebAssembly viewer, and the legacy `apps/canvas` viewer has been removed from the repository. Headless GPUI PNG output (spike step 6) remains tracked as a separate follow-up ([#1493](https://github.com/de-novo/dui/issues/1493), [#1494](https://github.com/de-novo/dui/issues/1494), [#1611](https://github.com/de-novo/dui/issues/1611)).
>
> App boundary (decided 2026-12-20, [#1611](https://github.com/de-novo/dui/issues/1611)): this renderer replaces the legacy HTML approximate renderer in `apps/canvas` and the default captured-PNG cards on every interactive surface (`dui open`, `dui desktop`, `dui.sh/demo/`), painting from the versioned source model at `dui-layout` geometry. Only the static `dui.sh` landing and documentation pages (`site/index.html`, `site/ko.html`, `site/zh-CN.html`, `site/architecture.html`, `site/cli.html`, `site/examples.html`) stay HTML. `--capture` PNGs remain optional pixel-verification evidence. See the [roadmap](roadmap.md#gpui-app-boundary).

The GPUI renderer adapter is a standalone Rust crate in [`adapters/render-gpui/`](../../adapters/render-gpui/). It reads a schema v1 source model and draws it with GPUI, Zed's official UI framework. Its single-threaded WebAssembly build is the shipped browser viewer for `dui.sh/demo/` and `dui open`. Separately, the cell-proof harness opens a real on-screen GPUI window on macOS, identifies that process-owned window directly, captures the window with macOS `screencapture`, converts the PNG to sRGB, and checks exact capture-scale pixel assertions. That macOS window-capture harness is not a reimplementation of GPUI painting and is not part of the default `dui` render path.

<a id="pages-and-local-archives"></a>
## Pages and local archives

The [native and web loaders](../../adapters/render-gpui/src/viewer/load.rs) share model selection. Pass a run directory, `graph.json`, `overview.json`, `report.json` or a model to `--map`. On the web, use `?archive=` for one archive or `?manifest=` for a project list. Directory URLs resolve to `graph.json`. With neither option the viewer probes `./archive/runs.json` and falls back to the bundled showcase if the manifest is unavailable.

A screen can name its own model. The loader tries the declared `expandedModel` first, then `expanded-model.json` beside `source-model.json`, then the original source model. A run graph can also put the expanded filename in a screen’s `sourceModel`. The run’s original model remains the fallback if expansion is missing or invalid. The viewer validates the model before using it and passes each complete screen component to `dui-layout`, including fragment roots. On desktop, `dui desktop` (`apps/desktop`) renders `expanded-model.json` using the same shared `dui-layout` multi-root geometry and GPUI painter. Comparison images have no role in this selection.

Pages expands the retained screens once for each card size with `dui expand --all-screens MODEL --width PX --height PX --out FILE --scrollbar overlay`. The command uses the sibling `source-inputs.json` default state. The optional `graph.json` array `viewportModels` associates each exact `width` and `height` with a relative `expandedModel` JSON file. The initial 390×844 model is `expanded-model.json`. The 1440×920 model is `expanded-model-1440x920.json`. The viewer loads both when opening the project. Switching sizes reuses the selected card and inputs offline. A missing size is unrenderable. Archives without the array retain the selection rules above.

Only the demo requests overlay scrollbars. The CLI leaves the setting unspecified by default. Pages requests sandboxed execution with `--execute` for every project, including new projects without a known build kind at both sizes. A page without scripts still runs the document lifecycle. A mapped dialog requires the original button to open it. Modal presentation stays `unverified`. Diagnostics count executed screens, unverified results and static fallbacks separately. Private execution inputs stay outside the archive.

With Node 26, the repository dependencies, a built dui CLI, Chromium and Trunk 0.22.2 installed, run the following from the repository root. Omit `SHOWCASE_PROJECTS` for the full catalog.

```sh
rustup target add wasm32-unknown-unknown
SHOWCASE_PROJECTS=dui-site npm run build:pages-demo
npm run verify:pages-demo
cargo run --manifest-path adapters/render-gpui/Cargo.toml --locked --bin dui-render-gpui -- --map site/demo/archive/workspace
```

Trunk writes the single-threaded application to the ignored `site/demo/` directory with relative asset URLs. The static landing pages (`site/index.html`, `site/ko.html`, `site/zh-CN.html`) display real GPUI captures and link to `./demo/`. The [Pages contract](web-viewer.md#github-pages-demo) describes the exported evidence and controls.

<a id="serve-a-saved-run"></a>
### Serve a saved run

Release builds (`scripts/package-release.mts`, with `DUI_EMBED_GPUI_WASM=1`) embed the GPUI WebAssembly viewer. `apps/canvas` has been removed, so a plain local `cargo build -p dui` without `DUI_EMBED_GPUI_WASM=1` embeds no viewer and never invokes Trunk; `dui open` then serves a bundle found through `DUI_GPUI_WEB_DIR` or the checkout's `adapters/render-gpui/target/web`. To serve the GPUI viewer from a local checkout, build its single-threaded bundle once. From the repository root with the CLI dependencies installed, run the following commands.

```sh
rustup target add wasm32-unknown-unknown
(cd adapters/render-gpui && trunk build --release --locked --cargo-profile release-wasm --public-url ./)
cargo build -p dui --locked
target/debug/dui map adapters/render-gpui/fixtures/workspace --entry App.tsx
DUI_GPUI_WEB_DIR=adapters/render-gpui/target/web target/debug/dui open --no-browser RUN_DIR
```

Replace `RUN_DIR` with the map result’s `output` directory. For a comparison, pass two runs of the same project, newest first. Open the printed URL or run `node adapters/render-gpui/scripts/verify-dui-open.mjs URL` with that URL and Chromium available. Set `DUI_CHROMIUM` to its executable if needed. The check exercises both viewports, the expanded model, screen selection, inspector tabs, review requests and unshared WebAssembly memory. Set `DUI_OPEN_FRAMES` to an existing directory to save the frames.

To package the prebuilt directory in the binary, run `DUI_EMBED_GPUI_WASM=1 cargo build -p dui --locked`. The build reads `adapters/render-gpui/target/web` by default. Set `DUI_GPUI_WEB_DIR` to override it. Relative paths at build time start at the repository root and runtime paths start at the working directory. See [local viewer selection and archive URLs](web-viewer.md#local-viewer).

<a id="deep-links-and-live-comments"></a>
### Deep links and live comments

The web viewer reads these query parameters next to `?manifest=` and `?archive=`:

| Parameter | Effect |
|---|---|
| `?run=<key>` or `?project=<key>` | Opens that project or run. `project` wins when both are present. |
| `?view=compare` | Selects the first screen and opens the `Diff` tab. |
| `?compare=<beforeKey>` | Same as `view=compare`. On `dui open` it also fetches `/api/diff?before=<beforeKey>&after=<activeKey>&pixels=0` and attaches that diff. |

Keys must be letters, digits, `-`, `_` or `.` and at most 128 characters. Other values are ignored. A static host never receives the `/api/diff` request. It keeps the manifest's `diff.json`.

`dui open` marks each saved run that has comments with `"writableComments": true` in `/archive/runs.json`. Static manifests never set this flag. For a writable run, the `Comments` tab shows a native comment box and, when the screen has comments, a resolve and reopen control. The comment box accepts Korean IME input. Enter commits a composition and sends nothing; the next Enter or `Add` sends `POST /api/comments` with `{"op":"add","target":{"kind":"screen","path":<route>}}`. Resolve and reopen send `{"op":"resolve"|"reopen","id":…}`. After each write the viewer reads `/api/comments?run=<key>` again and the inspector updates its count and list. While the tab is visible, it polls `/archive/runs.json` and the active run's comments every 4 seconds. When the list of runs changes, an `Archive updated · Reload` button appears and the status region announces it. Static hosts send no `/api` request, no comment write and no poll.

<a id="viewer-switch-gates"></a>
### Viewer switch gates

Run the gate check from the repository root after building the bundle and the CLI. It needs Chromium; set `DUI_CHROMIUM` if it is outside the default paths.

```sh
(cd adapters/render-gpui && trunk build --release --locked --cargo-profile release-wasm --public-url ./)
cargo build -p dui --locked
node adapters/render-gpui/scripts/verify-gates.mjs
```

The [script](../../adapters/render-gpui/scripts/verify-gates.mjs) runs in a temporary `HOME`. It maps the [Workspace fixture](../../adapters/render-gpui/fixtures/workspace/App.tsx) three times and starts `dui open --no-browser`. It also serves the bundle statically with one exported run, shaped like Pages. Then it drives headless Chromium at 1440×920 and 390×844. Any HTTP status of 400 or more, console error or uncaught exception fails the run. It writes [`gates.json`](../../adapters/render-gpui/evidence/gates.json), [1440×920](../../adapters/render-gpui/evidence/gpui-gates-1440x920.png) and [390×844](../../adapters/render-gpui/evidence/gpui-gates-390x844.png) screenshots, and [a video](../../adapters/render-gpui/evidence/gpui-gates.mp4).

Results recorded 2026-12-20 on arm64 macOS 26.5.2 with Chrome for Testing 161.0.8219.4 at device scale 1, Node 26.15.0 and Trunk 0.22.2. Every check below passed at both viewports.

| Check | Result |
|---|---|
| Keyboard and focus | `/` focuses search. `Escape` clears the filter and returns focus to the map. `ArrowRight` and `ArrowLeft` move the selection. `1`, `3` and `2` switch to Inspect, Comments and Diff. `Tab` reaches search, viewport, theme, field, value and copy. |
| Korean IME in search | CDP composition `ㅅ`, `서`, `서우`, `서울` filters the 40-card City Guide to 5 cards while composing. The field stays focused and keeps `서울`, and no `compositionend` fires before the commit. The commit keeps 5 cards. |
| Korean IME in comments | `주문 확인` is composed and committed. No `POST` is sent during composition. One Enter sends exactly one `POST /api/comments`. |
| Text selection and copy | The selection field shows the source location `App.tsx:66:5`. Copy selects the whole value, and the status region reports `Copied`. |
| Accessibility | `#status` has `role=status` and `aria-live=polite`. No visible control lacks a name. The canvas and map text area have labels. |
| Themes | Light → dark → light. `data-theme` on the root element follows each change. |
| Deep link | On the static host, `?run=workspace&view=compare` opens `/orders` on the Diff tab. On `dui open`, `?compare=<oldest run>` sends the live `/api/diff` request and opens on Diff. |
| Live comments | A comment is added on `/orders`, resolved, and still resolved after a page reload. The comment count goes 1 → 2 at 1440×920 and 2 → 3 at 390×844. |
| Live reload signal | A new `dui map` run shows `Archive updated · Reload` within one poll, and the status region announces it. |
| Static host | 17 requests, no `/api` request, no 404. |
| Layout | Horizontal overflow 0. One canvas. All visible native controls are inside the viewport. |

| Step 4 measurement (this build) | 1440×920 | 390×844 |
|---|---:|---:|
| First frame, 40-card City Guide | 316 ms | 278 ms |
| JS heap used after paint | 1,843,184 | 2,174,128 |
| WASM linear memory (bytes) | 34,472,936 | 31,064,064 |
| WASM memories / shared | 1 / 0 | 1 / 0 |
| `crossOriginIsolated` | false | false |

First frame runs from navigation to the second animation frame after all 40 cards report painted. Each value is from a single run with a fresh profile.

| Initial resources (this build) | Raw bytes | gzip level 9 bytes |
|---|---:|---:|
| WASM (`release-wasm`) | 13,550,970 | 5,457,305 |
| Generated JavaScript | 163,879 | 23,864 |
| DOM bridge | 10,825 | 3,342 |
| HTML | 5,316 | 2,018 |
| Local fallback font | 3,727,996 | 1,797,276 |
| Total | 17,458,986 | 7,283,805 |
| React viewer `apps/canvas`, all 17 built JS, CSS and HTML files | 1,191,967 | 352,727 |

WASM SHA-256 `3a82b4702bfdab7991d6c03bfa9c2b8eeffe29176f74548c42cb31226e480a98`. The React row is a size comparison only. React first-frame time and memory on the same 40-card map were not measured.

On pull requests and `main` pushes, [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml) builds the GPUI WebAssembly bundle and `dui` CLI and runs the 11-script verification suite (`check:viewer`, `check:viewer-renders`, `check:diff`, `check:i18n`, `check:comments`, `check:audit`, `check:transitions`, `check:hot-reload`, `scripts/check-project-hot-reload.mts`, `check:source-inputs`, `check:html-cards`) with `DUI_VIEWER=gpui` and `DUI_GPUI_WEB_DIR`. Headless GPUI PNG output (step 6 of [#1494](https://github.com/de-novo/dui/issues/1494)) remains tracked as a separate follow-up.

## Renderer environment

| Item | Recorded value |
|---|---|
| Renderer | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| Crate version | `gpui 0.3.0` |
| Source revision | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84) |
| SDK / toolchain | Xcode 26.6 (17F113), rustc 1.100.1, cargo 1.100.1 |
| GPU / display | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| Capture viewport inputs | 390×844 and 1440×920 logical pixels |
| Capture backing size | 780×1688 and 2880×1840 pixels at the recorded scale factor |
| Font scale | Fixture input; default 1.0 |

## Current cell result

The complete generated inventory in [`rules/render/gpui.json`](../../rules/render/gpui.json) currently has **4842 cells**. The cell identifiers use the shared Android inventory convention, including `tracks:fr`, `tracks:auto`, `tracks:min-content`, and `tracks:max-content` rather than grouped track keyword cells. [`rules/render/gpui.json`](../../rules/render/gpui.json) currently records **472 supported** and **4370 unsupported** cells.

| Unsupported reason | Count |
|---|---:|
| `no-official-renderer-proof` | 59 |
| `not-implemented` | 4311 |
| **Total unsupported** | **4370** |

Paint transforms come from `dui-layout`, which composes each box's `transform` list around its origin and the parent's perspective into one matrix and exposes it on the box (`BoxNode.transform`); layout geometry never includes a transform. GPUI 0.3 has no subtree transform, so the painter applies it in one of two ways ([`src/transform.rs`](../../adapters/render-gpui/src/transform.rs)). A translation, or a translation with one positive scale for both axes, moves and scales the subtree's coordinates, so every primitive stays a native, sharp GPUI primitive. Any other matrix (rotation, skew, unequal or negative scales, 3D and perspective) maps filled shapes (backgrounds, solid borders with radii, markers) point by point as exact GPU paths, clipped exactly by every convex overflow or rounded clip above them. Images, SVG drawings, gradient tiles, glyph runs, text shadows and blurred box shadows are sprites GPUI cannot turn: [`src/warp_raster.rs`](../../adapters/render-gpui/src/warp_raster.rs) resamples each into a bounded device-resolution image (at most 4096 px per edge and 8 M pixels, 4 premultiplied bilinear samples per pixel) and caches the result. A box whose own transform makes its plane projective (a varying perspective divisor), and that holds no planes of a shared 3D context, is drawn as one layer, as Chrome composites it ([`src/shared/projected_layer.rs`](../../adapters/render-gpui/src/shared/projected_layer.rs)): its subtree is rasterized flat at a whole number of texels per CSS pixel, the nearest whole number to the largest `1 / w²` over the centres of its corner pixels, and that image is sampled once, bilinearly, at each device pixel's centre, with the exact area coverage along its projected outline ([`src/warp_raster/composite.rs`](../../adapters/render-gpui/src/warp_raster/composite.rs)). Both were measured in Chrome. Two cases are not matched yet: Chrome rasterizes boxes wider than tall at a lower scale and taller ones at a higher scale than that rule, and it draws some textured layers under a parent's `perspective` without edge antialiasing, by a condition not yet known. A box whose back face shows with `backFaceVisibility: hidden` is not painted. Stroked paths (dashed and dotted borders, outlines, broken or wavy decorations) are mapped by GPUI's affine path transform with a uniform stroke width, which is exact for translations, rotations and equal scales; under a perspective projection they use the projection's affine map at their center. The analysis reports `transform` when an element with such strokes has any other operation, and the painter reports the stroke as unsupported when it lies under an ancestor's distorting transform. Every painter (box shadows, border images, non-round corner shapes, border and outline bands, CPU filter, mask and blend images, gradient text and text strokes, skip-ink cuts, emphasis marks, inline box fragments and control chrome) goes through the same transform path or reports its case as unsupported; none paints untransformed inside a transformed subtree. Generated boxes (`::before`, `::after`) are ordinary layout boxes, so their own transforms and their host's apply to them. Painted bounds in the exported layout evidence are the transformed border box, as `getBoundingClientRect` reports it.

CSS Motion Path 1 (`offsetPath`, `offsetDistance`, `offsetRotateMode` with `offsetRotateAngle`, `offsetAnchorX/Y`, `offsetPositionX/Y`) is placed by `dui-layout` ([`src/motion.rs`](../../crates/dui-layout/src/motion.rs)) as one more matrix in the transform list: T(point − box position) · R(angle) · T(−anchor), composed between the `transform` list and the individual `translate`, `rotate` and `scale` properties, where the cascade puts an `offset` marker operation. `path()`, `ray()`, the basic shapes and a bare coord-box are measured exactly: lines and circular arcs in closed form, cubic, quadratic and elliptical arcs by 8-point Gauss–Legendre quadrature on 32 intervals. Closed paths wrap the distance, open paths clamp it. `url()` and `shape()` paths, rounded polygons and containing-block corners that are not round stay unresolved with a reason. `transformDepthMode: shared` ([`src/depth.rs`](../../crates/dui-layout/src/depth.rs)) gives each 3D rendering context a back-to-front order of its planes (`BoxNode.transform.depthOrder`), and the painter paints one plane per pass in that order. Two planes that cross inside their overlap are cut along the projected line where they meet, as Chrome draws them: layout gives the root `depthClips`, the page polygon of each pass, and the cut plane is painted once on each side of the line ([`depth/crossing.rs`](../../crates/dui-layout/src/depth/crossing.rs)). Planes that overlap in a cycle, are seen edge-on or reach behind the viewer are reported on the context root and keep tree order. Planes use their own border box; transforms of flattened descendants do not enlarge them. `transform_stacking_context` (dui-layout) says whether a box forms a stacking context because of its transform, perspective, preserve-3d or motion path, and `paint_order::stacking_context` (render-gpui) is the one stacking-context decision the paint order, the CPU group's isolation and its backdrop roots all use.

GPUI 0.3 has no offscreen group, so group effects are drawn only where the result is exact. Colour filters whose every step keeps the unit colour cube (grayscale, invert, `brightness` and `contrast` up to 100%, `saturate` up to 100%) are applied to every colour the subtree paints, which equals filtering the group because such a map is linear on premultiplied colour and never clamps. A box whose only paint is its own background (no content, border, box shadow or outline) is composed on a bounded CPU raster at device resolution: background colour, fill layers with `background-blend-mode`, every filter function in list order, then mask layers by mode and operator. `background-blend-mode` is drawn this way for any box, because background layers blend only with each other. `background-clip: text` paints the background through the glyph coverage of the box's text, and `-webkit-text-stroke` paints a stroke centred on the glyph outlines with round joins. `isolation` changes nothing by itself; it bounds the blend modes inside the box.

Opacity, a filter, a mask, a mask border (`-webkit-mask-box-image`, the only mask border syntax Chromium parses) and a reflection (`-webkit-box-reflect`) on a box with content are drawn as one CPU group when the CPU raster can draw the whole subtree: backgrounds and fill layers, box shadows, solid borders and outlines, glyph coverage, images and SVG, and overflow clips. The subtree is drawn into one bounded raster at `dui-layout` geometry in the painter's order, then the filter, mask, mask border, reflection and opacity apply to it, so overlapping children under group opacity show the group, not each other. A reflection is the group mirrored across the chosen edge and moved by its offset; its mask lies over the unflipped box before the flip, as Chromium draws it. `mix-blend-mode` mixes the element with the group of its nearest stacking context, and `backdrop-filter: blur()` blurs what is painted behind the element up to its backdrop root (Filter Effects 2): when that ancestor is a stacking context or backdrop root, its group is drawn on the CPU; when it is the page, the page is painted as usual and the page group over the opaque canvas colour is drawn again over the area those elements paint. A backdrop blur reads only the backdrop inside the border box and mirrors its edges, so paint beside the box does not bleed in, matching Chromium. The CPU group draws the paint order steps of its group (CSS 2.2 Appendix E), the same steps the GPU painter runs: backgrounds, raised inline boxes with their own lines, z-index order in every stacking context and the clips of each step. A nested box with its own effect, blend or backdrop gets its own raster inside the group. Children of an overflow clip are drawn over a copy of what lies behind them, so blend modes and backdrop filters inside the clip still see their backdrop. Rasters for blurred nested groups and shadows extend past the parent raster by the blur reach, so a blur does not fade at a crop edge. Masks, background images and gradients are evaluated in model pixels at every zoom. Transformed content inside a group is drawn when the transform is a translation or an equal scale; any other transform is reported. When any step of the group cannot be drawn on the CPU (form controls, embedded content, rotated or skewed transforms, text shadows, strokes, decorations, list markers, text overflow ellipses, patterned or multicoloured borders, border images, decorated or wrapped inline boxes with effects), or the group is larger than the raster limit, the GPU path draws the element as before and the element is reported unsupported with the reason; content never disappears. In the viewer the report is kept per card, so a card shows the paint failures of its own groups. Colour emoji inside a colour-filtered subtree are reported, not filtered. A `clipShape` on a box whose subtree the CPU group can draw is applied there with an antialiased edge, as Chrome clips: the group raster is multiplied by the share of each pixel inside every clip area ([`src/shared/clip_coverage.rs`](../../adapters/render-gpui/src/shared/clip_coverage.rs)), and the rounded borders and outlines the CPU group draws take their share of each pixel the same way. Otherwise the clip keeps or drops whole device pixels by their centres.

Boxes are painted in the order of [CSS 2.2 Appendix E](https://drafts.csswg.org/css2/#painting-order), not one box after another. Within a stacking context the order is: the box itself, layered boxes with a negative `zIndex`, block backgrounds, floats, inline content and text, outlines, and then layered boxes by `zIndex`. `zIndex` acts on positioned boxes and on flex and grid items. Fixed and sticky boxes, `opacity` below 1, `isolation: isolate`, `blendMode`, `containment`, filters, masks and clip shapes also form a stacking context. An absolutely positioned box is clipped only by the boxes around its containing block. A `visibility: hidden` box paints nothing, but its visible descendants do. A control without author box styles keeps its native look even though the user-agent sheet gives it a border.

The vector checks draw one inline SVG per value and sample points where the result differs from the drawing without that style, for example the inner contour under each fill rule. The vector composition checks draw a CSS transform around its origin, a referenced end marker, a trimmed outline, a nested `svg` sized by CSS, and a drawing that keeps its shapes beside an element left out and reported. The `textShadow` checks compare solid glyph interiors and clear surroundings with each translated copy in the same capture. They verify signed offsets, colors, layer order and inheritance at zero blur. The `wordSpacing` check compares two lines and requires a 24 px shift only after the space.

`imageSampling: pixelated` and `crisp-edges` resample content images and background images from their nearest pixels, as Chrome draws both: the image is enlarged on the CPU to the device pixels it covers and drawn one to one ([`nearest.rs`](../../adapters/render-gpui/src/nearest.rs)). List marker images are resampled the same way. Border and mask images are still sampled smoothly and reported.

SVG filter primitives work in the colour space of `filterColorSpace`. `auto` is drawn in sRGB, as Chrome draws it; the spec lets a user agent choose ([`svg_style.rs`](../../crates/dui-layout/src/svg_style.rs)). In linear light the light colour of `feDiffuseLighting` and `feSpecularLighting` is converted before it lights the surface (Filter Effects 1 §15.11). The rasterizer would use the sRGB values as linear ones, so the painter hands it the converted colour ([`lighting.rs`](../../adapters/render-gpui/src/shared/lighting.rs)).

`node adapters/render-gpui/scripts/compare-chrome-boxes.mjs` compares geometry with Chrome without drawing anything. It lays out every web renderer cell fixture with `dui-layout`, measures the same model in Chrome through the web renderer, and lists each model whose boxes differ with the side that differs most. Build the helper first with `cargo build --manifest-path adapters/render-gpui/Cargo.toml --bin layout-boxes`. `--filter`, `--dir`, `--width`, `--height` and `--tolerance` select the models, the viewport and the allowed difference. `--line-height` hides differences that come only from font metrics.

`node adapters/render-gpui/scripts/compare-chrome-pictures.mjs` compares the painted result the same way. A small tool of its own, `adapters/render-gpui/tools/draw-models`, paints every model with the real GPU renderer without opening a window; Chrome paints the same models through the web renderer. Each model whose picture differs is listed with the number of differing pixels, where they are, and what the renderer reported for it. Antialiasing does not count: a pixel differs only when its color lies outside the colors next to it in the other picture. The web renderer stands in for the source page here, so a style it does not write cannot be judged by this comparison.

Only a cell whose fixture passes at both 390×844 and 1440×920 is marked `supported`. Passing proof means that the exact window capture has the expected backing dimensions and every assertion sample matches its expected sRGB color with maximum RGB channel difference at most 2. Geometry assertions are probe recipes materialized from the shared `dui-layout` box tree exported by the same fixture run; the fixture supplies declared facts such as node identifiers, colors, text, and non-layout paint inputs. Every asserted straight edge is bracketed exactly at the recorded backing scale factor 2: the last inside backing pixel and the first outside backing pixel are adjacent samples. Curved radius assertions solve the elliptical border-edge equation and compare normal-offset inside and outside samples far enough from the antialiased transition to remain exact.

The current proof coverage is intentionally narrow. It covers exact length and clamp resolution for width, height, width/height min/max constraints, logical row/column padding and margins in the LTR fixture direction, flex gaps, simple flex container alignment/distribution/wrapping/growth, inline-axis `justifyItems` (`start`/`center`/`end`/`stretch`) and `justifySelf` (`auto`/`start`/`center`/`end`/`stretch`) painted at precomputed `dui-layout` geometry (inline-axis `baseline` remains explicitly unsupported, and `--layout-mode legacy` emits fallback markers because GPUI's public `Style` API does not expose `justify_items` or `justify_self`), solid uniform borders, border radii including percentage radii, opacity, line-height-driven text layout, and one sRGB background-color fixture. Border-width and border-color fixtures declare `borderStyle: solid` because those cells test width or color, not absent-style behavior. It does not imply support for shorthand values, intrinsic sizing keywords, RTL writing, grid tracks, transforms, interactions, or motion.

## Layout

| Path | Purpose |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | Standalone crate manifest. It has its own empty `[workspace]` table and lockfile. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | Experimental GPUI model viewer (`--input` single-frame capture mode and `--map` interactive multi-project screen map). |
| [`adapters/render-gpui/src/bin/dui-render-gpui-web.rs`](../../adapters/render-gpui/src/bin/dui-render-gpui-web.rs) | Single-threaded GPUI WebAssembly viewer entry point supporting `?manifest=` (`projects.json` / `runs.json`), `?archive=` (`graph.json` / `overview.json` / `source-model.json`), [deep links](#deep-links-and-live-comments) (`?run=`, `?project=`, `?view=compare`, `?compare=`), and the built-in multi-project showcase. |
| [`adapters/render-gpui/src/viewer/`](../../adapters/render-gpui/src/viewer/) | Shared GPUI interactive viewer (desktop + WASM): multi-project switcher, declared state/slot/overlay switching, Inspector tabs (`Inspect` / `Diff` / `Comments`), camera/filter/search, and canvas painting from `dui-layout`. |
| [`adapters/render-gpui/scripts/verify-gates.mjs`](../../adapters/render-gpui/scripts/verify-gates.mjs) | Explicit [viewer switch gate](#viewer-switch-gates) check: static and `dui open` hosts, both viewports, keyboard, Korean IME, selection, accessibility, themes, deep links, live comments and the reload signal. |
| [`adapters/render-gpui/evidence/map-viewer.md`](../../adapters/render-gpui/evidence/map-viewer.md) | WebAssembly + native interactive map viewer verification, showcase evidence, and measurements (WebGPU & WebGL2 at 1440×920 and 390×844). |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | Canonical fixture validator using `dui-core` parsing and validation. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | Schema v1 smoke fixture used by the capture harness. |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | Generated per-cell source-model fixtures and capture assertions. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | Generates the canonical cell inventory from the merged schema by probing the canonical `dui-core` style validator. |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | Regenerates the per-cell fixtures and assertions. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | Regenerates `rules/render/gpui.json` from the inventory and proof report. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | Validates the column against `rules/render/schema.json` and checks for missing, duplicate, or extra cells. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | Validates source models with `dui-core` and archive metadata with the GPUI viewer parsers. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. It requires a built fixture binary and Screen Recording permission. |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | CoreGraphics window-list probe used to identify the process-owned on-screen GPUI window. |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | Re-runs one cell proof at both required viewport sizes. |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | Runs all generated cell proofs and writes `target/cell-proof/report.json`. |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | Materializes compact probe recipes against shared-layout evidence before pixel checking. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | Pixel assertion runner for captured PNGs: exact dimensions and RGB samples/regions with channel tolerance ≤ 2 by default. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | The GPUI platform column: renderer environment plus all cell results as JSON data. |

## Commands

```sh
# Regenerate the per-cell fixtures and assertions.
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
node adapters/render-gpui/scripts/check-fixtures.mjs

# Run every generated proof. Adjust concurrency down on a busy machine.
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs

# Re-run one cell proof exactly.
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# For a filtered run, keep existing results for cells outside the filter.
node adapters/render-gpui/scripts/run-cell-proof.mjs --filter style.textShadow=
node adapters/render-gpui/scripts/generate-column.mjs --merge
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

Proof output files are build artifacts under `adapters/render-gpui/target/` and are intentionally not committed. The committed fixtures, assertions, check commands, and column entries are the repeatable proof inputs.

## Shared layout mode

Since the shared-layout rollout ([layout](layout.md) §10) the viewer computes geometry with `dui-layout` instead of its own Taffy tree. Text is measured with GPUI's own text system, so the fonts used for measuring and painting agree. The binary paints every box and `textLines` fragment at its exact shared-layout coordinates in one canvas pass — no re-layout, re-wrapping or re-alignment — and writes `--bounds-out` directly from the box tree. The exported evidence includes resolved border/padding edges and node-relative text fragments so proof probes are materialized from the same geometry the renderer paints. CSS-styled controls paint as CSS boxes; native-looking chrome is limited to controls with no author box styling and a non-`none` `appearance`. The readiness line reports `layoutMode` (`shared` or `legacy`) and a `glyphCoverage` object counting missing `.notdef` glyphs across fixed Hangul, CJK and emoji probes plus all measured and painted runs. `--layout-mode legacy` keeps the pre-rollout path for before/after evidence, and the renderer falls back to it with a stderr warning when shared layout fails. Placeholder strips export no geometry box, matching the legacy recorder and the web oracle.

`dui-layout` change in this rollout (additive, minimal): placeholder nodes are modeled as the canonical height-fixed single-line strip renderers actually paint (`nowrap`, one 12px line box plus the 4px vertical insets — 16px total), because the canonical strip's content is absolutely positioned and never wraps.

## Known implementation gaps

- GPUI has a Taffy-backed subset of flexbox and grid layout, but it is not a browser CSS engine. Many CSS-like values in the source model have no direct GPUI API and require exact adapter-level implementation before they can be considered.
- Percentage border widths are unsupported because CSS Backgrounds 3 gives `<line-width>` no percentage base and the source model does not define one separately.
- `fontSize` and `color` glyph cells remain unproven because deterministic glyph-pixel samples require a shared font contract. Line-height geometry proofs do not fill that gap.
- General paint-order transforms, table display modes, fixed/sticky positioning, backdrop blur, dot-pattern backgrounds, box-shadow parsing, independent line spacing, optical font sizing, interaction conditions, and motion playback are not proven.
- Borders and outlines are drawn per side in every CSS line style, with the joins and radii of the shared painter. Box shadows draw outer and `inset` layers with spread and corner radii. A shadow with rounded, elliptical or shaped corners, blurred or not, and an inset shadow with a rounded hole are drawn from a CPU mask: the Gaussian blur of the antialiased shape, as Chrome draws it ([`src/shared/box_shadow.rs`](../../adapters/render-gpui/src/shared/box_shadow.rs)); square blurred shadows keep GPUI's own. As measured in Chrome, an outer shadow is cut away only where the box covers whole pixels, so it stays whole under the box's antialiased edge, and an inset shadow reaches every pixel the padding box touches, under the border's antialiased inner edge. `cornerTopLeftShape` and the other corner shapes bend the background, border, clip and shadows as superellipses. Logical corner shapes reach the painter as the physical corners they name.
- Dashed and dotted lines are fitted to each side from corner to corner, along the curve of a rounded corner: dashes twice the line width with the gaps closest to one width, and round dots one width across with one on every corner. A `double` line narrower than three device pixels is solid, and a wider one gives each line whole device pixels. Black three-dimensional lines keep black as the shadow. Neighbouring sides with the same bands are one path, so no seam shows. A CSS blur radius is two standard deviations of the Gaussian. A `scoop` corner is an exact quarter circle. Under a border, the inner edge of a concave corner is the same curve, still anchored at the outer corner. Each of its radii grows by the width of the side the curve meets along it, and the padding box cuts it, as Chrome draws. An outline grows a convex corner's radii by its distance from the box. Around a concave corner it keeps the radius box, and its outer edge is the box's curve moved out by that distance: the curve stays anchored at the box's own corner and meets each side in a straight step, as Chrome draws. Border images draw every visible tile and scale with the card; a width or outset in a font-relative or container unit and an image that does not decode are reported, and the border styles are drawn instead. The progress bar is half the box high, centred, with round ends, and attribute values given as strings are numbers.
- Native control chrome draws the progress and meter value in `accentColor` and their track in `controlTrackColor`; `auto` keeps the chrome colours. `controlThumbColor` stays unsupported because the chrome draws no thumb, and `controlSize` because control sizes are platform-defined. Gap decorations (`columnDivider*`, `rowDivider*`, `dividerOverlap`) are drawn on the gaps `dui-layout` exports, centred and just above the container's border, rows over columns unless `dividerOverlap` is `column-over-row`. Only the subset every CSS Gaps 1 draft agrees on is drawn: grid containers, `break: none`, `visibility: all`, zero insets, and `solid`, `dashed`, `dotted` or `double` lines. The rest stays unsupported with its reason: flex and multi-column gaps have no layout geometry yet; the drafts differ on where `normal` and `intersection` break at spanning items, on what `normal`, `around` and `between` hide, and on the names and percentage bases of the insets; and none says which side's shading a three-dimensional decoration takes. These cells are not proven in a window yet.
- Content images apply their Exif orientation for `imageOrientation: from-image` (also background and border images), ignore it for `none`, and turn and mirror their pixels for the other values; layout still sizes the box from the model's intrinsic size. `contentTintColor` recolors raster and SVG asset images with the Porter-Duff formula of its `contentTintMode` (`source-in` by default), and `contentMirroring: rtl` mirrors them in a right-to-left element. `imageSampling: pixelated` and `crisp-edges` stay unsupported only for border and mask images, which are sampled smoothly on the CPU. A list marker image is placed by `dui-layout`: a picture keeps its intrinsic size, and a gradient is a square of half the first font's ascent. Its bottom edge sits on the baseline, 7px from the item's text, and the painter draws it as a fill layer's image. An empty table cell with `emptyCells: hide` in the separated-borders model draws no background or border. A box that can be resized (`resizeHandle` other than `none`, and `overflow` other than `visible`) draws the grip Chrome draws in its end corner. `shadowBlurStyle` draws each outer shadow from its blurred and its sharp shape: `solid` fills the shape, `outer` leaves it empty and `inner` keeps only the inside; an inset shadow with a style other than `normal` is reported. `surfaceMaterial`, `surfaceMaterialTint`, `contentVibrancy`, `grainTexture`, `materialUnion`, `surfaceLighting` and `shaderEffect` draw nothing at their initial values and are reported otherwise, since the platforms do not publish their look as formulas and a custom shader is a program the model does not carry. `elevation` draws the published Material scale, kept as data with its sources in `elevation.rs`. The six levels are the Material 3 elevation tokens (0, 1, 3, 6, 8 and 12 dp). Each level has Material Web's key shadow in `elevationSpotColor` at 30% and its ambient shadow in `elevationAmbientColor` at 15%, under the box's own shadows; the web renderer writes the same shadows. A height between two levels has no published shadow and is reported. `boxDecorationBreak: clone` stays unsupported: it needs layout to give every line fragment its own borders and padding.
- Font-relative, line-relative and container units in painted properties (shadows, outlines, radii, tile sizes, SVG strokes) use the lengths `dui-layout` resolved for the element, when the caller builds the paint context with `SharedLayout::paint_context`. A missing shadow, outline or stroke color is `currentcolor`.
- An SVG image is drawn as an image of the size CSS Images 3 gives it: its own `width` and `height`, else its `viewBox` ratio, else the area it fills. Inline SVG drawings take inherited and `currentcolor` values from the model, not from attributes. A CSS transform on a shape inside an SVG drawing is reported and not drawn.
- Logical margins and padding are currently proven only in the LTR fixture direction. RTL correctness remains unsupported until separately implemented and proven.
- Grid track lists, `minmax`, intrinsic sizing keywords, most keyword values, token inheritance/unresolved behavior, state-dependent `when` conditions, roles, layers, and motion remain unsupported unless their individual cell entries say otherwise.
