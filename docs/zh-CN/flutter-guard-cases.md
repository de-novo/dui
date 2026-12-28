[English](../en/flutter-guard-cases.md) | 简体中文 | [한국어](../ko/flutter-guard-cases.md)

# Flutter 边界与异常场景

结合[构造函数检查](flutter-checks.md)与[取值案例](flutter-boundaries.md)阅读。以下按固定源码推导启用断言的非常量调用。通过仅限所引局部检查。其余检查、常量诊断、后续转换与发布模式观测另记。未运行或验证像素。

## 所属声明决定边界

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Q01 | [`Stepper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L232) · [`24`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L122) · [`80`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L125) · `24/24`, `80/80`, `24/null`, `24/25`, `23/23`, `81/81` | 前三组通过，后三组失败。提示语暗示开下界及必须成对，判定式允许 24 及仅指定一项。空步骤另行失败。 <a id="case-q01"></a> |
| Q02 | [`VisualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3188) · `-4.01`, `-4`, `0`, `4`, `4.01` | 另一轴保持默认 0，逐轴变更。各轴中间三个值通过。组件调整另验。 <a id="case-q02"></a> |
| Q03 | [`DropdownButton.itemHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1035) · [`kMinInteractiveDimension`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/constants.dart#L27) · `null`, `47.99`, `48` | 空值和 48 通过。此下限适用于该参数。固有行高及命中区域独立解析。 <a id="case-q03"></a> |
| Q04 | [`TabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L116) · [`DefaultTabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L368) · `length = 0`, `initialIndex = -1`, `0`, `1` | 前者立即拒绝负索引，包装器在长度为零时跳过此检查。追踪后续控制器创建。长度为 1 时仅 0 同时通过。 <a id="case-q04"></a> |
| Q05 | [`SpellCheckSuggestionsToolbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/spell_check_suggestions_toolbar.dart#L38) · [`CupertinoSpellCheckSuggestionsToolbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/spell_check_suggestions_toolbar.dart#L36) · `3`, `4`, `5` | 两者均接受 3 个按钮，只有 Material 接受 4 个，均拒绝 5 个。[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/spell_check_suggestions_toolbar.dart#L88) 和 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/spell_check_suggestions_toolbar.dart#L92) 均最多取 3 条建议。分开统计建议和按钮。 <a id="case-q05"></a> |
| Q06 | [`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1826) · [`SemanticsData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1165) · `null`, `0`, `1`, `6`, `7` | 属性接受空值或 1 至 6。数据为不可空的 0 至 6。解析前保留缺省。 <a id="case-q06"></a> |
| Q07 | [`IntrinsicWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3831) · [`stepWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3854) · [`RenderIntrinsicWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L644) · `-1`, `0`, `1`, `null` | 零通过组件检查并转发为空值。直接调用渲染构造函数拒绝零。高度同样复核。两者均拒绝负数。 <a id="case-q07"></a> |
| Q08 | [`CupertinoDatePicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L319) · [`initialDateTime`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L362) · `minuteInterval = 0, 7, 15` | 零和 7 未通过间隔检查。间隔 15 时分别取 30 和 31 分钟，仅 30 对齐。省略日期时固定时钟。 <a id="case-q08"></a> |

## 表示单位与时机

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Q09 | [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L330) · [`CupertinoTextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L313) · [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L944) · [`RenderEditable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L348) · `가`, `가`, `😀` | 遮蔽字符在前三项声明中须为一个 UTF-16 代码单元。只有预组字符通过。渲染检查中三项输入均为单个字素簇。正规化前比较码点。 <a id="case-q09"></a> |
| Q10 | [`TextStyle.height`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L514) · `null`, `0`, `-1`, `NaN`, `±∞` | 此自等检查只拒绝 NaN。无法据此推定有限行框或字体支持。 <a id="case-q10"></a> |
| Q11 | [`RawMagnifier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L467) · `-1`, `-0.0`, `0.0`, `1`, `NaN` | 正负零均失败。负一和 NaN 通过局部不等检查。默认倍率为 1。渲染未验证。 <a id="case-q11"></a> |
| Q12 | [`InteractiveViewer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L90) · `(minScale, maxScale)` = `(1, 1)`, `(2, 1)`, `(1, +∞)`, `(+∞, +∞)` | 相等有限边界及有限正下界配无穷上界通过。反向边界和无穷下界失败。边距仅左和上为无穷，其余为零。两轴之和均为无穷，满足汇总分支。 <a id="case-q12"></a> |
| Q13 | [`Title.color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L19) · `a = 0.998`, `0.999`, `1` | 保留指定浮点透明度，乘以 255 后舍入并限制范围，得到 254、255、255。仅后两项通过。同时保留原值及量化值。 <a id="case-q13"></a> |
| Q14 | [`FontVariation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1039) · `wght`, `wgh` · `-32768`, `32767.5`, `32768` | 四单元轴的前两个数通过，上端点失败。短轴另行失败。轴标签通过并不能证明所选字体支持。 <a id="case-q14"></a> |
| Q15 | [`weight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1147) · [`slant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1113) · [`width`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1129) · [`opticalSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1095) · [`italic`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1066) | 字重含 1 和 1000。倾斜排除 −90 和 90。宽度允许 0，光学尺寸须为正。斜体接受从 0 至 1 的整个区间，包括 0.5。检查每个端点两侧。 <a id="case-q15"></a> |
| Q16 | [`TextEditingDelta.fromJSON`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L272) · `assert(false)` | 检查已知编辑分支后的可达性。若到达，启用断言会在非文本更新前失败。禁用断言时另查后续返回。尚未验证可到达此处的具体输入。 <a id="case-q16"></a> |

## 异常及延迟任务

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Q17 | [`SliverList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L302) · `itemCount = 2`, `separatorBuilder → null` | 先同时提供两个索引回调，单独检验构造检查。再仅提供一个回调，分别请求委托索引 0 和 1。只在构建奇数分支时检查空分隔项。 <a id="case-q17"></a> |
| Q18 | [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L318) · [`Table`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L139) | 先组合平移和缩放，再组合平移和双轴拖动。表格分别使用不同行的相同键、不等长度或空行。逐项隔离原因，记录可达分支的首个诊断。 <a id="case-q18"></a> |
| Q19 | [`Vertices.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6733) · `positions.length = 5, 6`, `colors.length = 3` · `indices = [2], [3]` | 奇数长度在断言外失败。六个坐标值对应 3 个顶点与 3 种颜色。索引 2 通过上限检查，3 在断言内失败。原生初始化结果另行追踪。 <a id="case-q19"></a> |
| Q20 | [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L389) · [`appBarTheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L535) · `inputDecorationTheme` | 对各参数测试空值、正确包装、对应数据与无关对象。检查解包与正规化。若进入该分支，即使禁用断言，错误的非空类型仍触发普通参数错误。 <a id="case-q20"></a> |

## 范围内全部显式抛出位置


[组件](flutter-widget-checks.md)和[引擎与框架](flutter-sdk-checks.md)行保留逐处行号。核对断言内 10 处和外部 49 处。隐式类型转换失败或回调传播的异常等不在这 59 处内。桌面案例只计入本 SDK 清点。

| 形式 | 异常 | 位置 | 所属声明与失败条件 |
| --- | --- | --- | --- |
| `assert-throw` | `ArgumentError` | 2 | `Vertices`, `Vertices.raw` · 索引上限 |
| `assert-throw` | `FlutterError` | 8 | `GestureDetector` ×2, `Table` ×3, `SliverList.separated`, `StatefulElement`, `FlutterError.fromParts` · Q17、Q18、状态不兼容和多条摘要 |
| `throw` | `ArgumentError` | 11 | `ThemeData` ×2, `ImageFilter.matrix`, `ImageShader`, `Vertices` ×3, `Vertices.raw` ×4 · Q20、矩阵长度非 16、数组不匹配或初始化失败 |
| `throw` | `FlutterError` | 3 | `KeyHelper`, `RawKeyEvent.fromMessage` ×2 · 工具包、键映射或事件类型 |
| `throw` | `StateError` | 2 | `ImageFilter.shader`, `DialogWindowControllerLinux` · 着色器统一变量或无法解析父窗口 |
| `throw` | `Exception` | 6 | `ImageShader`, `Win32` ×5 · 引擎或窗口创建失败 |
| `throw` | `UnsupportedError` | 27 | `ImageFilter.shader`, `RawWebImage`, `_window.dart` ×16, `Linux` ×2, `macOS` ×2, `Win32` ×5 · 后端、目标或窗口前提 |
