English | [简体中文](../zh-CN/ios-controls.md) | [한국어](../ko/ios-controls.md)

# iOS controls and missing appearances

[iOS UI](ios-ui.md) · [Style inputs](ios-inputs.md) · [Host limits](ios-host.md) · [122 control trials](ios-control-inputs.md)

**A switch can change without a style write.** Follow [`SwiftUI.Toggle` and `UIKit.UISwitch`](../evidence/ios/catalog/controls.tsv) to the shared `switch` kind. In the [argument table](../evidence/ios/catalog/arguments.tsv), `isOn` supplies `checked`, `isEnabled` equal to false supplies `disabled`, and `isHighlighted` supplies `pressed`. A SwiftUI `toggleStyle` of `button` changes the kind to `toggle-button`. Keep the style selection, effective state, event and visible change separate.

Apple documents [`UISwitch.isOn`](https://developer.apple.com/documentation/uikit/uiswitch/ison) and [`UIControl.isEnabled`](https://developer.apple.com/documentation/uikit/uicontrol/isenabled). Neither has an identically named style key here. For the first action, compare a user tap with a direct value assignment. Check the callback count independently of the knob position.

## Count declared bindings once

| Bindings | Names | Distinct starting kinds | Check |
| --- | --- | --- | --- |
| SwiftUI | 54 | 38 | 5 entries inherit `SwiftUI.Button` via `like`. Preserve local arguments and owner identity. [`SwiftUI.Sheet`](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/input/content.v1.json#L911) is a table name produced from `sheet`. |
| UIKit | 68 | 55 | Several controllers can use the same kind. Compare the action and selected content for each controller. |
| Union | 122 | 67 | 26 shared kinds. [Short names](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/names.rs#L63-L109), styles, states and variants do not add declarations. |

The 72 raw argument rules include 24 shared keys (`*`) and 48 class entries. The [reader](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/bindings.rs#L122-L189) first decides the kind, applies ordinary values and then overrides. Check class rules before shared ones. Explicit null such as `SwiftUI.Slider.label` is consumed without a write here. Test a missing, unknown and explicit value separately, including accessible output.

<a id="panels"></a>

## Which panels have measured values?

The [earlier inventory](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/docs/en/platform-inventory.md#L1425-L1436) grouped 12 kinds together. [Matching them again](../evidence/ios/catalog/panels.tsv) finds 7 in [`uikit`](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/controls/uikit.v1.json) with 15 corresponding case keys from [simulated iPhone 17, iOS 26.5, English](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/controls/measured/ios-panels.v1.json). Their 22 `open` entries limit what the look can express. The other 5 still lack a starting recipe.

| Starting recipe | Bindings | What to verify independently |
| --- | --- | --- |
| `uikit` | 113 | For `color-picker`, `font-picker` and `dictionary-panel` isolate saved colors, installed fonts and dictionaries. For `file-picker`, `share-sheet` and `document-launch-screen` control file and app lists. Compare material and shadow separately in `text-format-panel`. |
| `cupertino` | 3 | Inherited `menu-button`, `swipe-actions` and `text-magnifier` require iOS references. A shared table cannot establish matching SDK behavior. |
| Missing | 6 | `image-placeholder` needs the actual loading phase. `photo-picker` and `video-editor` need a safe media fixture. Compare both controllers for `print-dialog`, including cancellation. Record pointer dwell and exit for `tooltip`. Keep [host limitations](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/input/content.v1.json#L1406-L1414) visible. |

## When two rules name the same input

The [content sections](../evidence/ios/catalog/owners.tsv) include 287 type entries for 238 distinct names. Exactly 92 names also occur as control bindings. Inspect the original owner, class arguments and children before inferring any missing control.

Read [834 input patterns](../evidence/ios/catalog/content.tsv) by priority. [Files in name order](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/adapters/native-map/content.mts#L6-L14) each [prepend rules](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/mod.rs#L99-L117). Within the resulting list the [first match](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/scripts/platforms/content-verdicts.mjs#L130-L205) wins that lookup. The overall decision can also depend on binding, proof or motion data. There are 825 distinct strings, 9 repeats and 7 pairs with different labels. Treat these as review points.

For example, `SwiftUI.View.presentationSizing(_:)` meets patterns 114 and 220. The earlier label is `not-visual` and the later one is `needs-control`. Compare the presented bounds, safe area, scroll extent and accessible dismissal after changing the size. `SwiftUI.CustomPresentationDetent.height(in:)` meets 120 and 219. Record the callback result at the offered maximum height before comparing positions.

To reproduce the [overlap](../evidence/ios/catalog/overlap.tsv), remove only `iOS/` from each catalog key. Match the full remaining string, letting `*` span any text. 1,566 keys match at least once, 432 more than once. These counts locate competing inputs. They cannot establish application support.
