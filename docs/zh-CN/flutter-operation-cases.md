[English](../en/flutter-operation-cases.md) | 简体中文 | [한국어](../ko/flutter-operation-cases.md)

# Flutter 操作核查实例

[判定规则](flutter-decisions.md) · [字段](flutter-operation-fields.md) · [场景索引](flutter-scenario-index.md) · [全链实例](flutter-traces.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

以下为现有场景内的核查建议。链接只验证静态依据。除指定变更外固定 SDK 版本、所有者、构造、键、路由、约束、区域、像素比、文字缩放、字体字节与帧。分别记录源码分支、宿主观测、模型值、绘制结果和独立对照。此处运行结果均为 `unverified`。

## 从形参到消费方

| 记录 | 静态区分 | 对照组 |
| --- | --- | --- |
| [`sdk11304`](../evidence/flutter/3.50.4/operations/material-03.tsv) | [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L512) 重定向到[父构造形参](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L987)。[平台分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L1003)可跳过[普通对话框传参](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L952)。 | 分别在 Android 与 iOS 主题平台下省略约束和指定可行最大宽度。对比几何前核对实际子类。Cupertino 调用未传此输入。 |
| `sdk26737` → `sdk26809` → `sdk39589` | [初始宽度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291)、[诊断](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055)与[编辑器参数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727)位置不同。 | 固定焦点和光标闪烁阶段，对比省略、`2.0` 及 `3.0`。去掉覆盖后重复，分别核对编辑器输入与光标部位。 |
| `sdk26145` · `sdk26146` | [`Switch.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L637) 传值及回调。存在回调不能确定父级下一值。 | 从关闭开始。分别缺少处理器、只记录和更新所有者，重复点按。先核对传递，再看重建值、无障碍状态和滑块位置。 |
| `sdk46390` → `sdk40379` | [`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722) 是[上级契约调用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907)的候选目标。单凭该位置无法确定接收者。 | 固定短标签。先对比明暗主题，再单独改变文字缩放。比较所选类型、解析样式、换行、基线与无障碍标签。核查继承样式和显式样式。 |

## 链路停止处

| 记录 | 静态证据 | 独立核查 |
| --- | --- | --- |
| `sdk33731` · `sdk33732` | [焦点及可编辑性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1383)控制 `SemanticsConfiguration` 的设值器。[取值及动作登记](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5895)有不同职责。 | 交叉焦点与只读状态。仅有焦点且可写的组合走此写入。检查语义树动作 ID，再请求修改文字。区分回调传递、控制器值及平台无障碍结果。 |
| `sdk40393` → `sdk40549` | [`State.setState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1223) 请求构建。帧前失效不能证明外观改变。 | 在同一已挂载所有者对比标签不变与变化。分别记录请求、重建、布局与绘制。 |
| `sdk40777` · `sdk40822` | [`onTapMove`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L385) 此处无直接正文读取。[`onPanUpdate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1207) 既有存在性检查又有[赋值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1216)。 | 使用同一指针轨迹，每次只设一个回调。保留移动、接受的识别器、取消与传递消息。平移回调无法证明点按回调。 |
| `sdk06089` · `sdk06091` | [普通](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/bit_field_test.dart#L13)及[填充](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/bit_field_test.dart#L44)调用传递长度。[移动实现](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13)将其用于断言。 | 按目标整数容量，在启用断言时核查等于上限和稍高于上限。其他模式与初始填充值分开。 |
| `sdk09598` | [弃用参数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388)明确标注无效。单凭缺少读取无法作同一结论。 | 固定 `selectedDate` 并改变 `YearPicker.initialDate`，再改变 `selectedDate`。对比返回日期的月份。区分 `CalendarDatePicker.initialDate`。 |
| `sdk36568` | 移动版本接收[必填子项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L33)，其[构建方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)抛出异常。 | 先核查导入选择。应用走此路径时保留失败边界。不可用成功子项替代或据传参推断菜单显示。 |
