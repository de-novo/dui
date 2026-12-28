[English](../en/flutter-edit-evidence.md) | 简体中文 | [한국어](../ko/flutter-edit-evidence.md)

# Flutter 编辑证据

[编辑](flutter-editing.md) · [场景](flutter-edit-scenarios.md) · [测试宿主](flutter-host.md) · [模型](flutter-model.md)

## 分开核对四类观测

1. **声明。**在 [Compass 样本](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L24)中按出现位置区分两个控制器，定位直至[释放](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L45)的生命周期、两个[字段](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L66)及[按钮监听器](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L70)。仅第二个字段显式开启遮蔽。观察对两个当前值的依赖，不提交、不保存初始文本、不调用后端。
2. **官方宿主。**在独立合成样本中比较[客户端与状态消息](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L133)、[普通输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L186)、[显式编辑值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L210)、[操作](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L231)及[连接关闭](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L274)。逐帧独立读取控制器、焦点、浮层、渲染几何和语义树。桩记录配置更新。移动渠道处理方式可能不同。
3. **转换和绘制。**分开保存声明来源、主题和状态决定的生效值及观测范围。布局和 GPUI 仅读版本模型。比较固定闪烁时刻的光标几何、选区边界、遮蔽长度、换行与语义操作。只有已确定生效但模型无法表达的样式才进入 `unmodeledStyle`。缺失状态、回调和未决生效值另取证据。
4. **独立对照。**匹配原始构建、OS、区域、字体、字号缩放、密度、键盘、输入法与采集时点。用合成输入对照原生选择、IME 组合、自动填充、无障碍与渠道记录。缺原始对照时保留 `unverified`。具体无法绘制时记录 `unrenderable` 及其原因。本报告未运行应用、官方测试宿主或设备。

## 仅看名称丢失的信息

| 清单输入 | 保留的区别 |
| --- | --- |
| `material.TextField.obscureText` · `obscuringCharacter` → `textMask` | 区分开关、字形与单元数。对照[遮蔽案例](flutter-conversion.md)、短时显示、语义与实际输出。 |
| `material.TextField.cursorColor` · `cursorErrorColor` · `showCursor` → `caretColor` | 可见性、时序与[随错误变化的颜色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1598)相互独立。仅颜色匹配无法确认闪烁或可见性。 |
| `selectionHeightStyle` · `selectionWidthStyle` → `selectionHighlightHeight` · `selectionHighlightWidth` | 对照混合文字、折行和尾随空格的框。独立于高亮绘制检查[手柄与光标缺口](flutter-conversion.md)。 |
| `widgets.EditableText.backgroundCursorColor` · `material.SearchAnchor.isFullScreen` | [清单](platform-inventory.md)原因分别为 `surroundings` 与 `context`。后者匹配两个构造函数。即使没有直接转换，也检查浮动光标和搜索路由。 |

## 官方测试源码索引

