English | [简体中文](../zh-CN/android-inputs.md) | [한국어](../ko/android-inputs.md)

# Android inputs and model gaps

[Screens](android-ui.md) · [Controls](android-controls.md) · [Model](source-model.md) · [Evidence files](../evidence/android/model/dui.tsv)

At [`1c52849964d004075f88f1a973eb6bba32444f2a`](https://github.com/de-novo/dui/commit/1c52849964d004075f88f1a973eb6bba32444f2a), the [matrix](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/support-matrix.v1.json) identifies possible property destinations for 1,301 of 2,142 registered input paths. A destination is a place to check a conversion. It says nothing by itself about source detection, executable state, effective values, rendered appearance or accessibility. The unit here is a rule path. Overloads and state combinations need separate trials.

## Trace either direction

| Measure | Views / XML · `Android` | `Compose` |
| --- | --- | --- |
| Paths · [Views](../evidence/android/model/views/paths.tsv) · [Compose](../evidence/android/model/compose/paths.tsv) | 661 | 1,481 |
| Definitions with destinations / without | 288 / 1 | 311 / 1 |
| Aliases with destinations / without | 140 / 7 | 562 / 1 |
| Bundles / explicit reasons | 120 / 105 | 166 / 440 |
| Paths with destinations / several destinations | 428 / 172 | 873 / 433 |
| Distinct input and property pairs | 1,385 | 1,984 |
| Properties / affect geometry / inherited | 163 / 100 / 47 | 190 / 102 / 55 |
| `writes.tsv` · [Views](../evidence/android/model/views/writes.tsv) · [Compose](../evidence/android/model/compose/writes.tsv) | 385 | 824 |

Start from `input`. Its `source` and 0-based JSON `pointer` locate a [native record](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/input/native.v1.json) or a [platform group](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/rules/input/native-inputs/android.v1.json). For an alias, retain its part, state and owner, then join `alias` to `definition`. Follow ordered `writeIndex` entries, selecting a branch only after resolving its selector. Expand maps, mirrors and additional destinations. Apply `directAlso` only on the registration that declares it, following the [collector](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/tools/check/src/matrix/sources.rs#L74-L109). A dash denotes an absent field. The pinned record resolves any ambiguity about types, defaults or ordering.

The 385 and 824 rows include partial, conditional and compound writes. Compose expands 14 selected writes into 28 branch rows. Examples include parent axis, scrollbar orientation and paint style. A property in the union can be inactive in the selected state. The `flags` column preserves options such as precedence, grouped resolution and assignment. A converter default need not be an SDK default.

Reverse the join through [231 properties](../evidence/android/model/concepts.tsv) and the per-family tables · [Views](../evidence/android/model/views/properties.tsv) · [Compose](../evidence/android/model/compose/properties.tsv). There are 122 shared, 41 reached only here from Views and 68 only from Compose. Shared names do not imply equal units, lifecycle or layout. Preserve `dp`, `sp`, pixels, parent constraints and effective direction.

## Inputs without a direct style property

| Reason | Views | Compose | What to check next |
| --- | --- | --- | --- |
| `surroundings` | 80 | 96 | Find the theme, parent, inherited value, placement or other node. Record the environment that chose it. |
| `component` | 0 | 116 | Trace constructor arguments, content slots, parts and control state. |
| `layout-result` / `measure-code` | 0 / 0 | 60 / 35 | Record the actual measurement, alignment line, constraints and placement pass. |
| `not-visual` / `not-a-style` | 13 / 2 | 54 / 51 | Check the next action, semantics and visible consequences. Preserve `contentDescription` separately from displayed text. |
| `resource` / `context` | 6 / 2 | 9 / 17 | Resolve the variant, resource, active owner and theme chain. |
| `device` / `runtime-state` | 2 / 0 | 0 / 2 | Capture the actual window or active runtime value. |

Within the reason rows, 80 Views and 69 Compose paths have `separate` rules. These counts overlap the table. Resolve bundles such as `R.attr.textAppearance` before choosing winners. Separately, the 8 Views `noWrites` paths are tint modes. The 2 Compose paths describe scrollbar orientation. A value can select a branch without writing a property of its own.

## Compare values independently

The [host value table](../evidence/android/model/host-values.tsv) reduces 690 observations to 678 platform and cell combinations using the [matrix order](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/tools/check/src/matrix/evidence.rs#L187-L228). The [property totals](../evidence/android/model/host-comparisons.tsv) count the strongest record for each. Direct means removing the value changed the picture in a proven case. Equivalent reuses a proven picture. A test with no visible effect or a mismatch cannot prove a match.

| Population | Properties | Direct | Equivalent | No visible effect | Unequal |
| --- | --- | --- | --- | --- | --- |
| Views | 31 | 39 | 351 | 3 | 0 |
| Compose | 24 | 31 | 244 | 10 | 0 |
| Views · with input route | 28 | 36 | 315 | 2 | 0 |
| Compose · with input route | 22 | 30 | 242 | 9 | 0 |

Views includes comparisons for `overflowClipRadius`, `elevationUnderBox` and `pixelSnapping` without a registered property route there. Compose includes `pixelSnapping` and `flexShareRounding` under the same condition. Only `lineHeightMode` and `caretColor` have both input links and host results on both sides. For `caretColor` the Views record has no visible effect. Separate the effect of hiding a caret from the effect of drawing one in a new color.

The [GPUI ledger](../evidence/android/model/viewer.tsv) excludes one `=unresolved` sentinel per property from the raw totals in `properties.tsv`. Of the 231 properties, 174 have all recorded concrete examples supported, 53 only some, and 4 none. A concrete placeholder remains in the denominator. GPUI examples may use other toolkits or Chrome. These counts cannot establish Android parity.

| First property to isolate | Supported / concrete | Independent trial |
| --- | --- | --- |
| `fallbackFontSpacing` | 0 / 4 | Keep the same family and change only the need for a fallback font. Compare ascent, descent, line boxes and clipping. |
| `slotPlacement` | 0 / 10 | Keep the label and icon fixed. Swap the content position and check occupied space, touch bounds and reading order. |
| `tallScriptGlyphVariant` | 0 / 5 | Compare a tall script with Latin in the same line and record actual font selection and baseline. |
| `grainTexture` | 0 / 3 | Keep geometry and input fixed, compare an effect-off frame and repeated effect-on frames. Preserve randomness or time dependencies as gaps. |

Keep declaration and effective value distinct. Use the converter’s `unresolvedStyle` evidence for unresolved inputs. Retain an effective style concept the model cannot express in `unmodeledStyle`. Treat an undrawable value as a renderer gap and include the reason. Missing observations stay unverified.
