[English](../en/android-compose-sdk.md) | 简体中文 | [한국어](../ko/android-compose-sdk.md)

# Compose UI · 版本与所有者核对

[屏幕](android-ui.md) · [模型输入](android-inputs.md) · [控件绑定](android-controls.md) · [宿主限制](android-host.md) · [目录](platform-inventory.md) · [Compose 场景](android-compose.md) · [重载](android-compose-overloads.md) · [值的来源](android-compose-values.md)

在 [`38533d85c18ac2305fbf0c62f16a935dd6992317`](https://github.com/de-novo/dui/commit/38533d85c18ac2305fbf0c62f16a935dd6992317) 的 1,481 条 Compose 登记路径中，1,387 条在 Android 稳定版产物中有候选，80 条仅在对照预发布版中找到，14 条未能匹配所有者或成员。从应用实际依赖图开始。所选版本即使没有相应 API 也可能存在模型目标。本次分析中的应用观测、转换与渲染检查均未验证。

## 选择产物

[`dui.tsv`](../evidence/android/compose/dui.tsv) · [`metadata.tsv`](../evidence/android/compose/metadata.tsv) · [`modules.tsv`](../evidence/android/compose/modules.tsv) · [`sources.tsv`](../evidence/android/compose/sources.tsv)

2026-12-29 · [仓库固定清单](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/reference/pins.json)覆盖 [Compose 1.13.1](https://developer.android.com/jetpack/androidx/releases/compose) 的 14 个 Android 库及 [Material 3 1.5.0](https://developer.android.com/jetpack/androidx/releases/compose-material3)。分别记录模块、分类器、版本、AAR、`classes.jar` 和源码 JAR 的 SHA-256，以及应用的 Kotlin 与 Compose 编译器版本。5 份 Google Maven 元数据快照区分稳定版和最新版。对其他构建需重新核实。

| `set` | 模块 | 可核对的范围 |
| --- | --- | --- |
| `stable` | 15 | 先核对固定 Android 产物。源码归档索引保留 `androidx/compose` 下 1,668 个 Kotlin 文件。排除其他包中的一个检查辅助文件。 |
| `alpha01` | 11 | 与[宿主固定清单](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/android-host/compose.txt)重叠的 10 个 `1.14.0-alpha01` 模块，另加单独对照的 Material 3 `1.6.0-alpha01`。宿主依赖与实际宿主观测证据不同。 |
| `alpha02` · `alpha03` | 8 + 8 | 仅比较 `animation`、`foundation`、`foundation-layout`、`ui`、`ui-graphics`、`ui-text`、`ui-unit` 和 `material3`，分别在 1.14.0 与 1.6.0 发布系列中核对。不推断未纳入的模块。 |

## 双向查询路径

[`routes.tsv`](../evidence/android/compose/routes.tsv) · [`abi.tsv`](../evidence/android/compose/abi.tsv) · [`controls.tsv`](../evidence/android/compose/controls.tsv)

去掉[登记路径](../evidence/android/model/compose/paths.tsv)的 `Compose/` 后按 `key` 关联。由 `members` ID 查 `abi.tsv`，由 `sources` ID 查 `sources.tsv`。源码线索给出文件 ID 和从 1 开始的标记或参数行号。标记也可能出现在使用点、导入或注解中。核对上下文声明、重载、可见性、接收者和调用方实际变体。短横线表示缺失或不适用。

| `firstSet` | 路径 | 有目标 | 无目标 | 待查示例 |
| --- | --- | --- | --- | --- |
| `stable` | 1,387 | 829 | 558 | `PaddingKt.padding` · `ButtonElevation.pressedElevation` |
| `alpha01` | 46 | 18 | 28 | `BackgroundAnnotation.alpha` · `DirectionalLight.color` |
| `alpha02` | 14 | 10 | 4 | `InteractiveScrollbarKt.interactiveScrollbar` |
| `alpha03` | 20 | 5 | 15 | `BackdropBlurKt.backdropBlur` · `Particle.alpha` · `SpotLight.penumbra` |
| – | 14 | 11 | 3 | `FocusRing.width` · `IndicatorOutline` |
| 总计 | 1,481 | 873 | 608 | 362 条路径有多个候选签名。 |

首个集合指本次对照中首次发现候选的版本，不能确定 API 的引入日期。1,981 条路径到成员的关联保留二进制所有者、方法或字段、名称、描述符和 JVM 标志。同一二进制名称可能对应多个样式部位或参数。分别保留设置与读取方法。

| 稳定版匹配 | 数量 | 核对源码的原因 |
| --- | --- | --- |
| `member` · `mangled` | 300 + 158 | 先核对字面所有者和名称。保留原名及[改编名](https://kotlinlang.org/docs/inline-classes.html)的重载。否则 `MenuDefaults.selectableItemColors` 只会指向合成方法。 |
| `accessor` · `capitalized` | 772 + 97 | 匹配 `get`、`is`、`set` 的属性部分。保留大小写候选和值类后缀。核对读写方向与单位。 |
| `receiver` · `jvm-name` | 6 + 8 | 核对 `DpRect`、`TrackedRange` 和 `AbstractComposeView` 对应的首个描述符参数。保留泛型键。对已弃用的装箱文本属性追踪显式 [`JvmName`](https://kotlinlang.org/docs/java-to-kotlin-interop.html)。 |
| `factory` | 28 | 将 20 个高度候选与公开工厂参数对照，将 8 个抽屉颜色与 `NavigationDrawerItemDefaults.colors` 对照。登记名以 `elevation` 结尾时，工厂参数可能是 `defaultElevation`。需核对实际交互和计算值。 |
| `parameter` | 18 | `nonInteractiveScrollbar` 有 8 个参数，`ToggleFloatingActionButtonDefaults` 的函数有 10 个端点。跟踪接收者、状态和进度。单凭别名无法解析中间帧。 |

`sourceHints` 中 `:` 表示匹配的声明文本，`=` 表示具名参数，`@` 表示 JVM 名称注解，`~` 表示较弱的标记线索。`+` 连接多行。例如用 `CS0601:54+89+117+144` 缩小 `padding` 重载范围。`CS1667:334+465` 仍需核对接收者。`DpRect.width` 对应第 465 行。源码线索或签名均无法证明实际发生了调用。

## 将名称视为控件之前

将 `binding` 关联到[控件种类](../evidence/android/model/compose/controls.tsv)。176 个名称中，130 个仅在 Material 3 有候选，43 个在两个 Material 系列均有候选，2 个在 Foundation，1 个未解析。共 380 条关联，92 个名称有多个候选。核对包、二进制所有者或作用域、接收者及描述符。`withComposer` 统计带 Compose 运行时 `Composer` 参数的描述符。作用域构建器无需此参数也可声明条目。

| 示例 | 源码核对 | 误判风险 |
| --- | --- | --- |
| `Switch` | `CS0670:93` · `CS0794:92` | 先确认导入的 Material 系列和 `thumbContent`，再比较插槽内容、触摸范围与默认值。 |
| `DropdownMenuItemChecked` · `DropdownMenuItemSelected` | `CS0765` · 463, 548–555, 705, 790–797 | 这是 `DropdownMenuItem` 隐藏重载的 JVM 名称。在源码中查找 `CheckableDropdownMenuItem` 和 `SelectableDropdownMenuItem`。核对勾选与选中语义及回调形式。 |
| `SplitButtonDefaults` | `CS0791` · 437–440, 476–479, 510, 551 | `leadingButtonShapes` 和 `trailingButtonShapes` 是隐藏的兼容条目。按实际按钮高度核对 `leadingButtonShapesFor` 与 `trailingButtonShapesFor`。调用方未知时保留原输入。 |
| `ButtonElevation` · `NavigationDrawerItemColors` | `CS0732` · 1435–1441, 1677–1684 · `CS0770` · 1170–1198, 1218–1227 | 私有高度字段及依赖选中状态的函数需要工厂、实际交互来源与观测状态。分别保留选中标签、图标、徽标和容器。 |

稳定版路径中 2 条仅关联合成成员，另有 38 条仅关联弃用成员。控件相应数量为 2 和 4。对 `mixed` 核对标志不同的候选。`LazyLayoutPinnedItemList.size`、`FontListFontFamily.size`、`Matrix.scale-impl` 有二进制线索，但关联源码中未找到相同标记。先检查委托或编译器转换后的名称。

## 版本冲突与未解析名称

[`version-checks.tsv`](../evidence/android/compose/version-checks.tsv)

[现有动效说明](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/rules/input/motion-inputs.v1.json#L48)将粒子、纹理图集文字及滚动字段惯性归到 `1.14.0-alpha01`。已核对的 Android 库中，前 2 项直到 `alpha02` 都没有匹配的公开所有者。`1.14.0-alpha03` 包含 13 个 `foundation.particles` 公开所有者和 1 个 `TextureAtlasTextKt`。`ScrollFieldDefaults.flingBehavior` 出现在 Material 3 `1.6.0-alpha03`。保留未解决状态与版本差异。未变更规则。

14 个未解析输入均位于 `androidx.compose.material3` 下。保留表中完整拼写。作为别名处理前核对调用方或权威声明。

| 数量 | 键或所有者 | 后续依据 |
| --- | --- | --- |
| 8 | `DividerColor` · `IndicatorColor` · `IndicatorOutline` · `IndicatorThickness` · `LabelAlignment` · `WavyIndicatorStroke` · `WavyIndicatorWavelength` · `WavyTrackStroke` | 查找所有者、插槽和单位。内部表中的标记可能同名。 |
| 3 | `FocusRing.color` · `inset` · `width` | 查找焦点节点与实际描边、裁剪和偏移。 |
| 2 | `SearchBarWidth.Companion.Bounded` · `adaptive` | 采集实际宽度约束。孤立的转换器样例不能证明库可用性。 |
| 1 | `FloatingNavigationBarItemDefaults.colors` | 控件 `FloatingNavigationBarItem` 同样未解析。分别记录两个缺口。不能借用短导航栏的依据。 |

## 从屏幕行为反查

[`reverse.tsv`](../evidence/android/compose/reverse.tsv) · [`review.tsv`](../evidence/android/compose/review.tsv) · [`selectors.tsv`](../evidence/android/compose/selectors.tsv) · [`binding-probes.tsv`](../evidence/android/compose/binding-probes.tsv) · [`probes.tsv`](../evidence/android/compose/probes.tsv)

从固定稳定版类中的公开 JVM 方法开始。排除合成方法、`invoke` 和编译器辅助项。选取首字母大写、接受 `Composer` 且返回 void 的名称，或首个参数为 `Modifier` 且返回 `Modifier` 的方法。比较名称时去掉值类后缀，保留完整描述符。修饰符位于后续参数的作用域扩展、状态工厂、内部方法及生成包装仍应单独核查。这是有界的遗漏排查。

| 首条线索 | `composable` | `modifier` | 解读 |
| --- | --- | --- | --- |
| `route` | 355 | 148 | 成员已关联路径或绑定。首个数值列中，298 个只关联绑定，48 个只关联输入，9 个同时关联两者。 |
| `other-rule` | 38 | 24 | 内容或动效键提供线索。检查规则段和所有者。例子包括 `BasicText` 与 `AnimatedContent`。 |
| `pattern` | 84 | 54 | 将完整所有者和方法主名与 506 条选择记录对照。按规则名及从零开始的索引查找。命中后仍可能是未解决项。 |
| `same-name` | 3 | 54 | 其他所有者有同名路径。检查 `weight` 的作用域来自哪个父级。保留原所有者。 |
| `open` | 100 | 158 | 先核对实际输入。包括 `Canvas`、`AndroidView`、`clickable` 和 `semantics`。258 行中有 8 个检查或测试线索。内部和辅助名称也可能通过筛选。 |
| 总计 | 580 | 438 | 共 1,018 个不同成员签名。按场景列选择检查，分组为分析安排。 |

## 独立核对与限制

逐个校验稳定版 AAR 摘要，读取 `classes.jar` 并检查 `androidx/compose/` 下的公开类。JVM [类文件](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html)对照找到 6,859 个类与 4,805 个公开所有者。其 35,351 个方法及 3,784 个字段合计 39,135 个二进制成员，含 6,056 个合成条目和 580 个桥接方法，标志可重叠。ABI 表仅列出选定的稳定版和预发布版记录 2,789 条。

通过[仓库读取器](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/reference/KotlinInventory.java#L100-L119)和项目官方 Kotlin [元数据](https://kotlinlang.org/docs/metadata-jvm.html)独立核对所有者可见性、类型、泛型边界、接收者、选择启用要求和隐藏成员。此次二进制对照仅检查归档，未运行编译器、应用或宿主。判定支持前应把相同调用及输入与实测屏幕、版本化模型、两端 GPUI 输出、独立 Android 对照及可重复回归场景关联。
