English | [简体中文](../zh-CN/flutter-keyboard.md) | [한국어](../ko/flutter-keyboard.md)

# Flutter keyboard configuration and return actions

[Editing](flutter-editing.md) · [Autofill](flutter-autofill.md) · [IME](flutter-ime.md) · [Scenarios](flutter-edit-scenarios.md)

## From widget to wire

Flutter 3.50.4. Compare the [service constructor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L534), [widget configuration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5406) and [serialization](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L818). The table gives the service omission before widget overrides. `∅` means no expression. Smart substitutions default off for obscured input and on otherwise. `=` in the last column means [group attachment](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L848) forwards the client value at the top level. `D` uses the service default there.

| Parameter | Service default | Wire key | Group |
| --- | --- | --- | --- |
| `viewId` | `∅` | `viewId` | `=` |
| `inputType` | `TextInputType.text` | `inputType` | `=` |
| `readOnly` | `false` | `readOnly` | `D` |
| `obscureText` | `false` | `obscureText` | `=` |
| `autocorrect` | `true` | `autocorrect` | `=` |
| `smartDashesType` | `∅` | `smartDashesType` | `=` |
| `smartQuotesType` | `∅` | `smartQuotesType` | `=` |
| `enableSuggestions` | `true` | `enableSuggestions` | `=` |
| `enableInteractiveSelection` | `true` | `enableInteractiveSelection` | `D` |
| `actionLabel` | `∅` | `actionLabel` | `=` |
| `inputAction` | `TextInputAction.done` | `inputAction` | `=` |
| `keyboardAppearance` | `Brightness.light` | `keyboardAppearance` | `=` |
| `textCapitalization` | `TextCapitalization.none` | `textCapitalization` | `=` |
| `autofillConfiguration` | `AutofillConfiguration.disabled` | `autofill` | `=` |
| `enableIMEPersonalizedLearning` | `true` | `enableIMEPersonalizedLearning` | `D` |
| `allowedMimeTypes` | `[]` | `contentCommitMimeTypes` | `D` |
| `enableDeltaModel` | `false` | `enableDeltaModel` | `D` |
| `hintLocales` | `[]` | `hintLocales` | `D` |
| `enableInlinePrediction` | `∅` | `enableInlinePrediction` | `D` |

A group forwards 12 out of 19 top-level fields. For the other 7 compare nondefault inputs against the nested `fields` entries, which serialize each client's own configuration. The top-level `autofill` entry is omitted when disabled. Smart dashes and quotes use stringified indices and locale hints use language tags. [Copying](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L747) a nullable value with null generally retains it. Equality compares MIME strings by list contents and `hintLocales` with the list's equality operator.

## Keyboard type

Join [declaration order](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L229) to [wire names](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L246), [Android decoding](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/TextInputChannel.java#L750), [Android input type](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L254) and [iOS type selection](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L106). Android abbreviates class or variation. The iOS suffix follows `UIKeyboardType`. These are requests. Actual keys, keyboards and accepted content remain unconfirmed.

| Index | `TextInputType` | Wire | Android | iOS |
| --- | --- | --- | --- | --- |
| 0 | `text` | `text` | `TEXT` | `Default` |
| 1 | `multiline` | `multiline` | `MULTI_LINE` | `Default` |
| 2 | `number` | `number` | `NUMBER` | `NumberPad` |
| 3 | `phone` | `phone` | `PHONE` | `PhonePad` |
| 4 | `datetime` | `datetime` | `DATETIME` | `NumbersAndPunctuation` |
| 5 | `emailAddress` | `emailAddress` | `EMAIL_ADDRESS` | `EmailAddress` |
| 6 | `url` | `url` | `URI` | `URL` |
| 7 | `visiblePassword` | `visiblePassword` | `VISIBLE_PASSWORD` | `ASCIICapable` |
| 8 | `name` | `name` | `PERSON_NAME` | `NamePhonePad` |
| 9 | `streetAddress` | `address` | `POSTAL_ADDRESS` | `Default` |
| 10 | `none` | `none` | `NULL` | `off` |
| 11 | `webSearch` | `webSearch` | `URI` | `WebSearch` |
| 12 | `twitter` | `twitter` | `EMAIL_ADDRESS` | `Twitter` |

- [`numberWithOptions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L109) defaults `signed`, `decimal` and `password` to false. Cross all 8 Boolean combinations, then check nullable forms. Android adds the numeric flags independently. iOS checks signed first, then decimal, then plain number. Check secure entry independently.
- [Android text flags](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L291) vary with obscuring, correction, suggestions and capitalization. The [editor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L338) also applies action labels, locale hints and the API 26 personalized-learning flag. [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1082) configures secure input, keyboard appearance, capitalization, selection, smart punctuation and correction. On iOS 17 and later a missing or null inline-prediction flag selects off at this pin.
- A [custom control](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2654) can replace the platform request with `none`. Retain the original type and effective wire type independently.

## Return actions and focus

See the [platform lists](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2073) and [attach assertion](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2132). A dash indicates exclusion by the actual mobile OS check. A desktop host changing its theme can miss this assertion. The columns give the [Android action suffix](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/TextInputChannel.java#L529), [iOS return key suffix](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L172) and the [widget's default handling](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3788) of the action named in the first column.

| `TextInputAction` | `IME_ACTION` | `UIReturnKey` | Default focus intent |
| --- | --- | --- | --- |
| `none` | `NONE` | — | Keep focus |
| `unspecified` | `UNSPECIFIED` | `Default` | Keep focus |
| `done` | `DONE` | `Done` | Unfocus |
| `go` | `GO` | `Go` | Unfocus |
| `search` | `SEARCH` | `Search` | Unfocus |
| `send` | `SEND` | `Send` | Unfocus |
| `next` | `NEXT` | `Next` | Request next |
| `previous` | `PREVIOUS` | — | Request previous |
| `continueAction` | — | `Continue` | Keep focus |
| `join` | — | `Join` | Keep focus |
| `route` | — | `Route` | Keep focus |
| `emergencyCall` | — | `EmergencyCall` | Keep focus |
| `newline` | `NONE` | `Default` | Unfocus only for single line |

- If the OS assertions are inactive, unmapped actions fall through to Android `UNSPECIFIED` or iOS `Default`. The [Android editor callback](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/InputConnectionAdaptor.java#L464) sends `newline` for `NONE`. [iOS default return](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1582) sends `newline` and allows the line break. A specific return key can send the corresponding action and suppress insertion. Record the received action.
- [Widget action selection](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5427) defaults by keyboard type. Multiline handling checks `maxLines` separately. For a multiline field `newline` skips finalization. Other paths reaching [finalization](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3964) call `onEditingComplete` if supplied. Otherwise clear composition and apply the indicated focus request. Then call `onSubmitted` if present with the current text. With that callback and a departure action, inspect the scheduled [connection restart](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4211) and the still-attached check.
- [`receiveAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L231) supplies the action after native translation. Pair it with independent platform evidence for the original key. A trigger fired in a test cannot establish the installed keyboard's return label or action.
