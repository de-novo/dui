# East Asian spacing in horizontal Japanese text

**Investigation only. Hold the digit change.** The reference renderer is `81a7e122f0ffbdb122bc4456c4e793bc84b16dcd` and the tested candidate is `51217f61f2cb554c14c338312c3d1aebdbf13dc7`. The candidate improves three pages with explicit normal spacing but regresses all three matching initial controls.

The two layout builds read the same expanded model. The only runtime change is how layout classifies decimal digits at an ideographic boundary. [CSS Text Level 4](https://drafts.csswg.org/css-text-4/#text-autospace-property) uses Unicode decimal numbers and excludes fullwidth digits here. The former ranges missed supplementary decimal scripts such as Brahmi. The new classifier uses the existing Unicode category data. The regression test exercises the two boundaries with normal spacing, disabled spacing and separate letter and digit modes. Those last two are layout controls only.

## Chrome observations

Google Chrome for Testing 161.0.8219.4, macOS, device scale 1. These results describe this binary and its installed fonts. [Syntax and computed values](support.tsv) include rejected forms. [Max-content measurements](measurements.tsv) compare the same strings with the declaration omitted.

- `text-autospace` accepted `normal` and `no-autospace`. Omission and `initial` computed to `no-autospace`. At 24px, `normal` added 6px across the two boundaries in both `国A国` and `国1国`. No extra space appeared around a fullwidth digit or a digit separated by literal spaces.
- [`text-spacing-trim`](https://developer.chrome.com/blog/chrome-123-beta) accepted `normal`, `space-all`, `trim-start` and `space-first`. `国」「国` measured 84px by default and 96px with `space-all`. At a width of 84px, the second line of `国国国「国」` measured 72px by default and 60px for both `trim-start` and `space-first`. After a forced break the second line measured 72px in all three cases.
- [`text-box-edge`](https://developer.chrome.com/blog/css-text-box-trim) accepted `auto`, `text`, `text text`, `cap alphabetic`, `ex alphabetic`, `cap text`, `ex text` and `text alphabetic`. The picture controls use `text-box-trim:trim-both` so the edge can affect the box. Chrome rejected the tested ideographic variants.
- `text-combine-upright` accepted `none` and `all` and rejected `digits`, `digits 2` and `digits 4`. This was a syntax check only.

## How the comparison was made

The [cases](cases.json) use 24px Hiragino Sans, a 40px line height unless overridden, and 24px body padding. Each page carries the esbuild output of its stylesheet. Chrome read the HTML from disk. The CLI read the same pages through `dui map --html-dir pages` and `dui expand` at 390×844 and 1440×920. GPUI drew the resulting models using `draw-models` with box reporting enabled. No Chrome coordinates, model substitutions or added font data went into the render.

[Values](values.tsv) lists declarations in the expanded models. [Lines](lines.tsv) records zero-based paragraph rows, Chrome range rectangles' widths and GPUI fragment widths summed by line. The extents also measure each line from the leftmost fragment to the rightmost edge. A range can cross multiple fragments, particularly with inline spans and explicit breaks. [Screens](screens.tsv) counts differing RGB pixels against Chrome at identical coordinates and the sum of absolute RGB channel differences across the full image. `exact2` counts pixels with any channel differing by more than two. `marks24` is the repository's additional neighborhood diagnostic. `changedPixels` compares the two GPUI outputs directly and `samePNG` compares their encoded bytes. No rows or image margins were excluded.

## Why the candidate is held

The [parent and child controls](controls.tsv) repeat at both sizes. For autospace, A through F are `国A国`, `国1国`, `国𑁦国`, `国１国`, `国 1 国` and `国৴国`. For trim they are `「国」`, `国国国「国」`, `国国国<br>「国」`, `「<span>国</span>」`, `「国」「国」` and `国」「国`. Rectangles from a span may overlap its text.

With a parent set to `normal`, Chrome computed `normal` for omission, `unset`, `inherit` and `revert`. Explicit `initial` and `no-autospace` both produced `no-autospace`. With the parent omitted or disabled, only an explicit `normal` enabled the spacing. Unsupported variants left the inherited value intact.

The [specification](https://drafts.csswg.org/css-text-4/#propdef-text-autospace) and [generated property data](../../../crates/dui-css/rules/css-property-values.v1.json) set the initial value to `normal`. [CSS-wide resolution](../../../crates/dui-expand/src/cascade/css_wide.rs) converts `initial` to that value before layout. The [Chromium support data](../../../rules/browser-chromium-support.v1.json) records accepted keywords, with no initial-value selection for this property. No user-agent stylesheet declaration sets it. The [layout reader](../../../crates/dui-layout/src/engine/glyph_space.rs) disables spacing when the property is absent. Explicit `initial` and `normal` reach that reader as the same keyword. Reading raw source text during rendering would violate the model boundary. A browser-default policy needs to be resolved before the winner enters the model.

The following strict RGB pixel counts were identical at both sizes. The other 26 pages per size were byte-identical between the GPUI builds. All pages reported the same unresolved root font size and color scheme, using the visible 16px and light defaults. The segmented digit on row 7 of the scripts page showed missing-glyph boxes in both systems, so it cannot prove glyph coverage. The measurements retain that row.

| Page | Before vs Chrome | After vs Chrome | Before vs after |
|---|---:|---:|---:|
| digits-normal | 6964 | 6846 | 440 |
| scripts-normal | 7513 | 5541 | 4559 |
| brahmi-normal | 6069 | 5238 | 3229 |
| digits-initial | 8800 | 8935 | 440 |
| scripts-initial | 5771 | 7825 | 4559 |
| brahmi-initial | 5574 | 6468 | 3229 |

The [phone clip](390x844/compare.mp4) and [desktop clip](1440x920/compare.mp4) show the table in order, one second each for before, original and after. Each directory also holds the original PNGs. [Effects](effects.tsv) compares each property with its controls inside each renderer. `trim-start` remains a separate mismatch on plain initial and forced lines. A leading opener followed by a span measured 12px in Chrome, compared with 24px for `space-first`. Treating both values alike would lose that distinction.

## Reproduction

From the repository root on macOS with the locked dependencies installed, Node 26, Rust and the specified browser, run

```sh
DUI_CHROME=/absolute/path/to/chrome-headless-shell bash .github/pr-evidence/east-asian-spacing/replay.sh
```

The script prints the output directory and builds a fresh CLI from the checkout. It preserves the original failed controls and compares the base classifier with the checked-out classifier. The evidence here used an earlier CLI from `f25d4a34dff7978c296b8562c63dc2ede3947357` for investigation because the candidate's strict TypeScript build failed in native-map and Flutter tooling. The CLI, HTML, built CSS, CSS and expansion crate sources and npm lockfile were identical. The earlier CLI is never substituted by the script. A fresh CLI run with the TypeScript repair is still required. The candidate passed 129 focused layout tests, 15 CSS tests, layout formatting, clippy with warnings denied and the wasm32 layout check.
