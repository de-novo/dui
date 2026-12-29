[English](../en/android-libraries.md) | 简体中文 | [한국어](../ko/android-libraries.md)

# Android Views · Material 与 AndroidX 控件

[入口](android-ui.md) · [框架 XML](android-sdk.md) · [平台场景](android-views.md) · [绑定](android-controls.md) · [构建与捕获](android-host.md) · [场景依据](../evidence/android/libraries/sources.tsv) · [Material 宿主清单](android-view-host.md) · [库调用](android-library-ui-calls.md) · [样式与颜色](android-library-resources.md) · [绘制与过渡](android-library-artwork.md)

同时保留具体类、XML 命名空间、样式所有者和状态。开关即使父类与模型种类相同，视觉输入也有差异。从框架控件 `AV01` 开始，再按库主题对照 `AL02`。下列应用结果均**未验证**。

## 对照范围

[`dui.tsv`](../evidence/android/libraries/dui.tsv) · [`modules.tsv`](../evidence/android/libraries/modules.tsv) · [`scope.tsv`](../evidence/android/libraries/scope.tsv)

2026-12-29 · [`d36f7504becfc083c7f9d056ebc2516970fb5dfa`](https://github.com/de-novo/dui/commit/d36f7504becfc083c7f9d056ebc2516970fb5dfa)。读取 Android 37.2 修订版 2 与[宿主清单](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material.txt)。显示样本覆盖 46 项中的 17 项。加入 Activity 以便从 `BottomSheetDialog` 经过 `ComponentDialog` 追溯到框架对话框。17 个 AAR 摘要均匹配。按模块对照固定版与采集时 Google Maven 元数据中纯数字三段最高正式版本。14 项不同。Material 1.14.0、CardView 1.0.0 和 CustomView 1.2.0 相同。

共 31 对不同的 [AAR](https://developer.android.com/studio/projects/android-library) 与源码归档，形成 `pin` 和 `compare` 两个检查集。共享归档标为 `same`。这些集合不能确定 Gradle 依赖图。需核查实际应用变体、合并清单、资源表、运行时类与类加载器。摘要标识从 Google Maven 取得的字节。[宿主下载器](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/libraries.mjs#L17-L31)有自己的仓库选择规则。未测试宿主下载、构建或回放。

## 类与重复绑定

[`bindings.tsv`](../evidence/android/libraries/bindings.tsv) · [`views.tsv`](../evidence/android/libraries/views.tsv) · [`open-bases.tsv`](../evidence/android/libraries/open-bases.tsv)

只展开已声明系列前缀。120 个绑定解析为 90 个二进制类。`TextView` 和 `android.widget.TextView` 共享一个类。`android` 的 38 个 Material 项和 `android-material2` 的 30 项共享 29 个类，得到 39 个不同 Material 所有者。保留两套外观记录。`MaterialCardView` 和 `MaterialDivider` 经查找使用 `material3` 配方。这无法证明 Compose 执行。

| 集合 | 核对结果 | 检查内容 |
| --- | --- | --- |
| 90 | 69 个派生自 `View`，框架 38 个，库 31 个。其余 21 个包括偏好项、片段、可绘制对象、对话框、构建器与布局管理器。 | 采用实际生成像素的所有者。`BadgeDrawable` 需要宿主。`TabItem` 是 View 声明，实际标签由父级创建。保留弃用与抽象标志。 |
| `pin` | 逆查库公开类文件得到 150 个 View 子类型与 18 个布局参数类型。视图含直接绑定 31 个、仅祖先 30 个、链上无绑定 83 个及抽象 6 个。 | 即使祖先匹配，也要检查 `SwitchCompat` 与 `MaterialTextView` 的附加输入。把布局参数与子节点和解释它的父级一起记录。JVM 公开标志可能包含内部辅助类。 |
| `compare` | 保留 168 个名称。新增 `androidx.activity.EdgeToEdge$enableEdgeToEdge$1$2` 是编译器生成的 View 候选。固定版 10 项、比较版 18 项的父类链止于输入范围之外。 | 所有已绑定类的父类链均已追溯。仅在真实布局、绘制、动态或操作需要时检查未解析父类。名称匹配无法证明行为不变。 |

## 资源所有者与默认值

[`attributes.tsv`](../evidence/android/libraries/attributes.tsv) · [`groups.tsv`](../evidence/android/libraries/groups.tsv) · [`slots.tsv`](../evidence/android/libraries/slots.tsv) · [`options.tsv`](../evidence/android/libraries/options.tsv) · [`public-only.tsv`](../evidence/android/libraries/public-only.tsv) · [`widgets.tsv`](../evidence/android/libraries/widgets.tsv)

逐一比较 AAR 的 `R.txt`、存在时的 `public.txt` 以及 `res/values/values.xml`。按模块、版本、组、命名空间和名称关联样式属性槽。保留源码行与从 0 开始的数组索引。`android:` 标识框架属性。用实际合并资源解析 `app:` 等库前缀背后的 URI，在构建应用的资源表中验证。

| 清单 | 宿主固定版 | 比较版 | 解读 |
| --- | --- | --- | --- |
| `R.attr` | 1,566 | 1,474 | 每个模块和名称计一次。固定版在对应模块基础 XML 有 1,472 项声明，另有 94 项无本地声明。比较版有 1,474 项本地声明。 |
| 名称 | 1,451 | 1,453 | 按模块间去重。19 个名称出现在多个模块。固定版有 245 个与 Android 公开字段同名，其中 161 个有同名[输入路径](android-inputs.md)。不能凭同名移用路径。 |
| 分组 | 205 | 171 | 本地 XML 组分别为 169 与 171 个。Material 与 AppCompat 都有 `SearchView`，Material 与 ConstraintLayout 都有 `Carousel`。核查声明库。 |
| 数组槽 | 2,325 | 2,087 | 保留 2,082 个本地槽。固定版有 7 个 AAR 包含 243 个本地 XML 无对应声明的额外槽。比较版 Core 增加 5 个本地槽。重复项减少本身不能证明界面移除。 |

2,082 个本地槽中有 1,673 个引用库名称。409 个框架槽使用 165 个不同名称，均与 Android 37.2 ID 吻合。124 个名称有注册路径。路径仍可能以条件或原因结束。`checked` 与 `text` 需要继续检查参数和内容。选项表保留 472 项枚举与 129 项标志。重复声明保留分组，仅组合允许的标志。

Material 提供 864 个属性符号、78 组和 770 个槽。761 个公开属性名称中有 760 个对应符号。剩余的 `scaleLabelWithFontSize` 仅见于 `public.txt` 第 1256 行，未出现在此 AAR 的 `R.txt`、XML 或对应的 Java 和 Kotlin 源码中。其行为待查。区分公开文件为空、文件缺失和未列出，不据此推断可见性或默认值。

Material 默认资源的 427 个 `Widget.*` 样式含 `Material3` 224 个、`MaterialComponents` 127 个、`Material3Expressive` 59 个、`Design` 11 个和 `Material` 6 个。另有 23 个样式名在横屏、夜间、最小宽度或 API 限定下出现 24 项声明。区分点号隐含父级、显式空父级和具名父级。核查[配置选择](https://developer.android.com/guide/topics/resources/providing-resources)、[样式优先级](https://developer.android.com/develop/ui/views/theming/themes)、主题叠加、状态列表和后续设置。表中列出直接项名称，实际值由所选构建确认。

## 首次库对照

`AL01` · 用实际主题上下文展开短 `Button` 标签。AppCompat 工厂可分派给 Material 布局加载器，该加载器也特化 `TextView`、`CheckBox`、`RadioButton`、`AutoCompleteTextView`。与全限定框架标签及库标签对照。保存实际类、样式资源、叠加顺序、局部主题覆盖、显式着色与最终设置。在夜间、RTL 和大字体下重复。

`AL02` · 在相同未勾选且启用的初始状态下对照[当前](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/dui/host/MaterialInputs.java#L129-L145)和[较早](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/dui/host/OlderCases.java#L38-L48)宿主输入。操作一次，选中时禁用，尝试再次操作，再启用。每步保留标签、回调次数、勾选状态、焦点、轨道、滑块、装饰、涟漪及命中区域。分别复核继承、显式与移除着色。

两个库开关都继承 `SwitchCompat`。`MaterialSwitch` 组增加 7 个滑块图标与轨道装饰输入。`Widget.Material3.CompoundButton.MaterialSwitch` 提供着色列表。`SwitchMaterial` 读取 `useMaterialThemeColors`，回退为假。`Widget.MaterialComponents.CompoundButton.Switch` 将其设为真。在挂接时分别补齐缺失的滑块和轨道着色。两个组都无法标识 `android.widget.Switch`。

## 编辑与控件状态

[66 条版本化源码引用](../evidence/android/libraries/sources.tsv)涵盖 65 个路径和所有 39 个 Material 绑定所有者。读取指定源码 JAR 中含首尾的行范围。参考列指向相关公开 API 或指南。XML 优先级可能改变构造回退值。逐例记录初始所有者、操作接收者、提议状态、已接受状态与可见结果。

| 场景 | 条件与边界 | 对照内容 |
| --- | --- | --- |
| `AL03` · `TextInputLayout` | 背景模式为 `0` 无、`1` 填充、`2` 轮廓。计数上限 ≤ `0` 时移除限制。单独的计数器不会截断文字。非空错误可启用错误显示。 | 计数上限 3 且无输入过滤时输入 4 个字符。核查子项值、浮动提示、超限、辅助 → 错误 → 辅助、末尾图标、无障碍错误与 IME 提示。单独清除辅助文字并重测高度。 |
| `AL04` · `MaterialButton` | 回退为 `checkable=false` 和 `toggleCheckedStateOnClick=true`。启用的可勾选按钮可通过点击切换。组默认允许多选和空集。 | 启用单选和必选，先选 A 再选 B，尝试点击取消 B。记录勾选 ID 与组形状。比较直接设置、禁用时按压和分离按钮主次操作。单独测试无效子项。 |
| `AL05` · `MaterialCheckBox` | `0` 未选、`1` 选中、`2` 不确定。`isChecked()` 仅识别 `1`。错误标志独立。标签组默认可多选且非必选。 | 设为 `2` 再切换，预期 `1`。分别跟踪状态监听、布尔监听和朗读状态。区分单选着色更新与选择，以及标签主体与关闭动作及焦点目标。 |
| `AL06` · `Slider` | 默认为 `valueFrom=0`、`valueTo=1` 与连续 `stepSize=0`。端点严格递增，值须在范围内。正步长表示距离。区间与取值必须落在刻度上。 | 比较 `0..100` 步长 `20` 与 `AC13`。预期 6 个位置。试用步长 `30`、非刻度值及负数设置。区分延迟校验与立即失败。`RangeSlider` 分开记录像素与数值单位下的最小距离。 |
| `AL07` · `BaseProgressIndicator` | 不定进度显示期间 `setProgress` 提前返回。有进度可绘制对象时 `setProgressCompat` 可存储请求值并切换模式。 | 比较可见、隐藏和分离时的调用、中断转换与最终比例。检查环直径与轨迹厚度。无目标的加载动画无可导入的确定比例。 |

## 导航、容器与叠层

| 场景 | 条件与边界 | 对照内容 |
| --- | --- | --- |
| `AL08` · `BottomNavigationView` | 在 Material 1.14.0 中上限为 6。添加第 7 项超出菜单上限。侧栏无此总数限制，另有折叠计数 7。负徽标数字转为 0。 | 选择、否决、带监听器重选、隐藏徽标并清除数字。核对目的地、选中 ID、指示器、文字、徽标锚点和无障碍描述。技术上限与实际容纳数量分开。 |
| `AL09` · `TabLayout` | 标签模式回退为 `MODE_FIXED`。`TabLayoutMediator` 挂接前需要分页适配器。重复挂接会失败。`ViewPager2` 的适配器非空时会将请求页限制在可用索引内。 | 滑动、点击已选标签并更改数据量。核对标签、指示器、选中页与稳定内容。替换适配器前先分离。用大字体和可滚动标签重复。 |
| `AL10` · `RecyclerView` | 重新绑定前可出现 `NO_POSITION=-1`。`PREVENT_WHEN_EMPTY` 在有数据后允许恢复。轮播初始对齐为 `ALIGNMENT_START`。 | 在勾选项前插入，滑出列表卡片操作，将其滚出并复用持有器。比较项键、适配器位置、选择与滑动状态、焦点、裁剪和恢复锚点。只观测已挂接行，单列屏幕外候选。 |
| `AL11` · `ConstraintLayout` | `MATCH_CONSTRAINT=0`，水平与垂直偏移比例初始为 `0.5`。约束下 `0dp` 宽度取决于锚点、尺寸模式与限制。`MotionLayout` 进度预期在 `0..1`。仅有越界警告无法证明位置已受限。 | 对照双锚点与缺失一侧、RTL 与 LTR、大字及隐藏兄弟项。记录解析边缘、基线、链、比例和父尺寸。挂接后采集动画两端、中点与逆向路径。 |
| `AL12` · `BottomSheetBehavior` | 初始折叠、适合内容，默认不可隐藏。半展开比例默认为 `0.5`，必须大于 `0` 且小于 `1`。自动露出高度的特殊值另计。其他负露出高度变为 `0`。 | 跟踪 CoordinatorLayout 的消费和稳定。外部设置拖动中或稳定中状态会被拒绝。隐藏请求可能被忽略。对话框可通过可取消性改变可隐藏性。另测抽屉的起止锁定、方向变化、选择与返回。 |
| `AL13` · `Snackbar` | 时长标记为 `-2` 无限、`-1` 短和 `0` 长。无障碍与操作可影响超时。选中日期与显示月份有别。时间构建器输入为小时 `0..23`、分钟 `0..59`。 | 将操作、滑动、超时与显式关闭对照。对话框检查创建的窗口、确认、取消与焦点恢复。分别在文字和日历模式输入日期。核对确认前后选中时间。无效值放在有效应用轨迹之外。 |

## 表面、环境与版本变化

| 场景 | 条件与边界 | 对照内容 |
| --- | --- | --- |
| `AL14` · `MaterialToolbar` | 标题居中标志变化会请求重新布局。停靠栏可显式设置上下边衬内边距。悬浮栏可覆盖背景着色。 | 展开和折叠应用栏，加入末尾动作并居中长标题。改变悬浮操作按钮对齐，隐藏、恢复、收缩再展开。比较文字边界、凹槽、菜单位移、系统栏与目标区域。 |
| `AL15` · `MaterialCardView` | CardView 回退为 `cardUseCompatPadding=false` 和 `cardPreventCornerOverlap=true`。卡片切换检查可勾选与启用状态。 | 逐项改变圆角、海拔与内容内边距。比较阴影范围、内容边界、勾选图标、描边和涟漪。分别解析两个方向的分隔线起止位置，按像素测量厚度。 |
| `AL16` · `SearchView` | 先解析全限定所有者。Material 的 `setupWithSearchBar` 连接搜索栏与叠层。正在显示或已显示时再次显示可提前返回。 | 打开两次、输入、清空、中断关闭并返回。记录提示、查询所有者、转换阶段、叠层、IME、结果行与恢复焦点。在 AppCompat 重复对应操作，独立核查所有者树。 |
| `AL17` · `FontFamily` | Core 1.16.0 → 1.20.0 新增 `fontProviderSystemCerts` 和 `isScrollToTopEnabled`。`fontProviderSystemFontFamily` 索引由 7 移至 8。比较版 `NestedScrollView` 读取新标志时回退为真。 | 使用内置字体或已记录结果。尝试无提供方、回退、100% 和 200% 缩放。检查所选字体族、基线与省略号。单独对照可用滚动操作。不可用输入保留为未解析。 |

## 依据与实现顺序

1. 在所选构建中确认 `AL01` 和 `AL02`。[宿主](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/libraries.mjs#L34-L97)分配资源编号并重建样式属性表。还提供 [Build 桥接](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/android/os/Build.java#L3-L15)并适配选择器的[样式查找](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/com/google/android/material/resources/MaterialAttributes.java#L9-L29)。每次宿主观测均记录这些差异。实际展开、触控、无障碍服务、IME 与窗口行为另行选择独立设备核对。默认路径不启动设备。

2. 对照每个已接受值与[模型输入](android-inputs.md)。明确记录丢失的状态、所有者、回调目标、范围或放置约束。无对应概念的胜出样式保留在 `unmodeledStyle`。先解决所观测屏幕需要的首个缺口。分别保留转换、共用布局与两个 GPUI 入口的依据。

3. 保留前后图像、几何、无障碍输出与事件序列。从全新启动回放同一转换，保存资源修改后重复。缺失证据记为 `unverified`，绘制失败记为 `unrenderable (reason)`。匹配、别名或宿主示例均不能升级为支持结论。
