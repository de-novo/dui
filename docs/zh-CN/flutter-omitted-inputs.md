[English](../en/flutter-omitted-inputs.md) | 简体中文 | [한국어](../ko/flutter-omitted-inputs.md)

# Flutter · 省略参数时会发生什么？

[默认值](flutter-input-defaults.md) · [位置](../evidence/flutter/3.50.4/omission/positions.tsv) · [构造函数](../evidence/flutter/3.50.4/omission/indirect.tsv) · [声明](../evidence/flutter/3.50.4/omission/contracts.tsv) · [接收方选择](../evidence/flutter/3.50.4/omission/receivers.tsv)

**先找调用方。** 范围滑块会显式传入重叠标记，即使形状允许省略此项。字段搜索结束后，主题仍可自行计算亮度。分别核对声明、接收方、传入参数和绘制结果。

[dui `8ed81ec41`](https://github.com/de-novo/dui/tree/8ed81ec4100c7222927f09f31bbf22b5e09f2e24) · Flutter `3.50.4` · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 核对参数位置

取每个[输入键](flutter-input-paths.md)中点号之前的可调用对象 ID。24,194 个位置中有 23,634 个同时具备导出和移动端标记。另计仅通过导入到达的 458 个以及范围外的 102 个。导出集合中有 1,119 个必传且可空的参数。显式空值与省略遵循不同规则。

| 连接 | 数量 | 说明 |
| --- | --- | --- |
| `member` | 11,029 | 构造函数在 `fields` 中至少到达一个[导出成员](flutter-public-inputs.md)。保留全部目标。 |
| `otherTarget` | 1,436 | 另外 809 个目标。尽管此字段查找未命中公开集合，仍有 50 个位置到达已登记的读取或写入目标。 |
| `body` | 295 | 没有字段记录。其他使用 238 个、名称线索 27 个、检查 28 个、无引用 2 个。 |
| `method` · `function` · `setter` | 9,856 · 462 · 556 | 区分调用与构造。最后一组包含 2 个库级设值方法。 |

按 `input` 打开 [1,731 个间接位置](../evidence/flutter/3.50.4/omission/indirect.tsv)。跟踪参数表的 `fields` 和 `reach`。`spelling` 保留了按名称得到的 624 个登记线索。将 `grade`、`goal` 和 `usePath` 接到[传递搜索](flutter-handoffs.md)。分配属性前确认选中的字段。

**FO14 · 主题。** 在 [`sdk27075.15`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L423-L448) 比较显式亮度、指定深色方案但省略亮度、两者均省略。依次取显式参数、配色方案，最后是 `Brightness.light`。两者冲突会触发调试断言。排除种子颜色和主色板，分别核对表面与其前景。

## 接口未提供表达式时

在[声明表](../evidence/flutter/3.50.4/omission/contracts.tsv)中保留全部 127 个 `no-body` 位置。104 个为已导出移动端输入，16 个仅经导入到达窗口相关声明，7 个在移动端范围外。不推断桌面或 Web 行为。按 `input` 和 `route` 将[实现候选](flutter-implementation-fields.md)连接到[接收方](../evidence/flutter/3.50.4/omission/receivers.tsv)。命名参数按名称匹配，位置参数按序号匹配。63 对路径与参数中命名位置发生变化。

范围内的 120 个位置在 355 条路径上形成 1,147 对。其中 25 对选择显式 `false`，1,121 对到达隐式 `null`。其余 `sdk28186.3` → `ir028862` 仍到达抽象的 `InputBorder.paint`，保留为未解决。按 `first` 找到使用点。空值可能被替换、复制、忽略或断言检查。[前次搜索](flutter-implementation-unread.md)中 `noRead` 的 11 个参数仍需单独的使用证据才能认定可见影响。

| ID | 分组 | 输入 | 配对 | 对照 |
| --- | --- | --- | --- | --- |
| FO01 | 绘制 | 7 | 8 | 比较下文的缩放、路径、占位符基线和图像尺寸。 |
| FO02 | `SceneBuilder` | 12 | 12 | 比较新建与复用图层。改变背景组时保持滤镜不变。 |
| FO03 | `SemanticsUpdateBuilder` | 2 | 2 | [缺少标签或提示](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L2225-L2228)时原生调用收到空字符串。检查实际操作与播报。 |
| FO04 | 诊断 | 3 | 33 | 除非可见浮层依赖检查器格式，否则将其排除在应用内容之外。 |
| FO05 | `PointerEvent` · `handleTapCancel` | 24 | 693 | 只改变局部位置或取消。逐个事件类比较保留字段与最终接收方。 |
| FO06 | `CupertinoLocalizations` | 1 | 1 | 比较[默认日期文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L433-L440)只给 `7` 日及同时传入星期一的情况。固定语言和选中日期。 |
| FO07 | 滑块 | 22 | 63 | 分别对照轨道、刻度、滑块与数值指示器。 |
| FO08 | `InputBorder` · `InteractiveInkFeatureFactory` | 8 | 46 | 固定输入框，只移动标签缺口或改变一项水波纹裁剪。 |
| FO09 | 绘制 | 10 | 103 | 双向比较方向性边框和渐变。分别检查图像重绘与内嵌片段大小。 |
| FO10 | 布局 | 7 | 19 | [Flow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flow.dart#L350-L370) 省略时使用单位变换。另查显示区域、轴及只提供部分滚动范围的情况。 |
| FO11 | `MethodCodec` | 2 | 4 | 仅当错误影响屏幕时，分别改变消息与详情。 |
| FO12 | 组件 | 6 | 104 | 改变单个继承条件。分别检查操作上下文、路由结果与手柄点按。 |
| FO13 | 窗口管理 | 16 | 59 | 仅保留导入证据。先确认移动端公开路径再检查屏幕。 |

## FO07 · 标签与滑块重叠

1. 在 [`sdk24653.6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L206-L221) 查询 `isOnTop`。它是本次查询中唯一具有两种省略结果的无正文参数。[桨形](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_value_indicator_shape.dart#L605-L639)提供 `false`。[矩形](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_value_indicator_shape.dart#L335-L368)、[圆角和水滴形](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L1275-L1383)接受空值，但选择描边时要求非空。单独检查形状时，提供文字缩放和溢出大小等其他全部依赖，只省略此参数。若执行到强制非空表达式，预期会出现错误。`sizeWithOverflow` 在桨形实现中从位置 `9` 移到 `14`。

2. 启用滑块并显示两个标签。[下层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1704-L1763)接收 `false`。[上层标签](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1765-L1851)在 LTR 下将中心间距与两个标签半宽之和加起始偏移再减结束偏移比较。RTL 下对调偏移差的方向。上层滑块与首选滑块宽度比较。两者都使用严格小于。改变最后选中的滑块后重复。

3. 半宽为 `18` 和 `22`，偏移均为零，滑块宽 `20`。取间距 `19, 20, 39, 40`。按标签和滑块顺序，预期标记为 `11, 10, 10, 00`。使用易于区分的重叠描边颜色。文字缩放后重新测量宽度再试。仅凭槽位一致无法确认绘制分支。

## FO01 · 省略一个尺寸

- [`Canvas.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7795) 在 `sy` 缺省时采用 `sx`。固定 `sx=2`，比较省略 `sy` 与 `sy=1`。[占位符](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3764-L3783)的基线偏移缺省时采用缩放前的高度，与零进行比较。在调试模式检查基线对齐所需的基线信息。

- 对 `3 × 2` 的原图，[图像描述符](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9113-L9132)将非正目标尺寸视为省略。两项都省略时为 `3 × 2`。只给高度 `3`，按[四舍五入](https://api.dart.dev/dart-core/num/round.html)得宽度 `5`。只给宽度 `4`，按[截断](https://api.dart.dev/dart-core/num/operator_truncate_divide.html)得高度 `2`。因此只给宽度 `1` 时，可能传入高度 `0`。原生解码结果尚未确认。

所有预测均为 `unverified`。分别记录分派、输入、实际值、模型转换、布局、各查看器和独立对照。未运行应用或测试。
