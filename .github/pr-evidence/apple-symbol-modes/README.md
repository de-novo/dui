# macOS symbol rendering modes

[Host facts](facts.jsonl) · [Full measurements](scores.tsv) · [Isolated findings](proofs.json) · [Frame index](visuals/frames.tsv)

These are offscreen comparisons on Apple M5 Pro, macOS 26.5 (25F71), Xcode 26.6 (17F113), SDK 26.5. The three findings cover natural-size SwiftUI symbols on macOS. The host runs only in the comparison tools. The shared verdict ledger, its existing blocks, the matrix and the shipped renderer are unchanged by this evidence.

## Source and controls

[host.swift](host.swift) calls the public SwiftUICore **View** modifier on a framed image. The SDK interface declares an optional mode and writes it to the environment. The outer frame sets the parent mode. The child either omits the modifier, passes nil or selects a mode explicitly. The frame uses the alignment width and image height from AppKit at 100 pt regular medium. SwiftUI ImageRenderer supplies every reference pixel. AppKit supplies the separate template-image probe.

[model.mts](model.mts) passes the recorded parent and child facts separately through the existing [converter](../../../scripts/platforms/convert.mjs) and its Rust WebAssembly tool. It uses the SDK dimensions for a centered box, the recorded symbol name or original template bitmap for content and white for the canvas. No target style is assigned by the harness. This exercises the recorded input path, without testing extraction from arbitrary Swift source.

| Child argument | Model declaration | Parent exposed by omission | Visible pairs |
| --- | --- | --- | ---: |
| nil | symbolRenderingMode=automatic | hierarchical | 8/8 |
| .monochrome | symbolRenderingMode=monochrome | hierarchical | 8/8 |
| .hierarchical | symbolRenderingMode=hierarchical | monochrome | 8/8 |

Each row covers person.2.fill in rose and square.stack.3d.up.fill in blue, at 390×844 and 1440×920 points, each at 1× and 2×. These symbols select a monochrome appearance automatically. Only the nil call against a hierarchical parent earns automatic credit. A reset under monochrome and the two repetitions of the parent mode have zero visible effect and earn no credit. All 72 child removals across the run restore the independently converted omission byte for byte, retaining the parent or prior tint assignment.

All 64 natural-size SDK/GPUI pairs have zero marks at the platform comparison's 24-level one-pixel neighborhood limit. They are **not byte-identical**. At identical coordinates, 956–2,224 pixels differ by more than two RGB levels, with peak errors of 60–197 around edges. The largest solid square exceeding two levels is 2 physical pixels on a side. [The Rust comparison](../../../tools/check/examples/apple-proofs/pictures.rs) rejects any such square at least four points wide, any nonopaque pixel, a missing box or an open report. Override and omission must visibly differ in both pictures, with over eight shared marked pixels covering at least 85% of the larger change mask. The measured intersection ranges from 1,614 to 9,882 pixels.

[The second run](repeat.tsv) reproduced every GPUI hash, every control hash and all 24 effects. Two of 112 SwiftUI/AppKit hashes changed. Only one count moved, by one pixel in the over-two-level column. [Replay](repeat.mts) requires identical GPUI and control hashes and compares any new SDK raster directly against the archived SDK PNG. At most eight pixels may differ by over two levels, with no channel more than 24 levels away. The fresh SDK/GPUI pairs independently pass the same comparison and omission checks as the original run.

## Limits retained

- All 16 SwiftUI resizable comparisons fail. The model here has no equivalent resizing declaration. The drawing occupies a different region even before the reset, so these are separate geometry negatives.
- All eight effective AppKit tint resets fail. Setting NSImageView.contentTintColor to nil after tinting a template converts to contentTintColor=none. AppKit applies its standard template treatment (#7f7f7f in the interior), while GPUI shows the black bitmap. Setting nil on an untouched view has no visible effect. The generic RGBA converter can accept a currentcolor string, but NSImageView takes an optional NSColor. No recorded public SDK call binds the tint to a foreground. Neither tint value earns credit.
- No iOS finding follows from these captures. The isolated host writes only its own proposal. It never rewrites shared verdicts or any required series.

## Replay

Check all required source rows, scores, omissions and negatives in both recorded runs with `bash .github/pr-evidence/apple-symbol-modes/replay.sh --check-records`. This check uses Rust. Run `cargo test --locked -p dui-check --example apple-proofs` for the regression cases.

For a fresh capture use the pinned SDK with Node 26, Rust 1.100.1, the wasm32-unknown-unknown target, FFmpeg and ffprobe. In the repository root run the following under the machine's build guard.

```sh
npm run build:native-map
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --bin draw-models
proof=.github/pr-evidence/apple-symbol-modes
bash "$proof/replay.sh"
```

The optional first argument selects a prebuilt draw-models binary. The optional second argument is a new TSV path for the fresh measurements. The replay regenerates the SDK records and all 184 GPUI drawings before checking the proposal and archived media. For a media-only verification run `node "$proof/visuals.mts"`.

Each 14-second lossless RGB clip alternates unscaled SDK and GPUI frames at four frames per second. Every frame has its original PNG and decoded RGBA digest in the index. The two samples occupy seven seconds each, in order of hierarchical parent, monochrome parent, resizing and template tint.

| Logical size | 1× | 2× |
| --- | --- | --- |
| 390×844 | [Clip](visuals/390x844/1x.mp4) | [Clip](visuals/390x844/2x.mp4) · [SDK](visuals/390x844/sdk/hierarchical-390-2-0-reset.png) · [GPUI](visuals/390x844/gpui/hierarchical-390-2-0-reset.png) |
| 1440×920 | [Clip](visuals/1440x920/1x.mp4) | [Clip](visuals/1440x920/2x.mp4) · [SDK](visuals/1440x920/sdk/monochrome-1440-2-1-hierarchical.png) · [GPUI](visuals/1440x920/gpui/monochrome-1440-2-1-hierarchical.png) |
