# Nested background masks

The 128 × 80 parent and its 96 × 64 child both have horizontal alpha gradients. At each pixel the child should fade relative to its own width over the parent's background. The parent mask then covers the composite. Before the change the child painted directly into the parent group and skipped its own mask.

The [measurements](results.json) compare decoded RGBA channels at identical coordinates on both viewports. `changed` counts any difference, `overTwo` counts pixels with a channel difference above two, and `maximum` is the largest channel difference. All images are full viewport captures. Each clip shows the original inherited case, the repaired inherited case, the repaired literal and omission for 1.5 seconds each.

| Viewport | Before | GPUI | Chrome | Clip |
| --- | --- | --- | --- | --- |
| 390 × 844 | [Before](390x844/before-inherit.png) | [After](390x844/gpui-inherit.png) | [Reference](390x844/chrome-inherit.png) | [Comparison](390x844/comparison.mp4) |
| 1440 × 920 | [Before](1440x920/before-inherit.png) | [After](1440x920/gpui-inherit.png) | [Reference](1440x920/chrome-inherit.png) | [Comparison](1440x920/comparison.mp4) |

The before pictures and reference pictures come from the original three control captures. The repaired pictures come from `7ffb47631a7ffb45411dd61ff7cf1274ef5b90d7`. The original comparison supplied a default 24 px line height on the root. The rerun used the same source controls without that optional comparison default. These boxes contain no text. The Chrome captures were identical across runs for all three controls.

- Both inherited and literal masks went from 6,080 pixels above two levels per viewport to zero. The largest difference fell from 65 levels to one. The two GPUI results were identical. Neither reported an issue.
- Omitting the child's mask produced the same image before and after, identical to Chrome.
- Additional models pair a partly transparent child with an unmasked sibling. The child is offset, translated or rotated 180 degrees. The last two pairs also set group opacity to 0.625. Every channel stayed within two levels of Chrome. The opacity advisory remained on the translated and rotated models with and without the child mask.

To repeat, pass the nine model JSON files in this directory to `cargo run --locked -q -p dui-check --example gpui-pictures --` using `--dir` on a folder containing only those inputs, with `--color 2 --pixels 0` and the dimensions above. The repository comparison accounts for neighbouring pixels. The raw counts here use same-coordinate comparisons throughout.
