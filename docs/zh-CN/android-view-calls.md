[English](../en/android-view-calls.md) | 简体中文 | [한국어](../ko/android-view-calls.md)

# Android Views · 加载后的调用

[SDK](android-sdk.md) · [XML](android-attribute-owners.md) · [视图用例](android-views.md) · [宿主](android-host.md) · [库调用](android-library-ui-calls.md)

先比较 [`members.tsv`](../evidence/android/view-calls/members.tsv) 第 2715、3539 和 3540 行的 `setTextSize`。从解析后的 XML 值开始，按顺序记录实际接收者的调用及 JVM 描述符。同名输入可能代表像素、缩放单位或被忽略的请求。下文说明 SDK 声明和选定源码分支。屏幕结果均未验证。

2026-12-29 · [dui `a750f2a0bd805cefe2f6dad3735af176dda9bc17`](https://github.com/de-novo/dui/commit/a750f2a0bd805cefe2f6dad3735af176dda9bc17) · [Google `37.2-r2` · `37.2-r1`](../evidence/android/entry/archives.tsv) · [`files.tsv`](../evidence/android/view-calls/files.tsv) · [`dui.tsv`](../evidence/android/view-calls/dui.tsv)

## 比较首个差异

固定构建、目标与运行 API、密度、文字缩放、主题、父级、焦点和时钟。比较全新启动、程序写入与相应用户操作。撤销并重建，分别更改主题和字号后重复。区分事件送达、最终值、模型、布局、各渲染器、独立基准与回归结果。下列行号位于固定 Java 源码包的 `src/android/` 下。

| 声明与源码行 | 首次比较 |
| --- | --- |
| [`TextView`](https://developer.android.com/reference/android/widget/TextView#setTextSize%28float%29) 4708–4728 · [`NumberPicker`](https://developer.android.com/reference/android/widget/NumberPicker#setTextSize%28float%29) 1753–1757 · `Paint` 1952–1953 | 两个控件都用 16。文本视图单参数使用 `sp`，双参数显式指定单位。自动大小启用时跳过此手动分支。选择器的注解要求正值，并将像素传给滚轮和编辑框。缩放后核对两处基线。原生绘制结果保留未知。 |
| `TextView` 5042–5045, 6529–6538, 6564–6574 · 3478–3479, 3495 | 用像素和显式单位比较 `setLineHeight` 的 0 和正值。负值列为拒绝输入用例。在 API 35 分别向 `setMinimumFontMetrics` 传对象与 `null`。核对下次测量和末行。保存引用本身无法证明重绘。 |
| `TextView` 7248–7251, 7611–7616, 12345–12347, 12398 · 3511–3512 | 比较字符串资源 ID 与数字文本。`setText(int)` 解析资源。`setSingleLine()` 调用真值分支。插入换行后显式恢复。在编辑框聚焦时检查转换后的文字、光标与高度。 |
| `EditText` 191–202 · `AbsSpinner` 281–295 · 2270–2271, 1881–1882 | `setSelection(1)` 指定文本偏移或适配器位置。更改文本或移除一行，布局后检查选择和焦点。对于动画变体，比较当前可见子项范围内外紧邻的目标。 |
| `ExpandableListView` 564–568, 600–612 · 2305–2307 | `setAdapter(ListAdapter)` 抛出异常。`setAdapter(ExpandableListAdapter)` 收到适配器时建立连接对象。检查空、填充、展开、分离状态与下一次组点击。同名桥接方法不足以选择重载。 |
| [`TimePicker`](https://developer.android.com/reference/android/widget/TimePicker#setHour%28int%29) 183–185, 204–206 · 3566, 3568 | 小时为 0–23，分钟为 0–59。源码在委派前分别限制二者。核对两个端点，在可调用时测试各越界一步。切换显示方式，比较可见时间与回调值。 |
| `ProgressBar` 1729–1768 · `ViewFlipper` 105–108, 173–193 | 在退出不确定模式前后写入超过上限的进度。第一次写入可能被忽略，之后会受范围限制。对翻页视图，启动后固定间隔并改变可见性。分别比较逻辑子项与采样帧。 |
| [`View`](https://developer.android.com/develop/ui/views/layout/custom-views/custom-drawing) 21454–21464, 21754, 26350, 29019, 29083 | 比较只更改 `width` 与调用 `setLayoutParams`。传入 `null` 会抛出异常。赋值时解析方向，存在父组则通知它，再请求布局。分别核对 `onMeasure`、`onLayout`、`onSizeChanged` 和 `onDraw`。绘制失效不一定改变几何。 |

## 阅读声明

[`classes.tsv`](../evidence/android/sdk/classes.tsv) · [`public`](../evidence/android/sdk/members.tsv) · [`members.tsv`](../evidence/android/view-calls/members.tsv) · [`parameters.tsv`](../evidence/android/view-calls/parameters.tsv) · [`versions.tsv`](../evidence/android/view-calls/versions.tsv)

`memberRow` 是从 1 起含表头的文件行号。`publicRow` 指向既有清单。83 个视图类型和 16 个参数类型中，SDK 有 3,778 个公开位置和 517 个受保护位置。子类可用的受保护入口与公开应用调用分开。四个类初始化方法和两个包级构造方法均不在两组内。后者属于 `InlineContentView` 和 `SplashScreenView`。此版本中两者均无公开构造方法。

| 匹配 | 数量 | 复核方式 |
| --- | --- | --- |
| `literal` | 4247 | 使用 `android.jar` 的二进制所有者、名称和描述符。在 `android-stubs-src.jar` 中去掉泛型实参后核对参数与结果拼写。嵌套类使用外层 Java 文件。`stubLine` 从 1 开始。未执行存根。 |
| `generic` | 6 | 保留存根中的 `T`。每个所有者与名称只有一个源码候选。并列保留已编译描述符。项目的类型实参仍待核对。 |
| `result` · `adapter` | 36 + 6 | 单列合成桥接方法。`nearRows` 指向本表中所有者、名称和参数类型相同的候选，仅对 `setAdapter` 比较参数个数。核实调用描述符。不添加动作或推定分派目标。 |
| `parameters.tsv` | 3787 | 每个源码声明的 `slot` 从 0 开始。参数与声明分别有 464 和 168 处可空性标记。近期引入的标记单列。缺少标记不能判定空值规则。 |
| `versions.tsv` | 4302 | 按类与字段或完整方法描述符核对 `data/api-versions.xml`。4,295 个位置中 3,239 个有本地元数据。另外 1,056 个追踪声明的父类及接口。7 个双重匹配均为 `requestLayout`，两者都保留。218 条祖先记录中的接收类晚于所引用的成员。无法由此推定本地重写日期。 |

原样保留 `36.1`、`37.0`、`37.1` 和 `37.2`。区分类与成员版本、类文件的弃用标记及弃用时间。在 4,253 个源码声明中有 652 个与其他声明重用所有者和名称，共 220 组。保留构造方法和参数顺序。

## 值约束与 XML 线索

[`annotations.tsv`](../evidence/android/view-calls/annotations.tsv) · [`symbols.tsv`](../evidence/android/view-calls/symbols.tsv) · [`paths.tsv`](../evidence/android/model/views/paths.tsv) · [`uses.tsv`](../evidence/android/attribute-owners/uses.tsv)

在 `data/annotations.zip` 的每个包 XML 内从 1 起读取 `item`。428 个条目含 432 个注解。其中 2 个属于类，另有 430 个关联到 412 个成员行，含受保护用例。保留 `CallSuper`、线程、单位、资源类型、尺寸及开区间端点。仅有声明范围无法确定越界处理。此处缺少 `GLSurfaceView` 与 `InlineContentView` 的包 XML。

124 个 `IntDef` 记录包含对 291 个整数字段的 528 次引用。用声明二进制名和有符号值在 `symbols.tsv` 中核对各 `fields` ID。保留单项和显式 `flag=true` 组合。这里 `getFitInsetsTypes` 和 `setFitInsetsTypes` 的列表均为空。不能据此判定只允许 0。

从 926 个公开和 13 个受保护的设置方法中除去 6 个桥接和 3 个静态宿主方法。930 个实例声明中有 3 个无参数，89 个有多个参数。将 `set` 后的首字母转为小写，得到 407 个与公开 XML 名称一致的拼写。其中 246 个有属性路径，另外 161 个没有。523 个名称不匹配的声明中，`setMinimumFontMetrics` 有方法路径，522 个在此两种线索都没有。确定属性能否表达该调用前先保留所有者与重载。

## 选择用例

这 26 个起点按接收者、名称与种类选择。读取可能有副作用，设置也可能被忽略。指定模型角色前检查实际分派。嵌入表面止于 Android 边界。

| `trial` | 行 | 屏幕对照项 |
| --- | --- | --- |
| `construct` | 295 | 在不同主题的两个父级中创建视图。比较默认样式属性、回退样式资源与显式值，然后重新绑定。 |
| `params` | 128 | 在不同父级下复用子项。比较复制参数、修改字段与重新赋值对象，核对下一次测量。 |
| `window` | 98 | 仅更改边距掩码或窗口字段。重新布局后检查生效的窗口配置、裁剪和可点区域。 |
| `children` | 78 | 插入、重排并移除子项。记录重新附加前后的父级标识、绘制顺序、重叠、焦点和命中对象。 |
| `geometry` | 280 | 固定内容，将一侧边界改变一个像素。分别记录测量约束、报告尺寸、基线与最终边框。 |
| `paint` | 137 | 替换一项可绘制对象状态。区分脏区、绘制回调与实际合成像素，比较父子裁剪。 |
| `text` | 128 | 交替使用资源和字面文字。固定字体、方向和可用宽度，比较调整大小后的样式区间、基线、换行和选区。 |
| `style` | 138 | 颠倒对同一显示区域的两次写入顺序。比较状态变化后的着色、变换、透明度与裁剪。 |
| `write` | 227 | 设置值，再次设置同一值，然后还原。核对下一帧、可用操作或无障碍节点是否变化。 |
| `change` | 147 | 比较程序性更改与一次用户操作。分别检查回调、逻辑选择、显示指示器和下一操作。 |
| `adapter` | 17 | 换入外观相同而 ID 不同的数据。比较下次布局后的选中状态、复用行内容和监听方。 |
| `scroll` | 184 | 请求移至屏外条目并中途打断，比较请求位置、已消费距离、最终可见范围和保留的焦点。 |
| `focus` | 177 | 在附加前后请求焦点。切换输入法并移除目标。比较实际接收者、编辑选区与键盘边界。 |
| `semantics` | 173 | 更改合成内容的标签、动作或敏感性。将导出节点、事件和后续无障碍操作与绘制分开比较。 |
| `listen` | 147 | 注册、替换并移除监听器，重复一项操作。先检查接收者与事件次数，再归因可见变化。 |
| `dispatch` | 143 | 在重叠目标上比较按下、取消和结束。分别记录接收者、返回值、回调与重绘。 |
| `callback` | 102 | 对基本控件与子类施加相同输入。核对回调顺序、所需父类调用与每次调用前后状态。 |
| `lifecycle` | 145 | 分离、重建并恢复。比较有无稳定 ID 的状态。记录每次回调时的实际附加与可见性。 |
| `timing` | 78 | 记录请求时间、首次变化帧与末帧。中途取消或分离。与同一时钟下的全新运行比较。 |
| `command` | 27 | 调用操作前先核对实际接收者和前提。记录返回或拒绝结果，再查找屏幕变化。 |
| `read` | 641 | 在动作前和布局后读取。与独立画面或节点对照。不得自动把返回值转为输入。 |
| `field` | 1 | 对 `QuickContactBadge` 使用合成联系人。若可用则观察受影响的选择列表。区分受保护字段与公开设置方法。 |
| `symbol` | 418 | 先找使用方。不同所有者的相等数值仍须分开，尤其是掩码与资源 ID。 |
| `bridge` | 42 | 核对描述符与实际分派目标。桥接方法不能让一次手势被计成两次操作。 |
| `host` | 339 | 记录 Android 边界、表面范围、裁剪、可用内容和回退结果。缺少对应宿主时，外部帧和设备操作保持未验证。 |
| `context` | 5 | 诊断及调度线索仅在解释观测失败或缺失时保留。 |
