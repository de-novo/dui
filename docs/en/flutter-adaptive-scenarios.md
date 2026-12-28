English | [简体中文](../zh-CN/flutter-adaptive-scenarios.md) | [한국어](../ko/flutter-adaptive-scenarios.md)

# Flutter adaptive behavior scenarios

[Selectors](flutter-mobile-scope.md) · [Control rules](flutter-adaptive.md) · [Input paths](flutter-adaptive-inputs.md) · [Host constraints](flutter-host.md)

These are proposed comparisons. First fix SDK, package lock, OS, build mode, assertions, locale, direction, fonts, size and clock. Use a Material ancestor, media data and localizations where required. Start each pair in a fresh process unless testing retained state. Compare the SDK and standalone imports in separate runs.

Capture initial, input, callback, post-rebuild and settled frames separately. Record widget, returned child, part, resolved state, bounds, direction, text metrics, semantics owner and action. Match by source, occurrence, part and frame. Check [model conversion](flutter-conversion.md), [geometry](flutter-layout.md) and [paint](flutter-paint.md) separately. A missing native event stays unverified. A drawing failure needs its own reason.

## Separate the inputs

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| AP01 | Linux, assertions on, `FLUTTER_TEST=false`, no override | The key exists. Expect Android default and Linux IO identity. <a id="case-ap01"></a> |
| AP02 | Override only the theme to iOS | The checkbox changes child. The [formatter call](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1158) sees iOS. Global icon selection stays Android. <a id="case-ap02"></a> |
| AP03 | Hold the Android theme and set an iOS debug override | The adaptive switch stays on its Android branch. Check [back icon](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L39) and reset the override. <a id="case-ap03"></a> |
| AP04 | Run the mobile variant, then a plain test | Record all three target members and prior override restoration. Check cached objects separately. <a id="case-ap04"></a> |
| AP05 | Interpolate Android → iOS at `0.49`, `0.5` and `0.51` | Record Android, iOS, iOS. Compare continuous colors separately from child replacement. <a id="case-ap05"></a> |
| AP06 | Override the scroll wrapper platform only | Compare its platform with the delegate's physics and overscroll behavior. Preserve disagreement. <a id="case-ap06"></a> |
| AP07 | Change theme during a back gesture | Check captured platform at start, in flight and after cancel. Try a custom transition builder too. <a id="case-ap07"></a> |
| AP08 | Supply an input action with only a desktop host | Separate debug OS validation from target-specific UI. Device IME acceptance remains unverified. <a id="case-ap08"></a> |

## Control, row and semantics

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| AP09 | [Checkbox](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/checkbox_test.dart#L2310) with null, then turn tristate off | Capture mixed semantics first. Disabling tristate with a null value should hit the constructor assertion. <a id="case-ap09"></a> |
| AP10 | [Checkbox tile](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/checkbox_list_tile_test.dart#L1159) with `enabled=false` and a callback | Tap the row and the control separately. Check both gates and the merged action. <a id="case-ap10"></a> |
| AP11 | Reject a proposed checkbox change in the parent | Record the callback value. Verify the prior value after rebuild. Repeat with acceptance and all three states. <a id="case-ap11"></a> |
| AP12 | [Radio](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/radio_test.dart#L1979) with explicit, inherited and absent registries | Check ordered selection and focus node. For forced enablement with neither callback nor registry expect the debug assertion. <a id="case-ap12"></a> |
| AP13 | Tap a checked [radio row](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/radio_list_tile_test.dart#L1343) twice | Cross toggleable with parent acceptance. Count registry and callback deliveries independently. <a id="case-ap13"></a> |
| AP14 | Reverse direction, change row selection only | Verify logical radio start versus checkbox and switch end. Compare selected color to actual value. <a id="case-ap14"></a> |
| AP15 | Omit a subtitle on a three-line [switch tile](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_list_tile_test.dart#L2053) | Check assertion before layout. Restore subtitle, double text size and check row height and hit bounds. <a id="case-ap15"></a> |
| AP16 | Set distinct row and checkbox shapes, then change child scale | Compare shape ownership, paint bounds, layout bounds, hit target and merged semantics bounds independently. <a id="case-ap16"></a> |

## Boundary and state changes

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| AP17 | [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3318) with `min = max = value = 0.5` | Compare Android disabled output with iOS normalization risk. Try initial creation and an update from a nonempty range. <a id="case-ap17"></a> |
| AP18 | Set secondary value out of range and divisions to 0 separately | Check assertions even on the iOS path. Then use valid bounds and inspect the iOS omission. <a id="case-ap18"></a> |
| AP19 | Change [divisions and value together](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3724) | Check snapping just below, at and above a midpoint. Compare callback sequence, semantic value and settled thumb position. <a id="case-ap19"></a> |
| AP20 | Omit then supply [thumb color](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3812) under both brightness settings | Verify the iOS white fallback and explicit override. Keep track color separate. <a id="case-ap20"></a> |
| AP21 | [Switch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_test.dart#L1188) with legacy active color only | Check thumb versus track destination. On iOS look for the internal switch configuration and absence of a CupertinoSwitch child. <a id="case-ap21"></a> |
| AP22 | Add explicit colors, then a resolving state property | Resolve selected plus disabled. Compare a non-null result with null fallback. Inspect [focus](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_test.dart#L4034) separately. <a id="case-ap22"></a> |
| AP23 | Change padding, theme adaptation and tap target one at a time | Compare outer size, painted track and semantic hit bounds. Check disabled opacity in a second pass. <a id="case-ap23"></a> |
| AP24 | Set an error listener without the corresponding image | Check both image guards. Supply a real image before testing decode failure. <a id="case-ap24"></a> |

## Indicators, dialogs and shared objects

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| AP25 | [Progress](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/progress_indicator_test.dart#L1160) from null to `-1`, `0`, `0.5`, `1`, `2` | Compare animation with clamped progress. Keep omitted semantic labels and [tick color](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/progress_indicator_test.dart#L1185) separate. <a id="case-ap25"></a> |
| AP26 | Pull to [refresh](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/refresh_indicator_test.dart#L810), hold the future, then complete | Compare hidden, armed, pending and settled states. Count returned spinner, callback and scroll offset independently. <a id="case-ap26"></a> |
| AP27 | Tap outside an [adaptive dialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2809) with no dismissal argument | Expect dismissal on Android and retention on iOS. Repeat with each explicit boolean and count route results. <a id="case-ap27"></a> |
| AP28 | Repeat through [adaptive about](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/about_test.dart#L1822) | Expect the supplied default to allow both dismissals. Also activate the license action and inspect the next route. <a id="case-ap28"></a> |
| AP29 | Supply a custom barrier color and [animation style](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2877) | Check forwarding, light and dark resolved colors and transition timing. Compare the route and content separately. <a id="case-ap29"></a> |
| AP30 | Use long [alert content](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2772) with actions and two controllers | Double text size. Compare independent offsets, overflow, title semantics, action order and focus. <a id="case-ap30"></a> |
| AP31 | Select text, change theme only, then the default only | Compare toolbar, button labels and actual callbacks. Check both toolbar classes and an explicit child list. <a id="case-ap31"></a> |
| AP32 | Read magnifier configuration, then change the override in the same process | Compare stored handle flag and later builder selection with a fresh process in the reverse order. <a id="case-ap32"></a> |

Linked SDK tests are reference locations. The extra combinations and expected negative cases here require independent evidence. Follow [host evidence](flutter-host-evidence.md) for prior results and [verification scenarios](flutter-host-scenarios.md) for failure handling.
