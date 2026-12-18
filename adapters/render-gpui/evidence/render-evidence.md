# GPUI 0.3 render evidence

Environment: macOS on `aarch64-apple-darwin`, stable Rust 1.100.1, Node 22.22.0, Google Chrome 158.0.8127.108. The web artifacts were built with Trunk 0.22.2, wasm-bindgen 0.2.130 and wasm-opt `version_131`.

## Fixture captures

`fixtures/basic.json` was drawn at both required logical viewports. Desktop captures use the existing real-window `scripts/capture.mjs`/macOS `screencapture` path; no GPUI 0.3 headless PNG path was used. Their PNG pixel dimensions are doubled by the Retina backing scale, while the GPUI window logical viewport is the requested size. Web captures use headless Chrome at device scale factor 1.

| surface | logical viewport | PNG pixels | file |
|---|---:|---:|---|
| desktop | 390×844 | 780×1688 | `desktop-390x844.png` |
| desktop | 1440×920 | 2880×1840 | `desktop-1440x920.png` |
| web | 390×844 | 390×844 | `web-390x844.png` |
| web | 1440×920 | 1440×920 | `web-1440x920.png` |

Web readiness state at both viewports: `ready=true`, `renderer=gpui`, `layoutMode=shared`, `unresolved=2`, `unrenderable=0`. The two unresolved entries are the fixture's unproven root font size and color-scheme fallbacks, also present in the desktop render reports. Glyph coverage was 8 missing of 23 measured glyphs; all 8 are the Korean/CJK/emoji font-coverage probes (`probeMissing=8`), because the wasm demo embeds only Roboto. The basic fixture's visible ASCII text rendered.

## Web backend and isolation

Chrome selected **WebGPU**, not WebGL2: the console line was `Browser graphics initialized successfully with BrowserWebGpu`, and `navigator.gpu` was true. The page was served by `python3 -m http.server`; the response had no `Cross-Origin-Opener-Policy` or `Cross-Origin-Embedder-Policy` header, and `window.crossOriginIsolated` was false. One document-owned canvas was created.

## Bundle sizes

Final optimized web output in `target/web`:

| artifact | bytes | gzip bytes |
|---|---:|---:|
| `dui-render-gpui-web-8c00454849ed5045_bg.wasm` | 11,141,702 | 4,652,213 |
| `dui-render-gpui-web-f820071642e8db5.js` | 157,402 | not recorded |

The wasm SHA-256 is `15e7e204b3c35f695677b368a62b5e213207b2ce5acf4a523542a4f06c55a321`. A plain release build before the committed `release-wasm` profile was 17,099,784 raw bytes / 6,706,336 gzip bytes; `opt-level=z`, fat LTO and one codegen unit reduced the final artifact to the size above.

## Build times

Measured on this machine with warm crates.io sources but cold Cargo target output:

- Desktop/native: `CARGO_TARGET_DIR=target/evidence-native-build cargo build --locked` finished the dev profile in 38.90 seconds; wall time 38.96 seconds (`user` 177.07, `sys` 22.97). The temporary target directory was removed after measuring.
- Web: `trunk build --release --locked --cargo-profile release-wasm` finished the cargo profile in 1 minute 48 seconds; total Trunk/script time including wasm-bindgen and wasm-opt was 116.55 seconds.
