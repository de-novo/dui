# Interactive GPUI map

This opt-in viewer uses the same GPUI view on native and WebAssembly. The embedded [City Guide fixture](../fixtures/map.rs) generates a deterministic schema-v1 source model with 40 screens, 32 links and one pass choice per screen. It needs no application server, external fonts, snapshots or images. The existing [single-frame evidence](render-evidence.md) describes the earlier spike.

## Run

From `adapters/render-gpui` run the following commands for the web viewer.

```sh
trunk build --release --locked --cargo-profile release-wasm
python3 -m http.server 8080 --bind 127.0.0.1 --directory target/web
```

Open `http://127.0.0.1:8080/` for the demo. To load a different map, pass a URL-encoded `?archive=...` pointing to a schema-v1 `source-model.json` with screens and component roots. The browser must be able to fetch the JSON under its normal origin rules. A fetch or validation failure appears in the viewer. No demo is substituted on error. To test with the earlier one-screen fixture, copy `fixtures/basic.json` into `target/web/` and open `/?archive=basic.json`.

On desktop use `cargo run --locked --bin dui-render-gpui -- --map` and optionally append the JSON path. The native `--input` capture mode remains separate.

## Controls

- Drag, touch-pan or Shift-scroll to move. Wheel or pinch to zoom around the pointer. The toolbar and `+` / `-` zoom around the view center. Fit and `0` return to the overview.
- Click a box to inspect it. Arrows and Tab / Shift-Tab move among matching screens. Escape closes details and restores the previous camera.
- Find or `/` starts a keyboard filter on screen name or route. Enter keeps the filter and Escape clears it.
- The dimension control or `v` changes the layout viewport. The theme button or `t` changes the color scheme. Both rebuild layout with the selected environment.
- A slot button cycles a declared boolean or enum. The `s` key cycles the first choice. Direct scalar text bindings use the selected value. The viewer does not evaluate application code, expand arbitrary branches, or synthesize undeclared values.

## Scope

The archive input is the versioned source model, not an entire saved-run directory. Use concrete model trees for paint. Links use the core's screen ownership and explicit screen targets. Unknown destinations do not create arrows. The inspector reports the selected box in model coordinates, its source, computed values, box diagnostics and screen-level adapter issues. This remains an approximate renderer with the [existing paint limitations](../../../docs/en/render-gpui.md#known-implementation-gaps). Web fonts are limited to embedded Roboto. Search uses keyboard events and requires a keyboard on touch devices.

## Repeat the browser checks

Set `DUI_CHROMIUM` to a local Chrome executable if it is outside the default paths. The explicit capture script starts a temporary loopback Python server and headless Chrome.

```sh
node scripts/capture-web.mjs --width 1440 --height 920 --interact
node scripts/capture-web.mjs --width 390 --height 844 --interact
node scripts/capture-web.mjs --width 1440 --height 920 --webgl2 --interact
node scripts/capture-web.mjs --width 390 --height 844 --webgl2 --interact
```

## Measurements

Measured 2026-12-20 on arm64 macOS 26.5.2, Chrome for Testing 161.0.8219.4, device scale 1, Python 3.14.6, rustc 1.100.1, Trunk 0.22.2, wasm-bindgen 0.2.130 and wasm-opt version_131. Each row is a single local run with a fresh Chrome profile. First frame is a presentation estimate from navigation through the second animation-frame callback after the GPUI map paint callback signals readiness. Memory is a post-paint sample of CDP JS heap used and the exported WASM linear memory capacity in bytes. Neither measures total process or GPU memory.

| Backend | Viewport | First frame | JS heap | WASM memory | Capture |
|---|---|---:|---:|---:|---|
| WebGPU | [1440×920](map-1440x920.json) | 257.2 ms | 1,801,040 | 29,949,952 | [PNG](map-1440x920.png) |
| WebGPU | [390×844](map-390x844.json) | 228.4 ms | 1,800,884 | 27,000,832 | [PNG](map-390x844.png) |
| WebGL2 | [1440×920](map-webgl2-1440x920.json) | 423.7 ms | 2,377,072 | 31,064,064 | [PNG](map-webgl2-1440x920.png) |
| WebGL2 | [390×844](map-webgl2-390x844.json) | 348.5 ms | 2,376,316 | 28,770,304 | [PNG](map-webgl2-390x844.png) |

All four runs reported `ready=true`, 40 cards painted, 32 links, one canvas and no console errors or uncaught exceptions. All 16 interaction assertions in each JSON report passed. Each card reports the unproven document root font size, which uses the existing 16 px fallback. No cards were unrenderable. WebGL2 logged the expected fallback and subpixel antialiasing warnings. A separate Chrome pass fetched the earlier one-screen fixture through `?archive=%2Fbasic.json` at both sizes and rejected a document missing `schemaVersion`.

[Desktop inspector](map-inspect-1440x920.png) · [Mobile inspector](map-inspect-390x844.png) · [Interaction recording at both sizes](map-controls.mp4)

| Trunk output | Raw bytes | gzip level 9 bytes |
|---|---:|---:|
| WASM | 12,265,402 | 4,977,256 |
| JavaScript | 159,663 | 23,511 |
| HTML | 1,151 | 670 |
| Total | 12,426,216 | 5,001,437 |

WASM SHA-256 `386d866cd61ca524b9b61a552a353f950c86fe46772a155485d1ba7458a6e94a`. A wasmparser 0.245.1 scan found one unshared 32-bit memory with 75 initial pages and zero atomic operators among 3,803,843 operators. The generated glue retains the previous Atomics.notify and Atomics.store shims and contains no worker or SharedArrayBuffer references. All four runs reported `crossOriginIsolated=false` with neither COOP nor COEP response headers.
