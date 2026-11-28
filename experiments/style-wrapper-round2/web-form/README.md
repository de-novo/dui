# Web control.edit

Causal capture for the web `control.edit` cell. The production card is `drawModel` from [modelDocument.ts](../../../apps/canvas/src/features/model/modelDocument.ts). The field wrapper is [fields.mjs](fields.mjs). It reads only frozen literal props `type`, `value`, `defaultValue`, `placeholder`, and `disabled`, then replaces each `[input]` mark with an inert input whose shown text is the plan `value`. [box.mjs](box.mjs) is separate: it paints the input node's own style declarations, which the card drops before style application. Neither file reads the Chrome document.

The paired reference measured 1,332 differing pixels at each width, and the card text was `[input][input]`. This run reproduces both.

Browser: Chrome/151.0.7922.108. Node v24.22.1. Boat `bx_b2433yv3`, inbound boat-only, loopback server, no published port. Captured 2026-11-28T19:04:43.997Z. Viewports 390×844 and 1440×920. Crop is the origin 360×300. Channel delta is 20. The delta was fixed before capture. Headless Chrome, device scale 1, light color scheme, reduced motion. The model sha256 is `7c587f4688bc17258d3fd93fe075ae45a71fac6b025f822a7178cbe59f3488ac`, the same bytes as the published 390 and 1440 fixture models. The card bundle sha256 is `1d456fa5415b6f92591f3beddda665f130047bca5100d62f9acb13df80d30f07`, built on that VM with esbuild 0.28.2 and ajv 8.20.0. Seven wrapper tests passed before the browser opened.

## Stage

Semantic mapping, then paint. `input` is outside the draw allowlist, so both nodes become the placeholder `[input]` and their declarations never paint. `drawModel` reports unresolved `input`. The section text is `[input][input]`.

## Props and DOM value

| Node | Frozen props | Left unread | Plan value | Repaired DOM value | Repaired DOM `aria-label` |
|---|---|---|---|---|---|
| `src/control-edit.tsx#Edit@0.0` | `defaultValue` `""` | `aria-label` `Name` | `""` from `defaultValue` | `""` | absent |
| `src/control-edit.tsx#Edit@0.1` | `defaultValue` `"Ada"` | `aria-label` `Name` | `"Ada"` from `defaultValue` | `"Ada"` | absent |

The model has no `type`, `placeholder`, `disabled`, `focus`, selection, caret, composition, or IME. The wrapper records those as unsupported model information and does not invent them. The fixture also has no handler or action. A separate test drops `onChange`, `action`, and `formAction` and does not call them. The repaired document contains no `form`.

Chrome's reference inputs do carry `aria-label="Name"`. The repaired inputs do not. With the authored box applied, the frames still match, so the painted result is the plan plus the model style, not the reference markup.

## What each arm changes

The field plan's `value` is what `applyPlan` writes to `input.value` and `input.defaultValue`. Editing that field leaves `authored.defaultValue` as it was read. The box object stays the same object for the empty, Bea, disabled, and focus arms.

| Arm | What changed | DOM of the second input | Crop and whole mismatch vs the Ada repair, both widths |
|---|---|---|---|
| Repair | plan value `Ada`, plus the model box | value `Ada`, enabled | 0 vs Chrome, 0 on the repair repeat |
| Empty plan | plan values set to `""` | value `""`; authored `defaultValue` is still `Ada` | 141 |
| Value `Bea` | plan value `Bea` | value `Bea`; authored `defaultValue` is still `Ada` | 111 |
| Disabled | plan `disabled` true | value `Ada`, disabled | 403 |
| Runtime focus | `focus()` after paint; the plan is unchanged | value `Ada`, field is the active element | 590 |

The Bea plan matches an independent Chrome page whose second value is Bea: 0 at both widths. The disabled plan matches an independent disabled control: 0. A recount of the stored PNGs with the same channel delta also matches the empty plan to the independent empty page at 0, and the focused repair to the focused Chrome page at 0. The same recount reproduces the capture job's 1,332, 0, and 1,390 counts. Those reference pages are served only to Chrome. `buildPlan` and `applyPlan` receive the model and the plan.

Focus, the caret, and the focus ring are runtime state. This capture calls `focus()` and does not implement IME or composition.

## UA visual defaults

On the repaired input and on the Chrome input, the computed control style matches completely: Arial at 13.3333px, black text, white background, `appearance: auto`, and a 2px inset border `rgb(118, 118, 118)` with 1px top padding and 2px left padding. The body font is 16px `system-ui`. The control font is the user agent's. None of those values are plan fields.

Without the model box, the same plan value still reads `Ada`, and the control uses the user-agent box: `inline-block`, 185×21, margin 0. The two controls sit on one line, and the second starts at x=185. That arm differs from Chrome by 1,390 whole-frame pixels and 1,353 crop pixels at both widths. The 37 pixels outside the crop are the part of the second control past x=360.

## Pixels

Nonblank counts a pixel whose channel is below 250. Every arm is above 20. A difference above 30 discriminates. Chrome's repeat is 0, so any positive count is outside repeat variation.

| Comparison | 390 whole / crop | 1440 whole / crop | Nonblank, whole, both widths |
|---|---:|---:|---:|
| Chrome repeat | 0 / 0 | 0 / 0 | Chrome 735, repeat 735 |
| drawModel vs Chrome | 1,332 / 1,332 | 1,332 / 1,332 | draw 727 |
| Fields only vs Chrome | 1,390 / 1,353 | 1,390 / 1,353 | fields 967 |
| Repair vs Chrome | 0 / 0 | 0 / 0 | repair 735 |
| Repair repeat | 0 / 0 | 0 / 0 | 735 |
| Empty plan vs Ada repair | 141 / 141 | 141 / 141 | empty 576 |
| Independent empty page vs Chrome | 141 / 141 | 141 / 141 | 576 |
| Bea vs Ada repair | 111 / 111 | 111 / 111 | Bea 735 |
| Disabled vs Ada repair | 403 / 403 | 403 / 403 | disabled 3,644 |
| Runtime focus vs Ada repair | 590 / 590 | 590 / 590 | focus 1,038 |
| Focused Chrome vs Chrome | 590 / 590 | 590 / 590 | focused Chrome 1,038 |

For every arm except the user-agent box, the whole-frame count equals the crop count. The 1,332-pixel loss sits inside the crop at both viewports. Disabled nonblank rises because the disabled control fills its 120×28 box with a gray background. The empty-page count of 141 and the focus count of 590 match the paired reference.

## Impact and repair site

The card loses the native field: 1,332 pixels at both widths, and both values are replaced by `[input]`. Mapping an inert input from the frozen value restores the DOM value and still leaves the user-agent box, 1,390 pixels from Chrome. Painting the model's own `display`, `width`, `height`, and `margin-bottom` on that input removes the difference. Further appearance changes come from the plan `value`, the plan `disabled` flag, or a runtime focus call.

[390px comparison](evidence/plate-crop-390.png) · [1440px comparison](evidence/plate-crop-1440.png) · [Raw frames](evidence/raw/) · [Measurements](evidence/results.json)

## Reproduce

Use the recorded Chrome build and Node version. From the repository root, the script copies the card source into a scratch tree, bundles it there, runs the wrapper tests, and captures on loopback. It does not modify the product card or the published measurement files.

```sh
sh experiments/style-wrapper-round2/web-form/run.sh
```

Set `CHROME` to the browser executable and `MODULES` to a directory that can hold `ajv@8.20.0` and `esbuild@0.28.2` when the defaults differ. The measured bundle digest is in `evidence/results.json`.
