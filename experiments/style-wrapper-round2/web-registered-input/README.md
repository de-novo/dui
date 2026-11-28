# Web registered control.edit

Paired proof that `control.edit` goes through the existing registry, then a native inert text input, then the model's own box. The reader is [read.mjs](read.mjs). It calls `compile().extract` and `lower` in [registry.mjs](../../platform-style-rules/registry.mjs). The drawer is [drawer.mjs](drawer.mjs). The box is [box.mjs](box.mjs). The drawer reads operation `text-input` and fields `value`, `hint`, and `enabled`. It does not import the registry, copy residual fields, set `aria-label`, call `focus()`, or draw IME.

The production card is `drawModel` from [modelDocument.ts](../../../apps/canvas/src/features/model/modelDocument.ts). `input` is outside the tag allowlist, so both nodes become `<small>[input]</small>`. The section root keeps its model id. The drawer replaces those marks by walking the model element tree inside that card, not by document order of `[input]`.

The earlier [web-form](../web-form/README.md) pilot is unchanged. Its plan reads props directly and replaces `[input]` marks in document order. This run uses the registry path and the same Chrome build. The overlapping pixel counts match that pilot.

Browser: Chrome/151.0.7922.108. Node v24.22.1. Captured 2026-11-28T19:35:33.884Z. Viewports 390×844 and 1440×920. Crop is the origin 360×300. Channel delta is 20. Headless Chrome, device scale 1, light color scheme, reduced motion, loopback `127.0.0.1` only. The model sha256 is `7c587f4688bc17258d3fd93fe075ae45a71fac6b025f822a7178cbe59f3488ac`. The card bundle sha256 is `9687a4adf0f3b8ab99971f956ea5678627056117501d65aa227ef65d33a49b1c`, built on the VM with esbuild 0.28.2 and ajv 8.20.0. Twelve reader tests passed before capture. All 63 capture checks passed.

## Live table

`loadRules` read `platforms/*.json`. The web `control.edit` cell is read `input:text`, draw `text-input`, loss `ua-appearance-ime`, fields `value`, `hint`, `enabled` in that order. `platforms/next` was not loaded.

## Frozen inputs

| Node | Path | Frozen props | Plan | Drawn DOM |
|---|---|---|---|---|
| `src/control-edit.tsx#Edit@0.0` | `[0]` | literal `defaultValue` `""`, literal `aria-label` `Name` | `value` `""`, `valueFrom` `defaultValue` | `type=text`, value `""`, no placeholder, enabled, no `aria-label` |
| `src/control-edit.tsx#Edit@0.1` | `[1]` | literal `defaultValue` `"Ada"`, literal `aria-label` `Name` | `value` `"Ada"`, `valueFrom` `defaultValue` | `type=text`, value `Ada`, no placeholder, enabled, no `aria-label` |

Absent `type` stays the table's text operation. A literal `value`, including `""`, wins over `defaultValue`. A literal `defaultValue`, including `""`, is copied into neutral `value` and also kept as residual `defaultValue`. A runtime `value` stays unknown: the field is omitted, and a literal `defaultValue` remains residual only. Absent value and `defaultValue` omit the field. The drawer assigns `value` only when the field is present.

`aria-label` is residual. Lowering keeps it in `platformFields` and records `platform-specific-field`. The independent Chrome page copies that residual string onto the input. The drawer does not. Both frames still match, so the painted result is the plan plus the model box.

Focus and IME are not registry fields. This capture does not call `focus()` and does not draw composition, caret, or selection. The probed active element is `BODY` on the registered card and on the Chrome page. Both registered inputs report `focused: false`. The loss string recorded on the plan is `ua-appearance-ime`.

## Unsupported inputs

A type other than text is not lowered. The plan keeps `fields: {}`, the source operation, the residual literals, the registry diagnostic `unsupported-source-operation`, and a local `unsupported-input-type` or `runtime-unknown` note.

| Case | Operation | `valueFrom` | Residual | Drawer |
|---|---|---|---|---|
| checkbox | `input:checkbox` | `defaultValue` | `value` `"no"`, `defaultValue` `"no"` | leaves `<small>[input]</small>` |
| password | `input:password` | `value` | `value` `"secret"` | not lowered; fields stay empty |
| email | `input:email` | `absent` | `{}` | not lowered |
| runtime type | `input:unknown` | `defaultValue` | `defaultValue` `"Kept"` | not assumed to be text |

