# Visible selective SVG cards

Issue #358 measured edit-to-SVG replacement on the two-screen fixture in `experiments/renderer-geometry/reload.mjs`. Its comments record medians around 19 ms on macOS and say display scanout was outside that measurement. Nothing in that fixture observes the two SVG cards in a browser. This directory adds that observation without changing the original script or any product source.

`reload-visible.mjs` is the browserless copy. It never starts Chrome. `verify.mjs` is the only opt-in verifier. It serves one loopback page, `/cards.html`, and inserts the SVG strings the pipeline just produced. It does not open a product route.

## Pinned setup

One headless Chrome process, one page, viewport 780×844, device scale 1, light scheme, reduced motion. Alpha is the left 390×844 card and Beta is the right card. The sample is the compositor-surface row at y=12, the middle of the 24 px rectangle. Both cards start at width 80. Two warmup edits (Alpha 81, Beta 81) are excluded. The timed series is 21 alternating edits: Alpha 82, Beta 82, Alpha 83, …, Alpha 92.

| Input | Value |
|---|---|
| Host | Boat `bx_b2433yv3`, small, Linux 6.8.0-117-generic x86_64 |
| Node | v24.22.1 |
| Chrome | 151.0.7922.108, headless, loopback DevTools only |
| GPU | SwiftShader via ANGLE. `gpu_compositing` enabled. `direct_rendering_display_compositor` disabled. No hardware Vulkan |
| Checkout | `06e2298dab57d99defbcca76c6ad6fdb7cd65361` |
| `dui` sha256 | `a24ba49b2bfa7175b8eece1c65c12d71a0b74c7d89c04c0946c5ed3d36a95859` |
| `renderer-geometry` sha256 | `7e89a8959a96ef2b98be893f8e03109ba86584250a1420ad2f34a6e4861c0801` |
| Oracle | exact black `[0,0,0,255]` through the width, exact white after it |

The fixture texts for `reload.mjs`, `src/main.rs`, both Cargo files, and `crates/dui/src/main.rs` matched this worktree byte for byte. The VM checkout itself is not this worktree’s HEAD.

## Result

21 / 21 timed edits updated one card. The other card’s SVG text stayed byte-identical, and its pixel-row hash stayed equal to the pre-edit row. Every timed capture matched on the first screenshot. 101 checks passed and 0 failed. 74 of those checks are pixel decisions: setup, both baseline repeats, three negative windows, 23 changed-card matches, 23 other-card matches, 21 preimage rejections, and the full-frame agreement. The other 27 checks are DOM attributes and card boxes.

Nearest rank, n=21. The clock starts when `writeFileSync` returns.

| Stage | Median ms | p95 ms |
|---|---:|---:|
| SVG replacement | 3.13 | 3.90 |
| rAF readiness | 13.34 | 14.12 |
| Screenshot acquisition | 49.52 | 50.99 |
| Physical display scanout | not measured | not measured |

The page clock from SVG insertion to the `requestAnimationFrame` callback has median 8.40 ms and p95 9.10 ms. That interval excludes extraction. A separate browserless run of the same 21 edits on these binaries, with no Chrome, had replacement median 2.57 ms and p95 3.18 ms. It is not pooled into the table above.

## Raw timed latencies

Milliseconds from write return. Full precision is in [evidence/samples.json](evidence/samples.json).

| # | Screen | Width | Other width | Replacement | rAF | Page rAF | Screenshot | Captures |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 0 | Alpha | 82 | 81 | 3.20 | 14.10 | 9.10 | 67.32 | 1 |
| 1 | Beta | 82 | 82 | 3.46 | 13.17 | 6.90 | 48.62 | 1 |
| 2 | Alpha | 83 | 82 | 3.26 | 13.35 | 8.40 | 49.47 | 1 |
| 3 | Beta | 83 | 83 | 2.90 | 13.40 | 9.00 | 50.07 | 1 |
| 4 | Alpha | 84 | 83 | 3.05 | 12.82 | 8.40 | 49.28 | 1 |
| 5 | Beta | 84 | 84 | 2.86 | 13.39 | 8.80 | 49.98 | 1 |
| 6 | Alpha | 85 | 84 | 3.15 | 12.76 | 8.20 | 49.39 | 1 |
| 7 | Beta | 85 | 85 | 2.92 | 13.64 | 8.70 | 50.30 | 1 |
| 8 | Alpha | 86 | 85 | 2.97 | 12.63 | 8.10 | 49.66 | 1 |
| 9 | Beta | 86 | 86 | 3.49 | 12.68 | 7.50 | 48.70 | 1 |
| 10 | Alpha | 87 | 86 | 4.33 | 13.67 | 7.30 | 49.52 | 1 |
| 11 | Beta | 87 | 87 | 3.13 | 13.94 | 8.80 | 49.48 | 1 |
| 12 | Alpha | 88 | 87 | 3.90 | 13.34 | 8.10 | 49.87 | 1 |
| 13 | Beta | 88 | 88 | 2.92 | 13.08 | 9.00 | 50.16 | 1 |
| 14 | Alpha | 89 | 88 | 2.94 | 13.21 | 8.60 | 49.45 | 1 |
| 15 | Beta | 89 | 89 | 2.86 | 14.13 | 9.00 | 49.01 | 1 |
| 16 | Alpha | 90 | 89 | 3.24 | 14.12 | 9.40 | 50.99 | 1 |
| 17 | Beta | 90 | 90 | 2.97 | 13.74 | 8.30 | 49.48 | 1 |
| 18 | Alpha | 91 | 90 | 3.41 | 12.87 | 8.00 | 50.09 | 1 |
| 19 | Beta | 91 | 91 | 3.12 | 12.87 | 7.70 | 49.86 | 1 |
| 20 | Alpha | 92 | 91 | 3.35 | 12.59 | 7.40 | 49.24 | 1 |

