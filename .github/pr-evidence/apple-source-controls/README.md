# Apple source controls

These are macOS model and renderer comparisons. They do not add native input rules, host verdicts, or iOS credit. The [inventory](inventory.tsv) lists every direct write for the five properties in [the registry](../../../rules/input/native.v1.json) at `f25d4a34dff7978c296b8562c63dc2ede3947357`. No registered Apple input emits any of the five requested keywords.

## What can be compared

The [reference host](reference.swift) records the application binding before handing the resolved value to the SDK. AppKit and QuartzCore take concrete colors. A getter or a pair of equal colors alone cannot reconstruct a binding. The [model controls](source.mts) require the saved binding, its arguments and the surrounding values. This tests an explicit model relationship at the drawing boundary. A production reader would need independent evidence of the relationship in the application.

| Model value | Independent SDK operation | Before | After |
|---|---|---:|---:|
| `repeatedCopyColor=inherit` | The child assigns its enclosing CAReplicatorLayer's instanceColor. Both multipliers affect the copies. | 24/24 | 24/24 |
| `symbolSecondaryColor=currentcolor` | The application passes its primary ink to the second slot of an NSImage palette. | 12/24 | 24/24 |
| `symbolTertiaryColor=currentcolor` | The same reference goes in the third slot only. | 12/24 | 24/24 |

Each row covers two parent inks, two viewport sizes (390×844 and 1440×920), two backing scales (1× and 2×), and three independent SDK drawings. Off leaves the inner layer untouched or retains the surrounding palette. Bound reads the parent or first palette entry. Literal substitutes a contrasting color. The [draw step](draw.mts) additionally removes just the bound declaration from each of the 24 bound models and draws again. It checks both the tree and the pixels against off. The smallest bound effect changes 2,859 visible pixels.

The [72 SDK records](facts.jsonl) include the actual frames, colors and settings. The [original rows](before.tsv) and [new rows](after.tsv) retain every control and both RGBA hashes. The [comparison](compare.mts) checks the whole window, all reported boxes and empty diagnostics. The report retains one box per ID, so the tile box describes the final copy. The pixel comparison includes all three. An omission must change the same set of pixels, show more than eight visible changes on both sides under the ordinary 24-level neighborhood test, and restore the off drawing byte for byte. Alpha must match, the largest RGB error must be at most two levels, and no neighborhood differences are allowed. The final pictures match exactly.

## Findings and limits

- At 2× the renderer asked AppKit to fit a symbol to twice the point size on a 1× bitmap. All 24 high-density palette comparisons failed, including off and literal, even though the neighborhood metric alone found zero differences. Keeping the logical extent on the bitmap and drawing at that extent fixes the rasterization. The cache distinguishes equal pixel counts at different point sizes. Every 1× picture and every replicated layer stayed byte-identical.
- The independent [SwiftUI experiment](foreground.swift) compares `.foreground` in a palette slot with using the primary ink explicitly and with omitting the override. [All eight comparisons](foreground.tsv) differ between `.foreground` and the primary ink. The columns count different pixels between the named pictures. On [three further runs](foreground-repeat.tsv) the final off comparison changed by 12 pixels, from 11,925 to 11,913. The difference between the two explicit styles remained 11,913 pixels in that row. Both recordings reject the mapping. This SwiftUI spelling remains unproven. The AppKit results cannot stand in for it.
- `overlongLineAlign=start` is the initial CSS behavior. The registered NSControl and UIKit line-break cases write only `left` or `aligned`. The SDK's clipping mode offers no separate start-edge override. A left-to-right sample agreeing with the initial position would not distinguish those choices.
- `surfaceMaterialSystem=auto` is the model's initial Mac appearance. NSVisualEffectView's material and activity do not select between iPhone and Mac systems. The explicit material-system writes in this inventory are all `ios`. There is no independent native reset in this host. Both initial-value cases remain unsupported.

## Full-window evidence

Each [capture](visuals) uses the original pixel grid. The SDK PNGs encode fresh RGBA output from the reference host. The GPUI PNGs come directly from draw-models at [the parent](https://github.com/de-novo/dui/commit/f25d4a34dff7978c296b8562c63dc2ede3947357) and [the scale fix](https://github.com/de-novo/dui/commit/b6bb646932b27046281b375a91c5b21cfd215b91). All three sources retain the 72 rows, including the replicated layers and the 1× controls. There is no resizing, cropping or overlay.

| Logical viewport | 2× comparison | 1× control | All PNGs |
|---|---|---|---|
| 390×844 | [780×1688](visuals/390x844/2x.mp4) | [390×844](visuals/390x844/1x.mp4) | [SDK](visuals/390x844/sdk) · [Before](visuals/390x844/before) · [After](visuals/390x844/after) |
| 1440×920 | [2880×1840](visuals/1440x920/2x.mp4) | [1440×920](visuals/1440x920/1x.mp4) | [SDK](visuals/1440x920/sdk) · [Before](visuals/1440x920/before) · [After](visuals/1440x920/after) |

Each 12-second lossless RGB clip alternates the historical frame and the fixed frame for half a second each. Seconds 0–2 show the secondary slot off, bound, and literal. Seconds 3–5 show the tertiary slot in the same order. Seconds 6–11 repeat both slots with the second ink. [Frame identities](visuals/frames.tsv) give the zero-based frame, start time, source PNG, SDK digest and decoded RGBA digest. The PNG stem is the exact row ID in both measurement tables. The 24 differing frames are the historical 2× palette rows. All 1× frames, all fixed frames and all copy controls match the SDK byte for byte.

## Replay

Measured without a window on macOS 26.5 (25F71), Apple M5 Pro, Xcode 26.6 (17F113), macOS SDK 26.5. The native references use CARenderer on Metal for the nested layers, NSImage on a bitmap for the palette, and ImageRenderer for the separate SwiftUI probe. The archive retains only full-window evidence and measurements. The operating system supplies the symbols at render time.

From the repository root with Node 26 and Rust 1.100.1, pass a newly built binary to the replay. It regenerates both SDK probes, verifies the inputs, tests missing facts, validates the models through draw-models, and checks the measured rows.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models
bash .github/pr-evidence/apple-source-controls/replay.sh adapters/render-gpui/target/debug/draw-models
```

To verify the saved PNGs and decode every clip, run the first command below with Node 26, FFmpeg and ffprobe. For a fresh comparison, build the same draw-models target separately at each linked revision, using distinct target directories. Pass those binaries in chronological order to the second command. This replay requires the macOS SDK and FFmpeg with libx264rgb. It checks both full measurement tables, including the original failed assertion, then reconstructs the clips in temporary storage and checks every frame against the archive.

```sh
node .github/pr-evidence/apple-source-controls/visuals.mts
bash .github/pr-evidence/apple-source-controls/replay-visuals.sh "$BEFORE" "$AFTER"
```
