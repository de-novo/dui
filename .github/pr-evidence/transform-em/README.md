# Transform distances computed on the declaring element

The [compiled CSS pages](pages.tsv) exercise three successive inheritance steps. The first case attaches `translate: 1em` to a 20px font. The section, article and final div have fonts of 35px, 9px and 42px. Their inherited translations are all 20px. The declaring element keeps its own local unit. An intervening winner starts a new chain, so `0.4em` on the 35px section gives both descendants 14px. Percentages stay relative to each box.

Each clip shows the omission control, inheritance, literal control and Chrome reference in that order, 1.5 seconds each. The final three frames should look identical.

| Viewport | Omission | Inheritance | Literal | Chrome | Clip |
| --- | --- | --- | --- | --- | --- |
| 390 × 844 | [Omit](390x844/omitted.png) | [Inherit](390x844/inherited.png) | [Literal](390x844/literal.png) | [Reference](390x844/reference.png) | [Video](390x844/comparison.mp4) |
| 1440 × 920 | [Omit](1440x920/omitted.png) | [Inherit](1440x920/inherited.png) | [Literal](1440x920/literal.png) | [Reference](1440x920/reference.png) | [Video](1440x920/comparison.mp4) |

## Proof

The M5 run used the HTML comparison tool to extract, expand and draw the pages. The [results](results.json) give the tested commit, Chrome version, same-coordinate RGB differences and model values. The model values were checked at both widths and are shown once. Each triple counts changed pixels, pixels where any channel differs by more than two, and the largest channel difference.

- `actual`, `control` and `empty` compare GPUI with Chrome on the inherited value, literal and omission respectively.
- `host` compares inheritance with the literal in Chrome. `literal` and `omission` compare inheritance with those controls in GPUI.
- `warnings` records the inherited page's drawing issues except the shared root font and color scheme notices.

The negative controls supply `1ch` as the distance or `4ch` as the declaring font size. Neither has proven font metrics. Their 20px literals are deliberate counterexamples. The inherited operations must stay unresolved and paint like the omissions. A separate percentage case with the same unknown font size requires no metrics.

The focused Rust cases also cover an unknown viewport where competing media rules set different owner sizes, sibling branches with different inline fonts, and a child-local transform combined with an inherited longhand.

## Outcome

At `e9592b847`, 40 of 42 pages at each size matched Chrome at every RGB coordinate. All 12 supported inheritance cases matched their literal controls and differed from their omissions. This includes literal 15pt, which the model retains as points and expansion converts to 20px for the inherited distance.

The two negative controls were the only differences. The metric case differed from Chrome at 9,320 pixels and the size case at 18,768, counting any channel difference above two. Both exactly matched the omission controls in GPUI. Each produced three unresolved transform reports, one per descendant. All 42 pages also reported the shared root font and color scheme fallbacks.

The focused run passed 24 transform tests and 20 CSS value tests. Formatting and Clippy with warnings denied passed for both crates.

## CSS point thresholds

The [four media probes](media.tsv) check a separate regression exposed by accepting CSS points. Reading the numeric part as pixels reversed both mobile choices. CSS defines 72pt as 96px, independent of the initial font and display scale.

| Viewport | Width bound | Equivalent in CSS pixels | Minimum matches | Maximum matches |
| --- | --- | --- | --- | --- |
| 390 × 844 | 310pt | 413⅓px | No | Yes |
| 1440 × 920 | 1100pt | 1466⅔px | No | Yes |

The Rust regressions cover both axes, inclusive and strict bounds, equality, negation and a missing viewport or height. At exactly 292.5pt wide and 633pt high, the mobile viewport satisfies both inclusive bounds and neither strict bound. The desktop equivalents are 1080pt and 690pt. A 15pt document root sets the model's root size to 20px, so its 30rem branch begins at 600px. Logical platform pixels keep their original scale. The captures above document transform inheritance only.

### Fractional and reversed media ranges

[The boundary probe](boundaries.html) ran on Chrome for Testing 161.0.8219.4 with fixed-size 390 × 844 and 1440 × 920 frames. For each axis it expressed the same 27 offsets in pt, px and em. The last two columns give the answers from `matchMedia` and stylesheet rules. Both agreed for all 324 rows. The bit order is minimum, maximum, then ≥, >, =, <, ≤ with the dimension first, followed by those five comparisons with the dimension last.

Inclusive and equality comparisons matched through ±0.015625 CSS pixels (1/64px), but not ±0.015626px. Strict comparisons distinguished even ±0.001px. Thus 292.51pt still satisfies the minimum at 390px, while 292.52pt does not. The equivalent desktop probes use 1080.01pt and 1080.02pt. At 390px, `292.5pt >= width` matches and `292.5pt > width` does not.