## Scoped lookup

A loose `<small>[input]</small>` and a twin section `src/other.tsx#Twin@0` were inserted before the card. The twin has its own input at child path `[0]` with plan value `Other`. `applyCard` replaced the two marks inside `src/control-edit.tsx#Edit@0` and left the loose mark and the twin mark as `[input]`. The drawn inputs carry `data-model-node` `…@0.0` and `…@0.1`. The same probe ran in Chrome through `DOMParser` before the screenshots. The box walk uses the same card root and does not style the twin.

## Plan edits

Edits clone the plan and change one neutral field. `valueFrom` and residual `defaultValue` stay as read.

| Arm | Change | Crop and whole mismatch vs the registered card, both widths | Vs its own independent page |
|---|---|---:|---:|
| Registered | plan value `Ada`, plus the model box | 0 vs Chrome, 0 on the repeat | |
| Value `Bea` | `value` on `…@0.1` | 111 / 111 | 0 |
| Hint | `hint` `"Hint"` on the empty field `…@0.0` | 139 / 139 | 0 |
| Disabled | `enabled: false` on `…@0.1` | 403 / 403 | 0 |

## Pixels

Nonblank counts a pixel whose channel is below 250. A crop mismatch above 30 discriminates. Chrome's repeat is 0.

| Comparison | 390 whole / crop | 1440 whole / crop |
|---|---:|---:|
| Chrome repeat | 0 / 0 | 0 / 0 |
| drawModel vs Chrome | 1,332 / 1,332 | 1,332 / 1,332 |
| Drawer only, no box, vs Chrome | 1,390 / 1,353 | 1,390 / 1,353 |
| Registered vs Chrome | 0 / 0 | 0 / 0 |
| Registered repeat | 0 / 0 | 0 / 0 |
| Bea vs registered | 111 / 111 | 111 / 111 |
| Hint vs registered | 139 / 139 | 139 / 139 |
| Disabled vs registered | 403 / 403 | 403 / 403 |

Nonblank whole counts are the same at both widths: Chrome and registered 735, card 727, drawer-only 967 (930 inside the crop), hint 898, disabled 3,644. The 37 pixels of the drawer-only arm outside the crop are the second user-agent control past x=360. With the box applied, computed style on the filled input matches Chrome: `display:block`, 120×28, `margin-bottom:8px`, Arial 13.3333px, black on white, `appearance:auto`, 2px inset border `rgb(118, 118, 118)`. Without the box the control is `inline-block`, 185×21, margin 0.

[390 crop plate](evidence/plate-crop-390.png) · [1440 crop plate](evidence/plate-crop-1440.png) · [390 frame plate](evidence/plate-frame-390.png) · [1440 frame plate](evidence/plate-frame-1440.png) · [Raw frames](evidence/raw/) · [Measurements](evidence/results.json)

## Provenance

Boat sandbox `bx_yvwx9hk6` (`dui-render-grid`), the id in the shared grid file under `$(cat /tmp/dui-grid-round)`. Linux 6.8.0-117-generic. Inbound `boat-only`, so `boat push` and `boat scp` are closed. Sources went up with `PUT /api/v1/sandboxes/bx_yvwx9hk6/files` (`encoding: base64`, 31,123 bytes) and came back with `GET` on the same route. No public port, no paid feature, no token, `--no-env`, TTL 1800. Chrome was already `/usr/bin/google-chrome` on that disk.

The successful resume was logged at 2026-11-28T19:35:24Z after a flock check: start counts `[0, 38, 144]` against caps `[8, 45, 150]`, `vmHoursRemaining` 301.49 of 555.56, `nextStartDollars` 0, keep-going off, state `stopped`. Stop `stop_c5e6b4b687bc86ca` was not forced. State `stopped`, snapshot `completed` at 2026-11-28T19:35:47.277Z. An earlier resume at 19:33:55Z stopped at 19:34:06Z after a reader comment matched a banned fixture word. It produced no pixels. The log lines are `stop`, not starts.

```sh
CAPTURE_VM=bx_yvwx9hk6 sh experiments/style-wrapper-round2/web-registered-input/run.sh
```
