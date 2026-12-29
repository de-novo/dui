[English](../en/flutter-widget-comparisons.md) | 简体中文 | [한국어](../ko/flutter-widget-comparisons.md)

# Flutter 组件查询场景

[组件查询](flutter-widget-lookup.md) · [统计与示例](flutter-widget-counts.md) · [转发输入](flutter-widget-paths.md) · [名称例外](flutter-widget-exceptions.md) · [对照](flutter-widget-comparisons.md)

按[共用条件](flutter-scenarios.md)记录构造标识、输入有无与值、所选目标、状态所有者、操作与独立结果。固定应用和环境，每次改变一个因素后恢复基线。以下源码预期尚无运行判定。

## 同名不同路径

`5,702` 种所有者与标签拼写中，恰有 `6` 种跨构造改变[首个匹配类别](flutter-widget-counts.md)。其他拼写的具体目标、默认值与用法也可能不同。

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| WL01 | 使用受控本地数据，在相同字节与密度下比较 [`Image.scale`](flutter-widget-paths.md#image)。 | 文件、显式倍率资源和内存到达提供者倍率字段。[网络构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L487)也传递倍率，但此处仅图像依赖已登记。保持断网。 <a id="case-wl01"></a> |
| WL02 | 在两个构造中增删同一 `CupertinoListSection.header`，再指定外边距。 | [内嵌分组](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L318)用标题决定默认外边距。对照[普通分组](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L238)。另查标题内容。 <a id="case-wl02"></a> |
| WL03 | 对 `AnimatedList.itemBuilder` 分别设置 `0` 和 `3` 项并切换分隔符。 | [含分隔符计数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L255)为 `0` 或 `5`。核查[嵌套构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L180)中的项目索引 `0,1,2` 和分隔符索引 `0,1`。只对已生成项目统计实际调用。 <a id="case-wl03"></a> |
| WL04 | 使用包含同类型提供者的局部覆盖替换 `Localizations.delegates`。 | 测量布局前核查[插入顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L527)、目标区域支持与所选消息。 <a id="case-wl04"></a> |
| WL05 | 在固定采集记录的两种声明中比较 `HtmlElementView.key` 与 `HtmlElementView.hitTestBehavior`。 | [标签构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L681)调用辅助函数。最后两种拼写变化在移动范围之外。只核对源码计数，排除在移动执行之外。 <a id="case-wl05"></a> |

## 取值与几何

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| WL06 | 宽高均为 `24`，对比 [`SizedBox.square`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2807) 与 [`SizedBox.fromSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2802)，再约束父级。 | 前者直接传递两个尺寸，后者读取尺寸对象。比较请求尺寸、传入约束与实际框。 <a id="case-wl06"></a> |
| WL07 | 传入 `dense` 为空的 `ListTileTheme.data`，并单独提供真值 `dense`。再用 `style` 重复。 | [取值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile_theme.dart#L459)选择数据字段。冲突的非空 `shape` 应触发调试断言。对照普通及放大字号的列表项。 <a id="case-wl07"></a> |
| WL08 | 对 `DataTable` 先设相同再设不同的高度上下限。在 `PaginatedDataTable` 重复。 | 上下限不等时[旧高度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L624)为空。保留两个限制、实际行高和换行。 <a id="case-wl08"></a> |
| WL09 | 设 `AppBarTheme.toolbarHeight` 为 `64`，省略栏自身高度，底部高度为 `24`。 | [使用高度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L237)在安全区影响前预期为 `88`。显式栏高度 `48` 时为 `72`。保留存储与使用尺寸。 <a id="case-wl09"></a> |
| WL10 | 使用普通 `Tab` 及文字与图标并存的另一页签，指示器粗细为 `2`。 | [页签默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L30)为 `46` 和 `72`。[栏](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1508)首选 `74`。移除第二项后为 `48`。在更大倍率下检查实际标签边界。 <a id="case-wl10"></a> |

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| WL11 | 为 `CupertinoNavigationBar` 设置 `20` 的底部高度。对照普通与大标题变体。 | [基准](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/constants.dart#L29)为 `44`，[增量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L50)为 `52`。[首选高度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L645)为 `64` 与 `116`。另查内边距。 <a id="case-wl11"></a> |
| WL12 | 在宽 `200` 的堆叠中省略子宽度，令 `Positioned.directional` 起点为 `8`、终点为 `12`。 | 方向变化时[物理边](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5003)交换。这些约束下宽度仍为 `180`。核对布局与命中几何。 <a id="case-wl12"></a> |

## 事件与范围

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| WL13 | 点击打开 `SearchAnchor.bar`，再用新控制器通过编辑打开。 | 核查[打开请求及回调顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1286)、首个可见帧及最终焦点。打开请求无法单独证明路由已显示。 <a id="case-wl13"></a> |
| WL14 | 分别以时间、日期时间、日期、年月模式新建 `CupertinoDatePicker`。 | [四处](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L538)产生三种状态类型。在相同区域下比较实例标识、滚轮、回报值与语义。 <a id="case-wl14"></a> |
| WL15 | 为 `Ink.image` 先后提供有效和失败的本地来源，切换 `onImageError`。 | [回调](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L202)是装饰构造的依赖。分别核查调用与替代像素。即便像素相同仍保留加载失败。 <a id="case-wl15"></a> |
| WL16 | 改变文本选区，再在相同逻辑选区下调整文字倍率。 | 比较字形高度、端点与派生的 [`SystemContextMenu.anchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L79)。测试替身无法验证原生菜单或辅助技术。 <a id="case-wl16"></a> |
| WL17 | 对 `AlertDialog.adaptive.insetPadding` 显式传空并对照省略。对[两个搜索参数](flutter-values.md)重复。 | 构造前核查调用侧诊断。省略时目标可以采用空默认值。分别保留编译器与运行证据。 <a id="case-wl17"></a> |
| WL18 | 仅改变 `YearPicker.initialDate`，另行核查 [IO 上下文菜单](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)的构建方法。 | 区分[文档明确无效的输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1389)与 `build` 抛出的组件。分别核查选中日期、运行错误、模型缺口与渲染结果。 <a id="case-wl18"></a> |

## 其他所有者

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| WL19 | 在相同前序路由下省略 `CupertinoSheetRoute.topGap`，再显式传入 `0.08`。 | [比例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L689)相同。检查[委托](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L819)、从前序路由过渡的条件与中间帧。保留是否提供参数。 <a id="case-wl19"></a> |
| WL20 | 比较直接构造 `ModalBottomSheetRoute` 与辅助调用，仅改变主题遮罩颜色。 | 分别检查[选定输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_sheet.dart#L1328)、[回读](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_sheet.dart#L1106)、动画不透明度、外部命中与关闭结果。 <a id="case-wl20"></a> |
| WL21 | 使用应用的 `SearchDelegate`。重建前改变 `leadingWidth`，再移除前置组件并关闭自动插入。 | 对比[应用栏输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L635)与实际槽位、查询边界、点击目标和焦点。存储宽度无法证明槽位存在。 <a id="case-wl21"></a> |
