[English](../en/android-library-resources.md) | 简体中文 | [한국어](../ko/android-library-resources.md)

# Android Views · 控件样式与状态颜色

[库](android-libraries.md) · [库调用](android-library-ui-calls.md) · [宿主输入](android-view-host.md) · [模型](mobile-model.md) · [绘制与过渡](android-library-artwork.md)

**追踪按下开关时的输入。** `styles.tsv` 第 1430 行的 `Widget.Material3.CompoundButton.MaterialSwitch` 有 12 项，包含 `thumbTint`。沿 `@color/mtrl_switch_thumb_tint` 找到 `selectors.tsv` 第 266 行。在 `states.tsv` 中取 `selectorRow=266` 的行。按选中、启用、按下的顺序读位。

[`styles.tsv`](../evidence/android/library-resources/styles.tsv) · [`items.tsv`](../evidence/android/library-resources/items.tsv) · [`chains.tsv`](../evidence/android/library-resources/chains.tsv) · [`selectors.tsv`](../evidence/android/library-resources/selectors.tsv) · [`states.tsv`](../evidence/android/library-resources/states.tsv) · [`scalars.tsv`](../evidence/android/library-resources/scalars.tsv) · [`refs.tsv`](../evidence/android/library-resources/refs.tsv)

| 位 | 首个匹配项 | 宏指向的主题输入 | 检查项 |
| --- | --- | --- | --- |
| `000`, `001` | 1 | `?attr/colorOnSurface` | 禁用且未选中。保留透明度引用。 |
| `100`, `101` | 2 | `?attr/colorSurface` | 禁用且选中。此处按下位不影响匹配。 |
| `111` | 3 | `?attr/colorPrimaryContainer` | 选中时按住。 |
| `110` | 4 | `?attr/colorOnPrimary` | 选中且未按下。 |
| `011` | 5 | `?attr/colorOnSurfaceVariant` | 未选中时按下。 |
| `010` | 6 | `?attr/colorOutline` | 未选中且未按下。 |

`chains.tsv` 按 1430 → 433 → 270 行追踪到框架边界。只取无条件父级时有 17 个不同属性名，其中 5 个继承，3 个先前的声明被覆盖。图标大小指向 16dp。分别检查图标、轨道和装饰的着色，再检查 [LC01](android-library-ui-calls.md) 的动画。开关可能自行构造状态数组。先核对数组和主题值再判断颜色。

## 按上下文解析输入

