# Web default interventions

Causal checks for four product-card defaults. The card is `drawModel` from [modelDocument.ts](../../../apps/canvas/src/features/model/modelDocument.ts). The reference is the run39 Chrome oracle, captured in two fresh targets at 390×844 and 1440×920. Channel delta is 20. This run does not change the product.

Each fixture gets one operation. Values are `margin: revert`, `margin: unset`, removal of `button{font:inherit}`, the card's own declared body font, or the archive declaration `margin-right: 12px`. Reference pixels are outputs.

| Fixture | Intervention | Inverse |
|---|---|---|
| text.run | `p { margin: revert }` | `p { margin: unset }` |
| list.items | `ul { margin: revert }` | `ul { margin: unset }` |
| control.action | remove `button{font:inherit}` | `button { font: 16px system-ui, sans-serif }` |
| navigation.destination | archive `a { margin-right: 12px }` | same length on `margin-left` |

Boat `bx_8n7e9nby`, Linux x86_64, Chrome 151.0.7922.108, Node 24.22.1. Reference repeat mismatch is 0 at both widths. Stock whole-frame counts reproduce the earlier measurement: 2808, 4583, 960, and 623.

```sh
experiments/style-wrapper-round2/web-default-interventions/run.sh
```

[Results](evidence/results.json) · [Operations](evidence/operations.json) · [Observations](evidence/observations.json) · [390 plate](evidence/plate-390.png) · [1440 plate](evidence/plate-1440.png)

## Counts

Whole-frame mismatch against reference A. Both widths agree.

| Fixture | Repeat | Stock | Intervention | Inverse | Negative | Verdict |
|---|---:|---:|---:|---:|---:|---|
| text.run | 0 | 2808 | 0 | 2808 | 2316 | supported |
| list.items | 0 | 4583 | 0 | 4583 | 3851 | supported |
| control.action | 0 | 960 | 252 | 960 | 252 | supported, 252 residual |
| navigation.destination | 0 | 623 | 0 | 1104 | 950 | supported for pixels |

Inverse versus stock is 0 for the paragraph, the list, and the button. The opposite anchor side moves away from both stock and the reference (1104).

## What the pixels support

**text.run.** Stock places the paragraph at y 0 with margin 0. `margin: revert` restores margin 16px and y 16, matching the reference ink box. Width stays 90, height stays 96, and the text is unchanged. The zero residual means glyph shaping does not account for the stock count of 2808.

**list.items.** Stock margin-top is 0 and the list origin is y 0. `margin: revert` restores margin 16px, origin y 16, and the same Alpha/Gamma boxes. Padding-left stays 40px. The zero residual accounts for the stock count of 4583. Row identity across insertion is not tested and stays open.

**control.action.** Removing `button{font:inherit}` changes the button from 55.28125×25 at 16px system-ui to 46.390625×21 at 13.3333px Arial, matching the reference. Border (2px outset) and padding (1px 6px) already matched, so they do not explain the count. The inverse, which writes the card's declared body font, stays on the stock box. The remaining 252 pixels match the enabled negative twin exactly (`interventionVsNegative` is 0). The card omits the `disabled` attribute. That omission is the residual. Activation is not tested.

**navigation.destination.** The model leaves `margin-right: 12px` unresolved on both logical sides. Painting that archive declaration moves the second link from x 43.78125 to x 55.78125. The first link stays at x 0. The whole-frame count goes from 623 to 0. `margin-left` with the same declared length moves the first link to x 12 and raises the count to 1104. Underline does not explain the stock count. The card still emits no `href` (`null` against `/inbox` and `/archive`). That difference does not contribute pixels. Extraction is unchanged, and back-stack behavior is not tested.

A separate UA page, not used as an input, computes paragraph and list margin as 16px and the button font as 13.3333px Arial under the same body font. Those outputs agree with the revert and removal arms.