## Cause

| Stage | What the median contains | What it leaves out |
|---|---|---|
| Replacement | Directory watch (median 0.07 ms), a `dui model` process (median 1.86 ms), and a `renderer-geometry` process (median 0.99 ms). The model process is the larger of those two. Each screen’s dependency set is only its own `.tsx` and `.css`, so one CSS write redraws one card. | DOM insertion, rAF, the compositor surface, display scanout, and the write syscall |
| rAF readiness | Replacement, the CDP call that parses the exact SVG into that card, and one animation-frame callback. The page-clock wait after insertion is about 8.40 ms of the 13.34 ms. | A compositor frame timestamp and display scanout. rAF runs before paint |
| Screenshot acquisition | The stages above, then one `Page.captureScreenshot` with `fromSurface: true`. All 21 edits matched on capture 1 of a back-to-back poll whose deadline was 2000 ms. The stamp is when the PNG had been received and decoded. Warm captures cost about 36 ms, which is most of the 49.52 ms. The matching pixels had reached the surface by this stamp. The capture does not establish when they first appeared | A viz BeginFrame time. Physical display scanout. The poll bound was not used as a wait for a stale frame, because the first capture already matched |
| Physical display scanout | Not measured | Headless Chrome on this VM has no display controller. SwiftShader composed the surface. `visibilityCallbackCallCount` was 0 |

## Controls

Cold and warm baseline repeats took two screenshots with no write. Both pairs matched. An unrelated `notes.txt` write, cold and again after warmup, produced no dependency event. Three surface screenshots in each window kept both row hashes. The same was true for rewriting Alpha’s CSS with the width it already had, 92, after the timed series. Every timed preimage rejected the new width, so a stale card does not satisfy the oracle. The full 780×844 surface at y=12 matched the last strip.

The stability windows were aimed at 0, 500, and 2000 ms after write return. The decoded stamps were about 32–49 ms, 532–535 ms, and 2015–2042 ms. The first sample is one capture later than the write. A change between samples could be missed.

[Filmstrip](evidence/filmstrip.png) is 780×22. Row 0 is the post-warmup frame, Alpha 81 and Beta 81. Each later row is one timed match. The edited card’s black run grows by one pixel and the other run stays. [Final surface](evidence/final.png) is Alpha 92 and Beta 91.

## Limitations

- These latencies are not the macOS debug edit-to-SVG figures on issue #358. That comment used Node 22, a debug `dui`, consecutive Alpha edits, and a clock that included the write. This run uses a release binary, alternating screens, and starts after the write returns.
- Screenshot acquisition is an upper bound on surface readiness, not the time the compositor produced the frame and not scanout. No BeginFrame or presentation timestamp was collected.
- The compositor is SwiftShader. The distro Chrome launcher added `--use-angle=swiftshader` and `--ozone-platform=headless`. This process did not pass `--disable-gpu`. A hardware GPU or a physical display can differ, including antialiasing. The exact black/white oracle passed here and would fail if the edge pixel were gray.
- The negative windows are three samples, not a continuous framebuffer recording.
- Invalidation is still one screen per changed file. Shared dependencies, renames, and burst coalescing were not tested.
- One pinned session, 21 timed edits. The browserless replacement run is a separate process.
- The verifier is external measurement tooling. The default script does not start a browser.

Run the browserless check with `node reload-visible.mjs DUI [RENDERER]`. Run the verifier only with `node verify.mjs DUI RENDERER EVIDENCE_DIR`.

The VM resume was `--no-env --ttl 1800` with `nextStartDollars` 0 and included hours at 294.54 of 555.56. Inbound stayed boat-only and `url` stayed null. Stop `stop_b6c715899aa4eb5b` completed unforced at `2026-11-30T01:34:36.176Z`. Snapshot status completed, verified at `2026-11-30T01:34:36.108Z`. The host record is [evidence/host.json](evidence/host.json).
