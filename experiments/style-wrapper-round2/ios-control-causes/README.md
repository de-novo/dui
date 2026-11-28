# control.edit and control.action causes

SwiftUI reads `sourceDeclaration.values`. UIKit reads `plan.fields` plus the fixed box and font size that lowering drops. The registry, the product, and `experiments/style-wrapper-round2/ios` were not changed. Toolkit drawing is not expected to become identical. The counts below separate a lowered field from the way each toolkit paints it.

Plan SHA-256 is `97090e975ef38194565a4d0a195f75eb012c9b045bd9b044311bab42de60fdd1`. `results.json` SHA-256 is `b760f9bb65eb1c0a59d109c3a78e9d2e8b9ad219d4e4c4c4b41659551bf9fed5`.

Lowering keeps `value`, `hint`, `enabled` for `control.edit` and `label`, `enabled`, `action` for `control.action`. It drops `box` and `fontSize`. Those two are reattached as a fixed paint context: field `{x:16, y:16, width:180, height:34}`, button `{x:16, y:16, width:120, height:36}`, font size 17. The numbers are the neutral-matrix fixture. They were not adjusted to a pixel delta. Recorded losses stay `environment-style` / `native-insets` for the field and `role-and-style` / `configuration-insets` for the button.

The reference field is an unchanged `TextField` with `.roundedBorder`, system font 17, frame width only, and padding origin. The candidate is a `UITextField` with `.roundedRect`, the plan value, hint, and enabled flag, and the fixed frame. The reference button is an unchanged `.bordered` `Button`, system font 17 on the label, padding origin, and no frame size. The same SwiftUI button is used for both candidate models. The candidates are `UIButton(type: .system)` with no configuration, and `UIButton(configuration: .bordered())` with the title and a system-font-17 transformer. No content inset, edge inset, or corner radius is assigned. `.bordered()` is the name match to SwiftUI `.bordered`.

Viewports are 390×844 and 1440×920 at renderer scale 1, white `#ffffff`, light style, Dynamic Type large, SwiftUI locale `en_US`. A mismatch counts when the max absolute RGB channel gap is above 20. Nonblank is any channel below 250. The region is 360×300. The plate crop is the top-left 360×180. Images are not shifted. Passes `a` and `b` are separate constructions. 16 rows, both passes, both widths.

## Reproduce

From the repo root, on an M1 with Xcode’s iOS 26.5 simulator installed:

```sh
python3 scripts/ios_simulator.py ios-control-causes -- experiments/style-wrapper-round2/ios-control-causes/capture.sh
```

`capture.sh` checks arm64 and an M1 brand, runs `node --test plan.test.mjs`, writes `evidence/plan.json`, and refuses any device type other than `com.apple.CoreSimulator.SimDeviceType.iPhone-17` or any runtime that does not contain `iOS-26-5`. The probe is `swiftc -parse-as-library` for the simulator. Scoring is AppKit on the Mac. The UI test destination is `platform=iOS Simulator,id=$DUI_IOS_UDID`. The wrapper creates one simulator and deletes it when the command exits.

## Host

Captured on an Apple M1 Pro, arm64, macOS 26.5.2 (25F84), Xcode 26.6 (17F113). The device type was iPhone 17. The runtime was `com.apple.CoreSimulator.SimRuntime.iOS-26-5`. The created simulator was `8780C7CD-D113-4514-BF51-0B3D381FACE2`. `simctl list` after the run has no device with that UDID. `uitest_status` is 0.

`UIScreen` bounds are 402×874. Native bounds are 1206×2622. Screen scale is 3. The process locale was `ko_KR`. `preferredContentSizeCategory` was empty. 1440×920 is a study window, not the device screen. Bitmaps are `layer.render` at scale 1. No field became first responder.

Every `deltaOver20` count below is the same at 1440 as at 390. Control frames, baselines, insets, and fonts match across the two widths. The extra pixels are the outside area: 323,040 versus 1,318,680 on fields, and 324,840 versus 1,320,480 on buttons. Whole area is 329,160 and 1,324,800. The 360×300 region’s `deltaOver20` equals the whole count on every row, because every differing pixel sits inside that region. `partitionSumsToWhole` is true on every row. Pass b matches pass a with `deltaOver20` 0 on both arms.

## Fields

The neutral matrix records 675 SwiftUI and 686 UIKit nonblank pixels for `control-edit-value`, a whole gap of 167, at both widths. This capture’s four `field-value` images are one image. The same is true of the placeholder row and the empty row.

