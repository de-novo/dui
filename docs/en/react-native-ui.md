English | [简体中文](../zh-CN/react-native-ui.md) | [한국어](../ko/react-native-ui.md)

# React Native mobile UI map

Start with the [first switch](react-native-next.md#first), [find a component](react-native-views.md#cases) or [choose a scenario](react-native-scenarios.md#topics). The RN `0.89.1` analysis covers iOS and Android. The full app path is `unverified`.

Start with a visible transition. [One button](react-native-entry.md#button) can change the label, the layer receiving the color and whether a press is available. Pin the project revision, package lock, platform, build variant, data, direction, viewport and font scale before comparing it.

<a id="map"></a>

## Where to start

### First mobile comparison

- [Decisions and blocking evidence](react-native-next.md)
- [First app screen, switch and acceptance checks](react-native-screen.md)
- [170 screen scenarios by topic](react-native-scenarios.md)

### Which entry or field?

- [Entry points and platform branches](react-native-entry.md) · [Root names](../evidence/react-native/0.89.1/entry/roots.tsv) · [First module per platform](../evidence/react-native/0.89.1/entry/modules.tsv)
- [Mobile views, system effects and all component cases](react-native-views.md)
- [Screen props, required names and overrides](react-native-props.md)
- [Value choices, defaults and boundaries](react-native-values.md)
- [Compound inputs, callbacks and payloads](react-native-events.md)

### Why does it look different?

- [Style fields, value boundaries and model paths](react-native-styles.md)
- [Style processors, transforms and paint](react-native-processing.md)
- [Appearance, dimensions, accessibility and remaining root names](react-native-environment.md)
- [Gestures, keyboard, animation and system surfaces](react-native-actions.md)

### Which build or host?

- [Build artifacts, Hermes and source identity](react-native-builds.md)
- [Headless observation and host cases](react-native-host.md)
- [Host fields and view configuration](react-native-host-inputs.md)
- [Fabric property paths and reset cases](react-native-fabric-props.md)

### Which view changed?

- [Android view updates](react-native-android-writes.md)
- [iOS Fabric updates](react-native-ios-writes.md)
- [App views, tabs and nested roots](react-native-app-views.md)
- [Starter screen and Android popup menu](react-native-companions.md)

### What can be compared?

- [Model conversion, recorded examples and limits](react-native-model.md)
- [Saved Yoga and GPUI geometry, models and pixel bounds](react-native-layout-evidence.md)
- [Official example screens and visual test targets](react-native-catalog.md)
- [Stored text and image reference checks](react-native-reference.md)

<a id="layers"></a>

## What each result can establish

| Stage | Keep for each case | Stop when |
| --- | --- | --- |
| Declaration | Selected export, file, owner, input, explicit value or omission, source range | A type name alone cannot choose the active branch. |
| Observation | Chosen state and action, mounted host identity, bounds, lines, accessibility tree, clock and event order | A resolved style or a JSX tag cannot establish a mounted view. |
| Conversion | Winning value and unit, condition, destination and loss reason | Keep a missing winner unresolved. Preserve a known style outside the vocabulary in `unmodeledStyle`. |
| Rendering | Versioned model, shared layout, paint, clipping and missing resources in both viewers | A known drawing failure needs `unrenderable` with the reason. |
| Verification | Separate iOS and Android observations at the same state. Record both viewers at 390 × 844 and 1440 × 920. | Keep missing comparisons `unverified`. Record source uncertainty as `unconfirmed`. |

[Saved Yoga comparison](react-native-layout-evidence.md#counts) covers 136 paired trees and 548 boxes. Its 88 omission trials span 41 style names and 42 paths. `flexBasis` occurs on different children. The [host](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/scripts/platforms/react-native-host/README.md) takes resolved views. Device text, rounding, input and paint need separate evidence. No app or viewer ran for this analysis. [Original record](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/.github/pr-evidence/react-native-layout/README.md)

[Roadmap](roadmap.md#visual-priority) · [Platform inventory](platform-inventory.md) · [Real screen](https://github.com/de-novo/dui/issues/2241) · [Host](https://github.com/de-novo/dui/issues/1495) · [Viewer checks](https://github.com/de-novo/dui/issues/2039)
