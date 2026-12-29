[English](../en/flutter-widget-runs.md) | 简体中文 | [한국어](../ko/flutter-widget-runs.md)

# Flutter 按构造函数划分的组件场景

[原有用例](flutter-scenario-index.md) · [位置与对照](flutter-widget-roles.md) · [所属类型](flutter-widget-lookup.md) · [证据](flutter-evidence.md) · [缺少的组合](flutter-widget-contrasts.md)

[dui `f1aecd399`](https://github.com/de-novo/dui/tree/f1aecd399f296d194e25daf5c8d3be574d48ecd4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`WC` 加[原始 ID](flutter-records.md)的五位数字标识本附录中的条目。按公开构造函数确认实际输入位置。`WC45295` 用类标识[框架创建的作用域](flutter-widget-widgets-q-s-runs.md#wc45295)。`TEU` 表中排除此项。同一类的不同构造函数共用问题并分别测试。与原有 `849` 个用例分开管理。

## 核对汇总及尚缺直接证据

`551` 个类型含 `544` 个具体组件和 `7` 个辅助类型。`697` 项包括 `689` 个组件构造函数、`7` 个辅助构造函数和一个无公开构造函数的作用域。`696` 个构造函数中，`651` 个在测试或示例源码中有直接表达式，`35` 个仅在库中有，`10` 个均无。这些场景是建议。本分析未运行组件、测试或应用。

直接表达式共 `74072` 个，测试 `62782`、示例 `8033`、SDK `3257`。`127784` 次参数传入中有 `542` 次显式空值。`7526` 个输入位置中 `4808` 个由测试或示例直接传入，另有 `668` 个仅由库传入。其余 `2050` 个含 `20` 个必需与 `2030` 个可选位置。所有 `20` 个必需空缺均属以下构造函数。先建立有效调用，再分别检查省略。

| 用例 | 无直接表达式 | 必需 | 全部输入 |
| --- | --- | --- | --- |
| [`WC02406`](flutter-widget-cupertino-runs.md#wc02406) | `cupertino.CupertinoAdaptiveTextSelectionToolbar.selectable` | `onCopy,onSelectAll,selectionGeometry,anchors` | 5 |
| [`WC08281`](flutter-widget-material-a-c-runs.md#wc08281) | `material.AdaptiveTextSelectionToolbar.selectable` | `onCopy,onSelectAll,onShare,selectionGeometry,anchors` | 6 |
| [`WC25094`](flutter-widget-material-s-runs.md#wc25094) | `material.SearchDelegate.new` | `-` | 7 |
| [`WC42736`](flutter-widget-widgets-l-p-runs.md#wc42736) | `widgets.OverlayPortal.targetsRootOverlay` | `controller,overlayChildBuilder` | 4 |
| [`WC45704`](flutter-widget-widgets-slivers-runs.md#wc45704) | `widgets.SliverGrid.extent` | `maxCrossAxisExtent` | 6 |
| [`WC45924`](flutter-widget-widgets-slivers-runs.md#wc45924) | `widgets.SliverPrototypeExtentList.list` | `children,prototypeItem` | 6 |
| [`WC38428`](flutter-widget-widgets-slivers-runs.md#wc38428) | `widgets.SliverSemantics.fromProperties` | `properties` | 8 |
| [`WC45663`](flutter-widget-widgets-slivers-runs.md#wc45663) | `widgets.SliverVariedExtentList.builder` | `itemBuilder,itemExtentBuilder` | 8 |
| [`WC45672`](flutter-widget-widgets-slivers-runs.md#wc45672) | `widgets.SliverVariedExtentList.list` | `children,itemExtentBuilder` | 6 |
| [`WC41560`](flutter-widget-widgets-slivers-runs.md#wc41560) | `widgets.SliverVisibility.maintain` | `sliver` | 4 |

`SearchDelegate` 是抽象类型。使用具体子类并单独追踪父类参数。`selectable`、`targetsRootOverlay` 和分片变体即使触达相近字段也保留构造函数 ID。作用域从 `SelectableRegion` 开始。缺少直接表达式无法判定运行时支持。

<a id="no-supply"></a>

## 无传参与显式 null 的不同对照

[dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 的[参数查询](flutter-widget-roles.md#lookup)显示有 535 个构造入口至少缺一处直接传参。上述 10 个入口涉及 60 处，其余 1,990 处有实际省略调用。缺失的 2,050 处中必需 20 处，已识别默认值 557 处，隐式或转发 null 有 1,473 处。从与项目相符的完整合法调用开始，只改目标参数，再跟踪其 `check` 和接收者状态。

| 入口 | 最小界面对照 |
| --- | --- |
| [`WC02406`](flutter-widget-cupertino-runs.md#wc02406) · [`WC08281`](flutter-widget-material-a-c-runs.md#wc08281) | 提供有效[选择几何](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L308)、复制与全选回调、主锚点，再移动锚点。比较折叠、范围选择和空内容。[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L147)未传分享回调。[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L157)先传 null 再传回调。此版本在这条路径上仅 Android 非折叠选择可增加分享。不实际分享，检查[顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L333)。 |
| [`WC25094`](flutter-widget-material-s-runs.md#wc25094) | 使用具体委托。输入查询，打开建议并显示结果。分开比较[字段样式与装饰主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L154)。同时提供时检查调试拒绝。 |
| [`WC42736`](flutter-widget-widgets-l-p-runs.md#wc42736) | 在嵌套浮层中使用控制器及构造可识别子项的构建器。显示、隐藏、移除所属节点。核对[根浮层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1902)绘制、命中和语义归属。已弃用变体单列。 |
| [`WC45704`](flutter-widget-widgets-slivers-runs.md#wc45704) | [最大宽 100](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L823)、横间距 10、足够子项下将宽从 220 改为 221。[列数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502)由 2 变为 3。分别跟踪 [`sdk45704.2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L825) 的 `fr2963` 和 `fr3617`。最大宽 0 的调试拒绝单列。 |
| [`WC45924`](flutter-widget-widgets-slivers-runs.md#wc45924) | 保持列表不变，只将[原型高度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L143)从 32 改为 48。比较子项长度、滚动界限、首个裁剪行及下个可访问项。 |
| [`WC38428`](flutter-widget-widgets-slivers-runs.md#wc38428) | 提供[语义属性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515)和可见分片。改变标签再阻止用户操作。分别核对暴露节点、语义传递和指针访问。 |
| [`WC45663`](flutter-widget-widgets-slivers-runs.md#wc45663) · [`WC45672`](flutter-widget-widgets-slivers-runs.md#wc45672) | 对相同三条记录使用有限数量[构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L625)与[列表](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L654)。按索引返回 32、48、64。无内边距纵向列表预期起点为 0、32、80。滚过 80，再改中间长度。比较可见标识、缓存及命中。 |
| [`WC41560`](flutter-widget-widgets-slivers-runs.md#wc41560) | 切换有状态可交互分片的可见性。[保留变体](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L588)要求保留状态、动画、大小、语义及交互。隐藏和恢复后核对五项及绘制。 |

按位置分为有表达式但无 null 字面值的 5,390 处（`expression`）、两者都有的 84 处（`both`）、仅有 null 字面值的 2 处（`onlyNull`）、无传参的 2,050 处（`absent`）。表达式仍可能求值为 null。有传参的位置中 4,446 处也有省略。仅有 null 字面值的对照如下。

| 输入 | 提议对照 |
| --- | --- |
| [`sdk26851.27`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L139) · `TextFormField.maxLines` | 省略 147 次，null 2 次。在固定宽度用折行文本比较默认 1、显式 1、2 和 null。分别检查 0、最小行数、扩展及遮蔽文本的[调试条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L196)。沿 `fr2270` 检查高度、裁剪和光标移动。 |
| [`sdk39258.10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L112) · `Dismissible.resizeDuration` | 省略 8 次，null 3 次。确认移除后比较默认 300 ms、null 和 150 ms。检查[是否开始缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L576)、垂直于滑动方向的长度、回调时刻及下一项命中目标。该输入无匹配样式接收者。 |

## 附录范围

| 分组 | 类型 | `WC` | 输入 | `T` | `E` | `U` | 代码块 | `testWidgets` | 传入 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-widget-cupertino-runs.md) | 58 | 81 | 904 | 3489 | 323 | 92 | 1426 | 3383 | 636 |
| [`material-a-c`](flutter-widget-material-a-c-runs.md) | 40 | 59 | 794 | 1238 | 526 | 52 | 941 | 1186 | 489 |
| [`material-d-i`](flutter-widget-material-d-i-runs.md) | 51 | 66 | 978 | 1991 | 325 | 117 | 1404 | 1902 | 719 |
| [`material-j-r`](flutter-widget-material-j-r-runs.md) | 46 | 53 | 814 | 8561 | 827 | 96 | 4614 | 8325 | 622 |
| [`material-s`](flutter-widget-material-s-runs.md) | 26 | 34 | 655 | 3144 | 644 | 23 | 2413 | 3018 | 449 |
| [`material-t-z`](flutter-widget-material-t-z-runs.md) | 26 | 28 | 416 | 2036 | 254 | 69 | 1309 | 1951 | 343 |
| [`widgets-a-b`](flutter-widget-widgets-a-b-runs.md) | 39 | 42 | 295 | 1875 | 109 | 256 | 1389 | 1777 | 220 |
| [`widgets-c-d`](flutter-widget-widgets-c-d-runs.md) | 40 | 42 | 232 | 12012 | 1203 | 494 | 6655 | 11331 | 193 |
| [`widgets-e-k`](flutter-widget-widgets-e-k-runs.md) | 48 | 66 | 762 | 3991 | 663 | 470 | 2403 | 3761 | 507 |
| [`widgets-l-p`](flutter-widget-widgets-l-p-runs.md) | 49 | 67 | 504 | 4061 | 394 | 577 | 2399 | 3805 | 380 |
| [`widgets-q-s`](flutter-widget-widgets-q-s-runs.md) | 59 | 68 | 476 | 8971 | 705 | 743 | 4635 | 8516 | 408 |
| [`widgets-slivers`](flutter-widget-widgets-slivers-runs.md) | 33 | 48 | 320 | 1273 | 112 | 37 | 523 | 1197 | 203 |
| [`widgets-t-z`](flutter-widget-widgets-t-z-runs.md) | 29 | 36 | 318 | 9886 | 1929 | 226 | 4842 | 9296 | 258 |
| `cupertino` · 辅助类型 | 1 | 1 | 6 | 23 | 4 | 2 | 18 | 23 | 6 |
| `material-j-r` · 辅助类型 | 2 | 2 | 28 | 117 | 7 | 1 | 44 | 111 | 26 |
| `material-s` · 辅助类型 | 2 | 2 | 14 | 96 | 8 | 0 | 50 | 96 | 7 |
| `widgets-a-b` · 辅助类型 | 1 | 1 | 7 | 9 | 0 | 1 | 9 | 0 | 7 |
| `widgets-e-k` · 辅助类型 | 1 | 1 | 3 | 9 | 0 | 1 | 3 | 1 | 3 |

`T`、`E`、`U` 为测试文件、API 示例或 SDK 库中已解析的直接构造表达式数。`Blocks` 统计不同的外层 `testWidgets` 和 `test` 注册。`testWidgets` 统计该注册类型内部的表达式。`Supplied` 统计三类来源中至少一处直接传入的不同参数位置数。一个注册可以包含多个调用或组。

| `TEU` | `100` | `010` | `001` | `110` | `101` | `011` | `111` | `000` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cupertino · `WC` | 9 | 1 | 6 | 30 | 16 | 0 | 19 | 1 |
| cupertino · `input` | 265 | 13 | 111 | 109 | 83 | 11 | 50 | 268 |
| material-a-c · `WC` | 12 | 0 | 4 | 20 | 12 | 0 | 10 | 1 |
| material-a-c · `input` | 252 | 6 | 62 | 70 | 61 | 1 | 37 | 305 |
| material-d-i · `WC` | 3 | 1 | 6 | 25 | 17 | 0 | 14 | 0 |
| material-d-i · `input` | 287 | 15 | 116 | 102 | 142 | 3 | 54 | 259 |
| material-j-r · `WC` | 3 | 0 | 4 | 25 | 15 | 0 | 8 | 0 |
| material-j-r · `input` | 273 | 12 | 79 | 103 | 123 | 3 | 55 | 194 |
| material-s · `WC` | 8 | 0 | 1 | 13 | 6 | 0 | 7 | 1 |
| material-s · `input` | 259 | 5 | 21 | 79 | 55 | 1 | 36 | 213 |
| material-t-z · `WC` | 2 | 0 | 1 | 7 | 12 | 0 | 6 | 0 |
| material-t-z · `input` | 122 | 0 | 50 | 48 | 81 | 4 | 38 | 73 |
| widgets-a-b · `WC` | 9 | 0 | 1 | 9 | 9 | 0 | 15 | 0 |
| widgets-a-b · `input` | 84 | 3 | 23 | 34 | 39 | 1 | 43 | 75 |
| widgets-c-d · `WC` | 4 | 0 | 1 | 6 | 15 | 0 | 16 | 0 |
| widgets-c-d · `input` | 52 | 0 | 13 | 19 | 58 | 0 | 51 | 39 |
| widgets-e-k · `WC` | 13 | 0 | 3 | 11 | 13 | 1 | 26 | 0 |
| widgets-e-k · `input` | 199 | 10 | 43 | 32 | 140 | 4 | 82 | 255 |
| widgets-l-p · `WC` | 3 | 0 | 5 | 6 | 23 | 0 | 29 | 1 |
| widgets-l-p · `input` | 115 | 3 | 55 | 22 | 104 | 0 | 81 | 124 |
| widgets-q-s · `WC` | 3 | 0 | 2 | 8 | 22 | 0 | 32 | 0 |
| widgets-q-s · `input` | 85 | 2 | 29 | 32 | 169 | 2 | 89 | 68 |
| widgets-slivers · `WC` | 9 | 0 | 1 | 16 | 7 | 0 | 9 | 6 |
| widgets-slivers · `input` | 120 | 2 | 6 | 31 | 25 | 0 | 19 | 117 |
| widgets-t-z · `WC` | 5 | 0 | 0 | 2 | 16 | 1 | 12 | 0 |
| widgets-t-z · `input` | 62 | 0 | 60 | 19 | 78 | 4 | 35 | 60 |

`TEU` 的三位按顺序表示是否存在。`010` 仅见于示例，`011` 在示例与库中均有。包含辅助类型，每个构造函数或位置只计入八组之一。`000` 表示直接证据空缺。辅助函数、间接工厂路径、构造函数引用、父类转发与外部应用仍可能使用该 API。

## 每个用例的对照条件

1. 固定应用版本、SDK、目标、宿主、字体、资源、时间、种子、区域、方向与像素比。先用逻辑尺寸 `390×844`，适用时再试 `1440×920`。触发动作前保留初始快照。
2. 采用必填列表与[参数默认值](flutter-input-paths.md)。逐位置按[输入映射](flutter-widget-roles.md)测试一个合法替代值。区分省略、允许的空值及显式取值。逐项满足其他要求后检查局部条件的通过与拒绝对照。记录断言模式。类型错误、构造拒绝与平台不可用的停止阶段不同。
3. 固定输入并实施所属类型的变化。保存请求、接受值、首个变化帧、稳定结果与同键重建。换新键重复。对照前后的语义角色、名称、值、边界、动作及顺序。非交互对象检查最近使用者，缺失则记录。
4. 每次变化前恢复基准。由浅色切换至深色。对比文字倍率 `1.0` 与 `2.0`，再以两个参考字号测试非线性配置。另查书写方向。核查前景与背景、对比度、换行、命中区域及裁剪。无依赖时核实稳定性。无法观测的项目保留 `unverified`。
5. 以独立[官方宿主证据](flutter-host.md)对照准确声明与事件轨迹。分别跟踪[模型转换](flutter-conversion.md)、共享 `dui-layout` 几何及 GPUI 绘制。将来源、部件、顺序、单位、模型缺口及绘制限制写入[对照记录](flutter-evidence.md)。重载后重复并比较全新启动。无证据的原生表面不计成功。

| 准备 | 重复条件 |
| --- | --- |
| <a id="setup-control"></a> `control` | 绑定父级值与记录器。分别接受和保留请求前的值，再通过实际条件禁用。 |
| <a id="setup-input"></a> `input` | 另设焦点目标。分开尝试指针、键盘和语义激活，包括取消。 |
| <a id="setup-overlay"></a> `overlay` | 提供导航器、浮层与已标识锚点。分别跟踪插入、焦点、遮挡、关闭及返回。 |
| <a id="setup-edit"></a> `edit` | 使用合成文档、焦点、选择及动作记录器。区分框架编辑与系统服务。 |
| <a id="setup-clock"></a> `clock` | 控制每个动画或时钟。固定起点、中点和终点取样，再反向一次。不要等待无限动画稳定。 |
| <a id="setup-route"></a> `route` | 使用已知的初始栈和结果记录器。记录成功与取消的过渡，另查恢复。 |
| <a id="setup-box"></a> `box` | 设置有界父级和已测量子项。比较严格与宽松约束，再试窄空间。先读布局后检查绘制。 |
| <a id="setup-scroll"></a> `scroll` | 使用有限视口、稳定键并记录偏移。区分用户拖动、程序移动、越界与静止。 |
| <a id="setup-scope"></a> `scope` | 放置监听子项与未监听的同级项。将祖先替换为相等值、不同值后再移除。 |
| <a id="setup-view"></a> `view` | 固定视图、安全区域及设备指标。一次只改一个指标，记录根与后代值。 |
| <a id="setup-sem"></a> `sem` | 固定边界与指针输入，分别记录语义树。仅在同一树生命周期内比较节点 ID。单列平台播报。 |
| <a id="setup-debug"></a> `debug` | 固定断言、构建模式与检查设置。以另一模式作对照，按源位置记录诊断。 |
| <a id="setup-asset"></a> `asset` | 仅使用指定本地测试数据。区分键查找、传递、解码、缓存、布局及绘制。禁用外部请求。 |
| <a id="setup-target"></a> `target` | 固定目标分支及宿主。将框架请求、测试替身与响应同独立平台输出分开。到不支持分支即停止。 |
| <a id="setup-desktop"></a> `desktop` | 保留桌面目标。仅在对应宿主核查桌面专用表面。手机资格评估排除该项。 |

主题示例链接所选字段与 SDK 中解析到的读取位置。使用者可能是后代节点或继承辅助对象。固定其他输入并只改一个字段。再查局部覆盖和不受影响的同级项。读取本身不能证明优先级或转换结果。

## 解读两份证据文件

在[源文件](../evidence/flutter/3.50.4/sources.tsv)查找位置。[记录方法](flutter-record-fields.md)固定文件、位置及散列。对照快照中 `998` 份 SDK 测试源码、`581` 份 API 示例源码与 `714` 个库单元中解析出的 AST 调用。只计直接构造目标。按解析后的形参标识匹配每个传入表达式，再与既有引用位置独立核对。仅读取源码，未运行应用或测试。这里所有用例均为 `unverified`。

| 文件与列 | 解释 |
| --- | --- |
| `calls` · `case`, `id`, `path`, `class`, `group` | 连接[调用表](../evidence/flutter/3.50.4/widget-forms.tsv)。`group` 指原有 `C` 或 `W` 用例。`inputs`、`required` 和 `conditions` 表示参数总数、必填名与局部构造条件。 |
| `test`, `example`, `sdk`, `widgetCalls` | 构造行计调用位置，参数行计实际传入。`widgetCalls` 限于最近一层已确认的 `testWidgets` 注册。 |
| `shapes`, `registrations`, `externalArgs`, `allArgs` | 分别为传入位置组合数、外围测试注册数、测试或示例传入的位置数及任一来源传入的位置数。集合比较不含取值。 |
| `testAt`, `exampleAt`, `sdkAt`, `testGiven`, `exampleGiven`, `sdkGiven` | 每类来源的一个调用位置和按书写顺序排列的形参序号。优先 `testWidgets`、`test`、断言与准备名称、较多直接传入及较早位置。短横线表示缺失或空列表。 |
| `context`, `block`, `blockWords` | `file` 表示在已识别注册之外。`blockWords` 给出此词法块内部分已解析 `flutter_test` 操作首次出现的位置，包括嵌套代码。附近的点击或断言不能单独证明目标或执行。 |
| `inputs` · `input`, `name`, `check`, `omission`, `literalNull` | 用 `input` 连接[对照表](flutter-widget-roles.md)。测试缺失前检查省略和空值许可。 |
| `omitted`, `omittedAt`, `nulls`, `nullAt`, `expressions` | 记录省略和显式空字面量的次数及各一个位置。`expressions` 统计传入表达式的外层语法形式。变量或调用仍可能得到空值。没有调用时省略与传入均为 0。 |
| `testValue`, `exampleValue`, `sdkValue` | 对应 `At` 列所选传入调用中的参数起点。命名参数从标签开始。每个参数可选用与构造行不同的示例。 |