| Row | Line | SwiftUI nonblank | UIKit nonblank | Whole delta > 20 | 390 SHA-256, all four files |
| --- | --- | ---: | ---: | ---: | --- |
| field-value | plan.mjs:191 | 675 | 675 | 0 | `4203c67f6f6a053f60f22efcea4e5aae0425a8191017a13bbed389500369e8d3` |
| field-placeholder | plan.mjs:192 | 811 | 811 | 0 | `6b00d3d2888cdb2b7f8060e0b659eed269476ff220dd2b06cb267c66a4a83b8f` |
| field-empty | plan.mjs:193 | 442 | 442 | 0 | `6d970bb796f62958724193a83708943aad0293c33cac24d8267be542470d0de5` |

At 1440 the four files of each of those rows also share one hash. That hash differs from the 390 hash because the canvas is larger. The channel gap is still 0.

Both arms are a `UITextField`, border style raw value 3, enabled, alpha 1, font `.SFUI-Regular` 17. Ascender 16.1865234375, line height 20.287109375. The control and the border rect are `(16, 16)` 180×34. Border inset from the control is 0. Layer corner radius and border width are 0. Alignment-rect insets are 0. Layout margins are top 54, left 8, bottom 8, right 8 on both arms. The editing rect equals the text rect: `(23, 18)` 166×30. Text inset from the control is top 2, left 7, bottom 2, right 7. The hosted SwiftUI field sits in a `UIKitPlatformViewHost` of that same 180×34 frame. The UIKit field’s parent is the viewport-sized root. Chosen control source is `control` on both arms. Instance ids differ across passes. The SwiftUI frame uses width only, and the measured height is still 34.

Visible geometry follows the string that is actually showing:

| Glyph source | Visible rect | Baseline from control top | Text-region pixels | Chrome pixels | Dark pixels in the text rect |
| --- | --- | ---: | ---: | ---: | ---: |
| text, `Oak` | `(23, 18)` 166×30 | 18.1865234375 | 4,980 | 1,140 | 88 / 88 |
| placeholder, `Species` | `(23, 23)` 166×20.333 | 23.1865234375 | 3,486 | 2,634 | 0 / 0 |
| none | `(23, 33)` 166×0 | 33.1865234375 | 0 | 6,120 | 0 / 0 |

`180×34 = 6,120`. With text showing, `166×30 = 4,980` and the chrome remainder is 1,140. With nothing showing, the visible rect has height 0, so the whole control is chrome. Placeholder gray stays at or above channel 80, so the dark-pixel counter is 0. That threshold is a counter. It is not a drawing constant.

Clearing `Oak` to empty while holding hint `Species` moves both toolkits by the same 356 pixels above 20 (514 above 0, max 255). Clearing `Species` while the value stays empty moves both by 252 above 20 (409 above 0, max 59). The glyph change is the same size once both arms show the same string.

### Plan-only value

`field-plan-only-value` keeps the `field-value` source location, `plan.mjs:191`. After lower, `plan.fields.value` is set from `Oak` to `""`. The source declaration and the fact stay `Oak`. Hint stays `Species`. Enabled stays true.

SwiftUI still shows `Oak`. Its image matches `field-value` with delta 0, and `swiftuiHeldAgainstFrom` is 0 above 20. UIKit shows the placeholder. `visibleGlyphSource` is `placeholder`, `textValue` is empty, and `uikitMatchesEmptySibling` against `field-placeholder` is 0 above 20: the two UIKit images match. The SwiftUI-versus-UIKit gap is 356 above 20, max 255, all of it in the text region (text 356, chrome 0, outside 0). Dark pixels in the text rect are 88 on SwiftUI and 0 on UIKit. Nonblank is 675 and 811.

The 356 is the same count as clearing the text on both toolkits. The source arm does not see the plan-only write. The candidate arm does. Nothing in the chrome moves.

## Buttons

The neutral matrix records SwiftUI nonblank 1,873 against UIKit 272 and 333, whole gaps 1,710 disabled and 1,879 enabled. The legacy `UIButton(type: .system)` rows reproduce those four numbers at both widths.

SwiftUI hosts no `UIButton`. `buttonCount` is 0 on every button row, both passes, both widths. The geometry has no class, no control rect, no text rect, and no instance id, so `independentInstances.swiftui` is false because the id is absent. The only recorded ancestor is the viewport-sized hosting view, which the chooser ignores because it covers more than half the viewport. Chosen control source is `ink-bounds-fallback`: `(16, 16)` 61×35. That area is 2,135 pixels, and `referenceChrome.pixels` is 2,135. `referenceText.pixels` is 0. The SwiftUI button has no measured baseline or text inset. Its ink is the fallback rect. UIKit instance ids differ across passes, and those repeats are still 0 above 20.

