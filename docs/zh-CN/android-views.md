[English](../en/android-views.md) | 简体中文 | [한국어](../ko/android-views.md)

# Android Views · 屏幕场景

[SDK 清单](android-sdk.md) · [各场景源码行](../evidence/android/sdk/references.tsv) · [XML 所有者计数](../evidence/android/sdk/probes.tsv) · [宿主](android-host.md) · [控件](android-controls.md) · [Material 与 AndroidX](android-libraries.md) · [属性使用方](android-attribute-owners.md)

以下场景针对 SDK 37.2 框架。在应用路径上均**未验证**。下文的默认值指受样式、主题、监听器、恢复操作或程序赋值影响前的源码回退值。区分省略、显式赋值、清除值和未解析输入。为场景选择的值是测试输入。

从 `AV01` 开始，将观测失败定位到单行。固定构建和资源哈希、变体、Activity 和窗口实例、所有者链、目标与运行版本、语言区域、方向、密度、边衬、字号缩放、主题、数据种子和帧时间。每次回放只改一个输入。记录事件及结果。恢复种子后重新启动，另行比较再次进入。

## 加载、布局与输入

| 场景 | 初始值与边界 | 操作和独立对照 |
| --- | --- | --- |
| `AV01` · `Switch` | 重新打开[着色样本对](android-host.md)。在 411 × 891 dp 下对照省略 `checked` 与显式为真。底层回退值为假。分开记录 `text`、`textOn`、`textOff`、`showText` 和 `contentDescription`。 | 比较轨道、滑块位置、色调和选中语义。在运行的屏幕上触发后再次触发。采集挂接和布局前后，检查可播放滑块动画的条件。加载出的状态对无法证明点击。分别用深色主题及 2× 密度重复。 |
| `AV02` · `View` | 改变纵向排列中的中间子项。`visible`、`invisible`、`gone` 的 XML 值为 0、1、2，公开常量为 0、4、8。`alpha` 通常在 0 到 1 之间，回退值为 1。 | 分别测量兄弟位置、占位、像素、命中目标和语义。此布局下不可见保留位置，消失释放位置。比较透明度为零和祖先隐藏。`ViewStub` 初始为消失，切换为可见或不可见都可能触发替换。重新核对身份和 `inflatedId`。 |
| `AV03` · `LinearLayout` | 无其他设置时横向排列。`fill_parent` 和 `match_parent` 均为 −1，`wrap_content` 为 −2。将兄弟项主轴尺寸设为 0 dp，权重设为 1 和 2。省略权重时为 0。正数 `weightSum` 替代合计值。 | 分别试用奇数可用像素、精确与限界测量、兄弟消失、固定外边距、基线对齐和 RTL。记录两轮测量和整数余量。比较 `layout_gravity` 与内容对齐。改用 `GridLayout` 父级后核对行、跨度和参数类，再检查 `grow`。 |
| `AV04` · `LayoutInflater` | 使用有主题的父级、样式和显式覆盖。比较日间与夜间的[限定资源](https://developer.android.com/guide/topics/resources/providing-resources)。保留选中文件、样式链、控件默认值、解析结果和后续赋值。 | 比较 `include` 指定两个尺寸和缺少其一的情况。跟踪最终布局参数、ID 和可见性。`merge` 需要父级并挂接。核对主题重建和 [Force Dark](https://developer.android.com/develop/ui/views/theming/darktheme) 适用条件。`forceDarkAllowed` 的 `not-visual` 分类不能证明颜色相同。 |
| `AV05` · `ColorStateList` | 将禁用、按下和选中条目放在通配项前，再反转顺序。查找采用首个匹配项。无匹配时检查调用传入的回退值。改变继承及父状态复制。 | 按下、移出、取消后再点按。分别记录目标、事件消费、回调次数和下一状态。禁用的可点击视图仍可能消费输入。从 API 31 起检查 `allowClickWhenDisabled`。比较触摸、直接调用 `performClick` 与键盘激活。 |

## 文本、语义与图像

| 场景 | 初始值与边界 | 操作和独立对照 |
| --- | --- | --- |
| `AV06` · `TextView` | 覆盖前最少、最多行数为 0 和 `Integer.MAX_VALUE`，字体内边距开启，行距倍数为 1，另加 0 px。固定宽度下比较 `lines`、`maxLines`、`lineHeight` 与省略号。记录最终设置顺序。 | 在 API 34 及以上按 [100% 和 200%](https://developer.android.com/about/versions/14/features) 回放。从平台 `sp` 转换读取实际 px。比较基线、实际字体、字形边界、截断和下一目标。包含韩语、阿拉伯语、表情及混合方向。API 35 下对照 `setMinimumFontMetrics` 和清空度量。 |
| `AV06` · `autoSizeTextType` | [自动调整](https://developer.android.com/develop/ui/views/text-and-emoji/autosizing-textview)初始关闭。启用均匀调整且未指定范围或预设时，检查 12 sp 到 112 sp、步长 1 px。核对适用控件及最终候选尺寸。 | 缩小到末词换行，再扩大并试用预设。均匀配置方法要求最小值与步长大于 0，最大值大于最小值。边界相等时预期拒绝。分别核对保留的布局和失败记录。 |
| `AV07` · `EditText` | 设置提示、选区与 `maxLength` 3。只剩 1 个 UTF-16 单元时粘贴补充字符，再替换选区。`LengthFilter` 计量代码单元，避免截断后以高代理项结尾。 | 比较显示文字、组合范围、插入点、选区、提示、错误和下一操作。使用本地建议列表。`AutoCompleteTextView` 的阈值回退为 2，`setThreshold(0)` 则归一为 1。核对关闭后才返回的结果。使用合成文本并隐去机密信息。 |
| `AV08` · `AccessibilityNodeInfo` | 以 `labelFor` 关联编辑器，加入标题、纯图标按钮和动态状态。对照自动重要性、显式排除及隐藏子树。区分 `text`、`contentDescription`、`stateDescription` 和操作名称。 | [移动焦点](https://developer.android.com/develop/ui/views/touch-and-input/keyboard-input/navigation)，分别用按键和无障碍操作激活。检查遍历、焦点环、边界、角色、选中与启用状态及播报条件。无障碍节点缺失不能证明画面缺失。实际语音需要单独观测服务。 |
| `AV09` · `ImageView` | 在同一方框内分别放置宽位图和矢量图。默认 `FIT_CENTER` 与 `adjustViewBounds=false`。启用调整可能设置 `FIT_CENTER`。记录后续 `scaleType`。区分图像透明度 0–255 与视图透明度 0–1。 | 切换至 `CENTER_CROP` 再切到 `MATRIX`。比较目标密度、固有尺寸、矩阵、源裁剪、内边距裁剪、着色和无障碍标签。资源缺失与透明像素分别记录。 |

## 选择、列表与窗口

| 场景 | 初始值与边界 | 操作和独立对照 |
| --- | --- | --- |
| `AV10` · `RadioGroup` | 初始无选中 ID（−1），纵向排列并设两个稳定子 ID。比较 XML `checkedButton` 与选中的子项。记录加载后的最终选择。 | 选择另一项、重复选择后清除。比较两个指示器、组 ID、焦点和回调。重排后按身份恢复。对照独立复选框和选择列表内的 `CheckedTextView`。 |
| `AV11` · `ProgressBar` | 初始最小值 0、最大值 100、主次进度均为 0。主题可能要求不确定模式。设置最小值 10、最大值 20，依次试 9、10、15、20、21。核对两端限幅及端点交错的结果。 | 不确定模式下常规进度设置会被忽略。允许时切回并读取保留值。比较 `SeekBar` 的点按、拖动、按键和程序更新。记录 `fromUser`、开始、结束、轴、滑块及 RTL 位置。 |
| `AV11` · `RatingBar` | 无覆盖时核对 5 星及步长 0.5。试用不能整除的正步长、0 和负数。设置方法忽略非正步长及非正星数。 | 比较请求评分、取整进度与回读值。切换 `isIndicator` 后检查触摸、按键及无障碍操作。不能根据星数推断选中值。 |
| `AV12` · `ScrollView` | 使用一个直接子项。第二个直接子项会引发异常。计入内外边距，分别关闭和开启 `fillViewport`，比较较短和溢出的内容。 | 滚动到起点前、末端及末端以外。区分临时过度滚动、稳定的 `scrollY`、可见裁剪与嵌套交接。放大文字，重新聚焦输入框再检查视口。 |
| `AV12` · `ListView` | 向空适配器插入超过视口的行。加入页眉和标签相同但 ID 不同的行。比较单选、多选和无选择模式。 | 选择、滚出、复用、重排、恢复后移除。比较稳定 ID、绑定位置、选中行、偏移、分隔线和空视图。未挂载行保持未知。[RecyclerView](https://developer.android.com/develop/ui/views/layout/recyclerview) 还需核对适配器与布局管理器版本。 |
| `AV13` · `Dialog` · `PopupWindow` | 从边缘附近的工具栏操作打开。固定锚点边界、根窗口、可聚焦性和外部触摸策略。对话框启用外部取消也可能启用可取消状态。核对设置顺序。 | 分别测试选择、外部触摸、返回和关闭。比较活动窗口、重叠、裁剪、焦点恢复、菜单选中状态以及取消与关闭回调。记录缺失的浮层根节点。 |
| `AV14` · `NumberPicker` · `TimePicker` | 使用非负端点。`NumberPicker` 拒绝负的上下限。范围足够且启用循环时滚轮才会回绕。比较长度等于闭区间大小的标签数组。 | 尝试小时 −1、0、23、24 和分钟 −1、0、59、60。设置方法限制在 0–23 和 0–59。切换 12/24 小时显示。对 `DatePicker` 保留从零开始的月份、语言区域、时区、最小和最大日期及日历模式。测试闰日和刚好越界的日期。 |
| `AV15` · `WindowInsets` | 比较铺至边缘与留出边衬的内容。记录目标 SDK、系统栏、切口、IME 可见性及消费边衬的父级。对变暗对话框，在有无 `FLAG_DIM_BEHIND` 时将 `dimAmount` 从 0 调至 1。 | 在 37.2 核对 `backgroundDimColor` 与窗口 `dimColor`。候选 `background` 写入目标为 `scrim`。比较对话框外部、安全内容边界、触摸范围和旋转后的重复应用。无窗口装饰的宿主无法验证系统栏。 |

## 时间、表面与环境

| 场景 | 初始值与边界 | 操作和独立对照 |
| --- | --- | --- |
| `AV16` · `ValueAnimator` | 采用源码默认时长 300 ms。比较 0 与会被拒绝的负时长。负的启动延迟变为 0。固定插值、重复次数、反转模式和系统动画设置。 | 观测开始、中间、中断、反转及稳定状态。记录帧时间、实际属性、边界、裁剪和命中目标。比较禁用动画的运行与可绘制对象自身的启动及停止。分别保留减少动态效果与时钟缺失的条件。 |
| `AV17` · `SurfaceView` | 在表面上放置普通兄弟视图。改变层序和裁剪。API 37.0 下使用 `setBlurRegions` 的局部坐标并清空集合。37.2 下对视图试用 `setBackdropRenderEffect` 前核实可用性与开关。 | 将创建和销毁与独立合成捕获关联。分别记录自定义 `onDraw` 内容、独立表面和 `RemoteViews` 宿主更新。明确标记生产者缺失或效果不支持。矩形不能证明媒体像素。 |
| `AV18` · `Activity` | 对照合并清单中的启动器、[别名](https://developer.android.com/guide/topics/manifest/activity-alias-element)与直接入口。核对禁用目标、任务状态、启动模式、方向、[初始窗口尺寸](https://developer.android.com/guide/topics/manifest/layout-element)及实际可用空间。 | 分别重新打开、旋转、调整大小和返回。比较新实例、新 Intent 和已保存状态路径。记录可见 Fragment 与当前根。发现的 Activity 在所选构建到达前仍为候选。 |
| `AV19` · `EditorInfo` | 聚焦底部附近的编辑器。记录 IME 操作、初始选区、输入模式、窗口策略和可见边衬。`getInsetsIgnoringVisibility` 拒绝 IME 掩码。缺失的高度保持未解析。 | 开始韩文组合输入，改变选区，提交或取消后按下一步。核对焦点输入框、视口滚动、被遮挡的提交操作和键盘关闭。缺少实际提供方时，键盘像素、自动填充界面和识别行为保持待验证。 |
| `AV20` · `LocaleManager` | 从系统语言区域切换至应用覆盖再恢复。使用长译文和从右到左的语言。核对选中资源、复数类别、格式化数量、文字系统和回退字体。单独固定时区。 | 比较重建和保留的实例、镜像起止内边距和图标、双向文本段、基线、换行、焦点顺序及恢复的用户输入。在同样数据下用大字号再测长标签。 |
| `AV21` · `Drawable` | 在级别 0–10,000 中设置共用端点与空隙。`LevelListDrawable` 按顺序判断包含上下限的区间。比较选择器、图层边衬、带描边的渐变、矢量视口、着色、透明度和 RTL 镜像。 | 记录命中的子项、密度、固有尺寸、实际边界、裁剪、内边距和边缘内外像素。分别记录缺失状态或资源的原因。合成前独立比较各图层。 |

## 每项失败需保留的依据

分别保存 XML 出现位置或调用、实际宿主观测、带版本的[模型路径](android-inputs.md)、计算布局、原生与 WebAssembly GPUI 输出和独立参考。保留准确文本与状态、含单位和变换的几何信息、可见差异和下一可用操作。对同样输入做阴性对照并从干净状态回放。即使恢复原状也保留变化帧及前一帧。

仅在记录的限制内将 Layoutlib 用于隔离渲染参考。设备对照需要在默认路径外显式选择。若仅有模拟输入、宿主创建的状态、已识别属性或截图，记录首个缺失阶段。无法观测时保持未验证。将已解析但无模型概念的样式记入 `unmodeledStyle`，将已证实的绘制限制记为 `unrenderable (reason)`。
