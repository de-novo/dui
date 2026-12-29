[English](../en/android-compose-values.md) | 简体中文 | [한국어](../ko/android-compose-values.md)

# Compose UI · 屏幕上的值由什么决定

[SDK](android-compose-sdk.md) · [重载](android-compose-overloads.md) · [开关回放](android-compose.md) · [宿主](android-host.md)

从 `AC02` 开始。即使选中状态不变，开关颜色也可能改变。分析像素差异前先记录 Material 版本、启用状态、主题、显式覆盖值和帧。分别保留颜色工厂、开关和实际绘制的滑块证据。以下所有应用行为均**未经验证**。

2026-12-29 · [dui `7b37090318ef917400ed11a9585b4f8324a834e1`](https://github.com/de-novo/dui/commit/7b37090318ef917400ed11a9585b4f8324a834e1) · [1.13.1, 1.5.0](../evidence/android/compose/modules.tsv) · [Kotlin](../evidence/android/compose/sources.tsv) · [SwitchDefaults](https://developer.android.com/reference/kotlin/androidx/compose/material3/SwitchDefaults) · [ColorScheme](https://developer.android.com/reference/kotlin/androidx/compose/material3/ColorScheme)

## 在表中追踪开关

[`members.tsv`](../evidence/android/compose-values/members.tsv) · [`declarations.tsv`](../evidence/android/compose-values/declarations.tsv) · [`inputs.tsv`](../evidence/android/compose-values/inputs.tsv) · [`positions.tsv`](../evidence/android/compose-values/positions.tsv) · [`cases.tsv`](../evidence/android/compose-values/cases.tsv) · [`ranges.tsv`](../evidence/android/compose-values/ranges.tsv)

表头后从第 2 行开始计数，位置从 0 开始。联合使用 `module`、`binary`、`jvmName` 和 `descriptor`。`prior` 列指向[已有 JVM 成员](../evidence/android/compose/abi.tsv)。在项目编译器确定调用前，保留重载选择为未确定。

| 成员 → 声明 | 比较内容 |
| --- | --- |
| `1764 → 669` · `CM1768` | 无参数工厂读取主题。分别记录两套配色方案下的最终颜色。 |
| `1765 → 670` · `CM1769` | 另一个重载有 16 个默认值。仅更改 `checkedThumbColor`，其余 15 个分别比对。区分透明边框与没有边框。 |
| `CS0794` · 344, 368–465, 566–614 | 交叉启用与选中状态。分别检查滑块、轨道、边框和图标。对于禁用且选中的滑块，追踪不透明度与表面颜色的合成。单一颜色无法证明存在图标。 |
| `CS0670` · `248` | 另一个 Material 包有独立工厂。跨包对应角色之前，先比较其参数和状态读取。 |

## 追踪取值，包括调用方省略的输入

[`dui.tsv`](../evidence/android/compose-values/dui.tsv) · [`compatibility.tsv`](../evidence/android/compose-values/compatibility.tsv) · [`legacy-inputs.tsv`](../evidence/android/compose-values/legacy-inputs.tsv)

读取 15 个稳定版归档中的 6860 个类文件。在 4805 个公开的 `androidx.compose` 类中查找有 `@Composable` 标记、描述符含 `Composer` 或恰好返回 `Modifier` 的公开方法。共 2252 项，包括[已有 1018 项](../evidence/android/compose/reverse.tsv)。普通访问器、字段、应用代码和其他依赖在此查询范围之外。

| 新增 JVM 行 | 读取规则 |
| --- | --- |
| 792 · `composable` | 返回值的方法。228 项已有成员，564 项缺少该关联。保留返回函数的情况，后续调用参数可能改变显示值。 |
| 23 · `modifier` + 18 · `delegation` | 额外的 `Modifier` 路径中有 16 项复用 `then`，2 项复用 `animateEnterExit` 或 `animateItem`。区分分派接收者和扩展接收者。 |
| 23 · `suffixed` + 34 · `invoke` | 带后缀的方法指向日期颜色和阴影高度等内部声明。函数调用方法只保留二进制证据。 |
| 344 · `compatibility.tsv` | 按签名前缀（146）、接口（8）、值包装（3）追踪 157 个默认参数辅助方法。分别保留 31 个访问器和 12 个注解载体。对 144 个已弃用的合成方法，保留 1212 个源码输入和附近的 `HIDDEN` 标记以供二进制比较。独立确认可调用性。 |

856 条关联在 224 个文件中指向 841 处不同声明，其中 3 处已在重载表中。新增的 838 处中，源码明确写有 `public` 的为 689 处，`internal` 的为 124 处。18 处没有访问修饰符，7 处为重写，需检查外层类型。公开声明也应确认接收者范围、版本、选择启用、弃用状态和编译器可用性。

比对文件、函数或属性名、参数数量和可用的局部名称。`basis` 记录唯一候选（686）、声明头附近的字节码行（115）、排除重写候选后的抽象方法（39）或继承的接口方法（16）。`firstLines` 可能包含内联代码。`sameOwnerRows` 只提供名称线索。先通过 `candidates` 追踪兼容项的其他成员，再选择输入。

| 位置 | 解读方法 |
| --- | --- |
| 3834 · JVM | 1807 个输入、79 个扩展接收者、18 个分派接收者、812 个组合器位置和 1118 个后续槽位。重复关联保留各自的寄存器位置。 |
| 1792 · Kotlin | 1338 个参数有默认表达式。98 个外层 `?` 标记中，69 个默认为 `null`，19 个有其他默认值，10 个没有默认值。另有 5 个标记属于回调返回值。区分省略、显式空值和传入值。 |
| `typeHead` · `operand` | 这些是语法线索。在这些关联中，73 个 `J` 结果均指向 `Color`，而 7 个 `F` 结果分成 4 个 `Dp` 和 3 个 `Float`。将源码和单位与二进制名称一同保留。默认调用还需检查参数和环境。 |

## 屏幕对照

[State](https://developer.android.com/develop/ui/compose/state) · [Insets](https://developer.android.com/develop/ui/compose/system/insets-ui) · [Lists](https://developer.android.com/develop/ui/compose/lists) · [Pager](https://developer.android.com/develop/ui/compose/layouts/pager) · [Slider](https://developer.android.com/develop/ui/compose/components/slider) · [Animation](https://developer.android.com/develop/ui/compose/animation/value-based) · [Kotlin](https://kotlinlang.org/docs/inline-classes.html) · [BlurredEdgeTreatment](https://developer.android.com/reference/kotlin/androidx/compose/ui/draw/BlurredEdgeTreatment)

每个声明对应一个起始用例。数量按源码声明位置计算。最后一个用例检查间接路径。固定构建和初始状态，只改变一个输入，记录预期差异和应保持不变的内容。

| 用例 | 声明 | 输入 → 独立比对 |
| --- | --- | --- |
| CV01 | 5 | 在浅色和深色主题中进行上述开关比较。禁用时点击，检查状态与可用操作。 |
| CV02 | 52 | 打开和关闭键盘。比较 `safeDrawing` 和系统栏、键盘、屏幕缺口的并集。测量父层已消耗的边距及最后可见基线。 |
| CV03 | 39 | 区分延迟列表第 96–98 行。滚动后在首个可见键前插入并恢复。分别检查分页偏移 −0.5、0、0.5 以及吸附阈值 0–1，后者默认 0.5。记录稳定后的页和偏移。 |
| CV04 | 24 | 第 656–657 行从 0 或 0–1 起步，轨道为 0–1，`steps` = 0。比较连续与分段移动、相等端点及反向输入。在拒绝输入的调用处单独验证 −1。记录滑块位置和朗读的范围。 |
| CV05 | 40 | 比较未选中、1900 年、2100 年和范围外相邻日期。在 00:00 和 23:59 改变地区和时制。保持选定时刻，比较显示的月、日和时段。 |
| CV06 | 26 | 保留同一资源 ID，切换地区和密度。比较格式化文字、选中的图像、固有尺寸及矢量着色。移除资源后重复，保留实际失败。 |
| CV07 | 74 | 第 124 行比较空字段与初始光标位于末尾的预填字段。编辑、恢复并放大字体。比对光标、选区、基线、尾部图标和可用的编辑操作。排除受保护文本。 |
| CV08 | 24 | 给第 416 行传入配色方案中的背景色和另一种不匹配的颜色。固定背景，改变局部内容色，分别检查继承值与最终前景色。 |
| CV09 | 47 | 在动画途中反向更改目标。记录起始、中间、中断、稳定帧和对应时刻，以及最近请求的目标。区分回调完成和绘制。 |
| CV10 | 25 | 限制容器，反转修饰符顺序，再改变对齐。逐次比较子项和图层边界、裁剪与命中区域。移除图层后再检查下一帧。 |
| CV11 | 22 | 按下后取消，再按下并松开。对比第 90 行的状态、反馈、无障碍焦点和触发次数。取消后操作不应保持触发。 |
| CV12 | 36 | 从稳定状态开始，双向慢拖至默认阈值 56 dp 的前、正中和后方。改变密度后重复。分开考虑速度影响，比对关闭、位置和下一操作。 |
| CV13 | 92 | 分别使用短内容和长内容，切换是否允许部分展开。检查测量后可达的锚点、遮罩范围、返回关闭与焦点恢复。 |
| CV14 | 73 | 从第 766 行隐藏的提示框开始，比较显示、关闭与锚点竞争。第 449–450 行在进度 0、0.5、1 读取菜单按钮的函数值。分别记录容器和图标。 |
| CV15 | 262 | 固定选中状态，分别或同时改变启用、按下与焦点。比较指定形状、实际轮廓、阴影、对比度、角色和点击区域。用多行标签重复。 |
| CV16 | — | 辅助方法第 2076、2078、2080 行比对 `BlurredEdgeTreatment` 与底层 `Shape`。在旁边放置对比色，比较省略、矩形与无界边缘。采样裁剪内外并记录设备 API 和半径。 |

每个用例分别保留声明输入、应用生效值与时刻、[模型目标](mobile-model.md)、绘制帧和独立参照。转换缺失时保留原单位与来源。仅靠声明或单张截图无法证明状态转移。