The button text region is therefore the UIKit `titleLabel` rect only. Its area is 798 pixels on every button row. Chrome is the union of the chosen controls outside that rect, 3,522 pixels. Outside is the rest, and its `deltaOver20` is 0.

| Row | Line | Model | Enabled | SwiftUI nonblank | UIKit nonblank | Whole > 20 | Text > 20 | Chrome > 20 | Max |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| button-default-disabled | plan.mjs:199 | legacy-system | false | 1,873 | 272 | 1,710 | 325 | 1,385 | 63 |
| button-default-enabled | plan.mjs:200 | legacy-system | true | 1,873 | 333 | 1,879 | 494 | 1,385 | 255 |
| button-config-disabled | plan.mjs:201 | configuration-bordered | false | 1,873 | 4,068 | 325 | 202 | 123 | 71 |
| button-config-enabled | plan.mjs:202 | configuration-bordered | true | 1,873 | 4,068 | 2,509 | 563 | 1,946 | 255 |

`325 + 1,385 = 1,710` and `494 + 1,385 = 1,879`. The chrome gap of the legacy button stays 1,385 when enabled flips. The extra 169 pixels of the 1,879 gap sit in the UIKit title rect (`494 − 325 = 169`).

Legacy UIKit ink is `(58, 27)` 36×15. That is the title, inside the assigned 120×36 frame. Nonblank 272 and 333 are that title. There is no painted chrome. SwiftUI ink is the 61×35 fallback, nonblank 1,873 on both enabled states. The 1,385 chrome gap is that SwiftUI control sitting where the legacy button paints nothing.

### What stayed put when enabled flipped

`enabled-default` holds `buttonModel` and `fontSize`. Both are true. Configuration `assigned` is false on both sides, and the resolved inset fields are null. `contentEdgeInsets` and `titleEdgeInsets` read back as 0. They were not assigned. Font point size stays 17. Title and `currentTitle` stay `Save`. `buttonType` raw value stays 1. Intrinsic size stays 33×37. The title rect stays `(57.667, 23.667)` about 37×20.333. Baseline from the control top stays 23.85319010416667. Text inset from the control stays about top 7.667, left 41.667, bottom 8, right 41.333. Alpha stays 1.

`titleColor(for: .normal)` is `{r:0, g:0.5333333333333333, b:1, a:1}`. `titleColor(for: .disabled)` is gray `{r:g:b:0.5241820812225342, a:0.45}`. `backgroundColor` is null. The enabled toggle still moves pixels: SwiftUI 242 above 20 (327 above 0, max 192), UIKit 266 above 20 (358 above 0, max 190). Dark pixels inside the title rect stay 0, because the system blue title has a channel above 80.

`enabled-config` holds the same two facts, both true. Resolved configuration is identical on the disabled and enabled sides: content insets top 7, leading 12, bottom 7, trailing 12; title padding 1; background corner radius 17; stroke width 1; corner style `dynamic`; button size `medium`. Those values were read back. SwiftUI moves by the same 242, because both config rows use the same `.bordered` button images as the legacy rows. UIKit moves 246 above 20, while 4,098 pixels differ by any amount and the max is 187. Nonblank stays 4,068. The enabled change is a color change across a filled control, and most of that change stays at or under 20.

### Default constructor versus `.bordered()`

`configuration-disabled` and `configuration-enabled` hold enabled and font size. Both holds are true. The label hold is false. The plan label is `Save` on both arms. The hold reads `title(for: .normal)`. The legacy button records `Save`. The configuration button records `""`, and `currentTitle` is also `""`, so `visibleGlyphSource` is `none`. `configuration.title` is `Save`. The false hold is that recorded `title(for:)` key. It is not a lowered label change.

Switching construction while enabled and font stay fixed:

| Pair | SwiftUI > 20 | UIKit > 20 | UIKit any delta | UIKit max |
| --- | ---: | ---: | ---: | ---: |
| disabled, legacy to `.bordered()` | 0 | 158 | 4,102 | 55 |
| enabled, legacy to `.bordered()` | 0 | 4,020 | 4,108 | 255 |

SwiftUI is unchanged because both candidate models share one reference button. The UIKit move is the construction.

