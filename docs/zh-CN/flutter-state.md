[English](../en/flutter-state.md) | 简体中文 | [한국어](../ko/flutter-state.md)

# Flutter 状态、主题和文本解析

使用[声明快照](flutter-declarations.md)与[包差异](flutter-packages.md)。分开记录控制器输入、提议事件、重建后接受的值、部位样式及语义。截图无法证明调用了哪个回调。下列为基于源码的预期。

## 状态解析

[`WidgetState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L168) 声明 `hovered`、`focused`、`pressed`、`dragged`、`selected`、`scrolledUnder`、`disabled` 和 `error`。8 个标记有 256 个子集。仅对给定纯解析器在固定输入下进行全子集对照。事件回放需要真实状态来源。禁用时应抑制悬停、焦点、按下和拖动。记录过渡中观察或外部传入的组合及其来源。不能推断组件可产生所有子集。

核对 205 个直接 `WidgetStateProperty` 参数时，区分属性省略、属性为 null、解析器返回 null 和透明色等具体值。[`WidgetStateMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1008) 采用映射迭代顺序中首个匹配项。无匹配时，可空结果为 null，非空结果抛出 `ArgumentError`。回调可能采用不同顺序。保留返回值，无证据时保持未解析。

| 用例 | 对照 | 判断 |
|---|---|---|
| S01 | `{pressed, selected}` | 交换两个匹配条件的顺序。把 `WidgetState.any` 分别置首和置尾。保存胜出条目。 <a id="case-s01"></a> |
| S02 | `{disabled, selected}` | 从选中开始，移除所有启用条件。检查选中值、语义操作、禁用样式和回调抑制。 <a id="case-s02"></a> |
| S03 | `{focused, error}` | 保持焦点触发校验失败。失焦前比较边框、辅助文字、标签与语义描述。 <a id="case-s03"></a> |
| S04 | `{hovered, pressed}` → `{}` | 按下，移出并取消。即便动作未提交也可能出现按压效果。单测无悬停触摸。 <a id="case-s04"></a> |
| S05 | `dragged`, `scrolledUnder` | 分别拖动滑块与滚动栏下内容。先观察所属部位，再判断父级是否有此状态。 <a id="case-s05"></a> |

## 启用条件和选择

[共享绑定](../../rules/controls/bindings.v1.json)含 `onPressed` 与 `onChanged` 为 null 的规则。按所有者核对实际结果。区分缺参、显式 null、禁用包装和未解析回调。以下为完整流程需检查的风险。

| 来源 | 规则与检查 |
| --- | --- |
| C01 · [ButtonStyleButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242), [CupertinoButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L296) | `onPressed` 或 `onLongPress` 可启用按钮。测试全部 4 种组合，尤其是仅长按。 |
| C02 · [IconButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L814) | 长按受 `onPressed` 限制。即使图标可见也检查语义与焦点。 |
| C07 · [Checkbox](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L615), [ToggleableStateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L242) | 三态提议按 `false → true → null → false` 循环。样式把 true 与 null 都视为选中。null 时复选语义为未勾选且混合。拒绝应保留原值。 |
| C08 · [Switch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1075) | 分开读取切换语义与滑块动画。拖动时禁用，记录取消、回调次数及后续父级值。 |
| C09 · [Radio](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/radio.dart#L475) | 显式启用优先。否则回调、组注册表或继承的类型化组都可启用项目。检查组选择、局部启用与显式 true 的调试前提。 |
| C13 · [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1182) | `enabled` 依次取组件、装饰、true。按选择、复制、编辑与焦点比较只读和禁用。 |
| C72 · [RawChip](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip.dart#L1016) | 主体点击需要 `isEnabled`、`tapEnabled` 与按下或选择回调。两种回调冲突，删除另测。 |

## 按部位解析样式

1. [选择 Material 应用主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L995)。系统模式跟随平台亮度。深色高对比度时尝试 `highContrastDarkTheme → darkTheme → highContrastTheme → theme → ThemeData()`。其他模式跳过不适用分支。逐一移除主题。已提供的深色主题可能优先于普通高对比度主题。
2. 针对同一状态集[解析按钮属性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L382)。普通属性取组件、控件主题和默认样式中首个非 null 结果。解析器返回 null 时继续查找。透明色是明确结果。不可把该顺序套用到所有控件。
3. 按钮图标依次比较组件图标、主题图标、组件前景、主题前景、默认图标及默认前景。设置冲突的主题图标色与组件前景色。分开检查标签和图标。
4. [Cupertino 动态颜色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1012)交叉亮度、高对比度、基础或抬升界面级别。给 8 种组合指定不同值，再用相同值重复。值相同时依赖可能消失。合成前记录解析分量、色彩空间与不透明度。
5. [点击目标尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L578)需测量视觉密度、绘制形状、边距、外层命中矩形与语义边界。填充型按密度调整 Material 最小值。紧缩型移除此附加下限，布局约束仍然有效。点击中心、外边距及边界外侧。

## 文字缩放与方向

[`Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L724) 在缺少局部样式或允许继承时合并上层样式。合并后检查粗体和间距覆盖。优先使用 `textScaler`。旧调用可改用线性 `textScaleFactor`。同时提供两者无法通过调试检查。全部省略则使用 `MediaQuery`。[系统缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2527)委托给平台。参见[非线性缩放](https://docs.flutter.dev/release/breaking-changes/deprecate-textscalefactor)。

| 用例 | 受控变化 | 对照 |
|---|---|---|
| S06 | `12 / 16 / 32` × `1.0 / 1.3 / 2.0` | 线性缩放作对照。按原字号记录缩放后尺寸、换行、基线、截断和卡片高度。 <a id="case-s06"></a> |
| S07 | `SystemTextScaler` | 对同样的 3 个字号保留实际平台样本。单一倍数无法确定非线性曲线。缺少平台样本时保持未确认。 <a id="case-s07"></a> |
| S08 | `ko / ar / en` | 固定宽度，独立改变方向、粗体、行高、字距和词距。记录双向文本片段、光标和后备字体标识。 <a id="case-s08"></a> |
| S09 | `light → dark → light` | 在聚焦并合成输入时切换主题。比较初始、中间及稳定样式。应用未重置时检查选择、合成及滚动位置是否保留。 <a id="case-s09"></a> |
| S10 | `LTR → RTL` | 比较方向边距与绝对边距、图标镜像、遍历及命中位置。独立切换区域。仅改变方向未必翻译文本。 <a id="case-s10"></a> |

把这些检查应用到[转换用例](flutter-transitions.md)。记录每个输入来源、有效值、胜出层、受影响部位与观测缺失原因。设备语音、原生键盘和平台文字缩放单独记录。
