# Percentage insets at isolated grid caps

The two items occupy the middle track of a 3 × 3 grid. Both axes use intersection breaks and between visibility. One 4px rule remains. Its ends are inside the grid and no other segment touches them. [CSS Gaps §3.3](https://drafts.csswg.org/css-gaps-1/#rule-inset) resolves each percentage against the crossing gap. At the outside edge, that basis is zero.

The original fully occupied fixtures put every cap at the outside edge, so Chrome painted 30% and 60% identically. The sparse fixtures expose a second issue. GPUI used junction insets at every interior endpoint. It now checks the continuation and both crossing neighbours before choosing the inset. Chrome classifies a crossing by segment visibility even when the rule style is hidden or the width is zero.

## Captures

The first GPUI build used `905e2a8ef`, with the new fixtures and the original renderer. The second used `2c21d0798`. Both used Chrome for Testing 161.0.8219.4 and the same model inputs. The clips show full-size frames in table order. Each sequence shows GPUI before, GPUI after, the pixel literal, omission, the 60% contrast and Chrome at 30%. The static frames are held for half a second each. These are sequences of renderer captures, with no interpolation.

[390 × 844 clip](390x844/caps.mp4) · [1440 × 920 clip](1440x920/caps.mp4) · [Before measurements](before.tsv) · [After measurements](after.tsv)

| Property | 390 × 844 | 1440 × 920 | Crossing gap | 30% literal | Pixels changed by omission per viewport |
| --- | --- | --- | ---: | ---: | ---: |
| `columnDividerInsetCapStart` | [Before](390x844/before/columnDividerInsetCapStart-percent.png) · [After](390x844/after/columnDividerInsetCapStart-percent.png) · [Chrome](390x844/chrome/columnDividerInsetCapStart-percent.png) | [Before](1440x920/before/columnDividerInsetCapStart-percent.png) · [After](1440x920/after/columnDividerInsetCapStart-percent.png) · [Chrome](1440x920/chrome/columnDividerInsetCapStart-percent.png) | 20px | 6px | 24 |
| `columnDividerInsetCapEnd` | [Before](390x844/before/columnDividerInsetCapEnd-percent.png) · [After](390x844/after/columnDividerInsetCapEnd-percent.png) · [Chrome](390x844/chrome/columnDividerInsetCapEnd-percent.png) | [Before](1440x920/before/columnDividerInsetCapEnd-percent.png) · [After](1440x920/after/columnDividerInsetCapEnd-percent.png) · [Chrome](1440x920/chrome/columnDividerInsetCapEnd-percent.png) | 20px | 6px | 24 |
| `rowDividerInsetCapStart` | [Before](390x844/before/rowDividerInsetCapStart-percent.png) · [After](390x844/after/rowDividerInsetCapStart-percent.png) · [Chrome](390x844/chrome/rowDividerInsetCapStart-percent.png) | [Before](1440x920/before/rowDividerInsetCapStart-percent.png) · [After](1440x920/after/rowDividerInsetCapStart-percent.png) · [Chrome](1440x920/chrome/rowDividerInsetCapStart-percent.png) | 30px | 9px | 36 |
| `rowDividerInsetCapEnd` | [Before](390x844/before/rowDividerInsetCapEnd-percent.png) · [After](390x844/after/rowDividerInsetCapEnd-percent.png) · [Chrome](390x844/chrome/rowDividerInsetCapEnd-percent.png) | [Before](1440x920/before/rowDividerInsetCapEnd-percent.png) · [After](1440x920/after/rowDividerInsetCapEnd-percent.png) · [Chrome](1440x920/chrome/rowDividerInsetCapEnd-percent.png) | 30px | 9px | 36 |

The comparison found differences in 56 of 104 pictures before the fix, with 1,776 changed RGB pixels across the full set. All 104 pictures matched exactly after the fix. Neither run had an alpha difference or an unresolved drawing. For the four percentage cells alone, the difference fell from 120 pixels to zero per viewport.

The clips above use H.264 with 4:2:0 chroma for playback. The [mobile](390x844/lossless.mp4) and [desktop](1440x920/lossless.mp4) lossless RGB copies decode to the original capture pixels. All measurements use the PNGs.

## Reading the measurements

Each table contains a row for every endpoint, viewport and variant. `comparatorPixels` comes from the ordinary repository comparison. The remaining counts compare decoded pixels at identical coordinates. RGB counts a pixel once if any colour channel changes. Alpha is counted separately. Over2 counts changes above two channel levels. The maximum includes alpha. The last two counts compare each image to the same renderer's 30% cell. A variant that moves the grid can also move its items. The final columns identify the full PNGs by SHA-256.

The literal replaces both declarations with the pixel equivalent. Omission removes both. Contrast keeps just 60%. The other cases cover right-to-left grids, a junction inset on the isolated segment, a perpendicular neighbour, hidden and zero-width crossing rules, collinear continuation, a spanning item, separated segments and a 10px crossing gap. The grid is horizontal in both reading directions. Vertical writing mode still reports unsupported gap decorations in layout.

## Replay

From the repository root with the GPUI build dependencies, Python 3 and FFmpeg installed, set `DUI_CHROME` to the official Chrome executable. Use a fresh output directory.

```sh
npm ci --prefix adapters/render-web
bash .github/pr-evidence/sparse-divider-caps/repeat.sh target/divider-check
```

The replay reads the four generated models and derives the controls. It requires clean renderer diagnostics, exact decoded RGBA equality and the measured omission contrast at both sizes. The replay uses the committed fixtures and leaves the verdict file alone.
