[English](../en/flutter-semantics.md) | 简体中文 | [한국어](../ko/flutter-semantics.md)

# Flutter 无障碍契约

可见标题、语义标签与语音播报可能不同。逐视图、逐帧追踪三种标识。保留源码声明、已挂载子树与拥有自身父子关系的暴露语义节点。记录合并、拆分与移除。对照[组件用例 W32–W41](flutter-widget-scenarios.md) 和[输入检查](flutter-input.md)。本次分析未运行无障碍服务。

## 构造函数输入

在 [2339f351f](https://github.com/de-novo/dui/tree/2339f351fb600c0e64310644f3f2028d1c2e40ad) 按 [Flutter 3.50.4 基准](flutter-audit.md)对照 [`Semantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7816) 的 84 个参数与 [`SliverSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4427) 的 84 个参数。后者把可选 `child` 换成必需 `sliver`。两者 4 个开关默认 `false`，`validationResult` 默认 `SemanticsValidationResult.none`。其余可选参数默认 `null`。

| Σ | 参数 | 检查 |
| --- | --- | --- |
| 2 | `key`, `child` | 追踪组件标识与嵌套内容。仅靠键无法标识合并节点。 |
| 4 | `container`, `explicitChildNodes`, `excludeSemantics`, `blockUserActions` | 4 个开关分别控制节点创建、子项边界、后代语义与用户操作阻止。 |
| 8 | `enabled`, `checked`, `mixed`, `selected`, `toggled`, `expanded`, `isRequired`, `inMutuallyExclusiveGroup` | 区分缺失与显式假值，分别追踪勾选、混合、开关与选中。 |
| 9 | `button`, `slider`, `keyboardKey`, `image`, `link`, `linkUrl`, `header`, `headingLevel`, `role` | 同时保留标志与角色。URI 需要链接标志，提供的标题级别为 1–6。 |
| 7 | `textField`, `readOnly`, `obscured`, `multiline`, `inputType`, `maxValueLength`, `currentValueLength` | 区分字段特征、键盘提示与长度报告。隐去敏感值。 |
| 5 | `focusable`, `focused`, `accessibilityFocusBlockType`, `hidden`, `hitTestBehavior` | 比较可聚焦性、实际焦点、无障碍焦点排除、隐藏与语义命中策略。 |
| 3 | `scopesRoute`, `namesRoute`, `liveRegion` | 记录导航中的路由边界、名称来源与实时更新。 |
| 6 | `identifier`, `traversalParentIdentifier`, `traversalChildIdentifier`, `sortKey`, `tagForChildren`, `controlsNodes` | 区分测试标识、遍历关系、排序组、子标签与受控节点标识。 |
| 10 | `label`, `attributedLabel`, `value`, `attributedValue`, `increasedValue`, `attributedIncreasedValue`, `decreasedValue`, `attributedDecreasedValue`, `hint`, `attributedHint` | 5 对中每对至多提供一种形式。保留范围及区域或拼读属性。 |
| 5 | `tooltip`, `onTapHint`, `onLongPressHint`, `textDirection`, `localeForSubtree` | 比较操作提示、工具提示、实际方向和区域。 |
| 3 | `validationResult`, `minValue`, `maxValue` | 按角色解读前保留校验状态与最小、最大值的原始字符串。 |
| 17 | `onTap`, `onLongPress`, `onScrollLeft`, `onScrollRight`, `onScrollUp`, `onScrollDown`, `onIncrease`, `onDecrease`, `onCopy`, `onCut`, `onPaste`, `onDismiss`, `onDidGainAccessibilityFocus`, `onDidLoseAccessibilityFocus`, `onFocus`, `onExpand`, `onCollapse` | 17 个回调无参数。区分触发与后续状态变化。 |
| 5 | `onMoveCursorForwardByCharacter`, `onMoveCursorBackwardByCharacter`, `onSetSelection`, `onSetText`, `customSemanticsActions` | 光标回调接受是否延伸选择的布尔值，其余分别接收选区、字符串和自定义操作回调映射。 |

[`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1721) 接受 78 个参数，与默认组件共享 75 个名称，用 `hintOverrides` 合并 2 个操作提示并增加 `onMoveCursorForwardByWord` 与 `onMoveCursorBackwardByWord`。78 个中只有 `validationResult` 默认非空。[盒](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7904)与 [Sliver](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515) 的 `fromProperties` 构造函数各有 8 个参数。使用 `key`、即使在 Sliver 也可选的 `child`、4 个开关、`localeForSubtree` 和必需的 `properties`。仍需遵守 Sliver 渲染契约。

### 条件检查

- [属性的 7 条断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1806)覆盖 5 对文本、标题级别与链接依赖。[数据的 35 个参数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1105)属于后续阶段。此处允许标题级别 0 表示缺失，非空工具提示或带属性的文本需要方向。
- [渲染注解](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4949)要求路由作用域有显式子节点，勾选和开关同时为真会触发断言。[混合状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6530)在勾选后应用。保留两项输入和枚举结果。仅将混合设为假不会设置勾选值。
- [焦点设置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6584)区分缺失、可聚焦但未聚焦和已聚焦。[注解顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5008)先应用 `focusable` 再应用 `focused`。即使声明冲突也要观察最终标志。

## 解析后的角色检查

按[节点更新断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4216)中的[框架检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L162)划分全部 34 个[角色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L361)。条件针对该调试路径，发布校验与设备播报另行验证。

| Σ | `SemanticsRole` | 调试条件 |
| --- | --- | --- |
| 7 | `none`, `dialog`, `alertDialog`, `tabPanel`, `list`, `form`, `loadingSpinner` | 无此角色的附加检查，仍运行通用检查。 |
| 2 | `tab`, `tabBar` | 标签栏须有标签子项，各标签须有选中状态。除禁用或阻止用户操作外，需点击操作。 |
| 4 | `table`, `row`, `cell`, `columnHeader` | 表的子项为行。行的父项为表，子项为单元格或列标题。单元格和列标题接受行或单元格父项。 |
| 1 | `radioGroup` | 标为互斥的成员中至多一项勾选为真，排除嵌套组。 |
| 5 | `menu`, `menuBar`, `menuItem`, `menuItemCheckbox`, `menuItemRadio` | 菜单或菜单栏需要子项。条目需有菜单或菜单栏祖先。复选项和单选项需有勾选状态。 |
| 1 | `listItem` | 直接父项必须为列表。 |
| 2 | `alert`, `status` | 此检查不允许与实时区域标志并用。 |
| 3 | `complementary`, `contentInfo`, `main` | 禁止地标祖先。角色重复时检查非空标签。实际唯一性另行验证。 |
| 2 | `navigation`, `region` | 重复的导航地标需要标签，区域始终需要标签。 |
| 2 | `progressBar`, `slider` | 提供数值和有序最小、最大值字符串。检查端点、越界、0% 和 100%。单测错误数字和非有限值。 |
| 5 | `dragHandle`, `spinButton`, `comboBox`, `tooltip`, `hotKey` | 固定调试分发器针对这些角色返回缺少检查的错误。即使平台桥接识别该角色，也要保留失败。 |

反例在数字中间放百分号。[进度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L215)检查尾随百分号。[滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L268)在解析前移除百分号并检查是否包含它。保留原始输入、解析结果与诊断。两种调试解析器均不代表通用值语法。

[通用检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L616)在展开状态已知时拒绝同时提供展开和折叠。测试已展开节点的展开和已折叠节点的折叠。键盘可聚焦但无障碍焦点被阻止也会遭拒绝。

## 标志、操作与引擎更新

[31 个标志常量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L594)与 [24 个结构化字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1223)表示方式不同。共同比较有无与取值，先记录结构化形式。

| Σ | 字段 | 取值 | 默认值 |
| --- | --- | --- | --- |
| 1 | `isChecked` | `none`, `isTrue`, `isFalse`, `mixed` | `CheckedState.none` |
| 6 | `isSelected`, `isEnabled`, `isToggled`, `isExpanded`, `isRequired`, `isFocused` | `none`, `isTrue`, `isFalse` | `Tristate.none` |
| 17 | `isButton`, `isTextField`, `isInMutuallyExclusiveGroup`, `isHeader`, `isObscured`, `scopesRoute`, `namesRoute`, `isHidden`, `isImage`, `isLiveRegion`, `hasImplicitScrolling`, `isMultiline`, `isReadOnly`, `isLink`, `isSlider`, `isKeyboardKey`, `isAccessibilityFocusBlocked` | `false`, `true` | `false` |
| + | `validationResult` | `none`, `valid`, `invalid` | `SemanticsValidationResult.none` |
| + | `inputType` | `none`, `text`, `url`, `phone`, `search`, `email` | `null` |
| + | `hitTestBehavior` | `defer`, `opaque`, `transparent` | `null` |
| + | `accessibilityFocusBlockType` | `none`, `blockSubtree`, `blockNode` | `null` |

`+` 行是额外组件参数及其默认值。例如组件缺失命中策略时，更新值可能为 `defer`。按输入路径核对 [26 个操作常量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L14)。

| Σ | `SemanticsAction` | 对照 |
| --- | --- | --- |
| 6 | `tap`, `longPress`, `dismiss`, `focus`, `expand`, `collapse` | 比较启用、禁用、阻止节点提供的操作、处理器和结果状态。 |
| 2 | `increase`, `decrease` | 核对数值、将播报的下一值、边界行为和实际接受结果。 |
| 4 | `scrollLeft`, `scrollRight`, `scrollUp`, `scrollDown` | 反向和嵌套滚动下复测，核对变化位置。 |
| 5 | `copy`, `cut`, `paste`, `setText`, `setSelection` | 记录合成剪贴板或文本输入后的实际选区和脱敏内容。 |
| 2 | `moveCursorForwardByCharacter`, `moveCursorBackwardByCharacter` | 测试两种延伸选择值、字素簇与反向选区。 |
| 2 | `didGainAccessibilityFocus`, `didLoseAccessibilityFocus` | 分开无障碍焦点与键盘焦点。[阻止掩码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L157)仅保留已存在的这 2 项。 |
| 1 | `customAction` | 比较自定义 ID、标签、提示、覆盖操作与实际回调。 |
| 2 | `moveCursorForwardByWord`, `moveCursorBackwardByWord` | 检查[属性路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5158)和[编辑渲染器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1396)。 |
| 2 | `scrollToOffset`, `showOnScreen` | 核对属性回调之外的[偏移处理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5693)和[默认显示路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5327)。 |

[`updateNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1942) 有 43 个参数，其中 38 个必需，包括可空值。省略的 `headingLevel`、`linkUrl`、`role`、`validationResult` 和 `hitTestBehavior` 分别默认 `0`、`''`、`none`、`none` 和 `defer`。保留节点的遍历与命中子序、变换、滚动、选区两端、平台视图、自定义操作和区域。这些是引擎边界字段。公开框架读取可能只呈现部分更新。

## 当前 DUI 模型可区分的范围

- 在 [12,968 个构造参数](flutter-values.md)中不区分大小写检索 `semantic` 子串，得到 195 处、37 个名称、141 个构造函数及 127 个所属类与参数名路径。3,740 种接收写法中无这些路径。`label`、`enabled`、`onTap` 等通用名称未被检索到。这里只衡量名称边界。
- [内容规则](../../rules/input/content.v1.json)中 `widgets.Image.semanticLabel` 和 `widgets.Text.semanticsLabel` 为空。视觉转换可能保留可见图文，同时语义覆盖不同。`widgets.RawTooltip.semanticsTooltip` 也有[单独判定](../../rules/input/content/tooltips.v1.json)。另存替代标签、排除状态和来源关系。
- [10 个元素角色](../../crates/dui-core/src/source_model/role.rs)、[4 个交互条件](../../crates/dui-core/src/source_model/condition.rs)和 [11 个控件状态](../../crates/dui-core/src/source_model/control.rs)描述不同维度。省略控件状态表示确定为假。不能把未观察语义状态编码为假。布局角色不能证明语音角色。通用[属性](../../crates/dui-core/src/source_model/tree.rs)本身无法证明合并后树或操作送达。

后续模型决策可考虑独立的无障碍树，保留来源关联、有序边、可选标志、操作能力与观察出处。未知项单列。验证一个暴露节点可关联多个可见部位，装饰子项也可能没有对应节点。此处分析缺口，未更改模式。
