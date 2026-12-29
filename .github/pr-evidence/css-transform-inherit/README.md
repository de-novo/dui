# CSS transform inheritance

At `8abce21c9`, all 21 inheritance cases draw the same pixels as their literal controls and differ from their omission controls. This holds at 390 × 844 and 1440 × 920. The other 183 pages at each size keep their baseline pixels.

The [compiled declarations](declarations.json) show where the value was lost. In `contrast-translate-parent-composed-inherit`, the parent has both `translate: 16px 10px` and `transform: translateY(12px)`. The child inherits only the first. The compiled cascade kept the keyword on both builds. The baseline attempted to compose the keyword as an operation. The new expansion follows the winning declaration of the requested property before composing the child's list.

## Captures

The blue block starts at x = 88 in the corrected horizontal chain. The body, main element and section each contribute 18 pixels. The clips show the baseline, corrected expansion, literal control, omission control and Chrome reference for 1.5 seconds each. All frames come from the corresponding full-size captures.

| Size | Baseline | Corrected | Literal | Omission | Chrome | Clip |
| --- | --- | --- | --- | --- | --- | --- |
| 390 × 844 | [Before](390x844/before.png) | [After](390x844/after.png) | [Literal](390x844/literal.png) | [Omitted](390x844/omitted.png) | [Reference](390x844/reference.png) | [Video](390x844/comparison.mp4) |
| 1440 × 920 | [Before](1440x920/before.png) | [After](1440x920/after.png) | [Literal](1440x920/literal.png) | [Omitted](1440x920/omitted.png) | [Reference](1440x920/reference.png) | [Video](1440x920/comparison.mp4) |

## Measurement

The baseline was `eebfdfec1`, which integrates `4d3e3185a` with `bf43c8052`. Both builds ran the 108 original and 96 extended cases through the repository HTML comparison tool, including extraction, expansion and GPUI drawing. Chrome for Testing 161.0.8219.4 produced identical reference pixels across the two runs. The [69 transform inputs](pages.tsv) are the subset covered by the per-case entries in [results.json](results.json). The input hash covers the full 204-page run.

The table counts pixels where any RGB channel differs from Chrome by more than two at the same coordinate. Counts are identical at both sizes. Each entry in the results file gives the baseline and corrected triples of changed RGB pixels, pixels over two and maximum channel difference.

| Inherited case | Baseline | Corrected |
| --- | ---: | ---: |
| Horizontal chain | 17,876 | 0 |
| Vertical chain | 33,728 | 0 |
| Translate with a composed parent | 6,184 | 0 |
| Translate with a composed child | 8,312 | 0 |
| Rotate with a composed child | 8,484 | 0 |
| Scale with a composed parent | 1,806 | 6 |

The repository comparator allows neighboring pixels. It reports 183/204 before and 204/204 after, with baseline chain counts of 17,866 and 33,722. The stricter comparison gives 179/204 before and 196/204 after. The remaining eight pages are four scale cases and their four literal controls. Each has the same six edge pixels over two as its baseline literal control, with a maximum channel difference of 42. The corrected inherited and literal images are byte-identical after decoding.

Each size lost all 25 unresolved transform reports, including two cases where the parent supplies no value. All other warnings stayed identical per page. The [results](results.json) retain the existing root font, color scheme, mask, dot and grid reports.

The focused Rust run passed 20 tests, including compiled CSS, inline competition, resets, media conditions, variable substitution and ancestor chains. Crate formatting and Clippy with warnings denied passed. Values that require unproven parent font or container metrics remain unresolved.
