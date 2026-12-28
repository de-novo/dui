[English](../en/flutter-editing.md) | 简体中文 | [한국어](../ko/flutter-editing.md)

# Flutter 移动端文本编辑

显示相同字符串的字段，其选择、输入连接、组合范围、验证与无障碍操作均可能不同。从字段实例、所有者、控制器与焦点节点开始，跟踪事件到生效值，分别读取渲染与原生结果。这里分析 Flutter 3.50.4 [`fd84ba6db81a704a5cc59ea539c3ecc244c930b3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart) 与 [dui](https://github.com/de-novo/dui/tree/333bb1cbd2584000fe2f198c2bbe515e06fac250) 源码。以下应用观测均为提案。

- [场景](flutter-edit-scenarios.md)及[证据、样本与模型](flutter-edit-evidence.md)
- [键盘与操作](flutter-keyboard.md)、[连接与增量](flutter-ime.md)、[自动填充](flutter-autofill.md)
- [格式与长度限制](flutter-formatting.md)、[菜单、撤销与搜索](flutter-edit-actions.md)、[表单](flutter-forms.md)

## 比较像素前检查的值

| 层 | 读取与区分 |
| --- | --- |
| [`TextEditingValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1000) | 默认为空串、−1 处折叠选区和空组合范围。用 UTF-16 偏移。[范围有效性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2677)检查两端非负。[组合有效性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1095)另查顺序和界限。区分无效、空与折叠。 |
| [`TextSelection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L136) | 保存基点、延伸点、有序范围、亲和性与方向标志。两个无效选区相等。有效时比较方向和端点，折叠时也比较亲和性。 |
| [`TextEditingController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L254) | [赋文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L289)将选择重置为 −1 并清除组合。[清空](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L385)将选择置于 0。[设置选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L363)超界可抛错。选区超出组合范围时清除组合。记录整值变更及后续监听器写入。 |
| [`Material`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L330) · [`Cupertino`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L313) | 两者均断言非空行数限制为正且有序。扩展时均须为空。遮蔽时最大行数须为 1，即使关闭遮蔽也检查遮蔽字符长度为 1。[直接编辑器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L944)此处缺少对最大值为正的单独断言。判断是否接受前需检查下游限制。 |
| [`Material.enabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1182) | 顺序为字段 → 装饰 → 真。对照[焦点模式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1286)、[实际只读](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1688)、[命中抑制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1801)及语义启用状态。[Cupertino 焦点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1129)、[子项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1572)和[指针](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1685)各取证据。 |

## 跟踪单次编辑

1. [聚焦时](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5013)核查显式选择策略、单行、选择可用性、内部焦点变化与恢复。未全选时无效选区移到文本末尾。Android 和 iOS 的[默认全选](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2165)关闭。[闪烁](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4867)需要焦点、折叠选区、光标显示设置、活动节拍器且无浮动光标。
2. [远端全量更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3703)检查连接资格，可能调整亲和性并保存远端值。相等即停止。文本和组合未变时走选择路径，手写、浮动光标与键盘的原因可能不同。[本地用户编辑](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5197)在值相等时也可请求焦点。
3. [格式化前](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4753)记录文本与选择变化和组合从展开到折叠的转换。文本变更或该转换触发格式化链。批次结束前比较输入、各输出、控制器监听器、选择处理及[为 `onChanged` 读回的文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4813)。此处仅最终字符串不同才触发回调。[直接监听器更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4968)无需该回调即可改变远端状态、光标与浮层。
4. [遮蔽](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L6086)按 UTF-16 单元重复。结合连接、平台设置、长度增加 1 与[闪烁节拍](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4920)测试[短时显示](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3755)。另查[遮蔽后的语义值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1341)及[选择与编辑操作](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1379)。仅用合成字符串，不在日志、模型和截图中保留敏感值。

## 构造函数交叉核对

从内置库选取 23 个所属类型，检查其所有公开显式构造函数。每个构造函数分别计算参数位置。匹配指接收者与形参名出现在[清单](platform-inventory.md)。末列为其中记载未转换原因的位置数。名称匹配无法证明执行、转换或绘制。另见[默认值和取值域](flutter-arguments.md)、[包差异](flutter-packages.md)、[读取路径](flutter-conversion.md)。

| 构造函数 | 位置 | 必需 | 匹配 | 有原因 |
| --- | --- | --- | --- | --- |
| [`widgets.EditableText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L840) | 77 | 5 | 30 | 1 |
| [`material.TextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L204) | 72 | 0 | 20 | 0 |
| [`material.TextFormField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | 77 | 0 | 0 | 0 |
| [`cupertino.CupertinoTextField.borderless`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L341) | 73 | 0 | 25 | 0 |
| [`cupertino.CupertinoTextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L189) | 73 | 0 | 25 | 0 |
| [`cupertino.CupertinoTextFormFieldRow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | 54 | 0 | 1 | 0 |
| [`cupertino.CupertinoSearchTextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/search_field.dart#L63) | 34 | 0 | 15 | 0 |
| [`material.SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | 44 | 1 | 10 | 1 |
| [`material.SearchAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L126) | 32 | 2 | 14 | 1 |
| [`material.SearchBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1409) | 31 | 0 | 11 | 0 |
| [`material.Autocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/autocomplete.dart#L60) | 11 | 1 | 2 | 0 |
| [`widgets.RawAutocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L172) | 10 | 2 | 1 | 0 |
| [`widgets.Form.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L61) | 8 | 1 | 0 | 0 |
| [`widgets.FormField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L517) | 11 | 1 | 0 | 0 |
| [`widgets.AutofillGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autofill.dart#L72) | 3 | 1 | 0 | 0 |
| [`widgets.TextEditingController.fromValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L257) | 1 | 1 | 0 | 0 |
| [`widgets.TextEditingController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L232) | 1 | 0 | 0 | 0 |
| [`widgets.UndoHistory.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L34) | 8 | 4 | 0 | 0 |
| [`widgets.UndoHistoryController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L362) | 1 | 0 | 0 | 0 |
| [`services.TextInputConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L530) | 19 | 0 | 1 | 0 |
| [`services.TextInputType.numberWithOptions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L105) | 3 | 0 | 0 | 0 |
| [`services.TextEditingValue.fromJSON`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1014) | 1 | 1 | 0 | 0 |
| [`services.TextEditingValue.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1001) | 3 | 0 | 0 | 0 |
| [`services.TextSelection.collapsed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L25) | 2 | 1 | 0 | 0 |
| [`services.TextSelection.fromPosition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L36) | 1 | 1 | 0 | 0 |
| [`services.TextSelection.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L14) | 4 | 2 | 0 | 0 |
| [`services.AutofillConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L638) | 4 | 3 | 0 | 0 |
| [`services.LengthLimitingTextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L448) | 2 | 1 | 0 | 0 |
| [`services.FilteringTextInputFormatter.allow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L270) | 2 | 1 | 0 | 0 |
| [`services.FilteringTextInputFormatter.deny`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L274) | 2 | 1 | 0 | 0 |
| [`services.FilteringTextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L254) | 3 | 2 | 0 | 0 |
| 31 | 667 | 32 | 155 | 3 |
