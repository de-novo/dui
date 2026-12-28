English | [简体中文](../zh-CN/flutter-paint-text.md) | [한국어](../ko/flutter-paint-text.md)

# Flutter line metrics before and after an update

[Findings](flutter-paint-evidence.md) · [Value checks](flutter-paint-values.md) · [Editing and selection](flutter-paint-controls.md) · [Screen cases](flutter-paint-cases.md) · [Table guide](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Compare the same paragraph twice.** First change the value while keeping the mounted paragraph. Then start a fresh process with that same value. Preserve a return to the previous value and a separate omission. An unchanged rectangle can conceal a shifted baseline.

## Visible inputs and limits

[`StrutStyle`](https://api.flutter.dev/flutter/painting/StrutStyle-class.html) supplies line metrics independently of visible glyphs. Preserve the [nullable fields](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L300), surrounding text and actual fonts. The [`fr3668` rule](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L16790) treats an empty value as absent. Its defaults for a supplied object include `system-ui`, 14 dp, `line-from-bottom` and `minimum`. `forceStrutHeight=true` selects `exact`. Do not materialize these defaults on every text node.

| Value | Condition in the pinned path | Measure |
| --- | --- | --- |
| `fontWeight` · `fontStyle` | [`FontWeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L65) asserts 1–1000. [Reader](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/kinds.rs#L311) checks integers in 1–1000. `ra582–585` default to 400 and `normal`. Preserve `italic` separately. | [Selected face and scaled size](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L48), ascent, descent and fallback. |
| `height` · `leading` | `ra586–589` require a positive height with a distribution and leading of 0 or more. Defaults are `normal` and `font`. Missing font metrics can leave the gap unresolved. | [Custom strut](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L82) needs family, size, weight, slant or line height. A leading value alone does not activate this path. |
| [`leadingDistribution`](https://api.flutter.dev/flutter/dart-ui/TextLeadingDistribution.html) | `ra590` maps `even` to 0.5 and keeps `proportional`. Record paragraph and strut values independently. | [Distribution and gap](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L102), line advance, metric baseline and actual ink. |

## First baseline in logical pixels

The [Flutter fixture](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/scripts/platforms/flutter-host/test/strut_resets_test.dart#L53) uses three lines at size 100 and an independent strut for all but `paragraph`. [GPUI `28c7a2338`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-strut-resets/README.md) uses the same declared inputs. These values from [`frames`](../evidence/flutter/3.50.4/paint/frames.tsv) are rounded to 4 decimals for 390×844 at 1×. The files keep full precision at both sizes and densities.

| Probe | Change | SDK before | SDK update | SDK fresh | GPUI before | GPUI supplied |
| --- | --- | --- | --- | --- | --- | --- |
| `paragraph` | `0.5 → proportional` | 105.0003 | 105.0003 | 120.0005 | 105.0003 | 120.0005 |
| `distribution` | `0.5 → proportional` | 105.7999 | 119.8542 | 119.8542 | 105.7999 | 119.8542 |
| `leading` | `0.3 → font` | 112.2999 | 82.2999 | 82.2999 | 97.2999 | 82.2999 |
| `height` | `1.5 → normal` | 105.7999 | 82.2999 | 82.2999 | 105.7999 | 82.2999 |
| `normal` | `italic → normal` | 83.7006 | 82.2999 | 82.2999 | 83.7006 | 82.2999 |
| `italic` | `normal → italic` | 82.2999 | 83.7006 | 83.7006 | 82.2999 | 83.7006 |
| `weight` | `400 → 700` | 82.2999 | 100.7004 | 100.7004 | 82.2999 | 100.7004 |

- `paragraph` has identical recorded input trees for `given` and `cold`. Only this probe changes between the two SDK pictures, by 2,529 pixels at 1× and 8,802 at 2× at each width. Cause unknown. In all 28 SDK restorations the initial pixels return.
- `leading` has a 15 pixel baseline difference before the change even though both advances are 133. Deleting `font` alone leaves the font gap in effect. Removing the winner over the earlier value reveals the difference.
- `weight` uses one numeric cell for both 400 and 700. Deleting that cell in the ordered control exposes the text weight. The captured picture cannot identify which declaration supplied identical ink.

## Agreement on the archived windows

| [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) | Rect | Width | Advance | Baseline | Height | Exact pixels | `visible=0` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `control` | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 | 0/28 | 28/28 |
| `set` | 28/28 | 84/84 | 56/56 | 72/84 | 24/84 | 0/28 | 24/28 |
| `fresh` | 28/28 | 84/84 | 56/56 | 84/84 | 24/84 | 0/28 | 28/28 |
| `absentVsOmitted` | 20/28 | 84/84 | 40/56 | 48/84 | 36/84 | 0/28 | 16/28 |
| `restored` | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 | 0/28 | 28/28 |
| `back` | 28/28 | 84/84 | 56/56 | 84/84 | 84/84 | 28/28 | 28/28 |
| `warmCold` | 28/28 | 84/84 | 56/56 | 72/84 | 84/84 | 24/28 | 24/28 |

The [independent counts](flutter-paint-fields.md) use absolute geometry error below 0.001. Even `fresh` has 999 pixels above 2 RGB steps at 1× and 1,980 at 2×. A neighborhood tolerance of 24 hides these residuals. A line metric height and a laid-out fragment height can refer to different quantities. Preserve both with the actual advances. No row proves general font support.
