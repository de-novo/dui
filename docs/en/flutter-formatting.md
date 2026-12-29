English | [简体中文](../zh-CN/flutter-formatting.md) | [한국어](../ko/flutter-formatting.md)

# Flutter editing units, filters and limits

[Editing path](flutter-editing.md) · [IME](flutter-ime.md) · [Scenarios](flutter-edit-scenarios.md)

## Measured units

Dart 3.14.4 and [`characters` 1.4.1](https://pub.dev/packages/characters/versions/1.4.1) from the [Flutter 3.50.4 lock](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L125). Measure the exact scalar sequence with [Dart string length](https://api.dart.dev/dart-core/String/length.html), rune count and character iteration. Accumulate the UTF-16 length of each extended grapheme from offset 0. Cross-check the units with independent UTF-16 encoding without a byte order mark. `<CR>` and `<LF>` denote single controls. No normalization, app execution, font measurement or input method is involved.

| Text | Hex scalars | UTF-16 | Runes | Graphemes | Boundaries |
| --- | --- | --- | --- | --- | --- |
| `가` | `AC00` | 1 | 1 | 1 | `0 1` |
| `가` | `1100 1161` | 2 | 2 | 1 | `0 2` |
| `각` | `1100 1161 11A8` | 3 | 3 | 1 | `0 3` |
| `é` | `0065 0301` | 2 | 2 | 1 | `0 2` |
| `é` | `00E9` | 1 | 1 | 1 | `0 1` |
| `😀` | `1F600` | 2 | 1 | 1 | `0 2` |
| `🇰🇷` | `1F1F0 1F1F7` | 4 | 2 | 1 | `0 4` |
| `👩🏽‍💻` | `1F469 1F3FD 200D 1F4BB` | 7 | 4 | 1 | `0 7` |
| `👨‍👩‍👦` | `1F468 200D 1F469 200D 1F466` | 8 | 5 | 1 | `0 8` |
| `<CR><LF>` | `000D 000A` | 2 | 2 | 1 | `0 2` |
| `<CR>` | `000D` | 1 | 1 | 1 | `0 1` |
| `<LF>` | `000A` | 1 | 1 | 1 | `0 1` |
| `1️⃣` | `0031 FE0F 20E3` | 3 | 3 | 1 | `0 3` |
| `a👩🏽‍💻나` | `0061 1F469 1F3FD 200D 1F4BB B098` | 9 | 6 | 3 | `0 1 8 9` |
| `ㄱ` | `3131` | 1 | 1 | 1 | `0 1` |
| `가나` | `AC00 B098` | 2 | 2 | 2 | `0 1 2` |
| `가나다` | `AC00 B098 B2E4` | 3 | 3 | 3 | `0 1 2 3` |
| `나🧑‍🎨` | `B098 1F9D1 200D 1F3A8` | 6 | 4 | 2 | `0 1 6` |
| `가<LF>나` | `AC00 000A B098` | 3 | 3 | 3 | `0 1 2 3` |
| `A3９٤9` | `0041 0033 FF19 0664 0039` | 5 | 5 | 5 | `0 1 2 3 4 5` |
| `🧑‍🎨가` | `1F9D1 200D 1F3A8 AC00` | 6 | 4 | 2 | `0 5 6` |

## Filtering and replacement

1. On the [widget editing path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4758), a text change or the transition from noncollapsed composition to collapsed composition enters formatting. A composition-only update that remains noncollapsed does not. The [formatter guidance](https://api.flutter.dev/flutter/services/TextInputFormatter-class.html) advises deferring edits inside composition. Record actual formatter output at every stage, including composition.
2. For one line, [remove LF first](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L990). Then apply supplied formatters in order, followed by the wrapper's length limiter when configured ([Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1554), [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1481)). Each call receives the current controller value as old and the previous formatter's output as new. A thrown exception is reported. Verify the value that survives a failed fold before checking callbacks.
3. [Filtering](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L360) partitions the new text into matches and gaps. In allow mode replace gaps, in deny mode replace matches. Empty banned regions contribute no replacement. Adjust selection base, extent and composition endpoints independently. [Finalization](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L193) retains valid selection affinity and direction and clears collapsed composition. Compare [`TextEditingValue.replaced`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1116) separately, especially a replacement of the same UTF-16 length.

**Conflict to reproduce.** The [filter comment](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L226) describes returning to the current value on a failed match. The [implementation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L361) does not read the old value. The [existing comparison](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L544) retains the old digits in the candidate. Instead compare old `42` with candidate `ab` under `digitsOnly`. Source analysis predicts empty text. The actual host result is unconfirmed. Also compare `A3９٤9` with `39`. The [built-in pattern](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L430) accepts ASCII digits.

## When the candidate is too long

[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L346) accepts null, −1 for counting without a limit, or a positive maximum. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L329) asserts null or positive. The [limiter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L566) returns a candidate within the limit or with no active limit. Only then distinguish the following over-limit cases.

| `MaxLengthEnforcement` | Condition and expected branch |
| --- | --- |
| `none` | Accept. In Material record the [counter and intrinsic error](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1184) even when the [semantic maximum](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1787) is absent. |
| `enforced` | Keep the old value if exactly full with a collapsed selection. Otherwise truncate the candidate by grapheme. Check an already over-limit old value too. |
| `truncateAfterCompositionEnds` | First, keep an exactly full old value with invalid composition. Next, allow a new valid composition. Otherwise truncate. A valid collapsed range and the empty sentinel differ for this test. |

[Android defaults to immediate enforcement and iOS to delayed truncation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L519). [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1156) passes the theme platform and [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1101) uses the default target. Vary each separately on a host. A direct controller write bypasses this edit pipeline.

[Truncation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L543) uses the first permitted graphemes. Selection is rebuilt using ordered start and end clamped at the UTF-16 boundary. With limit 2, input `a👩🏽‍💻나` and reversed selection (9, 1), predict end 8, base 1, extent 8. A noncollapsed composition starting before the cut is clipped there, one starting at the cut is cleared. Compare the [official grapheme case](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L418) and an independent host read. These are source predictions.
