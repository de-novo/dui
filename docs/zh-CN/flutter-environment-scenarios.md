[English](../en/flutter-environment-scenarios.md) | 简体中文 | [한국어](../ko/flutter-environment-scenarios.md)

# Flutter 环境对照场景

对 [#2038](https://github.com/de-novo/dui/issues/2038) 和 [#2048](https://github.com/de-novo/dui/issues/2048) 固定节点、部件、所有者及内容 ID。从同一场景中的可用按钮、已选控件、输入框、折行文本和滚动边界开始。仅在需要时加入目标子项。记录初始帧、操作或环境更新、下一帧、指定过渡采样、稳定状态及复位。除受测维度外保持字体、内容、时钟和逻辑视口相同。

以下均为基于链接源码审查的预期。执行均未验证。对比[独立宿主证据](flutter-host-scenarios.md)与[转换及渲染](flutter-traces.md)。记录有效值及来源、几何、文本行、相关颜色、焦点、语义边界和动作。证据缺失或不确定性不能通过。

## Material 和 Cupertino

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| E01 | [`MaterialApp`](flutter-themes.md) · `3 × 2 × 2 × 16` | 指定不同主题标记，核查 192 个选择，再以空值重复系统模式。分别记录实际亮度、选择和光标。 <a id="case-e01"></a> |
| E02 | `system` · `light → dark → light` | 保留选择和滚动位置。移除深色变体并重新启用高对比度。每次更新比较回退顺序及焦点保持。 <a id="case-e02"></a> |
| E03 | `disabled` × `selected` × `dark` | 禁用已选控件后改主题。对比启用语义、选择、部件颜色及零次接受点击。复位后再启用。 <a id="case-e03"></a> |
| E04 | `ThemeData.lerp` · `0, 0.49, 0.5, 0.51, 1` | 使用变换后的进度。比较平台与方案亮度的离散切换及颜色和密度插值。禁用动画重试并保留过渡采样。 <a id="case-e04"></a> |
| E05 | `ThemeData.copyWith` · `brightness` | 比较浅色主题复制为深色、新构造的深色主题及未指定亮度的深色方案。比较旧表面色、叠层标记、方案及实际绘制色调。 <a id="case-e05"></a> |
| E06 | [`ColorScheme.fromSeed`](flutter-palette.md) · `9 × 2 × 3` | 固定种子测试全部 54 个基准组合。先仅覆盖主色再改色调。比较生成值、直接值及获取器。主题工厂同时传入种子和主色是独立负例。 <a id="case-e06"></a> |
| E07 | [`grey`](flutter-swatches.md) · `350, 850` | 将两个键与红色对比，再比较强调 500 和强调 200。缺键保留空值，核查原始色样身份。 <a id="case-e07"></a> |
| E08 | `CupertinoDynamicColor` · `2 × 2 × 2` | 依次采用八个不同标记、全部相同值、系统背景和标签。即使所选值重复，也检查选中变体及依赖。 <a id="case-e08"></a> |
| E09 | `MaterialBasedCupertinoThemeData` · `CupertinoBasedMaterialThemeData` | 交换嵌套顺序，在深色媒体中省略亮度。比较继承范围、种子、主色、对比色及选择手柄。 <a id="case-e09"></a> |
| E10 | `Switch.adaptive` · `CupertinoSwitch.applyTheme` | 在 Android 和 iOS 固定请求值和颜色。替换适配后分别改变主题启用及显式激活轨道。分开记录尺寸与绘制。 <a id="case-e10"></a> |

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| E11 | `ThemeExtension` · `Adaptation` | 以相反顺序提供同键项。比较插值时共用、缺失及新增键的查找与应用。自定义结果在观测前未知。 <a id="case-e11"></a> |
| E12 | `InheritedTheme.capture` · `useSystemColors` | 在局部主题下固定浮层。改变祖先再重新捕获。比较实时和已捕获的消费方。保持引擎能力，仅切换系统颜色请求。 <a id="case-e12"></a> |

## 屏幕、边距与无障碍

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| E13 | [`MediaQueryData.fromView`](flutter-environment.md) · `1170 × 2532`, `DPR = 3` | 预期逻辑尺寸 390 × 844。以 780 × 1688 及倍率 2 重试。分开比较逻辑约束、图像变体及栅格结果。 <a id="case-e13"></a> |
| E14 | `widthOf` · `heightOf` · `orientationOf` | 固定宽度 400，高度从 401 经 400 到 399。仅最后为横向。固定子项身份对比仅宽度与整体订阅。 <a id="case-e14"></a> |
| E15 | `SafeArea` · `maintainBottomViewPadding` | 使用底部安全区 24 及键盘遮挡 0、12、300。普通填充为 24、12、0。启用保留并取最小值 8，对比底部贡献 24 和子代数据。 <a id="case-e15"></a> |
| E16 | `removePadding` · `removeViewInsets` · `removeViewPadding` | 从 `(P,V,I) = (12,24,12)` 开始，分别应用。预期 `(0,12,12)`、`(12,12,0)` 和 `(0,0,12)`。换边重试并检查其他边保持不变。 <a id="case-e16"></a> |
| E17 | `DisplayFeatureSubScreen` · `800 × 600` | 在 x 390 和 410 之间设置贯穿全高的铰链。两个候选宽度均为 390，父媒体宽度 800。比较左、右、缺省及等距锚点。同距取[首个候选](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart#L142)。 <a id="case-e17"></a> |
| E18 | `displayFeatures` · `displayCornerRadii` | 把零宽半开折痕改成平坦状态。比较列表身份、内容及子项约束。倍率 3 时物理半径 30 对应逻辑半径 10。比较缺失半径与零。 <a id="case-e18"></a> |
| E19 | `gestureSettings` · `systemGestureInsets` | 倍率 3 时提供物理触摸容差 36，再省略。对比逻辑 12、派生平移容差 24、空值及消费方回退。无独立目标时系统边缘拦截未验证。 <a id="case-e19"></a> |
| E20 | `disableAnimations` · `reduceMotion` · `accessibleNavigation` | 单独及组合改变三个标记。记录控件时序、临时内容保留、焦点遍历及各消费方是否实际读取标记。 <a id="case-e20"></a> |
| E21 | `onOffSwitchLabels` · `supportsAnnounce` · `invertColors` | 分开比较开关标签、语义值、宣告请求及图像反色。不可用的原生宣告及系统合成保留未验证。 <a id="case-e21"></a> |
| E22 | `alwaysUse24HourFormat` · `navigationMode` · `supportsShowingSystemContextMenu` | 固定语言环境和时间。逐一切换时制、方向导航及菜单能力。比较实际格式化器、焦点顺序及回退菜单。记录平台表面缺口。 <a id="case-e22"></a> |

## 文字缩放、字体和传播

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| E23 | [`MediaQueryData`](flutter-scaling.md) · `textScaler` × `textScaleFactor` | 同时提供缩放对象及旧倍率 1，再改成 1.1。对比构造和复制断言。省略倍率后确认有效对象。 <a id="case-e23"></a> |
| E24 | `TextScaler.linear` · `12, 16, 24, 40` | 倍率 2 时排版前预期 24、32、48 和 80。重排后比较行数、溢出、基线、触控范围及语义。再在无缩放范围内指定局部缩放对象。 <a id="case-e24"></a> |
| E25 | `PlatformDispatcher.scaleFontSize` · `15.25` | 示例查询中字号 15 映射为 26，16 映射为 27，预期 26.25。任一端点缺失且倍率为 2 时预期 30.5。输入为合成数据，与实际 Android 曲线独立。 <a id="case-e25"></a> |
| E26 | `clamp` · `size = 20`, `min = 1.1`, `max = 1.5` | 原结果 20、25 和 36 对应 22、25 和 30。再施加不相交的 2 至 3 限制，预期线性倍率 2。反向边界和 NaN 作为断言案例。 <a id="case-e26"></a> |
| E27 | `MediaQuery.updateShouldNotify` · `textScalerOf` | 采用报告倍率相同但尺寸结果不同的两个对象。先固定其他字段，再同时改变亮度。分别记录相等性、通知及子项重建。 <a id="case-e27"></a> |
| E28 | `boldText` · `inherit = false` · `TextSpan` | 指定父字重及不同的嵌套片段字重，再切换粗体。比较解析样式及实际字体选择。确认实际文字段后再判断字重变化。 <a id="case-e28"></a> |
| E29 | `applyTextStyleOverrides` · `StrutStyle` | 分别改变高度、字距和词距。比较原始文本片段、子类及嵌入组件。分别保留和移除支撑行高并显式清除覆盖。 <a id="case-e29"></a> |
| E30 | `paragraphSpacingOverride` · `null → 12 → null` | 对比普通文本子树和显式消费此值的应用。前者不能仅凭注册映射增加段距。后者需要消费证据。 <a id="case-e30"></a> |
| E31 | [`Typography`](flutter-palette.md) · `en, ko, zh, th` | 保持内容及主题不变，切换支持的语言环境。比较所选文字几何、后备字体及基线。再改变内容，另将字体缺失作为独立失败。 <a id="case-e31"></a> |
| E32 | `reload` · `reset` | 重复执行相同序列两次。回到初始数据，核查所有者 ID、节点顺序、恢复输入、控制器值、过期颜色或倍率缓存及缺失证据。未解析更新不能沿用此前成功结果。 <a id="case-e32"></a> |
