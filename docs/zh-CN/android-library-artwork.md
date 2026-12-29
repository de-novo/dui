[English](../en/android-library-artwork.md) | 简体中文 | [한국어](../ko/android-library-artwork.md)

# Android Views · 从资源名追踪界面变化

[库样式](android-library-resources.md) · [库调用](android-library-ui-calls.md) · [宿主](android-view-host.md) · [模型](mobile-model.md)

**从 `files.tsv` 第 518 行开始。** Material 开关滑块有 4 个状态项，按下、选中、有图标条件、默认依次匹配。选中和有图标指向同一图形，但 ID 不同。两者都要保留。根据实际起止 ID 查找 8 个有向过渡，单独记录缺少的配对。

[`files.tsv`](../evidence/android/library-artwork/files.tsv) · [`nodes.tsv`](../evidence/android/library-artwork/nodes.tsv) · [`inputs.tsv`](../evidence/android/library-artwork/inputs.tsv) · [`transitions.tsv`](../evidence/android/library-artwork/transitions.tsv) · [`targets.tsv`](../evidence/android/library-artwork/targets.tsv) · [`timing.tsv`](../evidence/android/library-artwork/timing.tsv)

沿第 520、521 和 526 行追踪。选中到按下请求 100 ms。取消选中时先 100 ms 再 150 ms，第二段从 100 ms 开始。反向时两段交换。将形变与[滑块位置](android-library-ui-calls.md)和[着色](android-library-resources.md)分别比较。端点或总时长相同仍需检查中间帧。

