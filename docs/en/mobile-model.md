English | [简体中文](../zh-CN/mobile-model.md) | [한국어](../ko/mobile-model.md)

# Mobile UI · trace a model property

[First screens](mobile-comparison.md) · [Source model](source-model.md) · [By property](../evidence/mobile/comparison/properties.tsv) · [By source](../evidence/mobile/comparison/scopes.tsv)

**Start with the visible difference and identify the owner.** A value may belong to a control part, child, ancestor, overlay or system surface. Match the winning input to that occurrence before checking the shared property. Resolve interaction state, semantics and actions separately. This review changes no model or verdict.

## What a link means

At `0540e6d5d7933bbe43bdd7ec27831f2c2687265d` the 6 framework groups lead to 353 different property names. Only 45 names occur in all 6, while 122 occur in one. QuartzCore adds 19 others for a union of 372. Retain concepts by their visible meaning even if only one toolkit supplies them. These counts cannot rank platforms or estimate support.

| Input scope | Keys | With destination | Other keys | Pairs | Properties | Only here among 6 |
| --- | --- | --- | --- | --- | --- | --- |
| [`Flutter`](../evidence/flutter/3.50.4/registry/receivers.tsv) | 3,740 | 2,568 | 1,172 | 8,474 | 200 | 38 |
| [`React Native`](../evidence/react-native/0.89.1/style/links.tsv) | 163 | 163 | 0 | 278 | 96 | 3 |
| [`SwiftUI`](../evidence/ios/catalog/paths.tsv) | 901 | 328 | 573 | 730 | 145 | 11 |
| [`UIKit`](../evidence/ios/catalog/paths.tsv) | 1,468 | 549 | 919 | 1,105 | 176 | 23 |
| [`Compose`](../evidence/android/model/compose/paths.tsv) | 1,481 | 873 | 608 | 1,984 | 190 | 28 |
| [`Views/XML`](../evidence/android/model/views/paths.tsv) | 661 | 428 | 233 | 1,385 | 163 | 19 |
| [`QuartzCore`](../evidence/ios/catalog/paths.tsv) | 161 | 88 | 73 | 137 | 88 | — |

Count a pair once by the full input path and property name. Keep aliases distinct from one another and keep the platform prefix. Group `SwiftUI` and `SwiftUICore` together. Retain `QuartzCore` separately to avoid attributing a layer to both UI frameworks. The last column excludes it from the comparison. A missing destination can mean a composite input, a non-style fact, an empty write, an unresolved route or a different rule.

React Native counts registered style paths. The [SDK comparison](react-native-styles.md) finds 154 common spellings, 3 SDK-only and 9 registry-only, so 0 in “Other keys” still leaves questions open. The [Flutter receiver list](flutter-registry.md) counts selected members. For [iOS](ios-inputs.md) and [Android](android-inputs.md), one input can supply several properties. Keep these different starting sets intact.

## Read one row in both directions

1. Look up `fontSize` in the property table. Follow `matrixPointer` to index 41 of `modelProperties` in [`rules/support-matrix.v1.json`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/rules/support-matrix.v1.json). Read `sourceInputs` for each platform. The counts are 182 Flutter, 1 React Native, 3 SwiftUI, 18 UIKit, 3 Compose, 3 Views and 1 QuartzCore. These are candidate paths. Compare unscaled input, environment, actual font, applied size, runs, wrap, baseline and clipping on the same frame.

2. Reverse the join using [Flutter destinations](../evidence/flutter/3.50.4/registry/destinations.tsv), RN `path` before alias collapse and each native `properties` list. Compare both set differences with the 5 selected matrix sources. For 8,575 input keys, 4,997 have a destination. All 14,093 pairs agree in this revision. Keys with no property stay in the source tables. The flags `affectsGeometry` and `inherited` describe the model, independent of whether a particular use changes a frame.

<a id="switch"></a>

## A switch can look right and still fail

Separate a request, the value accepted by the owner, the visible part and the accessible next action. For a tap capture the prior state, first feedback, callback count, accepted value, settled pixels, announced value and second attempt. A correction can return the thumb to its initial position.

| Source | What to compare | False positive to reject |
| --- | --- | --- |
| [Flutter](https://api.flutter.dev/flutter/material/Switch-class.html) | Check `value`, availability of `onChanged` and the winning thumb and track colors in the current state. | Change the proposed value without accepting it in the owner. A callback alone cannot prove the next frame. |
| [React Native](react-native-switch.md#platform) | There are 0 RN style links for `controlThumbColor`. Trace [`thumbColor` and `trackColor`](https://reactnative.dev/docs/switch) through [host fields](../evidence/react-native/0.89.1/inputs/declarations.tsv). | `RN106` rejects a write. Distinguish iOS animation from Android input gating and the JS commit. |
| [SwiftUI](ios-swiftui.md#is03) | Trace a binding through the same identity, then change identity. In `IS04` compare ancestor and child enablement. | Verify effective state and exposed actions. `Toggle` can resolve to another presentation. |
| [UIKit](ios-uikit.md#iu02) | The 2 UIKit `controlTrackColor` paths refer to a progress view and a slider. Check [`UISwitch.onTintColor`](https://developer.apple.com/documentation/uikit/uiswitch/ontintcolor) independently. Its exact style key is absent. | The earlier [`thumbTintColor`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/.github/pr-evidence/uikit-switch-tint/README.md#L1-L5) case retained blue in the model while the reference thumb stayed white. Compare actual part fill and state on the selected SDK. |
| [Compose](https://developer.android.com/reference/kotlin/androidx/compose/material3/SwitchColors) | Check all 4 combinations of enabled and checked for `SwitchColors`. Keep thumb, track and icon apart. | Tap the outside label in `AC02` and `AR02C`. Only the latter row requests a change. |
| [Views/XML](https://developer.android.com/reference/android/widget/Switch) | The [attribute list](../evidence/android/sdk/attributes.tsv) routes `thumbTint` and `trackTint` to different properties. Inspect `checked` and `contentDescription` outside those routes. | In `AV01` recheck the thumb after layout. A tint or a matching name in another library cannot establish state or delivery. |

## Where to record a gap

Keep unknown resolution, a missing shared concept, layout error and missing drawing separate. For a known winning style that the versioned model cannot express, retain `unmodeledStyle` and provenance. Never apply the raw input in a renderer. A missing action, focus transfer, accessible state or window owner needs its own evidence. Test a shared concept only after locating a real difference.

## Revision check

[7 baselines](../evidence/mobile/comparison/matrix.tsv) retain the same 6 matrix sections including `modelProperties`. The differences are confined to Web replay sections. The [12 earlier ledgers](../evidence/mobile/comparison/ledgers.tsv) refer to 222 distinct files in 275 rows. The [11 changed references](../evidence/mobile/comparison/changes.tsv) cover 7 files, including the matrix, documentation and 3 description-only rule edits. Recheck these sources after any update. A matching file cannot stand in for execution of a migrated reader.
