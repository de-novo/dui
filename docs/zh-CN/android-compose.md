[English](../en/android-compose.md) | 简体中文 | [한국어](../ko/android-compose.md)

# Compose UI · 从首个开关到可重复的屏幕

[入口](android-ui.md) · [构建产物与宿主](android-host.md) · [SDK 对照](android-compose-sdk.md) · [源码行](../evidence/android/trials/sources.tsv) · [成员分组](../evidence/android/compose/probes.tsv) · [控件分组](../evidence/android/compose/binding-probes.tsv) · [重载](android-compose-overloads.md) · [值的来源](android-compose-values.md) · [Compose 帧证据](android-compose-observations.md)

从 `AC02` 开始。先验证一次完整变化再扩展。在 [`e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4`](https://github.com/de-novo/dui/commit/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4) 这些均为**未验证**的场景规范。默认值限于所引重载、所有者、状态与版本。需读取实际解析的配置。所引源码支持输入约束和预期结果。本次审查未运行应用、编译器或宿主。

## 固定入口与产物

[`dui.tsv`](../evidence/android/trials/dui.tsv) · [`manifest.tsv`](../evidence/android/trials/manifest.tsv) · [`bom.tsv`](../evidence/android/trials/bom.tsv) · [`modules.tsv`](../evidence/android/trials/modules.tsv) · [`changes.tsv`](../evidence/android/trials/changes.tsv)

[Gradle 声明](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/fixtures/android-compose/build.gradle.kts#L12-L35)使用 AGP 9.5.2、Compose 编译器插件 2.4.21、编译 SDK 37.1、目标 35、最低 26、`activity-compose` 1.13.0 和 [BOM](https://developer.android.com/develop/ui/compose/bom) `2026.11.01`。该 BOM 共 251 项，其中 SDK 清单审查的 15 个 Android 模块有 14 个对应 1.13.0，Material 3 对应 1.5.0。确认变体实际选择的产物与其他约束是否覆盖版本。单独使用 BOM 不会添加库。

将这 15 个模块逐一与 1.13.1 和 1.5.0 参考集比较。按二进制类、成员种类、名称及描述符，39,135 个公开 JVM 签名全部一致。`androidx/compose` 下 1,668 个 Kotlin 路径中有 1,665 个文件的字节内容相同。`AnimateAsState.kt`、`LazyGridCacheWindowStrategy.kt` 和 `LazyLayoutCacheWindow.kt` 有差异。需对照中断的动画与不等高的复用行。额外的 Activity 和 3 个运行时归档为单独输入。105 条源码引用指向 100 个不同文件，均记录版本。

## 首次回放

[`switch.tsv`](../evidence/android/trials/switch.tsv)

对 [`/settings`](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/fixtures/android-compose/dui.json#L1-L8) 保留 `sh.dui.fixture/.SettingsActivity`、构建 ID、已安装包版本、数据种子、实际窗口和捕获时间。计划宽度 720 和 1080、高度 1920 无法保证两个不同视口。[ADB 渲染器](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/crates/dui/src/android.rs#L630-L677) 仅在 `resizeDevice=true` 时调整设备尺寸。样例未设置此项。核对请求宽度、实际窗口像素、密度、系统边衬和图像尺寸。默认延迟 200 ms 无法证明帧已稳定。

| 场景 | 输入与预期变化 | 对照 |
| --- | --- | --- |
| `AC01` | [源码预览](android-ui.md)从 `false / true` 开始，有条件状态行。 | 跟踪预览插槽。安装应用的初值和文字可能不同。 |
| `AC02` | [应用](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55)在安全区域放置各行。每行填满宽度，应用 `16.dp` 内边距、`SpaceBetween` 和垂直居中。有两个独立 `remember` 插槽。依次激活 Notifications、Reminders、Notifications、Reminders。预期为 `00 → 10 → 11 → 01 → 00`，1 表示开启。 | 记录标签、选中状态、滑块与轨道、边界、事件目标和下一操作。在扩展命中区外按标签，并在提交前取消手势。两者均不应切换。重排后重新测量坐标。 |
| `AC03` | `1.14.0-alpha01` 的 [Layoutlib 对照](android-host.md)记录 `Static` 67 × 20、`Animated` 68 × 20。 | 保留裁剪区域和字体。在实际版本核对字形步进和基线。另存完整窗口依据。 |

## 组合、布局与文字

各场景细化对应的 [SDK 分组](../evidence/android/compose/probes.tsv)。[源码索引](../evidence/android/trials/sources.tsv)给出各输入的版本、路径、含首尾的行范围、官方指南与 SHA-256。将 `id` 对应到 [SDK 索引](../evidence/android/compose/sources.tsv)。遇到 `-` 时使用[附加归档](../evidence/android/trials/modules.tsv)。边界仅适用于所述重载。无效输入测试与应用可达状态分开。

| 场景 | 初始条件与边界 | 操作与观测 |
| --- | --- | --- |
| `AC04` | `mutableStateOf` 默认比较结构相等性。`remember` 取决于组合插槽与键。`rememberSaveable` 可通过注册表与兼容的保存器恢复值。组合时输入变化会重置它。恢复时不会校验之前的输入。 | 分别写入相同值、更改、重组、更换键、移除节点并重建所有者。检查副作用取消与重启。区分重绘、`retain` 的配置保留、系统恢复与冷启动。`AC02` 在插槽不变的重组中预期为 `10`，新组合预期为 `00`。 |
| `AC05` | `padding` 省略的边默认为 `0.dp`，拒绝负尺寸。按布局方向解析起止边。记录有序链、传入约束和逐层内容框。 | 交换 `clickable` 与 `padding(16.dp)`。点击内部文字及最小目标扩展之外的内边距边缘。外层点击处理包含内边距。核对放置位置、根与窗口坐标、裁剪和实际接收者。 |
| `AC06` | `Constraints` 各轴默认为 `0..Infinity`。有界宽度下 `fillMaxWidth` 的比例在 `0..1`，默认 `1`。`weight` 必须为正，`fill=true`。`Box` 初始为 `TopStart` 和 `propagateMinConstraints=false`。 | 固定子项后将剩余宽度按 `1:2` 分配。尝试 `fill=false` 与无界滚动。避免分配无限余量。核对 `requiredSize` 溢出时在上报给父级的槽中居中、固有宽度和首末基线。 |
| `AC07` | `LazyColumn` 初始索引和偏移为 `0`，内边距 `0.dp`，`reverseLayout=false`。无键时以位置标识项。`rememberPagerState` 初始页 `0`，偏移 `0`，范围 `-0.5..0.5`。 | 在首个有键可见行之前插入，排序后滚回。核对锚点、吸顶标题、跨度、各网格行最高项与保留状态。局部拖动时分别采集当前页、目标页和稳定页。未组合项仍为候选。 |
| `AC08` | `Text` 默认为 `softWrap=true`、`Clip`、`minLines=1`、`maxLines=Int.MAX_VALUE`，无自动调节。要求 `1 ≤ minLines ≤ maxLines`。颜色依次取显式值、样式、本地内容色。 | 在换行边界对照韩文、行内内容与省略号。`StepBased` 使用 `12.sp..112.sp` 和 `0.25.sp`。拒绝低于 `0.0001.sp` 的步长。同单位下最小值超过最大值时降至最大值。记录所选字号、字形位置与可见行。 |
| `AC09` | `rememberTextFieldState` 初始为空，选区在末尾。状态式 `BasicTextField` 默认启用、可写、允许 `1` 至 `Int.MAX_VALUE` 行，无转换。 | 在 `X` 末尾粘贴 `ABC`，长度上限 `3`。对照 `maxLengthTrim` → `XAB` 与 `maxLengthReject` → `X`。两者均拒绝负上限。分别跟踪韩文组合、选区、存储文字和掩码输出。再试只读、禁用、单行与外部值替换。 |

## 输入、控件与窗口

| 场景 | 初始条件与边界 | 操作与观测 |
| --- | --- | --- |
| `AC10` | `semantics` 默认为 `mergeDescendants=false`。交互父项可合并后代。`clearAndSetSemantics` 替换后代对合并结果的贡献。 | 将两棵树与无障碍服务和可见标签对照。记录角色、描述、勾选或禁用状态与操作。测试标签用于定位。用 Tab 遍历，由父项预处理并消费按键，释放焦点后重试。区分无障碍焦点与输入焦点。 |
| `AC11` | `clickable` 默认启用。角色及点击标签默认为 `null`。手势检测器本身无法提供高级控件的全部语义、按键处理与反馈。 | 按处理器是否存在分别按下、转为滚动、取消、松开、长按与双击。依次记录指示效果、消费和回调。检查残留涟漪及父子重复激活。 |
| `AC12` | Material 3 `Switch` 接收 `checked` 和可空的 `onCheckedChange`。默认 `enabled=true`，无滑块内容。非空回调会安装切换与最小尺寸修饰符。本地最小值默认为 `48.dp`。 | 对照禁用、无回调、父项处理和忽略提议的回调。分别测量绘制、布局与命中边界。对单选组、三态复选框、按下的按钮重复。应用强制互斥时应仅选中一个单选项。 |
| `AC13` | `Slider` 默认为 `0..1` 且连续 `steps=0`。负步数失败。正步数产生含端点的 `steps + 2` 个停靠点。定值线性进度将有限值限制在 `0..1`。 | 在 `steps=3` 下检查 4 等分、两端、反向拖动、完成与键盘增量。将区间滑块靠拢。核对显示值、轨道与可访问范围。不定进度没有实测比例。 |
| `AC14` | `Scaffold` 向内容传递内边距。`NavigationBarItem` 需要选中状态，默认为 `alwaysShowLabel=true`。`rememberSearchBarState` 初始折叠。 | 滚动应用栏，切换目的地再返回。对照应用内边距前后栏下的内容。切换标签可见性，展开搜索、输入、返回。分别确认路由、查询、列表锚点、焦点和可见结果。 |
| `AC15` | Android `PopupProperties` 的焦点能力与平台宽度默认为假，裁剪与外部点击或返回关闭默认为真。返回处理取决于焦点能力。`DialogProperties` 默认使用平台宽度。提示初始隐藏且不持久。 | 在边缘打开菜单，选择或勾选一项，再试返回、外部点击和忽略关闭。验证锚点、裁剪、窗口顺序与焦点恢复。在 `showSnackbar` 中比较无操作 → `Short` 与有操作标签 → `Indefinite`。记录操作、关闭与排队顺序。 |
| `AC16` | `ModalBottomSheet` 初始状态为 `Hidden`，启用手势。默认集合还允许 `PartiallyExpanded` 和 `Expanded`。核对测量高度下实际存在的锚点。`ModalNavigationDrawer` 默认关闭且启用手势。 | 显示、拖动、反向，用 `confirmValueChange` 否决隐藏再允许。观测目标、偏移、遮罩、稳定状态、关闭回调与移除。从两个方向的起始边打开抽屉，关闭手势后重试。 |
| `AC17` | `DatePicker` 初始未选择，默认年份 `1900..2100`。选择按 UTC 日期规范化。`rememberTimePickerState` 时与分默认为 `0`，采用本地时钟格式。初值超出 `0..23` 和 `0..59` 会失败。 | 设置两端和超出 1 年的值。单日状态清除范围外的选择。在 `setSelection` 中比较同日、仅起点以及有效终点早于有效起点。最后一种清除两端。分别检查显示月份、不可用日期、时钟盘与文本输入。 |

## 环境、绘制与动态

| 场景 | 初始条件与边界 | 操作与观测 |
| --- | --- | --- |
| `AC18` | Material 3 `MaterialTheme` 继承当前值。无提供方时 `Values` 使用 `lightColorScheme()`。按安装配置、方向、密度、语言区域、字体缩放、夜间模式和动态调色板解析资源。 | 依次在浅色和深色、100% 与 200% 字体缩放以及 RTL 下测试 `AC02`。每次仅改变一个输入。验证实际配色、开关状态、安全区、复数与尺寸查询、字体回退和换行。不要假定必然切换调色板或文字边界恰好翻倍。 |
| `AC19` | `Image` 默认为 `Center`、`Fit` 且无滤色器。`Modifier.alpha(1f)` 保持链不变。此版本其他透明度值会使用启用裁剪的图层。 | 使用非正方形位图、矢量与缺失资源。比较裁剪、固有尺寸和着色。以 `1`、`0.5` 和 `0` 绘制越界重叠形状。独立于不透明度跟踪绘制顺序、`drawContent` 调用、裁剪、无障碍与命中结果。 |
| `AC20` | 顶级 `AnimatedVisibility` 入场淡入并展开，离场收缩并淡出。`AnimatedContent` 默认以目标状态为键，按 `TopStart` 对齐。核对行列中所用重载。 | 用[测试时钟](https://developer.android.com/develop/ui/compose/animation/testing)采集起始、中间、中断返回与完成。核对尺寸、位置、透明度与同时存在的新旧内容。另行验证销毁、减少动态和实际宿主帧。 |
| `AC21` | 应用使用 `safeDrawingPadding`。Compose 边衬内边距考虑已消费的部分。此源码版本的 Android 桥接属性 `AbstractComposeView.consumeWindowInsets` 回退为 `false`。 | 在末尾字段打开再关闭键盘。移动中与稳定后采集父级消费量、`imePadding`、系统栏、挖孔和内容边界。在 View 父级下重试，检查重复间距和焦点遮挡。 |
| `AC22` | `AndroidView` 由工厂创建后更新。`onReset=null` 排除复用。`ComposeView` 默认策略是 `DisposeOnDetachedFromWindowOrReleasedFromPool`。外部表面有独立生命周期。 | 复用已编辑的行，分离、重接再释放。记录实例、重置、更新、焦点和选择。独立检查表面创建、缩放、层序和销毁。仅凭视图矩形无法给出表面像素。 |
| `AC23` | `rememberScrollState` 从 `0` 开始。实测上限变小时可限制偏移。`PullToRefreshDefaults.PositionalThreshold` 为 `80.dp`。`nonInteractiveScrollbar` 默认淡出，`thumbMaxLengthFraction` 接受 `0..1`。 | 跟踪父级预滚动、子级消费及后滚动余量。在顶部拉到阈值之前、相等和超过的位置。释放时调整后距离必须严格大于阈值才请求刷新，正在刷新时抑制该请求。核对应用提供的 `isRefreshing`。滑块移动不能证明存在拖动处理器。 |
| `AC24` | 分离预览产物。比较 Material 3 `1.6.0-alpha02` 的滑块与轨道回调、`1.6.0-alpha03` 的滚动字段惯性策略和 Compose `1.14.0-alpha03` 的背景、粒子及纹理文本输入。 | 按[产物依据](../evidence/android/compose/version-checks.tsv)与可见需求逐项判断。区分轨道按压与滑块拖动。效果测试固定纹理、裁剪、背景和时间。明确记录缺失二进制、未解析输入和不可用的设备效果。 |

## 验收顺序

1. 还原声明分支、所选构建和已安装入口。记录[宿主](android-host.md)实际可观测的内容。分离源码预测与独立可选设备依据。无障碍节点缺失、超时或动画未完成时保留待查项。

2. 将[控件绑定](android-controls.md)与[属性路径](android-inputs.md)关联到观测实例。保留状态所有者、单位、修饰符顺序、继承值、基线和动作目标。无法表达的胜出样式记入 `unmodeledStyle`。缺失的非样式事实单独跟踪。

3. 对照序列化事实、共用布局、桌面和 Wasm GPUI 输出，用独立几何、语义和图像依据核对首个差异点。全新启动及保存标签修改后再检查。无法绘制记为 `unrenderable (reason)`，未测试记为 `unverified`。分组或样例通过不能认证全部成员。