在 LA01 中保留图标，滑块静止时只改变选中状态。`checked` 与 `with_icon` 之间两个方向都没有直接过渡。经由 `pressed` 再试，两段都有过渡条目。核对控件实际传递的状态。移除图标后，取消选中时采样 100 ms 前后，重新选中时采样 150 ms 前后。[时长值](../evidence/android/library-resources/scalars.tsv)第 2138–2140 行指向第 2106–2107 行。仅凭[状态匹配](https://developer.android.com/guide/topics/resources/drawable-resource#StateList)不能确定是否执行了[过渡](https://developer.android.com/reference/android/graphics/drawable/AnimatedStateListDrawable)。

## 定位来源

[dui `01a11cbda0c954397307d436b92cb865f4c87254`](https://github.com/de-novo/dui/commit/01a11cbda0c954397307d436b92cb865f4c87254) · [AAR](../evidence/android/libraries/modules.tsv) · [Styles](../evidence/android/library-resources/refs.tsv) · [`dui.tsv`](../evidence/android/library-artwork/dui.tsv) · [`roots.tsv`](../evidence/android/library-artwork/roots.tsv) · [`refs.tsv`](../evidence/android/library-artwork/refs.tsv) · [`sources.tsv`](../evidence/android/library-artwork/sources.tsv) · [`values.tsv`](../evidence/android/library-artwork/values.tsv) · [`ids.tsv`](../evidence/android/library-artwork/ids.tsv) · [`strings.tsv`](../evidence/android/library-artwork/strings.tsv) · [`layouts.tsv`](../evidence/android/library-artwork/layouts.tsv)

`roots.tsv` 追踪此前止于库符号的全部 200 个名称，包括 173 个文件资源、26 个字符串键和 1 个内联 ID。用 `priorRow` 查[样式引用](../evidence/android/library-resources/refs.tsv)。每组从 173 个名称开始，沿 XML 值指向的本地文件追踪，保留所有限定变体。逐步增加 58、15 和 7 个名称。其余 213 个名称仍可能由构造函数、代码、其他库或应用请求。

| 每组 | `pin` | `compare` | 解释 |
| --- | --- | --- | --- |
| 名称 | 466 | 466 | 246 个可绘制资源、113 个布局、44 个 `anim`、40 个 `animator`、18 个 `interpolator`、5 个 `xml`。独立颜色列表见[样式分析](android-library-resources.md)。 |
| 文件 | 614 | 613 | XML 引用路径包含 381 个文件。比较模块、限定路径及摘要。604 个文件字节相同，固定组 10 个和对照组 9 个单列。 |
| XML | 448 / 1663 | 447 / 1662 | 文件数及元素位置数。各项保留行号和父级。每组有 5338 个输入属性，排除 96 / 93 个工具属性。 |
| PNG | 166 | 166 | 110 个 NinePatch 和 56 个普通图像。尺寸为文件编码像素。分别检查密度、拉伸区域、内边距和镜像。 |
| 布局链接 | 46 | 46 | 40 个包含项和 6 个延迟加载引用。12 个布局以 `merge` 为根。检查实际父级及加载时机。 |
| 动效 | 28 / 50 | 28 / 50 | 9 个动画选择器中有 8 个声明了 28 条过渡及其两端状态。文件 442 在勾选标记与透明色之间选择，没有过渡条目。24 个动画矢量文件中 50 个目标各有一个同名候选。保留含分组在内的 391 条时间记录。 |

TSV 表头计作第 1 行。`files.tsv` 指向模块表，`nodes.tsv` 使用文件行和父行，`inputs.tsv` 使用节点行。`refs.tsv` 指向本地文件、内联 ID 来源、值行、[属性](../evidence/android/libraries/attributes.tsv)、先前的[标量](../evidence/android/library-resources/scalars.tsv)、[样式](../evidence/android/library-resources/styles.tsv)、[选择器](../evidence/android/library-resources/selectors.tsv)或框架 ID。`-` 表示缺失或不适用。文字字面量与路径几何使用空白归一后的摘要。保留归档摘要以定位原始字节。

## 检查引用控制的内容

70 个字符串键在每组有 2706 个声明位置。区分 18 个无障碍专用键、8 个文字键、3 个共用键、4 个提示、4 个字体、15 个几何值、6 个矢量名称、10 个缓动值和 2 个行为名称。每个键都有默认条目。检查长译文时从文字或提示角色出发，记录实际语言、换行和无障碍名称。

| 用例 | `files.tsv` | 边界和独立检查 |
| --- | --- | --- |
| LA01 | 518–527 | 对比按下、松开、代码切换和移除图标。逐次记录 ID、矢量目标、时间偏移、缩放、色彩以及完成或中断。另查减少动效。 |
| LA02 | 267 | 搜索下拉项在 XML 第 37 行声明 `@+id/edit_query`。第 48 行使用 `@id/android:icon2`。788 个不同的归一化 XML 引用中只有这一拼写未直接匹配。比对链接后的资源表与 `@android:id/icon2`（[`0x01020008`](https://developer.android.com/reference/android/R.id#icon2)）再确定 ID。分别检查编辑操作和第二个图标。 |
| LA03 | 544, 585, 586 | 旋转时钟界面。合并布局包含不同的时段切换控件。切到文字输入，检查延迟加载的视图，加载完成后再更新边界和焦点归属。增大字号再试。 |
| LA04 | 60, 87 | 在 mdpi 检查两个下拉控件 NinePatch 文件，编码尺寸均为 20 × 26 像素。反转方向，记录所选文件及内容内边距。再单独改变密度。尺寸相等仍需核查像素与拉伸区域。 |
| LA05 | 320–322 | 固定组的片段插值器有基本声明与 API 21 路径变体。对照组采用基本路径。比较中间点和完成状态前先检查应用实际依赖及最低 API。 |

[Drawable resources](https://developer.android.com/guide/topics/resources/drawable-resource) · [Animations](https://developer.android.com/develop/ui/views/animations/drawable-animation) · [Timing](https://developer.android.com/guide/topics/resources/animation-resource) · [Layout reuse](https://developer.android.com/develop/ui/views/layout/improving-layouts/reusing-layouts) · [Localization](https://developer.android.com/guide/topics/resources/localization)

以上为静态链接及待执行的比较。未解码图像作像素判定。分开验证活动树、选中资源、模型转换、几何、绘制、独立参照及回归。保留未解析目标和无法绘制的项目。
