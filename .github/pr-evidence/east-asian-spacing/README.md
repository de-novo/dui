# Compiled CSS checks for Japanese text

The fresh CLI and GPUI builds both used `eed2374c87675a71051336caa36f65fd35448f91`, based on `687fd01b9387160bc1cd2712d7795007df428e5a`. All 64 comparisons and 90 browser controls ran on the same Mac. Each GPUI report recorded the visible 16px root-size and light color-scheme fallbacks. The pages set the test font size in pixels.

This is a regression check for the existing renderer. It changes no runtime code or support record. The separate experimental decimal classifier regressed explicit resets and is excluded.

## Replay

From the repository root with the locked dependencies installed, Node 26, Rust and Hiragino Sans on macOS, run

```sh
DUI_CHROME=/absolute/path/to/chrome-headless-shell bash .github/pr-evidence/east-asian-spacing/replay.sh
```

The command prints the output directory. It builds both the CLI and GPUI drawing tool from the checkout into a new temporary target. Each page contains the output of esbuild's CSS transform. Chrome opens the local HTML. The CLI maps the HTML directory and expands each route at both sizes. GPUI renders those models. The comparison reads Chrome rectangles and pixels only after the models have been drawn. Set `DUI_PROOF_PARENT` to an existing directory to choose where the run is saved.

[The checks](check.mjs) can also be rerun on the recorded tables with `node .github/pr-evidence/east-asian-spacing/check.mjs`. They test the expanded properties, visible changes against omitted controls, line widths, text and block heights. They require zero neighborhood differences at 24 for the seven verified variants. The [same-coordinate pixel counts](screens.tsv) remain nonzero. No pixel threshold or ledger changed.

## What the two sizes show

At 390×844 and 1440×920 with device scale 1, 24px Hiragino Sans and Japanese document language, the following controls distinguish behavior.

| Value | Observed effect |
|---|---|
| `text-spacing-trim:normal` | Same as omission. The adjacent punctuation row takes 204px. |
| `space-all` | The same row takes 240px. In an 84px block, `漢字漢」「国` spans three 48px lines instead of two lines. |
| `space-first` | In `漢字漢「国」` the second line takes 60px after wrapping and 72px after a forced break. |
| `text-box-edge:text text` | With `text-box-trim:trim-both`, the box stays 24px high, like omission. |
| `cap alphabetic` | The box becomes 18.5px high. |
| `ex alphabetic` | The box becomes 13.203125px high. |
| `text alphabetic` | The box becomes 21px high. |

Box heights above are Chrome's CSS pixels. GPUI heights agree at the 1/64px precision of the observed rectangles. The first seven punctuation rows have integral advances. The last contains mixed Latin and numeric text. Its fractional widths are reported separately. See [Chrome's punctuation controls](https://developer.chrome.com/blog/chrome-123-beta) and [text box trimming](https://developer.chrome.com/blog/css-text-box-trim).

## Open controls

The frozen browser was Google Chrome for Testing 161.0.8219.4. [Accepted and rejected syntax](support.tsv) and [max-content widths](measurements.tsv) are separate from the picture results. The tested `text-combine-upright:digits` forms were rejected. The accepted `all` and `none` values received syntax checks only.

- Chrome accepted `text-autospace:normal` and `no-autospace`. With a normal parent, omission, `unset`, `inherit` and `revert` stayed normal. Explicit `initial` and `no-autospace` disabled spacing. At the root the default was disabled. The [CSS Text 4 initial value](https://drafts.csswg.org/css-text-4/#propdef-text-autospace) and [generated CSS data](../../../crates/dui-css/rules/css-property-values.v1.json) say normal. The [CSS-wide resolver](../../../crates/dui-expand/src/cascade/css_wide.rs) turns initial into normal. The [browser support facts](../../../rules/browser-chromium-support.v1.json) describe keyword acceptance and supply no initial-value override. The [expanded model](values.tsv) thus gives the layout reader identical keywords for explicit normal and initial. Omission leaves the property absent. The renderer has no evidence in that value to distinguish the two explicit declarations.
- Chrome adds 3px per adjacent boundary for supplementary decimal digits such as Brahmi under normal spacing. Layout misses those boundaries. Changing the classifier alone also adds this space under the incorrect reset. The segmented digit in the scripts page shows missing-glyph boxes and is kept as a diagnostic.
- Chrome's `trim-start` keeps the full leading opening quote on the plain first line and following a forced break here. GPUI halves it. When the opener precedes a span, Chrome halves it too. Replacing `trim-start` with `space-first` would lose this distinction.

[Parent and child controls](controls.tsv) report range widths in columns A through F. For autospace these are `国A国`, `国1国`, `国𑁦国`, `国１国`, `国 1 国` and `国৴国`. For trim they are `「国」`, `国国国「国」`, `国国国<br>「国」`, `「<span>国</span>」`, `「国」「国」` and `国」「国`. Span rectangles may overlap their text.

[Cases](cases.json) include the actual compiled styles. [Lines](lines.tsv) include zero-based rows, Chrome range widths, summed fragment widths and occupied extents. [Effects](effects.tsv) counts changed RGB pixels within each renderer. [Screens](screens.tsv) counts all differing RGB pixels against Chrome, absolute channel differences, pixels with a channel difference over two and the repository neighborhood diagnostic. No image margins were removed.


The [390×844 clip](390x844/compare.mp4) and [1440×920 clip](1440x920/compare.mp4) alternate between the original Chrome picture and GPUI for each scene, one second per frame. The order is omitted trim, space-all, space-first, omitted edge, cap alphabetic, ex alphabetic and text alphabetic. Both directories contain the unmodified PNGs. No product UI was changed.
