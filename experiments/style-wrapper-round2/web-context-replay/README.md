# Web context replay

Five web cells only: `text.run`, `list.items`, `layout.overlay`, `style.default`, and `length.resolve`. This is not a general CSS implementation and not a general UI implementation.

The reader in [read.mjs](read.mjs) is one path for all five frozen source-model v1 documents. It accepts the CSS file only when its sha256 matches that document's file record, parses the authored declarations, and lowers facts through `experiments/platform-style-rules/registry.mjs`. Web draw names are `shape-text`, `list-boxes`, `positioned-box`, `resolve-default`, and `resolve-css-length`. Fixed visuals (pixel sizes, colors, and parent margins) stay outside those fields. A length is serialized only when its unit and reference agree (`%` and `em` containing, `rem` root, `vw` viewport, `px` absolute). A disagreeing pair is withheld, not converted to pixels. Unsupported or ambiguous declarations are diagnostics.

The product card stylesheet is read from `drawModel` and applied as `style.default` with policy `revert` for type selectors the fixture does not set. That one rule covers the `p` and `ul` margin. The universal `box-sizing` rule is left alone.

## Capture

Research inline Boat `bx_k9kgkryz`. Chrome 151.0.7922.108, Node v24.22.1, Linux 6.8.0-117-generic x86_64. Loopback only. No published port.

The reference is the authored oracle HTML, loaded twice in the same Chrome session. The candidate is unchanged `drawModel` plus replay of the lowered facts and visuals. The negative and each field probe change only the lowered fact. Oracle bytes stay fixed. The 390 and 1440 model files for these five rows are byte-identical.

Channel delta 20. Crop 360×300. Repeat mismatch is the whole frame and is 0. A distinguishing negative has crop mismatch above 30 against the reference and against the candidate, and nonblank above 20. Counts and plates are from that run: [evidence/results.json](evidence/results.json), [evidence/brief.json](evidence/brief.json), [evidence/plate-390.png](evidence/plate-390.png), [evidence/plate-1440.png](evidence/plate-1440.png).

## Pixels

Every gate passed at both 390×844 and 1440×920. Candidate mismatch is 0 on the whole frame and on the crop. Repeat mismatch is 0. iframe `innerWidth` is 390 and 1440.

| Row | Negative field | Unseen value | Mismatch 390 | Mismatch 1440 | Nonblank reference |
| --- | --- | --- | --- | --- | --- |
| text-run | text | `ink` | 1506 | 1506 | 1625 |
| list-items | items | first item `item` | 383 | 383 | 3851 |
| layout-overlay | offsets.x | 3 | 840 | 840 | 14400 |
| style-default | display policy | `inherit` | 2352 | 2352 | 2490 |
| length-resolve | 10vw value | 3 | 432 | 1616 | 4784 / 6464 |

Negative versus candidate equals the negative versus reference in every cell. Text-run negative nonblank is 185. The other negatives stay above 20 as well (list 3850, overlay 14400, style 3276, length 4352 at 390 and 4848 at 1440).

## Fields that move pixels

Same-run mismatch against the candidate. A field absent from this list scored 0.

text-run, both widths: text 1506, font size 1559, line height 2216, direction 2504, card margin policy 2808. Language scored 0.

list-items, both widths: items 383, card margin policy 4583. Keys scored 0. Key identity is recorded below, not by pixels.

layout-overlay, both widths: offsets.x 840, offsets.y 936, children 720 (empty children hide the box). Alignment and childClip scored 0. The draw does not paint them.

style-default, both widths: display `initial` policy 2352, display `revert` policy 2944, color `inherit` policy 165, color `unset` policy 154. Text moves pixels for Init 135, Revert 310, Plain 733, Kid 404, and Sib 166. Direction moves pixels only on the Revert block, 524. Language, the other directions, and both stored `inheritedValue`s scored 0. The draw writes the policy keyword. The parent color visual supplies the used color.

length-resolve:

| Field | 390 | 1440 |
| --- | ---: | ---: |
| root font-size value | 1088 | 1088 |
| root font-size unit | 256 | 256 |
| root font-size reference | 256 | 256 |
| 50% value | 1504 | 1504 |
| 50% unit | 4640 | 6400 |
| 8em value | 800 | 800 |
| 8em unit | 1024 | 1024 |
| 4rem value | 320 | 320 |
| 10vw value | 432 | 1616 |
| 10vw unit | 2576 | 896 |
| 10vw reference | 2576 | 896 |

The 50% reference, the 8em reference, and the 4rem unit and reference scored 0. Those probes are `reference-unit-disagreement`, so replay withholds the declaration. The product card had already emitted `50%`, `8em`, and `4rem`. The unresolved list from `drawModel` contains `width: 10vw` and does not contain `width: 4rem`. Withholding `10vw` or the root `font-size: 20px` does move pixels, because the card had not emitted them.

## Geometry and ink

Candidate and reference rects agree within 1px, and the direct text agrees, on every measured node at both widths.

text-run: one paragraph, “Wrap boundary for glyph ink.”, 90px wide, margin-top 16px, font-size 16px, color rgb(26, 26, 26). The card margin `revert` restores that 16px margin.

list-items: the list margin-top is 16px. Items are Alpha at x 40, y 16, 100×19, and Gamma at x 40, y 39, 100×19.

layout-overlay: the stage is at x 28, y 18, 160×90, margin-left 28px, margin-top 18px. The badge is 36×20 at left 24px, top 16px, so its origin is 52, 34. The 28px parent margin is a visual. It is not an offset. The model binds `margin-left` to two properties, reported as `ambiguous-model-binding`.

style-default: Init is `display: inline` (used width about 25.6px). Revert is a block 80×16. Plain, Kid, and Sib are inline in color rgb(146, 28, 54). Ink is Init, Revert, Plain, Kid, Sib.

length-resolve: root font-size 20px. The bound box is 200×64 at font-size 10px. Bar widths are 100px (50%), 80px (8em), 80px (4rem), and 39px at 390 or 144px at 1440 (10vw). Each bar is 16px tall.

## List identity

Keyed and Inserted stay opaque. The frozen model does not carry their row text, and the reader reports two `opaque-list` diagnostics. It does not invent rows for them.

The literal Items list is probed by insertion, separate from pixels. The first replay stamps `data-identity` from the key. A second replay on the same document inserts an unseen key `k` and text `row` between the two rows and reuses nodes by key. At both widths:

| | key | text | identity |
| --- | --- | --- | --- |
| before | a | Alpha | a |
| before | c | Gamma | c |
| after | a | Alpha | a |
| after | k | row | none |
| after | c | Gamma | c |

Preserved keys are `a`, `c`, in that order. `orderKept` is true. `pixelComparison` is false.

## Diagnostics on these five rows

text-run: `card-author-conflict` on margin. list-items: two `opaque-list` diagnostics and the same margin conflict. layout-overlay: `ambiguous-model-binding` on margin-left. style-default and length-resolve: none. The reader still reports unsupported selectors, non-hex colors, and at-rules on other input. Those checks are in [read.test.mjs](read.test.mjs).

The reproducible reader uses the web experiment’s pinned PostCSS parser for rule boundaries and source positions. Boat replay checks compared the resulting draw fields, bindings and fixed visuals with all five frozen plans. Declaration locations now point at the declaration token. The original measurements and plans remain archived.

The measured 8em width has a neutral `reference` of `containing`. The CSS drawer can emit `8em` and produce the right pixels while a drawer using this label as the containing box width will compute the wrong length. This is a representation loss in this version of the reader. The root and viewport controls remain distinct.
