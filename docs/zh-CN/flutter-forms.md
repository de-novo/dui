[English](../en/flutter-forms.md) | 简体中文 | [한국어](../ko/flutter-forms.md)

# Flutter 表单状态与校验

[编辑](flutter-editing.md) · [场景](flutter-edit-scenarios.md) · [恢复](flutter-restoration.md) · [构造参数](flutter-arguments.md)

## 校验触发条件

Flutter 3.50.4 中区分[表单注册集合](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L241)和单独的[字段状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L640)。字段在构建时注册，在停用生命周期中注销。每次记录成员与遍历顺序，包含延迟创建的子项。[上层表单构建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L277)检查当时的汇总状态。启用字段在[自身构建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L909)时应用自己的模式。

| `AutovalidateMode` | 表单构建 | 启用字段构建 |
| --- | --- | --- |
| `disabled` | 默认，无自动校验。 | 默认，无自动校验。 |
| `always` | 校验已注册字段。 | 构建时校验。 |
| `onUserInteraction` | 表单交互标志为真。 | 本字段的交互标志为真。 |
| `onUserInteractionIfError` | 有交互标志且已有注册错误。 | 字段有交互标志且已有错误。 |
| `onUnfocus` | 构建时不校验，准备失焦处理。 | 构建时不校验，使用焦点包装。 |

表单模式为 `always` 时，[依赖钩子](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L807)还可安排帧后检查。当前无错误的启用字段调用 `isValid`。失败可继续调用 `validate`。逐次统计校验器调用。字段为 `onUnfocus`，或表单为此模式且字段不为 `always` 时，应用[焦点包装](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L890)。包装器在失焦时检查。核查焦点实际是否可达。

**静态核对。**选择目标字段和同级字段。组合 5 种表单模式、5 种字段模式、2 种启用状态，交互与错误各有 3 种位置（无、仅同级、含目标且同级任意）。汇总各标志。在同一前置状态下，450 行中有 225 行均不满足构建检查条件，仅表单 160 行，仅字段 35 行，两者均满足 30 行。144 行适用焦点包装，其中 72 行目标被禁用。这些是谓词检查。实际构建可能在下次检查前改变标志，显式校验也可能只标记表单已交互。

## 状态转换与独立检查

| 操作 | 记录项 |
| --- | --- |
| [`didChange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L751) · [`setValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L768) | 前者写值、标记交互并通知表单。[表单变更](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L251)先调回调，再汇总交互并更新代次。受保护的设置器只赋值。 |
| [`isValid`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L679) · [`validate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L720) | 有效性读取可调用校验器但不保存结果。显式字段校验保存错误。`forceErrorText` 非空值时绕过校验器，空字符串也如此。强制值变化能立即替换存储的错误。 |
| [`validateGranularly`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L376) | 对照返回的无效字段集合与各自错误。两种表单校验 API 都标记表单交互。[此版本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L392)的焦点条件覆盖两种结果，遍历没有启用过滤。加入有焦点字段和禁用字段。 |
| [`save`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L318) · [`reset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L331) · [`clearError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L345) | 保存直接传递字段当前值，不先校验。重置令每个字段回到组件初值，清除错误和交互并调用重置钩子。变化可逐字段触发并在表单层再触发一次。清除错误保留值且清除交互。观察下一次自动校验。 |
| [`SemanticsValidationResult`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L843) · [`sendAnnouncement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L405) | 对照字段保存的错误与语义结果。支持播报时，表单用视图与方向信息请求播报首个非空错误。检查 [iOS 的 1 秒延迟](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L30)和期间的纠正。语音及中断需平台证据。 |

## 文本包装器与重置

[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L194) 和 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L166) 都断言 `controller` 与 `initialValue` 不能同时提供。均未提供则初始为空。两者的字段编辑均在外层变更回调前调用 `didChange`。文本不同时控制器监听器也可进入 `didChange`。分别统计表单通知、字段通知及外部监听器。分开检查外部控制器编辑与 UI 编辑。

- 启用状态传到 [Material 两层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L214)。Cupertino 传给[子项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L228)，[基字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L527)保留默认 true。测试字段级 `always` 下显式禁用的子项。禁用外观不足以判定是否校验。
- [Material 错误构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L208)与装饰错误字符串冲突。分别检查生效错误组件、文本、占用高度与语义。[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L193)从字段状态构造错误文本子项。
- [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L381)在初始化时保存文本。[其重置流程](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L432)把该文本写入控制器后调用[基类重置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L687)，后者读取当前组件初值。[Cupertino 重置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L378)两处均取当前组件值。在[已有测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_form_field_test.dart#L1910)上加强检查。从 A 编辑到 B，保持控制器与键重建包装器，再重置。下一帧前后分别读取控制器文本、字段值、保存值与回调参数。仅凭已有的控制器断言，是否出现 A 与 B 分离仍未确认。
- [外部切换到本地再切回](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L394)，再在 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L340) 重复。区分完整编辑值传递与[恢复的文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L495)。独立恢复[错误及交互](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L777)。观察文本、选择、组合、控制器身份及销毁后剩余的监听器数量。
