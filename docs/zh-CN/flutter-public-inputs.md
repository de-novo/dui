[English](../en/flutter-public-inputs.md) | 简体中文 | [한국어](../ko/flutter-public-inputs.md)

# Flutter 样式清单之外的输入

[后续步骤](flutter-next.md) · [全部 4,149 个成员](../evidence/flutter/3.50.4/reverse/members.tsv) · [另外 69 个写入路径](../evidence/flutter/3.50.4/reverse/external-writes.tsv) · [开关示例](#thumb)

**即使样式清单中没有开关图标的名称，它仍可进入内容槽位。** 检查哪个状态选择图标以及绘制时的大小。手势、选择和无障碍值也要分别核对传递与实际应用。

[dui `884803166`](https://github.com/de-novo/dui/tree/88480316640f6c3d04c0851374e4d0c06010cec1) · [Flutter `3.50.4`](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3) · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 从声明开始计数

按 `id` 连接所保留 SDK 的[声明](flutter-record-fields.md)与[操作](flutter-decisions.md)。47,664 个标识中，201 个位于选定的移动端导入范围之外，另有 611 个在范围内但没有导出记录。取 `mobile=1` 且 `exported=1` 的 46,852 个。导出名称不能确定受保护成员的访问、特定 OS 的可用性或实际应用效果。

| 步骤 | 数量 | 复核 |
| --- | --- | --- |
| `field` · `variable` · `setter` · `library-setter` | 19,181 | 读取、调用、参数和类型名称保留在各自的[表](flutter-arguments.md)中。 |
| `role=constant` | 11,770 | 在使用处核对所选颜色或符号。 |
| [接收方](../evidence/flutter/3.50.4/registry/receivers.tsv) `target` ∪ `writer` | 3,262 | 3,004 个字段和 258 个设值方法。在 3,740 个名称中，共享声明只计一次。 |
| [其余](../evidence/flutter/3.50.4/reverse/members.tsv) | 4,149 | 3,768 个字段、83 个变量、296 个成员设值方法及 2 个库级设值方法。这一组没有完全匹配的样式接收方名称。 |

将余集与[原筛选表](../evidence/flutter/3.50.4/registry/style.tsv)取交集。原先缺少路径的 23 个公开项全部出现在 [`H01–H12`](flutter-missing-effects.md) 中。另有 4,126 项在该筛选范围之外。[未转换的 905 项](flutter-screen-effects.md)来自已登记路径，单独计数。2,874 个显式取值方法中有 649 个是接收目标，其余 2,225 个按[读取](flutter-access-paths.md)保留。

## 查询成员

1. 按路径打开 [`members.tsv`](../evidence/flutter/3.50.4/reverse/members.tsv)。将 `site` 对应到[单元、来源及哈希](../evidence/flutter/3.50.4/sources.tsv)。按 ID 连接操作的 `via`、`operation`、`limit`。直接线索有 3,950 个，基类线索有 23 个。另 176 个参见[补充证据](flutter-use-gaps.md)。即使没有正文连接，也可能有调用方。

2. 将 `inputs` 与导出的移动端可调用对象的[参数键](flutter-arguments.md)连接。按 ID 匹配构造函数 `fields`，按所属 ID 匹配设值参数。6,882 个位置得到 7,323 对。对没有此连接的 316 个成员，核对声明初始化、间接使用或其他来源。`omission`、`defaults` 和 `probes` 集合概括各选项。按原始参数行核对可空性、断言路径和解析类型。`widgetInputs` 是匹配的[组件位置](flutter-widget-roles.md)数。

3. `accesses` 统计[接收路径](flutter-access-paths.md)的读写总数，`writes` 单计写入。`exposures` 统计成员自身的导出行。`accessFR` 检查包括继承路径在内的接收名称。`readCandidate` 跟踪写入后的本地或继承取值方法。核对返回值是否与写入值相符。按确切名称将 `proofs` 与[用例标签](../evidence/flutter/3.50.4/effects/labels.tsv)匹配。6 个[内容与环境文件](flutter-fixtures.md)中有 224 对成员与用例，涉及 218 个成员。用例也可能间接触发输入。

## 从一次变化开始

分配 `H01–H12` 后，对其余每个 ID 取首个[操作角色](flutter-decisions.md)。每行列出一组声明和一个代表用例。复用前先核实作用机制是否相同。

| ID | 角色 | 数量 | 示例 | 首次对照 |
| --- | --- | --- | --- | --- |
| FW01 | `presentation` | 23 | `widgets.CustomPaint.foregroundPainter` | 只替换前景，核对与固定子项的绘制顺序。 |
| FW02 | `resolvedStyle` | 39 | `material.Switch.thumbIcon` | 在两端和中点比较选中的字形。 |
| FW03 | `geometry` | 143 | `widgets.DisplayFeatureSubScreen.anchorPoint` | 把锚点移到铰链另一侧，比较子屏幕选择和裁剪。 |
| FW04 | `timing` | 209 | `animation.AnimationController.duration` | 先固定经过时间，再固定归一化进度。 |
| FW05 | `setter` | 160 | `animation.AnimationController.value` | 写入超出设定端点的值，检查读回值、监听器和帧。 |
| FW06 | `contract` | 97 | `widgets.TextEditingController.selection` | 反转端点，检查选择、组合范围和光标方向。 |
| FW07 | `stateInput` | 138 | `material.SwitchListTile.selected` | 固定值，只改变行的突出状态。 |
| FW08 | `boolean` | 306 | `material.Switch.value` | 先拒绝再接受同一变更请求。 |
| FW09 | `interaction` | 686 | `material.TextField.controller` | 换用文字相同、选择不同的控制器。 |
| FW10 | `semanticsInput` | 227 | `material.ProgressIndicator.semanticsValue` | 固定填充，比较计算与指定的播报内容。 |
| FW11 | `callback` | 696 | `material.Switch.onChanged` | 移除回调后检查停用外观和可用操作。 |
| FW12 | `builder` | 110 | `widgets.Image.errorBuilder` | 使本地图像加载失败，再用其他键恢复。 |
| FW13 | `composition` | 415 | `material.Scaffold.body` | 替换正文，在不变的栏下核对子项标识。 |
| FW14 | `resource` | 37 | `widgets.Icon.icon` | 比较内含字形、缺失字体和空槽位。 |
| FW15 | `environment` | 48 | `widgets.MediaQueryData.devicePixelRatio` | 保持逻辑边界，核对资源选择和物理边缘。 |
| FW16 | `data` | 527 | `material.ProgressIndicator.value` | 在同一时刻比较缺值与零。 |
| FW17 | `openType` | 41 | `widgets.FormField.initialValue` | 编辑后更改传入的初始值，再重置。 |
| FW18 | `infrastructure` | 224 | `material.ExpansionTile.controller` | 跟踪显式展开请求，暂缓无关诊断。 |

## 跟踪写入

读取器的 1,846 个写入路径中有 1,362 个到达这张表的 516 个成员。516 个中有 296 个设值方法、219 个可变字段和 1 个[受保护的 `late final` 绘制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1438-L1442)。其[初始化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1483)不能视作可重复的公开设置。2 个库级设值方法没有类接收方。对 `TextEditingController.value`，将 `sdk39520` 上的写入与 `x0302` 上继承的 `ValueNotifier.value` 读取对应。此检查下 `ServicesBinding.systemContextMenuClient` 与 `WidgetInspectorService.isSelectMode` 没有匹配取值方法，跟踪使用它们的命令。

对读取器以外的[其余 69 个写入路径](../evidence/flutter/3.50.4/reverse/external-writes.tsv)，按声明比较 `targetFR`，按公开名称比较 `receiverFR`。私有所有者的 41 个路径中，26 个对应已登记的裁剪或物理模型输入。其余为[点击开始与重置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L497-L501) 8 个、[平台视图命中测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L851-L861) 2 个、[状态恢复](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L139-L156) 5 个。另 28 个写入路径包括 15 个类型化列表路径、9 个通知或监听器路径和 4 个矩阵行。仅在屏幕使用时比较相关值、通知或变换边界。

<a id="thumb"></a>

## FW02 · 一个开关与两种图标大小

从 [`CC068`](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/fixtures/native-content/flutter.json#L339-L343) 开始。[组合规则](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L142-L143)将 `thumbIcon` 传给内层开关，[槽位规则](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L248)选择 `icon`。[通用图标](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L22)及存储的槽位给出 `fontSize=24`。固定版本的[绘制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1819-L1839)在图标未指定大小时使用 `16`。这两个值来自不同阶段。分别核对最终字形和滑块。样例还省略了[必传但可为空的回调](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L175-L193)。在实际组件上显式记录它。

| 步骤 | 改变 | 检查 |
| --- | --- | --- |
| FW02-A | [`SwitchListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L579-L675) · `selected=false` · `value=true` | 分别点按标签与控件。先拒绝再接受请求。[行突出状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L51-L57)、回调和提交值可能不同。单独检查 `onChanged=null`。 |
| FW02-B | [`Switch.thumbIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1004-L1012) · [`SwitchThemeData.thumbIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1004-L1012) | 对每组[状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L298-L307)分别加入与移除 `selected` 后求值。结果为空时再查该端的主题。图标对象存在但字形数据为空时不会进入这个回退。 |
| FW02-C | [Material 3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L2315-L2370) · [`thumbRadiusWithIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L2370) | 静止且无图像时，比较关闭半径 `8` 与有图标时的 `12`。即使没有绘制字形，[图标对象的存在](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1065-L1071)仍影响半径。开启半径为 `12`。只加入关闭图像再试。 |
| FW02-D | [`position.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1512) · `0.49 → 0.50 → 0.51` | 使用不同字形和颜色。等于阈值时[字形](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1670-L1676)切换到开启状态，颜色继续插值。比较显式大小 `24` 与省略。分开记录位置和经过时间。 |
| FW02-E | [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L925-L950) · [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L729-L736) | 不自定义适配，仅在主题设置图标。[默认适配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1892-L1908)保留 Android 主题，在 iOS 返回空开关设置。[Cupertino 绘制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L1334-L1342)也默认采用 `16`。分别核对指定颜色和停用控件。 |

[宿主输入](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/scripts/platforms/flutter-host/test/dressed.dart#L223-L240)在开启的开关上固定一个红色加号。[存储记录](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/controls/measured/flutter-styles.v1.json#L57)不能证明整个过渡过程。固定设备缩放与字体，在每个位置记录原生参考、解析值、模型槽位以及两个查看器的字形边界和像素。分别改变深色主题和文字缩放后复查。此次未运行应用、查看器或组件测试，比较结果保持 `unverified`。
