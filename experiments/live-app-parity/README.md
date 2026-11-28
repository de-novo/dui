# Real-route and native-stack parity

Four public routes were loaded anonymously in Chrome on Boat Linux x86_64. The original page screenshot and visible light-DOM rectangles form the reference. Both widths use DPR 1. The Obora case is the public login screen. Organization data and authenticated screens were outside this run.

1. After capturing the reference, transform readable stylesheets with Lightning CSS 1.33.0. Keep other sheets in place. Match selectors against the serialized DOM with Rust selectors 0.41 via scraper 0.29. When a rule's static match set differs from the live browser, constrain its matches. Chrome resolves cascade, inheritance and computed style. Pseudo-elements are outside the selector guard. Record the style-only screenshot before Taffy layout.
2. Feed computed/typed CSS and text advances obtained from the document's actual font context (Canvas measureText) to the existing fractional Taffy 0.16 adapter. Record the platform faces Chrome used in the first 50 heading, paragraph, link, label and button nodes after stylesheet processing. Reference rectangles are reserved for scoring.
3. Draw Taffy's rectangles, backgrounds and direct text in a shadow root. Chrome supplies final text rasterization. The current adapter maps flex and block and only part of their sizing/spacing properties. It lacks general inline and grid formatting, relative asset URL rebasing, transforms, independent nested scrolling, SVG/image paint, and recursive shadow-root projection. Source extraction and routing are bypassed. The browser-assisted pipeline is an explicit experiment for identifying drawing limits.

A box passes when its x, y, width and height are all within 1 CSS pixel. Pixel mismatch counts the fraction of the full viewport where any channel differs by more than 20. White background and page area affect that denominator. A screen passes at up to 1% mismatched pixels. The same full-frame threshold is used for native surfaces, with an additional foreground-ink metric for text. Web and native geometry denominators differ; native foreground bounds are measured in the two images.

| Anonymous web route | 390 px boxes ≤1 px | 1440 px boxes ≤1 px | Full-frame pixel mismatch 390 / 1440 | Style-only mismatch 390 / 1440 |
|---|---:|---:|---:|---:|
| shadcn-admin /403 | 1/10 | 1/10 | 7.31% / 1.82% | 7.79% / 1.94% |
| dui.sh / | 0/34 | 0/37 | 29.21% / 19.49% | 0.09% / 0.02% |
| dui.sh /demo/ | 2/86 | 8/495 | 13.17% / 3.50% | 0.06% / 0.07% |
| Obora /login | 1/26 | 1/26 | 7.53% / 1.90% | 5.21% / 2.00% |

**0/8 web screens passed.** The style-only control on the dui.sh homepage was close before layout and paint; whole-screen error then increased by over 19 percentage points at both widths. On shadcn-admin and Obora, stylesheet/selector processing alone already exceeded the pixel threshold. These controls localize losses to stages, without assigning all downstream errors to Taffy. Layout errors can move pixels closer to the reference by chance. The demo's shadow-root contents are visible to screenshot scoring even where light-DOM box sampling cannot reach them.

## Native stacks

The same nested settings stack (title, two-label row, wrapping paragraph) ran on both platforms. SwiftUI used the iOS 26.5 simulator's ImageRenderer on an M1 Pro. Compose ran on a Boat Linux x86_64 KVM Android API 35 AOSP emulator at 160 dpi, font scale 1. Both comparison windows used actual GPUI on macOS 26.5.2 at Retina 2×, captured at logical resolution. For Android the GPUI renderer loaded the API 35 device's own Roboto file (SHA-256 9ca9debb09459bf4e3e7f826f5cd0f35f253902b85684921fce2ba3f28dd0f50). The Android UI hierarchy was checked for the four fixture labels before scoring. The native fixture is intentionally smaller than the live web routes.

| Native reference | Full-frame difference 390 / 1440 | Foreground ink difference 390 / 1440 | Largest ink-edge error 390 / 1440 | GPUI source save to observed window, median / p95 at 390 ; at 1440 |
|---|---|---|---|---|
| SwiftUI | 1.85% / 0.48% | 93.40% / 93.38% | 13 / 13 px | 220 / 234 ms ; 334 / 352 ms |
| Compose | 1.81% / 0.47% | 92.61% / 92.68% | 2 / 2 px | 219 / 241 ms ; 339 / 344 ms |

Two of four native images passed the full-viewport 1% cutoff, both on the larger white canvas; zero of four passed the 1% ink cutoff. A single full-frame threshold rewards empty backgrounds. Keep box and foreground scores alongside it. All 32 text edits were observed. Latency includes macOS window sampling and is an upper bound on first visibility.

The API 35 activity initially crashed while hiding system bars before its decor view existed. The measured APK adds one getDecorView() call before getInsetsController(); no composable was changed. A separate API 37 x86_64 emulator stayed offline in the attempted run. For source reproduction, access window.decorView immediately before the window.insetsController line in the research copy of Stack.kt and rebuild the fixture. The measurement used this equivalent invocation in the fixture bytecode, then realigned and locally re-signed the research APK.

## Reproduction

Use Boat Linux x86_64, Google Chrome 151.0.7922.108, rustc 1.97.1, Node and Python/Pillow. The URLs are live deployments. The JSON records the effective URL, title, readable stylesheet digest, platform faces, selector counts and raw pixel counts. Captures include consent-free public page state as served at measurement time. For both views, the full reference, style-only and Taffy images are in the respective ZIP.

```sh
cargo build --release --locked
cargo build --release --locked --manifest-path rust-selectors/Cargo.toml
npm ci
node web.mjs 390 && python3 score.py 390
node web.mjs 1440 && python3 score.py 1440
```

For the native stacks use the adjacent gpui-native experiment to capture the four actual GPUI windows and the iOS ImageRenderer surfaces. The model projector extracts literal text and supplies the known stack scaffold. Native layout uses Taffy and cosmic-text/Swash, while SwiftUI and Compose provide the reference. Web CSS selectors are specific to the web run. Use native.py with the native stage directory after capturing the Android framebuffer and validating all four labels. The native and web workloads are distinct; no cross-machine latency comparison is made. No production dependency change is proposed.
