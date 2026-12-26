# Explicit inheritance of structured style lists

The model reader now accepts the exact v1 keyword `inherit` for transforms, filters, fill and mask layers, and explicit and implicit grid tracks on both axes. The request is resolved against the immediate parent's computed value. The child does not gain the property on omission. An unresolved winner cannot expose a previous list.

## Model checks

[accepted.json](accepted.json) records two input shapes for every property, a fixture and a model expanded from HTML. The probe replaced a single declaration in each shape and passed the JSON through `SourceModel::from_json`. All 553 properties accepted the keyword in both shapes. All 1,106 unresolved controls also passed. The recorded ledger status is input metadata. Neither validation nor this evidence changes a support vote.

## Drawing checks

[check.json](check.json) records 27 cases at 390 × 844 and 1440 × 920. Each triple starts with the same HTML-derived model. The probe removes the compiled cascade and varies only the child's target declaration, keeping the parent, source evidence and all other declarations fixed. The three variants request inheritance, copy the entire parent list literally or omit the declaration. Nine composite cases per size were excluded because the parent's whole list would represent a different operation.

The 54 inherited GPUI PNGs matched the corresponding literals byte for byte. All 54 omissions changed visible pixels. All 108 literal and omitted PNGs were byte-identical to the controls from `2a0aed16f0049a5f56e1a7b8add377b65f8631b6`.

The reference images came from Google Chrome for Testing 161.0.8219.4 rendering the original HTML. Each `rgb` count is the number of pixels with a channel difference greater than two. `eq` compares inheritance with the GPUI literal and `toggle` compares inheritance with omission. `sourceDelta` compares GPUI with the original CSS-driven GPUI run. The isolated model checks do not establish compiled CSS correctness.

- 44 triples matched Chrome without property-specific issues. The comparison records root font size and color scheme notices separately as `ambient`.
- Six mask triples matched pixels but retained offscreen group warnings, including on the literal controls.
- Four scale triples differed from Chrome by six pixels each on both inheritance and the literal. Omission matched Chrome.

## Example with ordered transforms

The [source page](contrast-list-multi-inherit.html) supplies a rotation and translation. [Omission](omit.json), [inheritance](inherit.json) and [literal](literal.json) can be drawn directly with `draw-models`. Each video shows those three unmodified GPUI frames in that order, 1.5 seconds each. The last two frames look identical.

| Viewport | Chrome | GPUI | Controls | Raw report |
| --- | --- | --- | --- | --- |
| 390 × 844 | [Reference](390/chrome-inherit.png) | [Inheritance](390/inherit.png) | [Clip](390/controls.mp4) | [Report](390/report.json) |
| 1440 × 920 | [Reference](1440/chrome-inherit.png) | [Inheritance](1440/inherit.png) | [Clip](1440/controls.mp4) | [Report](1440/report.json) |

## Nested masks

The model results above are from `3607991b386940472e99774430141945ca2ed921`. The [nested mask comparison](masks/README.md) tests the subsequent GPUI change independently. A child that paints only its own background exposed a separate failure that the earlier mask examples with descendants did not reveal.
