# Web length bases

One fixed source. Parent layout width, parent font size, and child font size are separate numbers. This is not a general CSS implementation.

`web-context-replay` stores both `width: 2em` and `width: 50%` as reference `containing`. Re-emitting the unit still matches Chrome, because the browser resolves `em` and `%` itself. The check here is the lowered `value`, `unit`, and `reference` from `compile().extract` / `lower`, then a drawer that can resolve a used length from those fields alone.

## Bases

| Declaration | Reference | Frozen used length |
| --- | --- | --- |
| `width: 2em` on an element whose own font is 10px | `element-font` | 20px |
| `font-size: 2em` | `parent-font` | 32px |
| `width: 50%` | `containing` | 100px |
| `width: 2rem` | `root` | 40px |
| `width: calc(1em + 50%)` | none | diagnostic `mixed-basis` |
| `width: 10vw` | none | diagnostic `unknown-basis` |

The frozen context is root font 20px, parent width 200px, parent font 16px, child font 10px. Changing one of those four numbers moves only the row that names it. [context.json](source/context.json) · [lengths.css](source/lengths.css)

PostCSS tokenizes the sheet. The completed reader is called unchanged. On this sheet its width facts are `{value:2, unit:em, reference:containing}` and `{value:50, unit:%, reference:containing}`. It also labels `font-size: 2em` as `containing`. `width: 2rem` stays `root`.

The drawer in [draw.mjs](draw.mjs) reads the plan and the frozen context. It does not open the oracle. Applied CSS emits `2em` or `50%` and ignores a wrong reference. The used-length variant follows the reference: `element-font` is the child font, `parent-font` is the parent font, `containing` is a percentage of the parent width, and `root` is the root font.

The losing reading sets the em width reference to `parent-font` (32px) while the declaration stays `2em`. The plan-only swap exchanges the em-width and percent references (`4px` and `500px`) and does not change the oracle bytes. Applied CSS of that swapped plan is still `2em` and `50%`.

## Spec scope

[em](https://drafts.csswg.org/css-values-4/#em) is the computed font-size of the element it is used on. On `font-size`, the same section’s example uses the inherited font size, and [font-relative lengths](https://drafts.csswg.org/css-values-4/#font-relative-lengths) resolve against the parent when the property affects the font. [rem](https://drafts.csswg.org/css-values-4/#rem) is the em of the root element. A [percentage width](https://www.w3.org/TR/CSS22/visudet.html#propdef-width) is the containing block’s width ([percentage sizing](https://drafts.csswg.org/css-sizing-3/#percentage-sizing)). [vw](https://drafts.csswg.org/css-values-4/#vw) follows the viewport, which this frozen context does not carry. A [calc that mixes a percentage and a length](https://drafts.csswg.org/css-values-4/#mixed-percentages) has no single reference.

## Capture

Not run. No Chrome rectangles and no PNG pairs.

At 2026-11-28T19:48:49Z the shared start log had 0 create/fork/resume lines in the last minute, 40 in the last hour, and 152 in the last 24 hours. The guard is 8 / 45 / 150. The day count is already above 150, so `bx_b2433yv3` was not resumed. Included hours remaining were 299.67 of 555.56, above the 10% floor of 55.56. `nextStartDollars` was 0. The forms VM was stopped, small, inbound `boat-only`, with `url` and `desktopUrl` null. No second check and no retry.

`node --test read.test.mjs` passed, 6 tests. That run does not open Chrome. [run.sh](run.sh) is the capture command for a later resume: `--no-env`, TTL 1800, no paid option, then stop. It refuses macOS.

A later [paired Chrome run](native-reference/README.md) used an already-running Boat VM. Both sizes produced 7,428 whole-frame mismatches for the old used-length policy and zero for the basis-aware candidate. The reference was held fixed while the candidate swapped its percentage and em bases.