The configuration button still reports `buttonType` raw value 1. Its frame is the fixed box, `(16, 16)` 120×36, and its ink fills that rect. Intrinsic size is 34.333×61. That width matches the SwiftUI ink width of 61. The legacy intrinsic width is 37. `contentEdgeInsets` and `titleEdgeInsets` are still 0. The title rect is `(57.333, 23.667)` 37×20.333, baseline from the control top 23.853190104166664. Font on `titleLabel` is still 17.

`titleColor(for:)` reports the same blue and the same disabled gray as the legacy button. `baseForegroundColor` and `baseBackgroundColor` are null. The configuration background color is gray `{r:0.47058823529411764, g:0.47058823529411764, b:0.5019607843137255}` at alpha 0.12 disabled and 0.16 enabled. Stroke color is black at alpha 0. Disabled, the filled control is close to the SwiftUI button: 4,102 pixels differ, and 158 of them exceed 20 (text 202, chrome 123, whole 325, max 71). Enabled, the same nonblank count of 4,068 produces a whole gap of 2,509 (text 563, chrome 1,946, max 255). Dark pixels in the UIKit title rect are 0 when disabled and 103 when enabled. The enabled configuration draws a title darker than channel 80 inside a rect whose `titleColor(for: .normal)` is still the system blue.

The remainder after holding the plan fields is this drawing difference: the legacy system button paints a title and no chrome, the SwiftUI `.bordered` button paints a 61×35 control, and `UIButton.Configuration.bordered()` paints the assigned 120×36 frame with the resolved insets and corner radius above.

## Dispatch

The bitmap is taken before any action call. The action token `save` is never used as a selector. `actionTokenInvoked` is false on every row. `control.edit` has no action, so field dispatch is recorded as not applicable.

Three methods were separated.

Programmatic `UIControl.sendActions(for: .touchUpInside)` runs in the probe process after `addTarget`. On SwiftUI it is unsupported: there is no `UIButton` in the hosted hierarchy, the closure count stays 0, and the call is not made. On every UIKit button, both models, both enabled states, both widths, both passes, the added target’s count stays 0. `pointInside` at the control center is true. `userInteractionEnabled` is true. Alpha is 1. Enabled changes hit testing and does not change that counter. When enabled, `hitTest` returns the `UIButton` and `hitTestIsSelf` is true. When disabled, `hitTest` returns null and `hitTestIsSelf` is false. This capture does not show `sendActions` delivering on either state, so it does not show enabled as the thing that blocks `sendActions`.

A simulated user touch is unsupported. `UITouch()` has phase raw value 0, a nil view, and a nil window. It was not passed to `beginTracking`, `touchesBegan`, `touchesEnded`, or `sendEvent`. No private selector was invoked.

The user tap is an XCUITest in a separate process, bundle `sh.dui.ios-control-causes`, on the same simulator. `element.tap()` ran for every row because every element existed, was a button, and was hittable. A coordinate tap was not used. Disabled outcome is data. The test fails only when the app does not launch.

| Element | isEnabled | isHittable | Method | Count | Fired |
| --- | --- | --- | --- | --- | --- |
| swiftui-enabled | true | true | element-tap | 0 to 1 | true |
| swiftui-disabled | false | true | element-tap | 0 to 0 | false |
| uikit-default-enabled | true | true | element-tap | 0 to 1 | true |
| uikit-default-disabled | false | true | element-tap | 0 to 0 | false |
| uikit-config-enabled | true | true | element-tap | 0 to 1 | true |
| uikit-config-disabled | false | true | element-tap | 0 to 0 | false |

The UI test builds the same two UIKit constructions and the same SwiftUI `.bordered` button, without the fixed pixel frame. Enabled taps fire once. Disabled taps do not, on all three constructions, while the disabled element remains hittable.

## Plates

Whole plates are the full viewport, three columns: SwiftUI, UIKit, diff. Red is a channel gap above 20. Blue is a gap from 1 through 20.

- `experiments/style-wrapper-round2/ios-control-causes/evidence/plate-whole-390.png`
- `experiments/style-wrapper-round2/ios-control-causes/evidence/plate-whole-1440.png`
- `experiments/style-wrapper-round2/ios-control-causes/evidence/plate-crop-390.png`
- `experiments/style-wrapper-round2/ios-control-causes/evidence/plate-crop-1440.png`

Each row label carries the source line from the trace: `plan.mjs:191` through `plan.mjs:193` for the fields, `plan.mjs:191` again for the plan-only row, and `plan.mjs:199` through `plan.mjs:202` for the buttons.
