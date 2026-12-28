[English](../en/flutter-formatting.md) | 简体中文 | [한국어](../ko/flutter-formatting.md)

# Flutter 编辑单位、过滤与长度限制

[编辑路径](flutter-editing.md) · [输入法](flutter-ime.md) · [场景](flutter-edit-scenarios.md)

## 实测单位

使用 Dart 3.14.4 与 [Flutter 3.50.4 锁文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L125)中的 [`characters` 1.4.1](https://pub.dev/packages/characters/versions/1.4.1)。用 [Dart 字符串长度](https://api.dart.dev/dart-core/String/length.html)、码点计数与字符迭代测量准确的标量序列。自偏移量 0 起累加各扩展字素簇的 UTF-16 长度。用无字节顺序标记的独立 UTF-16 编码核对。`<CR>` 与 `<LF>` 各表示一个控制字符。未进行规范化、应用执行、字体测量或输入法操作。

| 文本 | 十六进制标量 | UTF-16 | 码点 | 字素簇 | 边界 |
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

## 过滤与替换

1. [组件编辑路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4758)在文本变更或非折叠组合转为折叠时进入格式化。仅改变组合且仍非折叠时不进入。[格式器指南](https://api.flutter.dev/flutter/services/TextInputFormatter-class.html)建议推迟组合中的修改。记录每个阶段的实际输出，包括组合。
2. 单行时[先移除 LF](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L990)。接着依次应用自定义格式器，如已配置长度限制则最后应用包装器的限制器（[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1554)、[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1481)）。每次调用的旧值为当前控制器值，新值为上个格式器的输出。异常会被报告。先检查格式器链失败后保留的值，再对照回调。
3. [过滤器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L360)将新文本分成匹配段与间隙。允许模式替换间隙，拒绝模式替换匹配段。空的禁用区域不插入替换。独立调整选区基点、终点和组合端点。[结束处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L193)保留有效选区的亲和性和方向标志，清除折叠的组合。另查 [`TextEditingValue.replaced`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1116)，尤其是 UTF-16 等长替换。

**待复现的分歧。** [过滤注释](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L226)说明匹配失败时回到当前值。[实现](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L361)没有读取旧值。[现有对照](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L544)的候选中保留了原有数字。使用 `digitsOnly` 比较旧值 `42` 和候选 `ab`。源码预测文本为空，宿主结果未确认。另比对 `A3９٤9` 和 `39`。[内置模式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L430)接受 ASCII 数字。

## 候选超过长度限制时

[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L346)接受 null、仅计数不限制的 −1 或正的上限。[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L329)断言为 null 或正数。[限制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L566)直接返回未超限或无限制的候选。仅对超过限制的情况进一步区分。

| `MaxLengthEnforcement` | 条件与预期分支 |
| --- | --- |
| `none` | 接受。在 Material 中，即使没有[语义上限](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1787)也记录[计数与内在错误](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1184)。 |
| `enforced` | 正好满额且选区折叠时保留旧值，否则按字素簇截断候选。也查旧值已经超限的情况。 |
| `truncateAfterCompositionEnds` | 先在旧值正好满额且组合无效时保留旧值。其次允许新的有效组合，否则截断。此检查区分有效的折叠范围与空哨兵。 |

[Android 默认立即限制，iOS 默认延迟截断](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L519)。[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1156) 传入主题平台，[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1101) 使用默认目标。宿主中分别改变。直接写控制器绕过此编辑路径。

[截断](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L543)取开头允许的字素簇。按有序的起止点重建选区，上界限制到 UTF-16 边界。上限 2，输入 `a👩🏽‍💻나` 与反向选择 (9, 1)，预计结尾 8、基点 1、终点 8。非折叠组合若起于截断前就裁至截断处，若起于截断处则清除。对照[官方字素用例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L418)与独立宿主读数。这些为源码预测。
