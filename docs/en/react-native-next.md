English | [简体中文](../zh-CN/react-native-next.md) | [한국어](../ko/react-native-next.md)

# React Native · first screen and decisions

[UI map](react-native-ui.md) · [170 scenarios](react-native-scenarios.md) · [Build inputs](react-native-screen.md#pins) · [Comparison](#compare) · [Gaps](#gaps) · [Decisions](#decisions)

**The first question is whether dui can identify the exact screen.** For [#2241](https://github.com/de-novo/dui/issues/2241) use the [RNTester switch](react-native-switch.md#ownership) as a candidate. The source check found zero matches in 287 files under the existing discovery rule. No app, host or viewer was run here. The real app, its native frames and the complete viewer path remain `unverified`.


<a id="first"></a>

## Start with one row and its neighbor

Use [dui `3044c08e5b4fdb53ceb48845a03d260016adb473`](https://github.com/de-novo/dui/tree/3044c08e5b4fdb53ceb48845a03d260016adb473) and [RN `0.89.1` at `83347d9dad0e9049beaa0ed77826832534af0bc2`](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester). The [49 source digests](../evidence/react-native/0.89.1/screen/inputs.tsv) still match, including 6 dui files. The [stack entry](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/stacks.toml#L154) remains `experimental` at `0.79.0`. The committed iOS [lock and package](react-native-screen.md#pins) disagree on `0.89.0` versus `0.89.1`. Record the actual build graph, OS, variant, selected assets and map before pairing any result.

The future [CLI probe](react-native-screen.md#probe) is `dui map packages/rn-tester` at the pinned root. The [navigation filter](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/adapters/native-map/discover-js.mjs#L1371) misses [237 example files, 36 other files in the JS folder and 14 elsewhere](../evidence/react-native/0.89.1/screen/discovery.tsv). If the selected branch completes with [no declarations](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/adapters/native-map/discover-js.mjs#L1955), stop there. A deep link can identify the proposed reference. It cannot supply the [screen ID](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/crates/dui/src/native_capture.rs#L136) required to attach a recording.

Target `rntester://example/SwitchExample/basic`. Use `on-off-initial-off` as A and `on-off-initial-on` as B. Keep the same two instances through the sequence. Use the [case definitions](react-native-screen-cases.md#series) as predictions.

| Trial | Expected labels for A, B | First comparison |
| --- | --- | --- |
| Cold start | `Off, On` | A requests `purple`. Record the resolved B track, thumb and both label boxes. |
| [Tap A](react-native-screen-cases.md#rn105) | `On, On` | A requests `yellow`. Check the new label, thumb endpoint, committed value and unchanged B. |
| Tap B | `On, Off` | Confirm that only B changes. Preserve event order, focus, action availability and each platform's chosen colors. |
| [Theme](react-native-screen-cases.md#rn110) and [larger text](react-native-screen-cases.md#rn111) | `On, Off` | Change each separately. Check inherited colors, line ends, clipping and next hit. Restore the environment. |
| Tap A, then B | `Off, Off` → `Off, On` | Compare the last frame with a fresh load. Account for retained focus separately. |


<a id="compare"></a>

## Which evidence can be reused

| Layer | Flutter [#2038](https://github.com/de-novo/dui/issues/2038) | React Native iOS | React Native Android |
| --- | --- | --- | --- |
| [Build](flutter-builds.md) | Pin Dart, engine, mode, fonts and assets. | [Xcode](react-native-builds.md#ios) target, resolved pods, bundle, map, resources and app. | [Gradle](react-native-builds.md#android) variant, Metro bundle, Hermes mode, map, resources and installed package. |
| [Simulator-free candidates](https://github.com/de-novo/dui/issues/1495) | [Widget tests](flutter-host.md) pump selected test code. Keep test binding and app identity distinct. | [Fantom](react-native-host.md#fantom) can exercise selected Fabric tests. UIKit drawing and the system keyboard remain open. | [Yoga](react-native-layout-evidence.md#counts) compares resolved boxes on either OS. It cannot supply Android theme insets, glyphs or native input. |
| First action | [Compass](flutter-next.md#first-screen) changes the guest count and advances to a card. | Inspect [`value`, tints and reuse](react-native-ios-cases.md#rn159) before and after a tap. | Inspect [`on`, `enabled` and the active track](react-native-input-cases.md#rn145) on the same control. |
| Independent reference | Compare [tree, semantics and paint](flutter-observations.md) with a same-state app. | Record native frame, label metrics, focus order, colors and accepted action. | Record native frame, density, theme, measured text, hit target and accepted action. |

Fantom and Yoga have different roles on both RN targets. Check [isolation](react-native-host.md#limits) with a fixed clock, seeded randomness, controlled inputs, no live network, a memory cap and a deadline across the whole process. The developer's own build still needs an execution record. Keep [static discovery](react-native-host.md#dui) labeled. The default path starts no browser, emulator or simulator. On launch failure, a stall, timeout, missing service or stale result, preserve the last confirmed stage and the reason.


<a id="gaps"></a>

## Locate the first lost fact

Read the figures by layer. Adding declarations, placements, active registrations, grouped keys and saved examples would count the same feature repeatedly. [#2033](https://github.com/de-novo/dui/issues/2033) keeps the SDK inventory independent of the converter.

| Start here | Recorded scope | What can still go wrong |
| --- | --- | --- |
| [Public inputs](react-native-props.md) | 26 primary and 6 preview entries, 3275 distinct component and field pairs. [592 declarations and 2308 alternatives](react-native-values.md#domains). | One owner can hide another. Keep conditional required fields, omission, explicit null, empty content and range boundaries. |
| [Styles](react-native-styles.md#gaps) | 157 SDK paths, 163 registry inputs, 154 shared paths, 3 SDK-only and 9 registry-only paths. | [Trace admission](react-native-style-admission.md) for `pointerEvents`, `userSelect` and `cursor`. Check removal against a fresh mount. Keep the extra borders outside the nested style table. |
| [Host](react-native-host-inputs.md#lookup) | 28 registrations, 397 declarations, 3004 host and field positions. [Fabric](react-native-fabric-props.md) has 505 owner and key pairs. | A wrapper can consume, rename or construct an input. Trace the selected OS, node, previous value, reset and event separately. |
| [Native writes](react-native-android-writes.md) and [reads](react-native-ios-writes.md) | 436 Android owner and key rows, 171 iOS class and member pairs. | [Border sides](react-native-android-cases.md#rn148) can collapse. [Image blur](react-native-ios-cases.md#rn160) can complete after reuse. Compare the current frame owner. |
| [Official examples](react-native-catalog.md#totals) | 138 UI registrations among 166, with 1206 example positions. | Check route, flags and actual selection. A [capture request](react-native-visual-tests.md) can miss the pressed frame. |


For an unmatched [name](../evidence/react-native/0.89.1/fabric/names.tsv) choose the next check by channel. Of 638 spellings, 425 have a raw key. For the other 213, apply these rules in order.

1. **80 with a host declaration.** Of these, 51 carry the event role. Check [listener registration](react-native-view-config.md#cross). For `id` and accessibility inputs follow [view normalization](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L66) into `nativeID` and the merged state.
2. **101 more with a public declaration.** Check the JS owner, child, list window or callback first. [Text input](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L581) forwards `experimental_acceptDragAndDropTypes` under `acceptDragAndDropTypes`. [Scroll](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1935) drops the prefix from `experimental_endDraggingSensitivityMultiplier`.
3. **32 remaining names.** Check style preprocessing, aggregated members and native setters. For the reverse check, 36 raw names lack all three of public, host and SDK style spellings. Of these, 27 start with `border`. Use the [actual surface](react-native-fabric-defaults.md) before calling any a missing feature.

<a id="model"></a>

## Keep conversion and drawing independent

[Model examples](react-native-model-proof.md) were counted at [`6097c9730`](https://github.com/de-novo/dui/tree/6097c97309634a3e3ff09743d3a845bd0f4aae17). At the handoff revision, the [96 property records](../evidence/react-native/0.89.1/model/destinations.tsv) still select the same 1971 example cells. Their stored labels cover 1818. The remaining 153 split into 96 unresolved values, 5 concrete placeholders and 52 with no official proof. This does not establish RN screen support. For [rounded image fill](react-native-model-cases.md#rn115) check the source, resolved paint and pixels independently.

The schema has since added [placeholder conditions](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L6329), [inline image data in fills](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L10078) and [history steps](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L444). Recheck RN inputs, resource bytes, route ownership and consumers before reusing any field. Keep missing observations `unverified`, known unrepresented style winners in `unmodeledStyle` and drawing limits `unrenderable` with a reason.


Of [216 stored trees](../evidence/react-native/0.89.1/layout/trees.tsv), 136 have paired Yoga and GPUI records. Across 548 boxes, 83 of 2192 coordinates differ. The largest absolute difference is `0.0000610351564`, within that check's `0.001` tolerance. The other 80 trees have Yoga evidence alone. Verify text, clips, assets, focus and pixels independently in [both GPUI entries](https://github.com/de-novo/dui/issues/2039) at 390 × 844 and 1440 × 920. Save each OS reference and both original viewer frames before any crop.

<a id="decisions"></a>

## Decisions before implementation

| Question | Recommendation | Evidence that would change it |
| --- | --- | --- |
| Keep RNTester if discovery is empty? | Keep it for the paired state comparison. First prove a general association between source, mounted route and instance. | A shipped CLI result identifies the same instance after a clean run and a save. A title, URL or imported screenshot alone is insufficient. |
| Which host can replace the labeled preview? | Retain the preview pending a bounded official host trial with a pinned build. | A repeatable initial frame, action and subsequent state agree with independent references. Check [service loss and stale output](react-native-screen-cases.md#rn113) as negative controls. |
| Which model change comes first? | Trace the first visible difference through [RN120](react-native-model-cases.md#rn120). Keep state, semantics, units, resource identity, bounds and provenance separate. | With an observed input, show whether the loss happens in conversion, shared layout or drawing. Add a shared concept only for a confirmed gap in expression. |

Follow the [visual order](roadmap.md#visual-priority). Web v0.0.1 → Flutter v0.0.2 → React Native v0.0.3 → iOS v0.0.4 → Android v0.0.5. At the RN step, integrate and recheck the first action before expanding the sequence. Rerun earlier platform checks on the same revision. [Flutter qualification](https://github.com/de-novo/dui/issues/2048) and [release approval](roadmap.md#release-gate) remain separate. Publication stays paused. After each platform's visual work, [two distinct popular open-source demos per framework](https://github.com/de-novo/dui/issues/2247) illustrate the result without contributing to support decisions.