[dui `dc5ea8a846d1daf25f51649f1b7f9ffcc350ec92`](https://github.com/de-novo/dui/commit/dc5ea8a846d1daf25f51649f1b7f9ffcc350ec92) · [Android 37.2](../evidence/android/entry/archives.tsv) · [AAR](../evidence/android/libraries/modules.tsv) · [`dui.tsv`](../evidence/android/library-resources/dui.tsv) · [`files.tsv`](../evidence/android/library-resources/files.tsv) · [`other-pins.tsv`](../evidence/android/library-resources/other-pins.tsv) · [`sources.tsv`](../evidence/android/library-resources/sources.tsv)

在控件上下文中检查应用合并后的资源、当前主题及覆盖层。按实际配置分别选择资源。读取样式属性时按直接 XML 值、视图样式、默认样式、主题的顺序核查。`defStyleAttr` 为 0 或主题中不存在时回退到 `defStyleRes`。再单独检查后续设置调用和文本跨度。区分命名空间、单位、`@null`、`@empty` 和省略值。

[Resources.Theme](https://developer.android.com/reference/android/content/res/Resources.Theme) · [Styles and themes](https://developer.android.com/develop/ui/views/theming/themes) · [Configuration](https://developer.android.com/guide/topics/resources/providing-resources) · [ColorStateList](https://developer.android.com/guide/topics/resources/color-list-resource)

| 范围 | `pin` | `compare` | 计数依据 |
| --- | --- | --- | --- |
| 样式 | 1762 | 1756 | 按模块和配置区分的名称。每组有 1513 个名称，含父级、主题及文本外观。 |
| 父级 | 1070 / 322 / 201 / 169 | 1070 / 320 / 199 / 167 | 依次为显式库父级、点分名称推导、显式框架父级、显式空白。 |
| `Widget.*` | 503 + 26 | 503 + 24 | 无条件与有限定条件的声明。Core 对照组取消了通知操作样式单独的 API 21 变体。 |
| 项目 | 7872 | 7868 | 每个样式条目的名称和值。没有条目的样式也能更换父级。 |
| 标量 | 2704 | 2700 | `values*` 文件内的尺寸、颜色、宏、整数、布尔值和可绘制值。保留单位和格式，包括 `dimen` 下的浮点数。 |
| 颜色列表 | 273 / 872 | 265 / 847 | 文件与有序条目。其余 29 个[宿主归档](android-view-host.md) 未增加样式声明或颜色列表。 |

17 个库模块涵盖 31 个版本。即使源文件不同，记录的声明相同时也以 `both` 共用。文件和表行从 1 起算，含 TSV 表头。沿 `pinFile` 或 `compareFile` 找到归档及内部文件摘要。每个控件的 `baseRows` 从指定声明沿无条件父级查找。`allRows` 还包括备选项。529 个固定组起点中 257 个有多条结构路径。配置规则可能排除整条路径。仅凭父级路径无法确定应用最终取值。

4844 个引用键中 529 个匹配框架字段，1011 个有[属性候选](../evidence/android/libraries/attributes.tsv)，3102 个指向本页的样式、标量或颜色表，200 个止于库的 `R.txt` 符号（模块和行号）。选择器 272 中的 `?attr/android:textColorPrimary` 和 `?attr/android:textColorSecondary` 命名空间顺序特殊。核对编译资源前保留原拼写。`-` 表示缺失或不适用。

## 不预设应用状态的选择器检查

逐个文件按 `bitOrder` 中的标志检查缺失（0）和存在（1）。取首个满足必需标志存在且排除标志不存在的项。`*` 表示无标志的唯一组合。此处颜色、透明度和 `lStar` 作为取值输入。对照原始构建检查属性 ID、资源加载实现、API 级别和传入状态。分开记录 Android 和兼容库的透明度字段。

固定组有 2091 种组合，对照组有 1997 种。两组均有 9 个列表的 24 项被更早的相同或更宽条件覆盖。15 个列表没有无条件项，其中 13 个覆盖全部组合，2 个各剩一种。未匹配时检查调用者传给 [getColorForState](https://developer.android.com/reference/android/content/res/ColorStateList) 的回退值。以上是静态条件比较。可达性、默认色和最终像素仍需单独证据。

| 用例 | 表与行号 | 改变一个输入再比较 |
| --- | --- | --- |
| LR01 | `styles.tsv` 1351, 510, 586 | `TabLayout` 默认填充，横屏及最小宽度 600dp 条件下居中。测试 599dp 和 600dp，旋转后检查指示器宽度和选中的标签。 |
| LR02 | `styles.tsv` 1644, 579 | 操作栏 `PrimarySurface` 在两处都有 0 个条目。夜间父级从 `Primary` 变为 `Surface`。重建后比较背景、标题与图标着色。 |
| LR03 | `styles.tsv` 1501, 511 | 在选择文字较长时旋转日历。横屏声明自动字号上限 `32sp` 和顶部内边距 `0dp`。另行增大文字缩放，记录行数、裁剪及焦点。 |
| LR04 | `styles.tsv` 1373, 608 | 在 API 28 前后检查底部导航。限定样式的两项轮廓阴影色均引用透明色。分别保留高度、形状和选中状态。 |
| LR05 | `selectors.tsv` 119, 138 | 区分列表上方辅助文字的 `android:checked`（`0x01010106`）和 `android:state_checked`（`0x010100a0`）。选中后禁用。对单选按钮着色比较位置 1 和 2，再比 3 和 7。记录实际状态 ID 及所选项。 |
| LR06 | `selectors.tsv` 142, 172 | 检查普通条目波纹的 `000` 和时间选择按钮背景的 `10`。记录传入的回退色和状态是否可达。更换主题再试。 |

分别记录最终来源和值、转换概念、测量几何、绘制结果和独立比较。本次分析未运行应用、宿主或查看器。重放和支持结论均未验证。
