[English](../en/android-library-ui-calls.md) | 简体中文 | [한국어](../ko/android-library-ui-calls.md)

# Android Views · 库控件与调用

[库输入](android-libraries.md) · [宿主前提](android-view-host.md) · [框架调用](android-view-calls.md) · [XML](android-attribute-owners.md) · [样式与颜色](android-library-resources.md)

**先看 `LC13`。** `members.tsv` 第 4014 行只列一次 `setOffscreenPageLimit(int)`。对照 `choices.tsv` 第 344–345 行和 353–354 行。两个版本的 `ViewPager2` 都接受 `-1`（默认保留策略）或大于等于 1 的整数，拒绝 0。若对两个注解取交集，所有合法输入都会消失。分别记录特殊值、范围、异常及当前页。

[dui `1284a0496caa86f3ac42f4bd7da8131f8a6e590c`](https://github.com/de-novo/dui/commit/1284a0496caa86f3ac42f4bd7da8131f8a6e590c) · [AAR + sources](../evidence/android/libraries/modules.tsv) · [Android 37.2](../evidence/android/entry/archives.tsv) · [`dui.tsv`](../evidence/android/library-calls/dui.tsv)

[`cases.tsv`](../evidence/android/library-calls/cases.tsv) · [`members.tsv`](../evidence/android/library-calls/members.tsv) · [`choices.tsv`](../evidence/android/library-calls/choices.tsv) · [`symbols.tsv`](../evidence/android/library-calls/symbols.tsv)

## 哪些调用影响这个界面

每行提出一项比较。`cases.tsv` 按模块、版本、文件、含首尾的行号及文件摘要定位 45 个源码区间。从同一保存状态改变一项输入，记录是否被拒绝。等布局或指定的过渡结束，再比较下一步操作。所有观测均未验证。

| 用例 | 接收对象 | 输入、边界与观测 |
| --- | --- | --- |
| LC01 | [`SwitchCompat`](https://developer.android.com/reference/androidx/appcompat/widget/SwitchCompat) · [`MaterialSwitch`](https://developer.android.com/reference/com/google/android/material/materialswitch/MaterialSwitch) | 对比挂接前和带窗口令牌完成布局后的选中操作，分别记录滑块直接定位与 250 ms 动画请求，再读取选中状态和说明。单独改变标签显示、最小宽度、轨道分割、图标及轨道装饰。 |
| LC02 | [`ChipGroup`](https://developer.android.com/reference/com/google/android/material/chip/ChipGroup) · `MaterialButtonGroup` | 未解析到值时，单行、单选和强制选择均回退到假。对比 `setSingleSelection(boolean)` 与 `BoolRes` ID，尝试取消最后一个选中的标签。以 px 改变按钮间距，比较下一次布局。 |
| LC03 | `MaterialAutoCompleteTextView` | 保持同一适配器。对比普通下拉框与触摸探索或库的开关控制检测选中的模态弹窗。记录弹窗归属、焦点和选项。 |
| LC04 | [`Barrier`](https://developer.android.com/reference/androidx/constraintlayout/widget/Barrier) | RTL 下 `START` 从左侧变到右侧。将参照视图设为 `GONE`，切换是否包含它，并在两种密度下比较 `setDpMargin` 与 px。属性读取回退到 `LEFT`、真、0。保留请求方向和解析后的方向。 |
| LC05 | `ShapeableImageView` | 先改变图像内容内边距，再改变视图相对内边距。反转方向，对比图像矩形、外框、遮罩和描边。设置绝对内容内边距会清除相对值。 |
| LC06 | [`RecyclerView.Adapter`](https://developer.android.com/reference/androidx/recyclerview/widget/RecyclerView.Adapter) | 注册观察者之前调用 `setHasStableIds`。注册后再次调用应出现 `IllegalStateException`。另行更改恢复策略，重排后记录行标识、选中项和滚动锚点。 |
| LC07 | `ListItemLayout` | 选择要显示的视图或方向。对照有无动画时的 `STATE_CLOSED`、`STATE_OPEN` 和 `STATE_SWIPE_PRIMARY_ACTION`。分别测试无效状态、缺少配对子项和对应方向无目标。在解释偏移量前记录是否拒绝。 |
| LC08 | `BottomSheetDragHandleView` | 未绑定底部面板行为时辅助调用返回假。绑定后改变贴合内容和跳过半展开的条件，检查请求状态、静止位置以及下一个无障碍操作。 |
| LC09 | `ExploreByTouchHelper` | 为虚拟子项提供文本或说明及父级或屏幕坐标的边界。分别省略一对信息，或直接加入无障碍焦点设置或清除动作。将失败与子项绘制、键盘焦点分开检查。 |
| LC10 | `DrawerLayout` · `ActionBarOverlayLayout` | 从 1.1.1 到 1.2.0，受限的 `setChildInsets` 首个参数由 `Object` 变为 `WindowInsetsCompat`。对比顶部嵌入量、状态栏背景与内容边界。分别检查 AppCompat 对 `fitSystemWindows` 的重写和 `onApplyWindowInsets`。 |
| LC11 | [`CoordinatorLayout.Behavior`](https://developer.android.com/reference/androidx/coordinatorlayout/widget/CoordinatorLayout.Behavior) | 1.4.0 为 `onRequestChildRectangleOnScreen` 加入请求来源。基类重载委托给旧形式。在相同矩形和立即处理标志下对比重写。记录处理请求的回调和子项移动情况。 |
| LC12 | `TextAppearanceSpanCompat` | AppCompat 1.8.0 新增文本跨度。对比缺少字体和加载完成后的测量与绘制。API 29 及以上已有平台跨度字体时不会进行兼容替换。先复查换行再判断绘制差异。 |
| LC13 | [`ViewPager2`](https://developer.android.com/reference/androidx/viewpager2/widget/ViewPager2) | 在 1.0.0 和 1.1.0 中从 `-1` 开始，设置 1，尝试 0 和 `-2`，再恢复 `-1`。空闲时区分已挂接的屏外子项与可见页。记录适配器和布局策略。 |
| LC14 | [`Snackbar`](https://developer.android.com/reference/com/google/android/material/snackbar/Snackbar) | 区分无限期 `-2`、短时 `-1`、长时 0 与正数时长。从 API 29 起记录有限请求的建议超时。旧版本中同时存在操作与触摸探索时可能变为无限期。对比消失、焦点和后续可用操作。 |

## 查找匹配的声明

[`families.tsv`](../evidence/android/library-calls/families.tsv) · [`classes.tsv`](../evidence/android/library-calls/classes.tsv) · [`members.tsv`](../evidence/android/library-calls/members.tsv) · [JVM](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html#jvms-4.7.20) · [AppCompat](https://developer.android.com/jetpack/androidx/releases/appcompat) · [JSpecify](https://jspecify.dev/docs/user-guide/)

按两组已记录的版本分别查看 17 个[库模块](../evidence/android/libraries/modules.tsv)。在 31 个模块版本中保留具有公开类标记且父类链到达指定根的二进制类。列出直接声明的公开和受保护字段、构造函数及方法。在声明类上查找继承调用。34 个根覆盖所选控件与相关界面行为。独立接口契约、其他辅助项和应用类仍需项目证据。

| 计数 | `pin` | `compare` | 含义 |
| --- | --- | --- | --- |
| 所属类 | 296 | 299 | 模块、版本和二进制名组成 450 个组合。两组各有 5 个受保护的嵌套类型。对照组另有 2 个局部类。 |
| `bound` / `via` | 39 / 31 | 39 / 31 | 31 个视图名和其他 8 个名称准确匹配[绑定](../evidence/android/libraries/bindings.tsv)。`via` 只找到祖先。226 / 229 个均无匹配。 |
| 成员 | 7959 | 8013 | 去掉合成项后剩下 6838 / 6889 个公开声明和 569 / 570 个受保护声明。 |
| `setter` / `listener` | 2102 / 243 | 2115 / 247 | 名称用于定位。按描述符和调用点确定实际控件与影响。 |
| [`RestrictTo`](https://developer.android.com/reference/androidx/annotation/RestrictTo) | 1160 | 1159 | 按包、类或成员注解核查范围。另查嵌套访问与源码可见性。 |
| [`RequiresApi`](https://developer.android.com/reference/androidx/annotation/RequiresApi) | 146 | 143 | 类或成员标记。检查实际目标与运行条件。各项计数可重叠。 |

使用二进制名、成员名、种类与完整 JVM 描述符。8015 个键中 7957 个两组共有，2 个仅在固定组，56 个仅在对照组。缺少直接声明时仍可能继承。`pinClass` 和 `compareClass` 为从表头 1 起算的文件行号。`-` 表示缺失或不适用。`arity` 统计描述符的参数。`Integer` 保存已有的有符号整型常量。`Role` 区分合成成员、字段、构造函数后再按名称分类。

共有键中 7150 个的已记录成员信息相同。711 个对齐顶层 JSpecify 类型位置与声明槽位后标签相同（`mark-site`）。其余 96 处差异中 95 处涉及注解，1 处是 `ComponentDialog.onBackPressed` 弃用。保留嵌套类型位置。`0=` 等从 0 起算的前缀表示参数。对比 AndroidX、JetBrains 和 JSpecify 标记及位置。缺失标记不能确定可空性。运行时是否等价仍需验证。

## 追溯取值来源

[`choices.tsv`](../evidence/android/library-calls/choices.tsv) · [`symbols.tsv`](../evidence/android/library-calls/symbols.tsv) · [`IntDef`](https://developer.android.com/reference/androidx/annotation/IntDef) · [`IntRange`](https://developer.android.com/reference/androidx/annotation/IntRange)

按类行号、XML 文件、从 1 起算的项目编号和槽位追踪 `annotations.zip`。354 个标记中 344 个可按描述符定位，10 个还需泛型 `Signature`。224 个对应公开声明，4 个受保护，25 个包内可见，101 个私有。只有前两组有 `memberRow`。341 个 `IntDef` 标记包含 58 组标志。其余 13 个范围标记需结合特殊值和判断条件检查。

1190 处引用指向 262 个全限定符号、323 个按版本区分的字段和 24 个不同整数值。保留完整符号和所属类。相同数字可表示方向、模式、时长或状态。标志组合受具体控件约束。整数注解本身无法预测拒绝、限幅或产生新帧。

可执行后将原应用与独立采集的基准比较。保存实际版本、主题、文字缩放、方向、输入顺序、可见边界及下一步操作。每次改变一项环境设置后重复 `LC01` 和 `LC03`。分别核查[模型](mobile-model.md)、布局和各查看器。宿主、解析值或参照缺失时该步骤仍未验证。
