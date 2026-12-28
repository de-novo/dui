[English](../en/flutter-bundle-extra.md) | 简体中文 | [한국어](../ko/flutter-bundle-extra.md)

# Flutter 样式表外的 UI 输入

[结果](flutter-bundles.md) · [界面案例](flutter-bundle-cases.md) · [选择规则](flutter-bundle-controls.md) · [表格说明](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

检查缺少的成员是否经子项、环境、状态转换或计算默认值影响画面。仅在确认语义缺口后增加模型概念。回调或缓存提示本身不提供绘制值。

在 `63` 个投影类型中，登记的 `788` 个成员之外还有 `85` 个取值器。另有 `24` 个名称仅作为所属类型的构造实参出现。[`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) 将全部 `109` 项分配到对照案例。[`inputs`](../evidence/flutter/3.50.4/bundles/inputs.tsv) 关联其 `116` 个位置及其余 `893` 个位置。`77` 个名称也符合内容模式。核对实际使用处。以下观测均为建议。

## 主题、内容与状态

| ID | `fm` | 改变一个条件 | 观测或排除 |
| --- | --- | --- | --- |
| `FA01` | `fm001–003`, `fm086` | [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L682)。分别改变亮度、主题范围与组件开关。 | 检查主色选择。另比较 `CupertinoTextThemeData` 派生的操作文字与显式样式。 |
| `FA02` | `fm004`, `fm008`, `fm016`, `fm038`, `fm042`, `fm062` | [`enableFeedback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L452)。分别切换可用与禁用控件。 | 区分回调、反馈请求和可见墨水效果。实际声音或振动留给平台验证。 |
| `FA03` | `fm005`, `fm010`, `fm012–014`, `fm017`, `fm039–040`, `fm043`, `fm045`, `fm050`, `fm053`, `fm056` | [指针](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L1154)。进入可排序表头及行，禁用交互后离开，再以触控重复。 | 按部位与设备检查实际光标。不能从光标样式推断点按处理器。 |
| `FA04` | `fm007`, `fm009`, `fm011`, `fm057`, `fm061` | [按钮层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L382)。依次加入前景、背景构建器。按下再取消。 | 记录子项顺序、裁剪、墨水起点与生命周期。新增结构需要构建器输出。 |
| `FA05` | `fm006`, `fm015`, `fm025`, `fm037`, `fm055`, `fm060` | 对[提示淡化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2350)、展开、标签页、按钮或路由变化比较合法的默认、时长 0与中断。 | 记录首尾值、中点、曲线、替换与减少动态效果。 |
| `FA06` | `fm018–019`, `fm021–024`, `fm026–032`, `fm034–036` | [装饰槽位](flutter-bundle-cases.md)。在不同有效字段中交换文字与子项版本。改变前后缀、辅助、错误与计数内容。 | 比较占用宽度、行框、基线、重叠、溢出和错误时的显示替换。 |
| `FA07` | `fm020`, `fm033`, `fm063` | 改变启用状态和计数播报。再切换[工具提示排除](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L535)。 | 区分显示文字、语义标签、启用标记、可用操作与实际播报。 |
| `FA08` | `fm041`, `fm048`, `fm054` | 改变子菜单、选中分段与[开关滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1821)的图标。 | 追踪所选状态下的替换、预留空间、方向、图标字体和着色。 |

## 交互、环境与默认值

| ID | `fm` | 改变一个条件 | 观测或排除 |
| --- | --- | --- | --- |
| `FA09` | `fm044`, `fm046–047`, `fm049`, `fm051–052` | 分别暂停进度、拖动滚动条、请求搜索大写、改变滑块交互、选择重叠[滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1392)或滑动消息条。 | 分别比较帧、滚动位置、输入法请求、活动滑块与消失。检查[允许的手势](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1585)、所有者和下一操作。 |
| `FA10` | `fm064–067` | [`Tooltip`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L546)。依次进入、延时前离开、再次进入、关闭。用触摸和主动触发重复。 | 按时间点检查触发条件、悬停等待、触摸时长、退出延时与最终浮层边界。 |
| `FA11` | `fm068–071` | 延迟[装饰图像](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L391)再令其失败。移除图标主题成员。 | 检查占位图、错误处理与[图标默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme.dart#L66)。[`isComplex`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2504) 不作为独立样式。 |
| `FA12` | `fm072–085`, `fm107–109` | [`MediaQueryData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L231)。分别改变视图、像素比、边距、折叠区与圆角。另改变辅助功能、导航、开关标签、时间格式、动效与手势设置。 | 检查实际视图、逻辑安全边界、插入符可见性、播报及下一可达操作。功能标志不能证明系统菜单已显示。 |
| `FA13` | `fm058–059`, `fm100–106` | [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L431)。测试种子色、色板与系统颜色的合法组合。分别改变字体、后备字体、包、扩展或适配。 | 追踪实际调色板、所选字体与文字度量。自定义扩展需找到使用处。种子色冲突保留为断言案例。 |
| `FA14` | `fm087` | 在[数据构造器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L390)与[继承主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90)中分别只传 `color`、只传 `backgroundColor` 和同时传两者。 | 此版本的 `AppBarThemeData.new` 仅在断言中检查旧参数。`AppBarTheme.new` 可将其用作后备。区分调试冲突、存储颜色与实际应用栏绘制。 |
| `FA15` | `fm088–094` | 比较[材料按钮](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L435)的启用、禁用、焦点、悬停与按下。 | 私有字段供方法使用。比较填充和墨水，再对照[点按边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L660)与显示尺寸。分开处理 `ButtonStyle`。 |
| `FA16` | `fm095–099` | 分别改变[纸片](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip_theme.dart#L226)或[滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_theme.dart#L332)工厂的颜色。 | 记录各部位、各状态的结果颜色和不透明度。提出缺色前复查选中、禁用与激活变体。 |
