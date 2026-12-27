# Logical scroll insets, whitespace and legacy line clamping

The Rust converter now expands both axes of `scroll-margin` and `scroll-padding` into logical start and end longhands. The existing writing-mode pass decides which physical declarations compete. Splitting in the ordinary simple-style table failed its invariant because the targets have no fixed physical property. The final implementation uses the cascade's axis expander and keeps that check unchanged.

The [compiled CSS cases](../../../crates/dui-expand/tests/cascade/logical_inputs.tsv) also show three existing conditional conversions that the [fact generator](../../../crates/dui-expand/examples/support_facts.rs) missed. It used initial-value expansion and immediate property lookup, both of which precede the following steps.

- `white-space-collapse` and `text-wrap-mode` compete with `white-space` separately. Only their final pair determines `whiteSpace`. The mode written by the already linked `text-wrap` shorthand contributes as well. The converter now handles substituted longhands and canonicalizes representable two-part shorthand values in either order. Unsupported combinations keep their evidence and cannot leave a stale resolved keyword.
- `-webkit-line-clamp` supplies `maxLines` and `blockEllipsis` only when the legacy box and its other inputs justify the composition. A standalone substituted positive count now works. Orientation is a prerequisite. It is excluded from the input total. An unproven block axis or unclipped overflow still cannot establish a resolved line limit.

At base `b6ca6b8da` the Web matrix links 610 of 733 Chrome names. Regeneration links 617 and leaves 116 gaps. The seven added names use existing model vocabulary. The trace has [11 distinct destination properties](winners.tsv) and [18 existing property/value IDs](values.tsv) across the winning and control declarations. Each pair of physical scroll sides is recorded with its actual source range. These are exercised IDs, with no change to renderer verdicts or model schema.

## Evidence

The [Rust tests](../../../crates/dui-expand/tests/cascade/logical_inputs.rs) parse compiled sheets at `styles/app.css` through the public expansion path. They check the declared winner, exact source slice, deletion, replacement and restoration. Separate tests cover inheritance, initial and unset, invalid literals and substitutions, importance, logical versus physical declarations and unsupported combinations.

The [browser measurements](effects.tsv) replay those same sheets directly in Chrome for Testing 161.0.8219.4. Each of 18 cases at both 390×844 and 1440×920 changes from the removed and wrong-value controls. All restored tiles equal the original winners byte for byte in RGB. The scroll scenes use a real scroll port and `scrollIntoView`. The first vertical-rl margin trial used an auto-width port which grew to the track width, so it could not scroll horizontally and produced zero changed pixels. Bounding every port to its column made that control observable. No CSS value, image region or threshold was adjusted to hide the result.

The independent renderer comparison uses the exact Rust declarations in model scenes. Both resolved scroll sides replace the specimen values in the existing snap fixtures. The text fixtures keep the original background and use the compiled declarations and sample text. Each model is drawn with GPUI and with the Web adapter in Chrome. These model comparisons have separate controls from the direct CSS captures.

[All 54 GPUI comparisons per width](gpui.tsv) have zero differences under the repository comparator and no diagnostics. Every winner changes against both model controls. A separate strict RGB comparison counts pixels with a channel difference above two. That count is zero throughout the scroll scenes. It is 306–1,458 pixels per text or clamp frame, including controls. The text pictures are not pixel-identical.

| Viewport | Chrome winner | Prior → winner → removed |
|---|---|---|
| 390×844 | [PNG](390-after.png) | [Video](390.mp4) |
| 1440×920 | [PNG](1440-after.png) | [Video](1440.mp4) |

## Replay

Run from the repository root on macOS with Node 26, the locked dependencies, ffmpeg and `DUI_CHROME` pointing to Chrome for Testing 161.0.8219.4.

```sh
npm --prefix adapters/render-web run build:validator
npm --prefix adapters/render-web run build
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir target
bash .github/pr-evidence/web-css-links/verify.sh "$(mktemp -d)/proof" "$PWD/target/debug/draw-models"
cargo test --locked -p dui-expand --example expand-support-facts
cargo run -q --locked -p dui-check -- matrix --check
```

The output folder retains the exact sheets and model declarations in `scan.log`, full browser states, all source frames, individual model scenes and renderer diagnostics. The script compares the checked-in tables and winner PNGs, without recording any verdicts.
