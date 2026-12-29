[English](../en/android-compose-overloads.md) | 简体中文 | [한국어](../ko/android-compose-overloads.md)

# Compose UI · 重载、接收者和省略的输入

[SDK 所属类](android-compose-sdk.md) · [界面对比](android-compose.md) · [宿主](android-host.md) · [输入](android-inputs.md) · [值的来源](android-compose-values.md)

**应用调用了哪个 `clickable`？** 从项目依赖和准确描述符入手。`CM0184` 的 `interactionSource` 可以省略，默认为 `null`。`CM0183` 中的 `interactionSource` 和 `indication` 都可空，声明中均没有默认值。分别追踪两个调用点。对比禁用前后的反馈来源、按住状态、焦点、角色和下一步操作。

[dui `79667a7f22bc4a9958acbbdba13e1ba8be7f91bf`](https://github.com/de-novo/dui/commit/79667a7f22bc4a9958acbbdba13e1ba8be7f91bf) · [Android artifacts](../evidence/android/compose/modules.tsv) · [ABI](../evidence/android/compose/abi.tsv) · [Kotlin](../evidence/android/compose/sources.tsv) · [`dui.tsv`](../evidence/android/compose-overloads/dui.tsv)

[`members.tsv`](../evidence/android/compose-overloads/members.tsv) · [`positions.tsv`](../evidence/android/compose-overloads/positions.tsv) · [`declarations.tsv`](../evidence/android/compose-overloads/declarations.tsv) · [`slots.tsv`](../evidence/android/compose-overloads/slots.tsv) · [`delegates.tsv`](../evidence/android/compose-overloads/delegates.tsv)

## 定位源声明

在 15 个稳定 Android 归档（1.13.1 和 Material 3 版本 1.5.0）中核查 [1018 个反向条目](../evidence/android/compose/reverse.tsv)。沿用上次选择的两种形态，含 580 个可组合函数形态和 438 个修饰符形态。另有 11 个修饰符也标记 `@Composable`。同时保留这两个事实。宿主固定版本和其他预发行版见[版本对照](android-compose-sdk.md)。

| 步骤 | 范围 | 证据与限制 |
| --- | --- | --- |
| `member` | 1018 | 保留二进制所属类及 JVM 描述符。846 个按形态和已有名称筛选后只有一个候选，130 个使用源码行线索，36 个区分抽象声明，5 个对比函数参数形态，1 个借助默认实现辅助项。 |
| `declarationRow` | 977 | 除 977 个直接声明外，40 个条目经 69 步委托，`CM2111` 指回 `CM2109`。确定能否调用前检查源码所有者的可见性、显式启用要求与重写链。 |
| `position` | 7754 | 源码参数出现 5488 次，扩展接收者 455 个，分派槽位 1 个，组合器位置 591 个，后续槽位 1219 个。624 个没有对应的局部名称，含 83 个源码参数位置。保留这些缺口。 |
| `ordinal` | 5443 | 3367 个位置有本地默认值，其中 708 个显式默认为 `null`。2076 个没有本地默认值，含 4 个可变参数。重写可继承默认值。检查 Kotlin 实际选择的声明。 |
| `question` | 988 | 974 个外层问号中 187 处无本地默认值。另有 12 处修饰回调的返回值，2 处修饰可变参数元素。泛型上没有标记也无法保证代入类型的可空性。 |

表头是第 1 行，位置和序号从 0 开始。`first` 和 `through` 包含参数列表或槽位的首尾行。`-` 表示缺失或不适用。`defaultKind` 记录语法形式。有名称时标明引用或调用目标。值需在应用中求取。有默认值的直接声明中有 1374 处源码类型末尾无问号却有 JVM `Nullable` 标记。不能仅凭二进制标记允许调用点显式传入 `null`。

`CM0556` 将 `weight` 委托给 `CM0551`。对比 `ColumnScope` 的 `CM0547` 和 `RowScope` 的 `CM0687`。测试权重 0 和正值，省略 `fill`（真）与传假。检查主轴剩余空间与兄弟项。先前缺少同名线索的 28 项和偶然同名的 8 项来自流式布局委托。另有 4 项转发宽度或高度比例。

[Functions](https://kotlinlang.org/docs/functions.html) · [Delegation](https://kotlinlang.org/docs/delegation.html) · [JVM local variables](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html#jvms-4.7.13) · [Composable](https://developer.android.com/reference/kotlin/androidx/compose/runtime/Composable) · [Modifiers](https://developer.android.com/develop/ui/compose/modifiers)

## 选择界面对比用例

[`unlinked.tsv`](../evidence/android/compose-overloads/unlinked.tsv) · [`scenarios.tsv`](../evidence/android/compose-overloads/scenarios.tsv) · [`ranges.tsv`](../evidence/android/compose-overloads/ranges.tsv) · [Review](../evidence/android/compose/review.tsv) · [Trials](android-compose.md)

先从原来没有路径线索的 258 项中分出 8 个检查或测试线索。余下 131 个内部声明、113 个显式公开候选、3 个未标明可见性、2 个重写和 1 个分派辅助项。131 项沿用原界面分组并检查调用者。下表安置其余 127 项，包括辅助项。支持判定不变。

| 用例 | 条目 | 改变输入并记录结果 |
| --- | --- | --- |
| [OC01](https://developer.android.com/develop/ui/compose/graphics/draw/modifiers) | 5 | 对比有说明的 `Canvas`（`CM0181`）与无说明（`CM0182`）。保持绘制内容，改变边界，另试省略内容绘制。分别检查像素和语义。 |
| [OC02](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/tap-and-press) | 13 | 交换内边距与 `clickable` 顺序。按住内边距边缘内外，比较范围、反馈、长按、禁用状态及选中状态归属。 |
| [OC03](https://developer.android.com/develop/ui/compose/accessibility/merging-clearing) | 4 | 对比拆分、合并与清除后代。`mergeDescendants` 默认为假。对比 `progressSemantics` 的不确定状态与 0–1 范围、0 步和越界值。区分暴露的进度和填充像素。 |
| [OC04](https://developer.android.com/develop/ui/compose/migrate/interoperability-apis/views-in-compose) | 4 | `AndroidView` 有简短和可复用两种形式。比较省略 `onReset`（`null`）与传回调。滚出后返回再移除。跟踪创建、重置、更新、释放及表面边界。仅凭表面句柄无法得到像素。 |
| OC05 | 15 | 对比选择、传输接受与拒绝、手写和文字菜单。核对光标、选区、下一步操作及平台输入边界。 |
| [OC06](https://developer.android.com/develop/ui/compose/touch-input/focus/change-focus-behavior) | 16 | 离开焦点组，删除原焦点项再返回。检查回退目标、滚动请求、高亮和键盘操作。 |
| [OC07](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/scroll) | 12 | 在嵌套滚动边界对比消耗位移、父级移动、取消和停留位置。仅在存在时加入旋转输入。 |
| [OC08](https://developer.android.com/develop/ui/compose/graphics/draw/overview) | 4 | 变换矢量组。分开记录路径、裁剪、变换原点和动画属性。 |
| [OC09](https://developer.android.com/develop/ui/compose/lists) | 4 | 重排带键条目并滚动。区分位置、持久键、保留项和可见边界。 |
| OC10 | 7 | 对比 Material 抽屉、导航、标签及背景面板状态。记录遮罩、选中项、焦点和返回操作，再单独核查 Material 3 对应项。 |
| OC11 | 4 | 在下拉阈值前后松开，区分位移、缩放、刷新回调和刷新状态。 |
| OC12 | 10 | 反转修饰符链并替换局部提供者。复查尺寸、绘制顺序及操作区域。保留键和接收作用域。 |
| OC13 | 8 | 裁剪后显示子项。比较放置、全局边界和可见性回调。`CM2331` 默认为 0 ms 和可见比例 1。 |
| OC14 | 7 | 对系统手势区域和敏感内容检查系统适用条件及采集策略。参照无法提供的受保护内容保持缺失。 |
| OC15 | 4 | 声音、保持唤醒及帧率偏好推迟到具体用例需要时。不做性能测量或视觉支持判定。 |
| OC16 | 10 | 分出此前 8 个工具线索及 `Wrap`、`toolingGraphicsLayer`。计入控件前先对比没有预览包装的真实界面。 |

这些是依据 Kotlin 源码写法、编译位置和记录版本得到的静态候选。重载选择需由项目编译器确认。更改主题和文字缩放后重复所选输入。仅凭名称、描述符或回调匹配无法确定运行、转换、绘制、独立比较或回归。以上均未验证。
