[English](../en/flutter-key-events.md) | 简体中文 | [한국어](../ko/flutter-key-events.md)

# Flutter 硬件按键事件

[交互](flutter-interaction.md) · [逻辑键](flutter-logical-keys.md) · [物理键](flutter-physical-keys.md) · [快捷键](flutter-shortcuts.md) · [IME](flutter-ime.md)

## 表格证实的范围

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L70)中用 Dart 分析器 14.8.0 核实 444 个逻辑常量和 269 个物理常量。各自集合内数字标识唯一且完全匹配已知键查找表。两集合有 233 对同名键。如 `keyA` 的逻辑 ID 为 `0x61`，物理用法码为 `0x70004`。比较不同键盘布局的逻辑结果与输出字符。单独保留物理开关。

| Dart | 条目 | 不同目标 | 引擎 | 相同对 |
| --- | --- | --- | --- | --- |
| [`kAndroidToLogicalKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L17) | 260 | 260 | [313](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/KeyboardMap.java#L313) | 260 |
| [`kAndroidToPhysicalKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L281) | 232 | 204 | [72](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/KeyboardMap.java#L72) | 232 |
| [`kAndroidNumPadMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L519) | 19 | 19 | — | — |
| [`kIosToPhysicalKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1309) | 159 | 159 | [37](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/KeyCodeMap.g.mm#L37) | 159 |
| [`kIosSpecialLogicalMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1476) | 21 | 21 | [332](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/KeyCodeMap.g.mm#L332) | 21 |
| [`kIosNumPadMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1503) | 19 | 19 | — | — |
| [`kIosToLogicalKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1531) | 73 | 73 | [201](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/KeyCodeMap.g.mm#L201) | 73 |

配对的 5 张表中 745 个条目均相同。Android 有 28 个物理键各有 2 个扫描码，含 `gameButton1` 的 256 与 288。两张辅助小键盘表属于 [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_android.dart#L195) 和 [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_ios.dart#L86) 原始路径。Android 的 19 个中有 19 个重复主表项。iOS 重复 17 个，在 182 和 183 增加小键盘括号。仅对照表格无法确认设备采用的分支。

## 待测平台分支

| 来源 | 待查结果 |
| --- | --- |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/KeyEmbedderResponder.java#L74) | 物理查找采用扫描码，回退时由扫描码或扫描码为零时的键码生成 Android 专有 ID。逻辑查找使用键码。[两者为零](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/KeyEmbedderResponder.java#L278)结束此路径。对照[修饰键同步](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/KeyEmbedderResponder.java#L285)、[重复及修正抬起](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/KeyEmbedderResponder.java#L313)与无匹配抬起。 |
| [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEmbedderKeyResponder.mm#L73) | 物理编码可回退至 iOS 专用区。[逻辑路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEmbedderKeyResponder.mm#L158)依次检查特殊字符串、数字编码、适用字符及平台回退。比较[重复按下](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEmbedderKeyResponder.mm#L681)、[释放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEmbedderKeyResponder.mm#L713)与事件字符。 |
| [`UIKeyInputEnd`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/dev/tools/gen_keycodes/lib/data.dart#L27) | [Dart](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1495) 与[引擎](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/KeyCodeMap.g.mm#L351)将此字符串关联到 `enter`。数字编码 77 映射 `end`。推断行为前记录[实际接收的标签](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEmbedderKeyResponder.mm#L677)与顺序。开关断言核查[双单元输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEmbedderKeyResponder.mm#L183)。 |
| [`LogicalKeyboardKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L242) | [侧别名](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L3029)将 `shift`、`meta`、`alt`、`control` 各自左右键归组。比较归组、展开及按下的物理键集合。测试两侧同时按下。 |

## 焦点分派前的键盘状态

| 类型 | 取值 |
| --- | --- |
| `dart:ui.KeyEventType` | `down`, `up`, `repeat` |
| `dart:ui.KeyEventDeviceType` | `keyboard`, `directionalPad`, `gamepad`, `joystick`, `hdmi` |
| `services.KeyboardLockMode` | `numLock`, `scrollLock`, `capsLock` |
| `services.KeyDataTransitMode` | `rawKeyData`, `keyDataThenRawKeyData` |

1. [绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L96)在安装处理器前请求[键盘状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L602)。此处初始化物理到逻辑映射。另查锁定模式。从 [KeyData](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/key.dart#L65)跟踪设备类型、时间、逻辑和物理编码、字符、按下、重复、抬起与合成标志。
2. [键数据先到](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L1094)可缓冲到原始消息到达。两个 ID 均为零时此处忽略。缓冲为空的合成事件可立即分派。[原始先到](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L1169)走其他路径。保留过滤的键与对应抬起。核查未知[标识重建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L1356)。
3. [处理器调用前](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L666)，按下保存对应关系并切换匹配的锁定。重复刷新对应关系，抬起则移除。[每个注册处理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L615)都能观察更新后状态。跟踪含[焦点路径](flutter-focus.md)的[综合响应](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L1197)。将[规则化按键事件](https://api.flutter.dev/flutter/services/HardwareKeyboard-class.html)和文本插入分开。
4. [宿主按键注入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/event_simulation.dart#L755)构建事件。记录所选传递模式及显式平台、键和字符。系统重复频率、当前键盘布局、固件、外设和失焦期间传递仍未确认。
