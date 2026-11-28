# Web loss ledger

Machine-readable diagnostics for the seven web cells whose full-frame difference exceeds repeated-reference variation. The other nine web cells stay inside that variation. Counts come from the pinned wrapper measurement and, for `image.fit`, from the archive recheck. No new browser capture was made. Astra decides; this directory does not edit the checklist.

[Diagnostics](diagnostics.json) · [Validator](validate.mjs)

The validator reads the pinned JSON, the original fixture sources, and the raw PNGs. It checks that all 16 cells have integral full-frame and crop counts, a repeat count, nonblank counts, and a discriminating negative at 390 and 1440. Pass means the candidate's full-frame mismatch is within the chrome repeat mismatch. Repeat mismatch is 0 at both widths for every cell, so any positive candidate count is a loss. Channel delta remains 20. A negative discriminates when its mismatch against chrome is above 30. Chrome, the repeat, and the candidate each have more than 20 nonblank pixels.

`image.fit` uses the archive arm of [the paired recheck](../../wrapper-followup/image-recheck/results.json). Archive versus chrome is 0/0. The web-measure candidate and the restrictive replay are both 1669/1669 and are not the verdict.

`list.items` is the one cell whose negative is blank: the twin is an empty list, so nonblank is 0/0 at both widths. The mismatch against chrome is 3851, so the control still discriminates. The cell is not held.

The seven losses were not replayed by the wrapper. Candidate pixels match the product-card baseline (paired 0). The loss is that card against the chrome oracle.

## Seven losses

| ID | Full frame 390/1440 | Node | Cause |
|---|---:|---|---|
| text.run | 2808/2808 | `src/text-run.tsx#Run@0` | Authored 90×96 ink matches. Chrome is 16px lower because the card sets `p{margin:0}` and the oracle shell does not. A 16px translation leaves 0 residual. |
| control.edit | 1332/1332 | `src/control-edit.tsx#Edit@0.0`, `@0.1` | Both inputs, including `defaultValue` `Ada`, are replaced by the placeholder `[input]`. The tag is outside the draw allowlist. |
| control.action | 960/960 | `src/control-action.tsx#Action@0.0` | `disabled: true` is in the model and on the oracle button, and null on the card. The card box is also larger. Those two shares of the 960 pixels were not separated. |
| list.items | 4583/4583 | `src/list-items.tsx#Items@0` | Alpha and Gamma match. Chrome `ul` margin-top is 16px and the card's is 0px. A 16px translation leaves 0 residual. |
| navigation.destination | 623/623 | `src/navigation-destination.tsx#Destination@0.0`, `@0.1` | `margin-right: 12px` is unresolved. A 12px shift of x≥44 accounts for 622 pixels. Href is in the model and missing on the drawn anchor; it is not painted. |
| style.default | 2352/2352 | `src/style-default.tsx#Defaults@0.0` | `display: initial` is unresolved, so the card paints a block 80×16 instead of inline about 25.58×19. The extra 3px of chrome height shifts the rest. Aligning that tail leaves 0 residual. |
| length.resolve | 2832/1152 | `src/length-resolve.tsx#Lengths@0.2`, `@0.3` | `4rem` is 80px in chrome and 64px on the card because `html { font-size: 20px }` is absent from the model. `width: 10vw` is unresolved, so the bar stays 200px while chrome is 39 and 144. Every mismatched pixel is in those two overhangs. |

### text.run

Source: `.run { width: 90px; font-size: 16px; line-height: 24px; color: #1a1a1a; }` at `src/text-run.css:1`, element `src/text-run.tsx#Run@0` (`src/text-run.tsx:3:5`), text node `@0.0`. Chrome and the card both measure 90×96, 16px font, 24px line height, and the same sentence. Chrome's block starts at y=16. The fixture declares no paragraph margin. [modelDocument.ts](../../../apps/canvas/src/features/model/modelDocument.ts) line 90 zeros `p` margin; the oracle shell only zeros `html, body`. The class name `run` is unresolved style syntax, and the declarations were still extracted, so that class token is not the pixel loss.

### control.edit

