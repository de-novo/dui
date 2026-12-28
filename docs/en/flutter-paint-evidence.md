English | [简体中文](../zh-CN/flutter-paint-evidence.md) | [한국어](../ko/flutter-paint-evidence.md)

# Flutter evidence for what appears on screen

[Value checks](flutter-paint-values.md) · [Lines and baselines](flutter-paint-text.md) · [Editing and selection](flutter-paint-controls.md) · [Screen cases](flutter-paint-cases.md) · [Table guide](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Start with the focused field, its insertion point and the next line of text.** An empty field can match while the caret in a word differs. A paragraph can match on first paint and differ after an update with the same inputs. Both happen in the archived comparisons.

| Screen symptom | What the evidence says | Check next |
| --- | --- | --- |
| Caret stays at the start | All 80 comparisons at nonzero insertion offsets differ. This path only records the SDK offset for measurement. Glyphs can also differ. | [`FP01–05`](flutter-paint-cases.md) · [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) |
| Wrong selection or handles | The model can hold a highlight and a handle style. Visibility still needs selection, trigger, control family and actual endpoint geometry. | [`FP06–09`](flutter-paint-cases.md) · [`selectionHandles`](flutter-paint-controls.md) |
| Text moves on a change | All 84 line baselines agree for a fresh start. Only 72 agree for an update. Keep both states and the return to the original value. | [`FP10–12`](flutter-paint-cases.md) · [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) |
| Popup, thumb, shadow or layer differs | Check available space, scroll axis, positive elevation or compositing context first. A failed earlier comparison can keep a value unsupported even with Flutter evidence. | [`FP13–17`](flutter-paint-cases.md) · [`pv2589–2601`](flutter-paint-values.md) |

## Which comparisons count

The [model](flutter-model.md) links Flutter inputs to 200 properties. [`properties`](../evidence/flutter/3.50.4/paint/properties.tsv) counts their concrete examples by the proof selected for GPUI. [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) retains every full value key. The 3,435 concrete examples include 3,271 supported examples and 164 other results. The 200 additional `unresolved` records are placeholders for missing values. These counts measure the shared renderer’s examples. They give no percentage of a Flutter screen.

| Selected source | Examples | Limit |
| --- | --- | --- |
| `browser` | 2,702 | A previously recorded comparison for a common value. No Flutter entry for these exact keys. |
| `flutter · direct` | 28 | The ledger reports a matching picture and an effect on removal in the recorded context. |
| `flutter · equivalent` | 402 | The case reuses a proven picture. Inspect the original reference, resolved value and deletion control. |
| `otherHost` | 139 | 106 have no Flutter record. Of the other 33, Flutter has 3 direct, 29 equivalent and 1 with no visible effect. |
| `unproved` | 154 | 47 earlier assertion failures, 96 without a host entry, 9 without an eligible result and 2 failed picture checks. |
| `placeholder` | 10 | Percentage lengths for backdrop blur, shadow offsets, blur, spread and border widths. |

The 430 Flutter selections cover 24 properties. On `caretColor=color`, `caretWidth=length:dp` and `scrollbarPlacement=left`, another host wins before a direct Flutter record. Conversely, `blendMode=plus` has a direct result (`ph001`) and an earlier failed assertion (`pv2589`). The aggregate stays unsupported. [`host`](../evidence/flutter/3.50.4/paint/host.tsv) keeps all 520 records across 509 keys. 483 keys fall in the 200 properties. The remaining 26 cover `pixelSnapping` and `scrollbarThickness`. Keep them outside the Flutter style input count until a source path is established.

## What to investigate first

For 43 properties with at least one unsupported example, [match the forms emitted by the registered writers](flutter-paint-values.md). Among the 164 unsupported examples, 31 match a direct form on 15 properties. Start with the 7 forms of the 5 properties that have no supported concrete example. Include a form only if the target screen can reach it. Preserve the remaining 133 for indirect, inherited, token, unit or other source checks.

The [original measurements and decision rules](flutter-paint-fields.md) remain versioned separately. This is a static recheck of existing files. No application or renderer ran. The next version, the two viewers, device input and a real application flow remain `unverified`. A future demonstration cannot substitute for this comparison.
