English | [简体中文](../zh-CN/flutter-widget-checks.md) | [한국어](../ko/flutter-widget-checks.md)

# Flutter widget constructor checks

339 explicit constructors, 702 assertions and 41 throw sites in the [Flutter 3.50.4 review](flutter-checks.md). Follow each declaration link to the file. Numbers after each [test family](flutter-checks.md) are source lines in that file. `c` adds a column when two sites share a line. Test every site and the combination.

`assert-throw` marks an exception inside an assertion and `throw` one outside. See [conditions and exception paths](flutter-guard-cases.md). Nested checks can run later or only in a selected branch. No row certifies reachability, release behavior, public export or conversion.

Other libraries are in the [engine and framework index](flutter-sdk-checks.md). This table includes helper classes in the three widget libraries.

## `cupertino`

| Constructor | Test family and source line |
| --- | --- |
| [`CupertinoActionSheet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/dialog.dart#L1068) | `needs` 1083 |
| [`CupertinoActivityIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L35) | `positive` 41 |
| [`CupertinoActivityIndicator.partiallyRevealed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L44) | `positive` 55 · `nonnegative` 56 · `bound` 57 |
| [`CupertinoApp.router`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L200) | `needs` 236 |
| [`CupertinoButton.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L137) | `bound` 165 · `choice` 166 |
| [`CupertinoButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L72) | `bound` 97 · `choice` 98 |
| [`CupertinoButton.tinted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L101) | `choice` 134 |
| [`CupertinoCheckbox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L89) | `needs` 125 |
| [`CupertinoContextMenu.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/context_menu.dart#L130) | `count` 141 |
| [`CupertinoContextMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/context_menu.dart#L119) | `count` 127 |
| [`CupertinoDatePicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L252) | `positive` 317 · `date` 318, 322, 328, 334, 339, 345, 351, 361, 371 · `mode` 357, 365 |
| [`CupertinoDesktopTextSelectionToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/desktop_text_selection_toolbar.dart#L65) | `count` 70 |
| [`CupertinoFormSection.insetGrouped`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/form_section.dart#L111) | `count` 155 |
| [`CupertinoFormSection.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/form_section.dart#L67) | `count` 109 |
| [`CupertinoLinearActivityIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L215) | `positive` 221 · `bound` 222 |
| [`CupertinoListSection.insetGrouped`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L252) | `needs` 311 |
| [`CupertinoListSection.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L185) | `needs` 247 |
| [`CupertinoMagnifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/magnifier.dart#L242) | `positive` 263 |
| [`CupertinoMenuAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L321) | `mode` 339 |
| [`CupertinoNavigationBar.large`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L391) | `mode` 420 |
| [`CupertinoNavigationBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L357) | `mode` 385 |
| [`CupertinoPageRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L300) | `mode` 314 |
| [`CupertinoPicker.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/picker.dart#L106) | `positive` 138, 139, 140, 141 |
| [`CupertinoPicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/picker.dart#L66) | `positive` 98, 99, 100, 101 |
| [`CupertinoPopupSurface.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/dialog.dart#L534) | `nonnegative` 540 |
| [`CupertinoScrollbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L72) | `finite` 88, 89 |
| [`CupertinoSearchTextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/search_field.dart#L63) | `choice` 149, 156 |
| [`CupertinoSegmentedControl.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/segmented_control.dart#L92) | `count` 120 · `index` 121 |
| [`CupertinoSheetRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L635) | `bound` 647 · `needs` 651 |
| [`CupertinoSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L65) | `relation` 89 · `positive` 90 |
| [`CupertinoSlidingSegmentedControl.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sliding_segmented_control.dart#L355) | `count` 381 · `index` 382 |
| [`CupertinoSliverNavigationBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L948) | `needs` 973, 979 |
| [`CupertinoSliverNavigationBar.search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L987) | `needs` 1031 |
| [`CupertinoSliverRefreshControl.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L287) | `positive` 304 · `nonnegative` 305 · `relation` 306 |
| [`CupertinoSpellCheckSuggestionsToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/spell_check_suggestions_toolbar.dart#L29) | `count` 36 |
| [`CupertinoSwitch.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L112) | `needs` 154, 155 · `choice` 156, 157 |
| [`CupertinoTabBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/bottom_tab_bar.dart#L61) | `count` 78 · `index` 79 · `nonnegative` 80 |
| [`CupertinoTabController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_scaffold.dart#L39) | `nonnegative` 44 |
| [`CupertinoTabScaffold.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_scaffold.dart#L130) | `index` 139 |
| [`CupertinoTextField.borderless`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L341) | `text` 453 · `positive` 458, 459, 469 · `relation` 460 · `mode` 464, 468, 471 |
| [`CupertinoTextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L189) | `text` 313 · `positive` 318, 319, 329 · `relation` 320 · `mode` 324, 328, 331 |
| [`CupertinoTextFormFieldRow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `choice` 166 · `text` 167 · `positive` 168, 169, 179 · `relation` 170 · `mode` 174, 178 |
| [`CupertinoTextSelectionToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_selection_toolbar.dart#L95) | `count` 102 |
| [`CupertinoTimerPicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L2183) | `date` 2211, 2212, 2213, 2214, 2215, 2216 · `positive` 2217 |
| [`RestorableCupertinoTabController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_scaffold.dart#L518) | `nonnegative` 524 |

## `material`

| Constructor | Test family and source line |
| --- | --- |
| [`ActionChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L128) | `nonnegative` 161, 162 |
| [`ActionChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L91) | `nonnegative` 124, 125 |
| [`AppBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L189) | `nonnegative` 229 |
| [`AppBarTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L37) | `choice` 64, 68 |
| [`AppBarThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L389) | `choice` 413 |
| [`Badge.count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L60) | `nonnegative` 81 · `positive` 82 |
| [`BottomAppBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_app_bar.dart#L65) | `nonnegative` 85 |
| [`BottomAppBarTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_app_bar_theme.dart#L34) | `choice` 46 |
| [`BottomNavigationBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L184) | `count` 249, 250 · `index` 254 · `nonnegative` 255, 256, 261, 262 · `choice` 257 |
| [`BottomSheet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_sheet.dart#L78) | `nonnegative` 100 |
| [`ButtonBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_bar.dart#L96) | `nonnegative` 117, 118, 119 |
| [`ButtonBarThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_bar_theme.dart#L41) | `nonnegative` 59, 60 |
| [`ButtonSegment.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart#L38) | `needs` 47 |
| [`ButtonTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `nonnegative` 100, 101 |
| [`ButtonThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L175) | `nonnegative` 199, 200 |
| [`CalendarDatePicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L94) | `date` 141, 145, 149, 153 |
| [`Card.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card.dart#L95) | `nonnegative` 114 |
| [`Card.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card.dart#L74) | `nonnegative` 92 |
| [`Card.outlined`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card.dart#L117) | `nonnegative` 142 |
| [`CardTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card_theme.dart#L37) | `choice` 51 · `nonnegative` 62 |
| [`CardThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/card_theme.dart#L233) | `nonnegative` 244 |
| [`Checkbox.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L107) | `needs` 145 |
| [`Checkbox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L69) | `needs` 105 |
| [`CheckboxListTile.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox_list_tile.dart#L219) | `needs` 268, 269 |
| [`CheckboxListTile.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox_list_tile.dart#L159) | `needs` 216, 217 |
| [`Chip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip.dart#L688) | `nonnegative` 719 |
| [`ChipThemeData.fromDefaults`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip_theme.dart#L209) | `needs` 232 · `choice` 236 |
| [`ChoiceChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/choice_chip.dart#L108) | `nonnegative` 147, 148 |
| [`ChoiceChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/choice_chip.dart#L65) | `nonnegative` 104, 105 |
| [`CircleAvatar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/circle_avatar.dart#L66) | `choice` 79 · `needs` 80, 81 |
| [`CircularProgressIndicator.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L891) | `choice` 921 |
| [`CircularProgressIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L864) | `choice` 888 |
| [`DataTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L447) | `count` 499, 503 · `index` 500 · `nonnegative` 507 · `relation` 508 · `choice` 513 |
| [`DataTableThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table_theme.dart#L40) | `relation` 62 · `choice` 67 |
| [`DatePickerDialog.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L311) | `date` 339, 343, 347, 351 |
| [`DatePickerThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L45) | `mode` 90 |
| [`DateTimeRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L453) | `date` 454 |
| [`DefaultTabController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L357) | `nonnegative` 367 · `index` 368 |
| [`DesktopTextSelectionToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/desktop_text_selection_toolbar.dart#L34) | `count` 36 |
| [`Dialog.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L68) | `nonnegative` 86 |
| [`DialogTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog_theme.dart#L35) | `choice` 53 |
| [`Divider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/divider.dart#L57) | `nonnegative` 69, 70, 71, 72 |
| [`Drawer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/drawer.dart#L139) | `nonnegative` 155 |
| [`DropdownButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L971) | `index` 1022 · `bound` 1035 |
| [`DropdownButtonFormField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `index` 1843 · `bound` 1856 · `choice` 1857 |
| [`DropdownMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L181) | `mode` 232, 233, 238 · `choice` 239 |
| [`DropdownMenuThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L33) | `mode` 41 |
| [`ExpansionTile.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/expansion_tile.dart#L119) | `mode` 157 |
| [`FilterChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filter_chip.dart#L120) | `nonnegative` 164, 165 |
| [`FilterChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filter_chip.dart#L72) | `nonnegative` 116, 117 |
| [`FlexibleSpaceBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L80) | `bound` 92 |
| [`FlexibleSpaceBarSettings.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L375) | `nonnegative` 388, 389, 390, 391 · `relation` 392, 393, 394 |
| [`FloatingActionButton.extended`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L210) | `nonnegative` 246, 247, 248, 249, 250 |
| [`FloatingActionButton.large`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L167) | `nonnegative` 197, 198, 199, 200, 201 |
| [`FloatingActionButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L82) | `nonnegative` 111, 112, 113, 114, 115 |
| [`FloatingActionButton.small`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L124) | `nonnegative` 154, 155, 156, 157, 158 |
| [`IconButton.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L216) | `positive` 247 |
| [`IconButton.filledTonal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L250) | `positive` 283 |
| [`IconButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L176) | `positive` 213 |
| [`IconButton.outlined`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L286) | `positive` 318 |
| [`Ink.image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `geometry` 198 |
| [`Ink.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L139) | `geometry` 159 · `helper` 160 · `choice` 161 |
| [`InkFeature.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L676) | `debug` 682 |
| [`InkSparkle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L60) | `mode` 115 · `debug` 165 |
| [`InputChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_chip.dart#L87) | `nonnegative` 135, 136 |
| [`InputDatePickerFormField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_date_picker_form_field.dart#L39) | `date` 69, 73, 77, 81 |
| [`InputDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2772) | `choice` 2847, 2851, 2855, 2859, 2863, 2867 |
| [`InputDecorationTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L4292) | `choice` 4335 |
| [`LinearProgressIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L415) | `positive` 438 · `choice` 439 |
| [`ListTile.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L386) | `needs` 430 |
| [`ListTileTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile_theme.dart#L360) | `choice` 384 |
| [`Material.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L184) | `nonnegative` 208 · `choice` 209 · `mode` 210 |
| [`MaterialApp.router`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L278) | `needs` 323 |
| [`MaterialBanner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/banner.dart#L101) | `nonnegative` 124 |
| [`MaterialButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_button.dart#L54) | `nonnegative` 94, 95, 96, 97, 98 |
| [`MaterialPageRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page.dart#L36) | `mode` 48 |
| [`NavigationBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L98) | `count` 122 · `index` 123 |
| [`NavigationRail.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L69) | `index` 116 · `positive` 117, 118, 119 · `relation` 120 · `mode` 121 |
| [`OutlineInputBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L310) | `nonnegative` 335 |
| [`PaginatedDataTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/paginated_data_table.dart#L66) | `needs` 131 · `count` 132 · `index` 133, 151 · `relation` 136 · `choice` 141, 155 · `positive` 147 · `nonnegative` 148 · `helper` 149 |
| [`PopupMenuButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L1328) | `choice` 1361 |
| [`RadioListTile.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/radio_list_tile.dart#L214) | `needs` 271 |
| [`RadioListTile.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/radio_list_tile.dart#L154) | `needs` 212 |
| [`RangeSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L122) | `relation` 176, 177, 178, 179 · `positive` 180 |
| [`RawChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip.dart#L847) | `nonnegative` 896, 897 |
| [`RawMaterialButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button.dart#L48) | `nonnegative` 81, 82, 83, 84, 85 |
| [`RefreshIndicator.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L167) | `nonnegative` 199 |
| [`RefreshIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L139) | `nonnegative` 165 |
| [`RefreshIndicator.noSpinner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L201) | `nonnegative` 224 |
| [`ReorderableListView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/reorderable_list.dart#L137) | `nonnegative` 206 · `choice` 207, 213 |
| [`ReorderableListView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/reorderable_list.dart#L67) | `choice` 118, 128 · `count` 124 |
| [`SearchDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L117) | `choice` 162 |
| [`SegmentedButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart#L120) | `count` 146 · `mode` 147, 148 |
| [`SelectableText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/selectable_text.dart#L149) | `positive` 201, 202 · `relation` 203 · `choice` 207 |
| [`SelectableText.rich`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/selectable_text.dart#L213) | `positive` 260, 261 · `relation` 262 · `choice` 266 |
| [`ShapedInputBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L607) | `nonnegative` 632 |
| [`Slider.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L211) | `relation` 253, 254, 258 · `positive` 262 |
| [`Slider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L151) | `relation` 200, 201, 205 · `positive` 209 |
| [`SliverAppBar.large`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L1688) | `mode` 1751 · `positive` 1752 · `relation` 1753 |
| [`SliverAppBar.medium`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L1617) | `mode` 1680 · `positive` 1681 · `relation` 1682 |
| [`SliverAppBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L1568) | `mode` 1609 · `positive` 1610 · `relation` 1611 |
| [`SnackBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/snack_bar.dart#L272) | `nonnegative` 296 · `choice` 297 · `bound` 298 |
| [`SnackBarAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/snack_bar.dart#L88) | `mode` 97 |
| [`SnackBarThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/snack_bar_theme.dart#L66) | `nonnegative` 85 · `mode` 86, 95 · `bound` 90 |
| [`SpellCheckSuggestionsToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/spell_check_suggestions_toolbar.dart#L33) | `count` 38 |
| [`Stepper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L205) | `index` 232 · `bound` 233, 238 · `relation` 242 |
| [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L144) | `needs` 199, 200 |
| [`Switch.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L95) | `needs` 141, 142 |
| [`SwitchListTile.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L228) | `needs` 291, 292, 293 |
| [`SwitchListTile.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L161) | `needs` 224, 225, 226 |
| [`Tab.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L116) | `needs` 123 · `choice` 127 |
| [`TabBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L993) | `mode` 1045 |
| [`TabBar.secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1047) | `mode` 1101 |
| [`TabBarTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_bar_theme.dart#L30) | `choice` 51 |
| [`TabController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L101) | `nonnegative` 115 · `index` 116 |
| [`TabPageSelector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L2592) | `positive` 2600 |
| [`TextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L204) | `text` 330 · `positive` 335, 336 · `relation` 337 · `mode` 341, 345, 348 · `bound` 346 |
| [`TextFormField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `choice` 194, 208 · `text` 195 · `positive` 196, 197 · `relation` 198 · `mode` 202, 206 · `bound` 207 |
| [`TextSelectionToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_selection_toolbar.dart#L42) | `count` 49 |
| [`ThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L221) | `throw` 393, 539 · `mode` 423 · `choice` 431, 432, 433 |
| [`ThemeData.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L693) | `needs` 812 |
| [`TimePickerThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L46) | `mode` 74 |
| [`ToggleButtons.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/toggle_buttons.dart#L202) | `count` 241 |
| [`Tooltip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L98) | `choice` 139, 143 |
| [`TooltipThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip_theme.dart#L37) | `choice` 58 |
| [`Typography.material2014`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L104) | `needs` 122 |
| [`Typography.material2018`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L133) | `needs` 151 |
| [`Typography.material2021`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L162) | `needs` 184 |
| [`VerticalDivider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/divider.dart#L245) | `nonnegative` 257, 258, 259, 260 |
| [`VisualDensity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3184) | `bound` 3189, 3190, 3191, 3192 |
| [`YearPicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1380) | `date` 1399 |

## `widgets`

| Constructor | Test family and source line |
| --- | --- |
| [`Align.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2494) | `nonnegative` 2503, 2504 |
| [`AndroidView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L71) | `needs` 86 |
| [`AnimatedAlign.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L980) | `nonnegative` 991, 992 |
| [`AnimatedContainer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L608) | `geometry` 627, 628 · `helper` 629, 630 · `choice` 631 |
| [`AnimatedDefaultTextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L2058) | `positive` 2072 |
| [`AnimatedFractionallySizedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L2344) | `nonnegative` 2359, 2360 |
| [`AnimatedGrid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L386) | `nonnegative` 401 |
| [`AnimatedList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L77) | `nonnegative` 92 |
| [`AnimatedList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L94) | `nonnegative` 177 |
| [`AnimatedOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1851) | `bound` 1862 |
| [`AnimatedPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L890) | `geometry` 899 |
| [`AnimatedPhysicalModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L2195) | `nonnegative` 2216 |
| [`AnimatedPositioned.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1130) | `choice` 1148, 1149 |
| [`AnimatedPositionedDirectional.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1302) | `choice` 1319, 1320 |
| [`AppLifecycleListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L66) | `debug` 80 |
| [`AspectRatio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3763) | `positive` 3767 |
| [`BackdropFilter.grouped`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L676) | `needs` 695 · `choice` 699 |
| [`BackdropFilter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L651) | `needs` 666 · `choice` 670 |
| [`BannerPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart#L62) | `debug` 72 |
| [`BouncingScrollSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L19) | `relation` 42 · `finite` 65, 72 |
| [`ChildVicinity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1836) | `bound` 1839, 1840 |
| [`ConstrainedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2892) | `helper` 2894 |
| [`Container.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L247) | `geometry` 271, 272 · `helper` 273, 274 · `needs` 275 · `choice` 276 |
| [`ContentInsertionConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L478) | `count` 488 |
| [`ContextMenuButtonItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/context_menu_button_item.dart#L197) | `choice` 206 |
| [`CustomPaint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L848) | `needs` 857 |
| [`DefaultTextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L56) | `positive` 73 |
| [`DialogWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1659) | `throw` 1671 |
| [`DialogWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L550) | `throw` 582 · `geometry` 588 |
| [`DialogWindowController.shrinkWrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L602) | `throw` 622 |
| [`DialogWindowControllerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L767) | `throw` 794 |
| [`DialogWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L590) | `throw` 613, 634 |
| [`DirectionalCaretMovementIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L70) | `mode` 76 |
| [`Dismissible.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L94) | `needs` 118 |
| [`DisposableBuildContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/disposable_build_context.dart#L26) | `lifetime` 33 · `debug` 37 |
| [`DragTarget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L626) | `choice` 647 |
| [`Draggable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L181) | `nonnegative` 205 |
| [`DraggableScrollableNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L437) | `nonnegative` 449 · `bound` 450 · `relation` 451, 452, 453, 454 |
| [`DraggableScrollableSheet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L305) | `nonnegative` 318 · `bound` 319 · `relation` 320, 321 · `date` 322 |
| [`DrivenScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L694) | `date` 703 |
| [`EditableText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L840) | `text` 944 · `positive` 950 · `relation` 951 · `mode` 955, 959, 982 |
| [`Element.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3576) | `debug` 3580 |
| [`ExtendSelectionToLineBreakIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L188) | `mode` 194 |
| [`FadeInImage.assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L234) | `mode` 303 |
| [`FadeInImage.memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L148) | `mode` 212 |
| [`FadeInImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L93) | `mode` 138 |
| [`Flex.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5314) | `needs` 5338 |
| [`Form.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L61) | `choice` 80, 84 |
| [`FractionallySizedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3269) | `nonnegative` 3279, 3280 |
| [`GestureDetector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L225) | `helper` 305 · `assert-throw` 318, 328 |
| [`GridPaper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/grid_paper.dart#L64) | `positive` 72, 76 |
| [`HeroController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L830) | `debug` 835 |
| [`Icon.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L75) | `bound` 91 · `positive` 92, 93 |
| [`IconThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme_data.dart#L28) | `bound` 42 · `positive` 43, 44 |
| [`Image.asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) | `positive` 745, 746 |
| [`Image.file`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L501) | `mode` 563 · `positive` 575, 576 |
| [`Image.memory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L748) | `positive` 812, 813 |
| [`Image.network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) | `positive` 498, 499 |
| [`ImageIcon.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image_icon.dart#L26) | `mode` 36 |
| [`InteractiveViewer.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L107) | `positive` 134, 135, 137 · `finite` 136, 138, 142 · `relation` 139 |
| [`InteractiveViewer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L68) | `positive` 90, 91, 93 · `finite` 92, 94, 98 · `relation` 95 |
| [`IntrinsicWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3827) | `nonnegative` 3831, 3832 |
| [`KeySet.fromSet`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L86) | `count` 91 |
| [`KeySet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L52) | `debug` 61, 68, 75 · `count` 80 |
| [`LimitedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3380) | `nonnegative` 3388, 3389 |
| [`ListView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) | `nonnegative` 1439 · `relation` 1440 · `choice` 1441 |
| [`ListView.custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `choice` 1633 |
| [`ListView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) | `choice` 1357 |
| [`ListView.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) | `nonnegative` 1565 · `choice` 1566 |
| [`ListWheelScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L580) | `positive` 603, 604, 606, 608, 609 · `bound` 605, 607 · `mode` 610 |
| [`ListWheelScrollView.useDelegate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L616) | `positive` 639, 640, 642, 644, 645 · `bound` 641, 643 · `mode` 646 |
| [`ListWheelViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L1003) | `positive` 1031, 1032, 1035, 1036 · `bound` 1033, 1034 · `mode` 1037 |
| [`Localizations.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L479) | `count` 486 |
| [`MediaQueryData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L206) | `mode` 247 |
| [`MultiChildRenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7187) | `helper` 7189 |
| [`NavigatorPopHandler.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator_pop_handler.dart#L41) | `choice` 52 |
| [`Opacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L343) | `bound` 351 |
| [`OverlayEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L112) | `debug` 123 |
| [`OverscrollNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L227) | `finite` 235 · `bound` 236 |
| [`PageController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L120) | `positive` 127 |
| [`PageView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L726) | `mode` 770 |
| [`PageView.custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L784) | `mode` 812 |
| [`PageView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L681) | `mode` 716 |
| [`PhysicalModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1388) | `nonnegative` 1403 |
| [`PhysicalShape.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1488) | `nonnegative` 1501 |
| [`PlatformMenuItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L719) | `choice` 728 |
| [`PopScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pop_scope.dart#L84) | `choice` 96 |
| [`PopupWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1769) | `throw` 1780 |
| [`PopupWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L928) | `throw` 955 |
| [`PopupWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L1025) | `throw` 1056 |
| [`Positioned.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4914) | `choice` 4936, 4937 |
| [`RawAutocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L172) | `needs` 187, 192 · `choice` 193 |
| [`RawMagnifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L452) | `bound` 467 |
| [`RawRadio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_radio.dart#L49) | `needs` 62 |
| [`RawScrollbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1002) | `mode` 1031 · `nonnegative` 1035, 1037 · `relation` 1036 · `choice` 1038 |
| [`RawView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L337) | `needs` 356, 360 |
| [`RawWebImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart#L11) | `throw` 22 |
| [`RenderTwoDimensionalViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L533) | `mode` 557, 561 · `debug` 576 |
| [`ReorderableList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L141) | `nonnegative` 182 · `choice` 183, 189 |
| [`RestorableEnum.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L616) | `index` 620 |
| [`RestorableEnumN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L522) | `index` 526 |
| [`RichText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6515) | `positive` 6544 · `needs` 6545 · `mode` 6546 |
| [`Route.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L164) | `debug` 175 |
| [`RouteInformation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L50) | `choice` 63 |
| [`Router.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L359) | `needs` 374 |
| [`RouterConfig.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L136) | `needs` 148 |
| [`SatelliteWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1827) | `throw` 1839 |
| [`SatelliteWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1155) | `throw` 1196 · `geometry` 1200 |
| [`SatelliteWindowController.shrinkWrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1216) | `throw` 1238 |
| [`SatelliteWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L1240) | `throw` 1267, 1291 |
| [`ScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L68) | `debug` 70 |
| [`ScrollDragController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L257) | `positive` 265 · `debug` 274 |
| [`ScrollPositionWithSingleContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position_with_single_context.dart#L47) | `lifetime` 74 |
| [`ScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L96) | `choice` 131 · `mode` 137 · `bound` 138 · `nonnegative` 139 |
| [`Scrollable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L121) | `nonnegative` 136 |
| [`ScrollbarPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L94) | `choice` 112 · `nonnegative` 113, 115 · `relation` 114 · `geometry` 116 · `needs` 117 |
| [`SelectionOverlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L1091) | `lifetime` 1129 · `debug` 1130 |
| [`ShortcutSerialization.character`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L46) | `text` 54 |
| [`ShortcutSerialization.modifier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L69) | `mode` 79 |
| [`SingleActivator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L434) | `mode` 466 |
| [`SingleChildScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/single_child_scroll_view.dart#L148) | `choice` 163 |
| [`SizeTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L446) | `nonnegative` 464 · `choice` 465 |
| [`SliverAnimatedGrid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L1135) | `nonnegative` 1143 |
| [`SliverAnimatedList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L989) | `nonnegative` 996 |
| [`SliverAnimatedOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1966) | `bound` 1977 |
| [`SliverCrossAxisExpanded.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1702) | `bound` 1706 |
| [`SliverFillViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_fill.dart#L36) | `positive` 43 |
| [`SliverList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L232) | `choice` 303 · `helper` 317 · `assert-throw` 319 |
| [`SliverOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1344) | `bound` 1352 |
| [`SliverReorderableList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L574) | `nonnegative` 599 · `choice` 600, 606 |
| [`SliverVisibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L546) | `mode` 565, 569, 573, 577 |
| [`Spacer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/spacer.dart#L42) | `positive` 45 |
| [`StatefulElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5919) | `lifetime` 5921, 5936, 5938, 5945 · `assert-throw` 5923 |
| [`StretchEffect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L24) | `bound` 34 |
| [`Table.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L119) | `needs` 129 · `count` 133, 146, 168 · `assert-throw` 139, 150, 157 |
| [`Text.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L498) | `choice` 532 |
| [`Text.rich`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L537) | `choice` 570 |
| [`TextEditingController.fromValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L257) | `text` 262 |
| [`TextSelectionOverlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L331) | `debug` 351 |
| [`Title.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L13) | `bound` 19 |
| [`TooltipWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1703) | `throw` 1715 |
| [`TooltipWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L786) | `throw` 816 |
| [`TooltipWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L864) | `throw` 895 |
| [`Transform.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1676) | `needs` 1724 · `choice` 1728 |
| [`TwoDimensionalChildBuilderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L995) | `bound` 1003, 1004 |
| [`TwoDimensionalViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L137) | `mode` 162, 166 |
| [`UiKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L314) | `needs` 327 |
| [`View.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L76) | `needs` 99, 103 |
| [`Viewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L57) | `index` 82 · `needs` 83 |
| [`Visibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L237) | `mode` 257, 261, 265, 269, 273 |
| [`WidgetSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L72) | `needs` 82 |
| [`WidgetsApp.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L291) | `choice` 375, 380 · `needs` 385, 399, 413 · `count` 419 |
| [`WidgetsApp.router`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L426) | `helper` 467 · `choice` 469 · `needs` 479, 483 · `count` 489 |
| [`Window.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1558) | `throw` 1570 |
| [`WindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L198) | `throw` 240 · `geometry` 244 |
| [`WindowController.shrinkWrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L257) | `throw` 295 |
| [`WindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L348) | `throw` 369, 384 |
| [`WindowEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L2510) | `throw` 2520 |
| [`WindowRegistry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L2380) | `throw` 2386 |
| [`WindowScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1894) | `throw` 1919 |
| [`WindowingOwnerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L67) | `throw` 80, 84 · `lifetime` 87 |
| [`WindowingOwnerMacOS.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_macos.dart#L65) | `throw` 75, 79 · `lifetime` 82 |
| [`WindowingOwnerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L106) | `throw` 120, 124 · `lifetime` 127 |
