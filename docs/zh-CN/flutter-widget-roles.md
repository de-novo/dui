[English](../en/flutter-widget-roles.md) | 简体中文 | [한국어](../ko/flutter-widget-roles.md)

# Flutter 组件输入与对照表

[逐构造函数场景与 SDK 直接调用](flutter-widget-runs.md)

[输入映射](flutter-widget-roles.md) · [状态和事件](flutter-widget-state.md) · [样式和布局](flutter-widget-paint.md) · [内容和环境](flutter-widget-context.md) · [所属类型](flutter-widget-lookup.md)

[dui `4030b7f3f`](https://github.com/de-novo/dui/tree/4030b7f3fc09b2b67aa53529f0a394f6e8d767af) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

从具体构造函数开始，区分命名变体。选择一个参数，查看 `check` 对照，再沿接收字段核对 SDK 与当前模型。所有[公开具体组件](flutter-widget-counts.md)均可查询。[框架创建的作用域](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L1965)另行跟踪。

<a id="lookup"></a>

## 直接查询实际输入

在 [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 的 [`entries`](../evidence/flutter/3.50.4/ui/entries.tsv) 中查确切构造函数，再到指定表中按 `owner` 和 `name` 查参数。保留 `input` ID。尚未知参数时从[应用顺序](flutter-replay-order.md)开始。此处仅有关联和提议对照，未作支持判定。

| 文件 | 输入 | 必需 | 默认值 | 枚举 | 条件 | 无传参 | 关联 | 属性 | 嵌套 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](../evidence/flutter/3.50.4/ui/cupertino.tsv) | 904 | 112 | 283 | 72 | 125 | 268 | 330 | 272 | 13 |
| [`material`](../evidence/flutter/3.50.4/ui/material.tsv) | 3657 | 316 | 607 | 265 | 434 | 1035 | 1808 | 1468 | 262 |
| [`widgets`](../evidence/flutter/3.50.4/ui/widgets.tsv) | 2907 | 463 | 838 | 363 | 386 | 738 | 901 | 643 | 50 |
| [`companions`](../evidence/flutter/3.50.4/ui/companions.tsv) | 58 | 10 | 18 | 7 | 5 | 9 | 27 | 22 | 2 |

对 696 个构造函数的 7,526 个位置各计一次。[框架作用域](flutter-widget-runs.md)是位置数 0 的额外项。含抽象委托在内的辅助类型单列文件。901 个必需位置中 114 个允许 null 字面值。全部位置中 5,065 个允许 null 字面值，2,454 个拒绝，7 个需检查泛型实参。已识别 1,746 个默认常量。707 个外层枚举位置指向 109 个枚举类型。950 个位置至少有一个已记录的构造条件。仍需检查嵌套条件和隐式运行约束。

| 查询 | 一起查看 |
| --- | --- |
| [`entries`](../evidence/flutter/3.50.4/ui/entries.tsv) | `case` 和 `page` 定位[构造场景](flutter-widget-runs.md)。`file` 选择位置文件，`prior` 保留已有 ID。先看 `entry`、`deprecated` 和 `state`。缺失名含必需项。 |
| `input` | `site` 配合[源码单元](../evidence/flutter/3.50.4/sources.tsv)。由 `table` 查[形参](flutter-input-paths.md)，`value` 与 `defaultID` 查[默认值](flutter-input-defaults.md)，`enum` 按所有者查[枚举项](../evidence/flutter/3.50.4/variants.tsv)，`signature` 查[回调](flutter-signatures.md)，`conditions` 查[条件式](flutter-predicates.md)。 |
| [`checks`](../evidence/flutter/3.50.4/ui/checks.tsv) | `check` 标识[对照方法](flutter-widget-state.md)，`axis` 和 `also` 是影响范围，`limit` 是平台或构造限制。`sample` 与 `absent` 为代表位置。按实际选择状态对照。 |
| `supply` | 按示例、测试、库顺序取首个可用组。`valueSite` 选一处源码。`times` 和 `nulls` 计全部组。`omitted` 统计省略该位置的调用，例见 `omitSite`。横杠表示此处未找到。参见[缺失样例](flutter-widget-runs.md#no-supply)。 |
| `goal` | `use`、`action`、`grade` 和 `invocation` 按 `input` 跟踪[参数路径](flutter-handoffs.md)。读取或调用候选可能延迟或未发生。另查[未找到使用的 28 个位置](flutter-implementation-unread.md)。 |
| [`receivers`](../evidence/flutter/3.50.4/ui/receivers.tsv) | `fs` 关联[对照行](flutter-registry-fields.md)，`fr` 关联接收者。保留全部匹配。单凭 `spelling` 不计。`family` 打开[影响](flutter-screen-effects.md)。`noWrites` 需另找证据。 |
| [`properties`](../evidence/flutter/3.50.4/ui/properties.tsv) | 直接查 `properties` 中各名称。`bundles` 需查[成员路径](flutter-bundles.md)、根、实际类型、可空性、状态与条件。`paths` 计候选路径，`leafCount` 计末端不同属性名。另查[其他起点](flutter-paint-evidence.md#other-starts)。 |

`firstMatch` 按下列顺序选择首个种类。[直接存储](flutter-registry-storage.md)有 2,806 处，另有 118 处选择、嵌套或计算存储，还有 142 处仅匹配读取器输入。4,460 处没有与此登记表匹配的字段或读取器。在关联的 3,066 处保留 3,025 个存储对与 450 个读取对。另将 3 个仅同名的配对隔开。计算和嵌套依赖可影响不同类型，直接路径也可能有条件。

## 按影响选择下一观测

| 维度 | 输入 | 无传参 | 关联 | 属性 | 嵌套 | 影响 | 对照 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 行为 | 1683 | 407 | 107 | 81 | 6 | 31 | [回调与接受的改变](flutter-handoffs.md) |
| 布局 | 1440 | 411 | 1321 | 1061 | 68 | 203 | [父级、位置与裁剪](flutter-replay-geometry.md) |
| 样式 | 1357 | 385 | 1317 | 1108 | 228 | 66 | [选中值与绘制像素](flutter-paint-evidence.md) |
| 内容 | 1098 | 92 | 93 | 17 | 2 | 81 | [数量、槽和源记录](flutter-replay-results.md) |
| 结构 | 841 | 503 | 9 | 0 | 0 | 9 | [重排与替换时的标识](flutter-identity.md) |
| 状态 | 549 | 85 | 104 | 73 | 0 | 33 | [初始、改变与恢复](flutter-replay-saves.md) |
| 无障碍 | 347 | 116 | 0 | 0 | 0 | 0 | [角色、阅读顺序和实际操作](flutter-semantics.md) |
| 平台 | 211 | 51 | 115 | 65 | 23 | 28 | [实际选择条件与宿主](flutter-mobile-scope.md) |

主维度只计一次。后四项计数有交集。关联可直接指向属性候选（`outerTarget`）、经由组合对象（`innerTarget`）或需周边事实、内容及操作（`effect`）。例如 [`Semantics.checked`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7824) 有 40 次直接传入、802 次省略。检查实际暴露节点、勾选值与可用操作。以无障碍为主的 347 个位置均无此样式登记表的存储或读取器匹配。应独立核查无障碍证据。

## 从调用到测试

| 文件 | 用途 |
| --- | --- |
| [`widget-forms.tsv`](../evidence/flutter/3.50.4/widget-forms.tsv) | 用 `path` 查找调用。保留 `id`、状态所有者及条件。按 `cases` 查询原[控件或组件场景](flutter-widget-lookup.md)。 |
| [`widgets`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) · [`material`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) · [`cupertino`](../evidence/flutter/3.50.4/widget-inputs/cupertino.tsv) · [`companions`](../evidence/flutter/3.50.4/widget-inputs/companions.tsv) | 按 ID、点与从 1 开始的参数位置查 `input`。以该键连接 `table` 中的[输入记录](flutter-input-paths.md)。同名可有不同含义。 |
| [`widget-receivers.tsv`](../evidence/flutter/3.50.4/widget-receivers.tsv) | 按逗号拆分 `fields`，查询各 `id`。预测状态或绘制前检查[正文引用](flutter-decisions.md)。在[字段复核](flutter-field-review.md)中另查注册效果。 |

## 一个开关的三项判断

使用 `material.Switch.new`，`sdk26086`。另列 `Switch.adaptive` 调用。保持键、约束、文字方向和事件顺序一致。

| 位置 | 核对 | 解释 |
| --- | --- | --- |
| `sdk26086.2` | [`choice`](flutter-widget-state.md#check-choice) | [`value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L108) 是必填项。记录每次构建的父级输入，与[上次输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L753)对照。 |
| `sdk26086.3` | [`notifyValue`](flutter-widget-state.md#check-notifyvalue) | [`onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L109) 必填且可为空。`sdk26146` 有[转发读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L638)。在该分支分别检查[空值条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786)、[拖动提议值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L886)及[语义值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1076)。 |
| `sdk26086.13` | [`resolve`](flutter-widget-paint.md#check-resolve) | `thumbColor` 有 `linked` 注册。将解析颜色与模型目标 `controlThumbColor` 对照。转换、绘制与像素分别需要证据。 |

## 范围与重名

| 集合 | 类型 | 调用 | 输入 | 必填 | 条件 | 同名 | 经字段 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 297 | 368 | 2907 | 463 | 386 | 718 | 888 |
| material | 189 | 240 | 3657 | 316 | 434 | 1664 | 1681 |
| cupertino | 58 | 81 | 904 | 112 | 125 | 301 | 329 |
| Σ | 544 | 689 | 7468 | 891 | 945 | 2683 | 2898 |
| companions | 7 | 7 | 58 | 10 | 5 | 27 | 26 |

每列中即使有多个接收端，同一位置也只计一次。`Σ` 包含 `544` 个组件。另列 `7` 个辅助类型。抽象的 `SearchDelegate` 需要具体子类。在全部 `7,526` 个位置中，`1,536` 个名称里有 `80` 个对应多项对照。先按类型、调用和位置筛选。

| 名称 | 输入 | 同名的对照项 |
| --- | --- | --- |
| `controller` | 70 | [`controller`](flutter-widget-state.md#check-controller) · [`edit`](flutter-widget-state.md#check-edit) · [`motion`](flutter-widget-state.md#check-motion) · [`platform`](flutter-widget-context.md#check-platform) · [`route`](flutter-widget-state.md#check-route) · [`scroll`](flutter-widget-paint.md#check-scroll) · [`selectText`](flutter-widget-state.md#check-selecttext) |
| `data` | 58 | [`content`](flutter-widget-context.md#check-content) · [`environment`](flutter-widget-context.md#check-environment) · [`payload`](flutter-widget-context.md#check-payload) · [`theme`](flutter-widget-paint.md#check-theme) |
| `decoration` | 24 | [`motion`](flutter-widget-state.md#check-motion) · [`paint`](flutter-widget-paint.md#check-paint) · [`resolve`](flutter-widget-paint.md#check-resolve) · [`style`](flutter-widget-paint.md#check-style) |
| `enabled` | 41 | [`access`](flutter-widget-context.md#check-access) · [`effect`](flutter-widget-paint.md#check-effect) · [`enabled`](flutter-widget-state.md#check-enabled) · [`motion`](flutter-widget-state.md#check-motion) · [`route`](flutter-widget-state.md#check-route) |
| `style` | 46 | [`motion`](flutter-widget-state.md#check-motion) · [`paint`](flutter-widget-paint.md#check-paint) · [`style`](flutter-widget-paint.md#check-style) · [`typography`](flutter-widget-paint.md#check-typography) |
| `value` | 34 | [`access`](flutter-widget-context.md#check-access) · [`choice`](flutter-widget-state.md#check-choice) · [`init`](flutter-widget-state.md#check-init) · [`listen`](flutter-widget-state.md#check-listen) · [`payload`](flutter-widget-context.md#check-payload) · [`range`](flutter-widget-state.md#check-range) |

| `axis` | 主项 | 附项 | `check` |
| --- | --- | --- | --- |
| `state` | 549 | 1578 | [`init`](flutter-widget-state.md#check-init) · [`state`](flutter-widget-state.md#check-state) · [`choice`](flutter-widget-state.md#check-choice) · [`enabled`](flutter-widget-state.md#check-enabled) · [`range`](flutter-widget-state.md#check-range) · [`date`](flutter-widget-state.md#check-date) · [`mode`](flutter-widget-state.md#check-mode) · [`controller`](flutter-widget-state.md#check-controller) · [`listen`](flutter-widget-state.md#check-listen) · [`validation`](flutter-widget-state.md#check-validation) · [`edit`](flutter-widget-state.md#check-edit) · [`retain`](flutter-widget-state.md#check-retain) · [`visible`](flutter-widget-state.md#check-visible) |
| `style` | 1357 | 625 | [`color`](flutter-widget-paint.md#check-color) · [`paint`](flutter-widget-paint.md#check-paint) · [`outline`](flutter-widget-paint.md#check-outline) · [`theme`](flutter-widget-paint.md#check-theme) · [`typography`](flutter-widget-paint.md#check-typography) · [`resolve`](flutter-widget-paint.md#check-resolve) · [`tone`](flutter-widget-paint.md#check-tone) · [`glyph`](flutter-widget-paint.md#check-glyph) · [`style`](flutter-widget-paint.md#check-style) · [`effect`](flutter-widget-paint.md#check-effect) |
| `layout` | 1440 | 1901 | [`box`](flutter-widget-paint.md#check-box) · [`space`](flutter-widget-paint.md#check-space) · [`place`](flutter-widget-paint.md#check-place) · [`arrange`](flutter-widget-paint.md#check-arrange) · [`layout`](flutter-widget-paint.md#check-layout) · [`scroll`](flutter-widget-paint.md#check-scroll) · [`clip`](flutter-widget-paint.md#check-clip) · [`fit`](flutter-widget-paint.md#check-fit) · [`transform`](flutter-widget-paint.md#check-transform) · [`writing`](flutter-widget-paint.md#check-writing) |
| `access` | 347 | 770 | [`access`](flutter-widget-context.md#check-access) · [`accessEvent`](flutter-widget-context.md#check-accessevent) · [`tip`](flutter-widget-context.md#check-tip) |
| `behavior` | 1683 | 828 | [`touch`](flutter-widget-state.md#check-touch) · [`gesture`](flutter-widget-state.md#check-gesture) · [`pointer`](flutter-widget-state.md#check-pointer) · [`activate`](flutter-widget-state.md#check-activate) · [`event`](flutter-widget-state.md#check-event) · [`focus`](flutter-widget-state.md#check-focus) · [`notification`](flutter-widget-state.md#check-notification) · [`notifyValue`](flutter-widget-state.md#check-notifyvalue) · [`notifyEdit`](flutter-widget-state.md#check-notifyedit) · [`selectText`](flutter-widget-state.md#check-selecttext) · [`undo`](flutter-widget-state.md#check-undo) · [`shortcut`](flutter-widget-state.md#check-shortcut) · [`refresh`](flutter-widget-state.md#check-refresh) · [`confirm`](flutter-widget-state.md#check-confirm) · [`ime`](flutter-widget-state.md#check-ime) · [`physics`](flutter-widget-state.md#check-physics) · [`timing`](flutter-widget-state.md#check-timing) · [`motion`](flutter-widget-state.md#check-motion) · [`barrier`](flutter-widget-state.md#check-barrier) · [`route`](flutter-widget-state.md#check-route) |
| `content` | 1098 | 224 | [`slot`](flutter-widget-context.md#check-slot) · [`items`](flutter-widget-context.md#check-items) · [`part`](flutter-widget-context.md#check-part) · [`builder`](flutter-widget-context.md#check-builder) · [`payload`](flutter-widget-context.md#check-payload) · [`content`](flutter-widget-context.md#check-content) · [`source`](flutter-widget-context.md#check-source) · [`delivery`](flutter-widget-context.md#check-delivery) · [`decode`](flutter-widget-context.md#check-decode) |
| `platform` | 211 | 175 | [`platform`](flutter-widget-context.md#check-platform) · [`locale`](flutter-widget-context.md#check-locale) · [`system`](flutter-widget-context.md#check-system) · [`environment`](flutter-widget-context.md#check-environment) · [`scale`](flutter-widget-context.md#check-scale) · [`privacy`](flutter-widget-context.md#check-privacy) |
| `structure` | 841 | 0 | [`key`](flutter-widget-context.md#check-key) · [`cache`](flutter-widget-context.md#check-cache) · [`diagnostic`](flutter-widget-context.md#check-diagnostic) · [`ignore`](flutter-widget-context.md#check-ignore) |

`axis` 是首要对照维度。`also` 为附加建议，计数有重叠。`basis` 记录外层类型（`type`）、按类型区分的名称（`name`）、函数用途（`signature`）与按所属类型调整（`owner`）。这些是调查选择。[声明类型](flutter-input-defaults.md)及[模型覆盖](flutter-model.md)应分开检查。

## 对照前的限制

| `entry` / `limit` | 判断 |
| --- | --- |
| `scope` | `sdk45295` 没有公开构造函数。在区域内外对比 [`maybeOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3545)。区分同一通知对象的值变化与[替换通知对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3552)。 |
| `ignored` | SDK 明确说明 `7` 个输入无效。见 [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1389)，以及 [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1217)、[`CupertinoApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L435)、[`MaterialApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L774) 的 `useInheritedMediaQuery`。保留其他已弃用输入并追踪效果。 |
| `ioFactory` / `ioBuild` | 选择 [IO 导入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L14) 时，`HtmlElementView` 在 [`fromTagName`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart#L21) 或[构建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart#L32)时中断。`PlatformSelectableRegionContextMenu` 接受 `child`，但[构建会抛错](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)。`12` 个位置均不能作为移动端绘制成功的证据。 |
| `android` / `ios` / `macos` / `surface` | 区分 [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L70)、[UIKit](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L313) 与 [AppKit](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L353) 目标。[视图请求](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1239)或[纹理 ID](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L36) 无法证明原生表面。手机对照排除 AppKit。 |

短横线表示该列无记录，不能据此假设当前宿主可运行该调用。参阅[宿主限制](flutter-host.md)。此次对照未执行应用、测试或渲染引擎。

## 复核连接

| 字段 | 读法 |
| --- | --- |
| `id`, `classID`, `kind`, `entry` | `697` 行包括 `696` 个调用及作用域。在[原始记录](flutter-records.md)中查找标识。`call` 为普通构造函数，`factory` 为工厂。`outside` 单列辅助类型。`controls` 列出[绑定键](flutter-bindings.md)。 |
| `create`, `state`, `stateID`, `hooks` | 查看 `229` 个有状态组件的创建位置、状态类型及已记录的生命周期方法。未列方法仍须检查继承。 |
| `args`, `required`, `functions`, `registered`, `reached` | 按调用统计位置。`functions` 只计外层为函数的类型。`signature` 对应[函数形式](flutter-signatures.md)。`deprecated` 分开记录所有者与构造函数。`oldInputs` 和 `flags` 标明 `98` 个弃用位置。 |
| `type`, `literalNull`, `omission`, `defaultID` | 依据[输入定义](flutter-input-paths.md)区分省略、显式空值和默认常量。检查转发后的接收端。 |
| `assertions`, `throws`, `conditions` | 调用中有 `573` 个断言位置及其中的 `6` 处抛错。`conditions` 以 `control@siteID` 记录 `950` 个位置的 `1,165` 条[连接](../evidence/flutter/3.50.4/constructor-links.tsv)。两个键均须匹配。未连接的抛错需从整个调用中检查。 |
| `reach`, `exact`, `registration`, `receivers` | 采用[字段分类](flutter-field-uses.md)。`2,710` 个位置匹配注册名称。包括间接路径在内，`2,924` 个位置到达至少一个已注册字段。有 `133` 个位置的同名注册没有出现在该位置的实际到达列表中。例如 `sdk05347.4` 的 `activeColor` 到达 `activeTrackColor`。 |
| `fields`, `inputs`, `source`, `table`, `registrations` | `7,506` 个位置经 `7,986` 条连接到达 `4,365` 个不同接收字段。`inputs` 表示到达的输入数。`source` 指[文件与位置](flutter-record-fields.md)。接收表中的 `table` 选择[操作文件](flutter-operation-fields.md)，其中 `via` 与 `consumer` 说明示例引用。 |
| `use`, `site`, `action`, `phase`, `allContexts` | 核对[引用与阶段定义](flutter-operation-fields.md)。`4,115` 个字段有直接引用，`3` 个有潜在的基类路径，`29` 个两者皆无，`218` 个在原始记录之外。`7,229` 个位置至少有一个字段存在路径。包含诊断及条件代码，无法据此推断执行次数。 |