固定 Flutter 3.50.4。用官方 Dart 分析器 14.8.0 解析选定的 57 个文件。按语法位置统计无目标表达式的 `testWidgets` 与 `test` 调用，每处一次。全部文件均无语法诊断。`variant` 和 `skip` 列统计命名参数，含两者都有的 167 处。10 处无法读取字面量描述。循环、变体、辅助函数、平台过滤及条件跳过都会改变运行数。链接指向每个文件的首个位置。对照[重复格式化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_test.dart#L11261)、[部分过滤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L544)与[无匹配探测](flutter-formatting.md)。

| 文件 | `testWidgets` | `test` | `variant` | `skip` |
| --- | --- | --- | --- | --- |
| [`cupertino/form_row_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/form_row_test.dart#L10) | 10 | 0 | 0 | 0 |
| [`cupertino/form_section_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/form_section_test.dart#L10) | 13 | 0 | 0 | 0 |
| [`cupertino/search_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/search_field_test.dart#L9) | 37 | 0 | 0 | 0 |
| [`cupertino/spell_check_suggestions_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/spell_check_suggestions_toolbar_test.dart#L14) | 3 | 1 | 0 | 1 |
| [`cupertino/text_field_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_field_cursor_test.dart#L16) | 2 | 0 | 2 | 0 |
| [`cupertino/text_field_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_field_restoration_test.dart#L12) | 2 | 0 | 0 | 0 |
| [`cupertino/text_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_field_test.dart#L238) | 228 | 0 | 108 | 31 |
| [`cupertino/text_form_field_row_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_form_field_row_restoration_test.dart#L12) | 4 | 0 | 0 | 0 |
| [`cupertino/text_form_field_row_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_form_field_row_test.dart#L15) | 26 | 0 | 2 | 3 |
| [`cupertino/text_selection_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_selection_test.dart#L122) | 16 | 0 | 10 | 10 |
| [`cupertino/text_selection_toolbar_button_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_selection_toolbar_button_test.dart#L11) | 4 | 0 | 0 | 0 |
| [`cupertino/text_selection_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_selection_toolbar_test.dart#L110) | 10 | 0 | 0 | 8 |
| [`material/autocomplete_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/autocomplete_test.dart#L47) | 22 | 0 | 0 | 0 |
| [`material/search_anchor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_anchor_test.dart#L53) | 112 | 0 | 7 | 2 |
| [`material/search_bar_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_bar_theme_test.dart#L10) | 8 | 3 | 0 | 0 |
| [`material/search_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_test.dart#L36) | 36 | 0 | 2 | 1 |
| [`material/search_view_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_view_theme_test.dart#L10) | 8 | 3 | 0 | 0 |
| [`material/selection_area_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/selection_area_test.dart#L22) | 13 | 0 | 7 | 9 |
| [`material/spell_check_suggestions_toolbar_layout_delegate_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/spell_check_suggestions_toolbar_layout_delegate_test.dart#L9) | 1 | 0 | 0 | 0 |
| [`material/spell_check_suggestions_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/spell_check_suggestions_toolbar_test.dart#L38) | 4 | 2 | 0 | 1 |
| [`material/text_field_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_cursor_test.dart#L16) | 4 | 0 | 3 | 0 |
| [`material/text_field_focus_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_focus_test.dart#L13) | 13 | 0 | 3 | 0 |
| [`material/text_field_helper_text_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_helper_text_test.dart#L9) | 1 | 0 | 0 | 0 |
| [`material/text_field_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_restoration_test.dart#L12) | 2 | 0 | 0 | 0 |
| [`material/text_field_splash_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_splash_test.dart#L79) | 2 | 0 | 0 | 0 |
| [`material/text_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_test.dart#L82) | 412 | 0 | 159 | 68 |
| [`material/text_form_field_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_form_field_restoration_test.dart#L9) | 4 | 0 | 0 | 0 |
| [`material/text_form_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_form_field_test.dart#L32) | 60 | 0 | 7 | 9 |
| [`material/text_selection_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_test.dart#L59) | 16 | 0 | 10 | 8 |
| [`material/text_selection_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_theme_test.dart#L10) | 8 | 3 | 0 | 0 |
| [`material/text_selection_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_toolbar_test.dart#L83) | 8 | 0 | 0 | 1 |
| [`material/text_selection_toolbar_text_button_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_toolbar_text_button_test.dart#L11) | 6 | 0 | 0 | 0 |
| [`services/autofill_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/autofill_test.dart#L28) | 0 | 4 | 0 | 0 |
| [`services/clipboard_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/clipboard_test.dart#L17) | 0 | 5 | 0 | 0 |
| [`services/delta_text_input_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/delta_text_input_test.dart#L29) | 0 | 5 | 0 | 0 |
| [`services/scribe_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/scribe_test.dart#L12) | 0 | 4 | 0 | 3 |
| [`services/spell_check_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/spell_check_test.dart#L9) | 0 | 2 | 0 | 0 |
| [`services/text_boundary_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_boundary_test.dart#L60) | 0 | 12 | 0 | 0 |
| [`services/text_editing_delta_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_editing_delta_test.dart#L13) | 0 | 16 | 0 | 0 |
| [`services/text_formatter_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L22) | 0 | 36 | 0 | 0 |
| [`services/text_input_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_input_test.dart#L17) | 13 | 56 | 0 | 1 |
| [`services/undo_manager_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/undo_manager_test.dart#L15) | 0 | 2 | 0 | 0 |
| [`widgets/autocomplete_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/autocomplete_test.dart#L58) | 52 | 0 | 2 | 0 |
| [`widgets/autofill_group_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/autofill_group_test.dart#L14) | 4 | 0 | 0 | 0 |
| [`widgets/default_text_editing_shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/default_text_editing_shortcuts_test.dart#L60) | 22 | 0 | 22 | 2 |
| [`widgets/editable_text_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_cursor_test.dart#L71) | 26 | 0 | 7 | 0 |
| [`widgets/editable_text_scribble_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_scribble_test.dart#L34) | 10 | 0 | 10 | 9 |
| [`widgets/editable_text_scribe_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_scribe_test.dart#L81) | 5 | 0 | 5 | 5 |
| [`widgets/editable_text_shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_shortcuts_test.dart#L124) | 121 | 0 | 115 | 0 |
| [`widgets/editable_text_show_on_screen_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_show_on_screen_test.dart#L63) | 14 | 0 | 0 | 0 |
| [`widgets/editable_text_styles_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_styles_test.dart#L87) | 4 | 0 | 0 | 0 |
| [`widgets/editable_text_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_test.dart#L142) | 337 | 1 | 73 | 85 |
| [`widgets/form_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/form_test.dart#L14) | 49 | 0 | 0 | 0 |
| [`widgets/spell_check_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/spell_check_test.dart#L24) | 13 | 0 | 13 | 0 |
| [`widgets/text_selection_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/text_selection_test.dart#L144) | 49 | 2 | 14 | 1 |
| [`widgets/text_selection_toolbar_layout_delegate_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/text_selection_toolbar_layout_delegate_test.dart#L9) | 1 | 0 | 0 | 0 |
| [`widgets/undo_history_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/undo_history_test.dart#L31) | 12 | 0 | 6 | 3 |
| 57 | 1827 | 157 | 587 | 261 |