`src/control-edit.tsx#Edit@0.0` (`control-edit.tsx:4:7`) has `defaultValue` `""`. `@0.1` (`:5:7`) has `defaultValue` `"Ada"`. Both carry display block, 120×28, and margin-bottom 8. Chrome paints those boxes at y=0 and y=36, and the filled value is Ada. The card probes are missing and the section text is `[input][input]`. Draw unresolved is `input`.

### control.action

`src/control-action.tsx#Action@0.0` (`control-action.tsx:3:28`) has `disabled: true`, label Save, and background `#921c36`. Chrome reports the disabled attribute and a box about 46.39×21. The card background matches, the label matches, and the disabled attribute is null. Element props are not copied onto the drawn node. The card box is about 55.28×25 at both widths. The enabled negative twin keeps the oracle box, so the disabled flag is not what changes the box size. The card document also sets `button{font:inherit}`; the oracle shell does not. Computed button font-size was not probed. The split of the 960 pixels is unknown.

### list.items

The drawn screen is `src/list-items.tsx#Items`, not the keyed variants. `Items@0` is the `ul` (`list-items.tsx:3:5`). `Items@0.0` is Alpha with key `a`. `Items@0.1` is Gamma with key `c`. Item background, width, and margin-bottom are extracted. The fixture sets no list margin. Chrome margin-top is 16px and y is 16. The card margin-top is 0px and y is 0. Padding-left is 40px on both. Height is 42 on both. The card document includes `ul` in `margin:0`.

### navigation.destination

`Destination@0.0` (`navigation-destination.tsx:4:7`) and `@0.1` (`:5:7`) are anchors. The model edges are `/inbox` and `/archive`, and the props repeat those hrefs. Chrome exposes the attributes. The card hrefs are null. Color `#1d4e89` matches, and the first link's box matches, so the missing href is not the painted loss. `margin-right: 12px` (`navigation-destination.css:1:28`) is stored as unresolved `marginStart` and `marginEnd` on both anchors. Shifting the card region x≥44 onto chrome at x+12 leaves no residual at either width. One pixel remains inside x<44: (43, 14), card `[198, 227, 218]` versus chrome `[198, 243, 255]`, max channel delta 37. That pixel's cause is unknown.

### style.default

`Defaults@0.0` (`style-default.tsx:4:7`) has `display: initial` as an unresolved value (`style-default.css:1:9`), while width 80, height 16, and the background are resolved. Chrome computes display inline and a box about 25.58×19. The card computes display block and 80×16. `display: revert` on `@0.1` is also unresolved, and both sides compute block. `color: inherit` and `color: unset` are unresolved, and plain, kid, and sib all measure `rgb(146, 28, 54)` on both sides. From y=16, the card matches chrome at y+3 with no residual, which is the 19−16 height gap of the init box.

### length.resolve

`Lengths@0.0` percent is 100 on both. `@0.1` em is 80 on both (`8em` at the bound's 10px). `@0.2` rem is 80 in chrome and 64 on the card. The fixture says `html { font-size: 20px }`, so 4rem is 80. That rule is not on any model node. The card body font is 16px, and 4×16 is 64. `@0.3` `width: 10vw` (`length-resolve.css:6:7`) is kind unresolved. The card bar is 200px, the bound width, at both viewports. Chrome is 39 at 390 and 144 at 1440. The mismatched pixels are exactly x 64–80, y 32–48, plus x from 10vw to 200, y 48–64. Nothing outside those rectangles differs. (200−39)×16 + 16×16 = 2832. (200−144)×16 + 16×16 = 1152.

## Checks

From the repo root:

```sh
npm ci --ignore-scripts --prefix experiments/style-wrapper-round2
node experiments/style-wrapper-round2/web-ledger/validate.mjs
node experiments/style-wrapper-round2/web-ledger/validate.mjs --check
```

`--check` exits non-zero when a fresh derivation differs from `diagnostics.json`.

`dui-render-cascade` (`bx_aej8h4ec`) was idle and answered a read-only listing, then reported stopped. It was not resumed. The validator was run again on the idle research VM `dui-render-web` (`bx_8n7e9nby`), Node 24.22.1, from a `/tmp` copy of these inputs. Inbound stayed boat-only. The check printed `9 pass 7 loss image.fit=archive pixelProofs=ran` and the copy was removed. No port was published.
