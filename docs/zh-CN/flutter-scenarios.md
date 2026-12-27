[English](../en/flutter-scenarios.md) | 简体中文 | [한국어](../ko/flutter-scenarios.md)

# Flutter 移动端场景

改变单一输入或测试失败行为时补充[边界用例](flutter-boundaries.md)。

使用[包与区域变体](flutter-packages.md)重复相关用例，包括 L01–L05。

结合[分析](flutter-audit.md)和[控件绑定](../../rules/controls/bindings.v1.json)阅读。82 个场景按类型归纳 186 个绑定，其中 179 个类、5 个具名构造函数和 2 种搜索外观。均未执行。只执行真实应用提供的操作。缺少证据时保留场景并记录原因。

## 每个场景的证据

记录版本、应用入口、平台、区域、字体、像素比、时钟、种子和提供的响应。观察初始状态、操作、首帧、稳定状态和重载。可用时比较 390×844 和 1440×920 逻辑像素。分别改变明暗主题、字体缩放和方向。标明不支持的窗口，分开记录 iOS 和 Android。

转换时保留节点、部件、顺序、单位、状态和来源。将独立应用输出与共享布局及 GPUI 比较。操作顺序、值和辅助功能结果须完全一致。运行前固定几何和像素容差。缺失观测保持未验证。无法表达的胜出值保留在 `unmodeledStyle`。无法渲染的单元须记录原因。

## 连续场景

- C08 → C42 → C01。从关闭开始，分别点击行和开关。接受一次更改，拒绝下一次，禁用后重试。比较提议值、最终值和播报值。重复保存或禁用时发生更改均为失败。

- C13 → C19 → C01。从空值开始，组合输入韩文、确认、选择、删除再提交。只读时重复。比较组合区间、选区、光标、焦点和回调。单独记录无法获取的 IME 证据。

- C41 → C22 → C27。滚动带键列表、刷新、重排并打开底部面板。在列表中部和顶部拖动。关闭后更改主题、放大文字并重载。比较保留的条目标识和焦点。快速保存后拒绝过期结果。

## 场景索引

| ID | 类型 | 操作→证据 | 绑定 |
|---|---|---|---|
| C01 | button | 点击、长按和取消 → 回调次数 | cupertino.CupertinoButton, material.ElevatedButton, material.FilledButton, material.MaterialButton, material.OutlinedButton, material.SnackBarAction, material.TextButton |
| C02 | icon-button | 聚焦后禁用 → 无障碍名称和操作 | material.CloseButton, material.DrawerButton, material.EndDrawerButton, material.ExpandIcon, material.IconButton |
| C03 | floating-action-button | 滚动并打开键盘 → 点击边界 | material.FloatingActionButton |
| C04 | back-button | 连续返回 → 根路由和焦点 | cupertino.CupertinoNavigationBarBackButton, material.BackButton |
| C05 | dialog-action | 选择普通或破坏性操作 → 返回值 | cupertino.CupertinoDialogAction |
| C06 | sheet-action | 取消后再选择 → 区分结果 | cupertino.CupertinoActionSheetAction |
| C07 | checkbox | 循环三态 → 混合语义 | cupertino.CupertinoCheckbox, material.Checkbox |
| C08 | switch | 接受或拒绝切换 → 最终值 | cupertino.CupertinoSwitch, material.Switch |
| C09 | radio-button | 组内重复选择 → 取消选择规则 | cupertino.CupertinoRadio, material.Radio |
| C10 | segmented-control | 清空最后选项 → 允许的集合 | cupertino.CupertinoSegmentedControl, cupertino.CupertinoSlidingSegmentedControl, material.SegmentedButton, material.ToggleButtons |
| C11 | slider | 拖至两端 → 步长和滑块 | cupertino.CupertinoSlider, material.Slider |
| C12 | range-slider | 交叉拖动 → 端点顺序 | material.RangeSlider |
| C13 | text-field | 组合输入、选择和删除 → 文本与光标 | cupertino.CupertinoTextField, cupertino.CupertinoTextField.borderless, material.InputDatePickerFormField, material.InputDecorator, material.TextField, material.TextFormField |
| C14 | autocomplete-field | 颠倒响应顺序 → 选中建议 | material.Autocomplete |
| C15 | search-field | 清空再取消 → 文本和焦点 | cupertino.CupertinoSearchTextField, material.SearchAnchor.bar, material.SearchBar |
| C16 | search-view | 固定和全屏展开 → 返回后的锚点 | SearchAnchor.docked, SearchAnchor.full-screen, material.SearchDelegate |
| C17 | text-label | 缩窄并放大 → 行数和省略 | material.SelectableText, widgets.Text |
| C18 | text-magnifier | 拖至屏幕边缘 → 放大镜位置 | cupertino.CupertinoMagnifier, cupertino.CupertinoTextMagnifier, material.Magnifier, material.TextMagnifier |
| C19 | text-selection-toolbar | 切换只读 → 可用编辑命令 | cupertino.CupertinoAdaptiveTextSelectionToolbar, cupertino.CupertinoDesktopTextSelectionToolbar, cupertino.CupertinoSpellCheckSuggestionsToolbar, cupertino.CupertinoSpellCheckSuggestionsToolbar.editableText, cupertino.CupertinoTextSelectionToolbar, material.AdaptiveTextSelectionToolbar, material.DesktopTextSelectionToolbar, material.SpellCheckSuggestionsToolbar, material.SpellCheckSuggestionsToolbar.editableText, material.TextSelectionToolbar, widgets.SystemContextMenu |
| C20 | progress-bar | 比较缺省、0、中间值、1 和越界值 → 轨道 | cupertino.CupertinoLinearActivityIndicator, material.LinearProgressIndicator |
| C21 | progress-ring | 冻结旋转 → 帧和进度语义 | cupertino.CupertinoActivityIndicator, material.CircularProgressIndicator |
| C22 | refresh-indicator | 取消再刷新 → 完成时刻和偏移 | cupertino.CupertinoSliverRefreshControl, material.RefreshIndicator, material.RefreshProgressIndicator |
| C23 | alert-dialog | 分别点击遮罩和确认 → 关闭行为 | cupertino.CupertinoAlertDialog, material.AlertDialog |
| C24 | about-dialog | 打开许可后返回 → 元数据保留 | material.AboutDialog |
| C25 | dialog | 放大文字并选择末项 → 结果 | material.Dialog, material.SimpleDialog |
| C26 | action-sheet | 滚动后取消 → 固定操作区 | cupertino.CupertinoActionSheet |
| C27 | bottom-sheet | 列表顶部和中部拖动 → 手势归属 | cupertino.CupertinoSheetRoute, material.BottomSheet, material.ModalBottomSheetRoute |
| C28 | popover | 更改对比度 → 裁剪和背景 | cupertino.CupertinoPopupSurface |
| C29 | menu | 边缘打开子菜单 → 位置和关闭 | cupertino.CupertinoContextMenu, cupertino.CupertinoMenuAnchor, material.MenuAnchor |
| C30 | menu-bar | 移动焦点再激活 → 命令次数 | material.MenuBar, widgets.PlatformMenuBar |
| C31 | menu-button | 取消再打开 → 选中值 | material.PopupMenuButton |
| C32 | menu-item | 点击已选和禁用项 → 操作 | cupertino.CupertinoContextMenuAction, cupertino.CupertinoMenuItem, material.CheckboxMenuButton, material.CheckedPopupMenuItem, material.DropdownMenuItem, material.MenuItemButton, material.PopupMenuItem, material.SimpleDialogOption |
| C33 | menu-separator | 经过分隔线 → 无选择事件 | cupertino.CupertinoMenuDivider, material.PopupMenuDivider |
| C34 | drop-down-button | 重复选中值 → 断言条件 | material.DropdownButton |
| C35 | drop-down-list | 选择并重置表单 → 值和错误 | material.DropdownButtonFormField, material.DropdownMenu, material.DropdownMenuFormField |
| C36 | calendar | 切换月份 → 闰日和禁选日 | material.CalendarDatePicker, material.YearPicker |
| C37 | date-picker | 尝试两个边界后取消 → 返回值 | cupertino.CupertinoDatePicker, material.DatePickerDialog, material.DateRangePickerDialog |
| C38 | time-picker | 跨越午夜 → 区分时间与时长 | cupertino.CupertinoTimerPicker, material.TimePickerDialog |
| C39 | picker-wheel | 快速滑动并停止 → 最终索引 | cupertino.CupertinoPicker, widgets.ListWheelScrollView |
| C40 | picker-overlay | 缩放文字 → 覆盖层对齐 | cupertino.CupertinoPickerDefaultSelectionOverlay |
| C41 | list | 按键重排 → 项状态保留 | material.ReorderableListView |
| C42 | list-row | 分别点击行和子项 → 事件次数 | cupertino.CupertinoFormRow, cupertino.CupertinoListTile, cupertino.CupertinoTextFormFieldRow, material.AboutListTile, material.CheckboxListTile, material.ListTile, material.RadioListTile, material.SwitchListTile |
| C43 | list-section | 删除一行 → 分区边缘 | cupertino.CupertinoFormSection, cupertino.CupertinoListSection |
| C44 | panel-list | 展开两个面板 → 同时打开的标识 | material.ExpansionPanelList, material.ExpansionPanelList.radio |
| C45 | expander | 折叠再展开 → 输入保留 | cupertino.CupertinoExpansionTile, material.ExpansionTile |
| C46 | grid-cell | 限制标题宽度 → 图标边界 | material.GridTileBar |
| C47 | table | 排序和翻页 → 已选行键 | material.DataTable, material.PaginatedDataTable |
| C48 | carousel | 反向滑动 → 卡片可见范围 | material.CarouselView |
| C49 | navigation-bar | 折叠顶部 → 标题和顶部边距 | cupertino.CupertinoNavigationBar, cupertino.CupertinoSliverNavigationBar, material.AppBar, material.FlexibleSpaceBar, material.SliverAppBar |
| C50 | navigation-drawer | 打开后返回 → 抽屉和焦点 | material.Drawer, material.NavigationDrawer |
| C51 | navigation-drawer-header | 改变顶部边距 → 标头内边距 | material.DrawerHeader |
| C52 | navigation-drawer-item | 重复选择目标 → 路由数量 | material.NavigationDrawerDestination |
| C53 | navigation-indicator | 冻结选择变化 → 指示器位置 | material.NavigationIndicator |
| C54 | navigation-rail | 展开导航栏 → 标签位置 | material.NavigationRail |
| C55 | navigation-rail-item | 聚焦其他项 → 区分选中状态 | material.NavigationRailDestination |
| C56 | toolbar | 移动浮动按钮 → 缺口和点击区 | material.BottomAppBar |
| C57 | classic-tab-bar | 首尾切换 → 标签和颜色 | material.BottomNavigationBar |
| C58 | tab | 切换方向 → 文字和图标位置 | material.Tab |
| C59 | tab-bar | 选择末项和无效索引 → 边界 | cupertino.CupertinoTabBar, material.NavigationBar |
| C60 | tab-bar-item | 选择并缩放 → 图标和语义 | material.NavigationDestination |
| C61 | tab-strip | 交替滑动和点击 → 控制器索引 | material.TabBar |
| C62 | page | 键盘打开时旋转 → 内容区和边距 | cupertino.CupertinoPageScaffold, cupertino.CupertinoTabScaffold, material.Scaffold |
| C63 | page-indicator | 中断翻页 → 选中点 | material.TabPageSelector, material.TabPageSelectorIndicator |
| C64 | step | 修复错误 → 图标和状态 | material.Step |
| C65 | step-list | 前进后退 → 表单保留 | material.Stepper |
| C66 | snack-bar | 排队和关闭 → 顺序和原因 | material.SnackBar |
| C67 | message-bar | 滚动后关闭 → 恢复内容高度 | material.MaterialBanner |
| C68 | tooltip | 长按并释放 → 时序和播报 | material.Tooltip |
| C69 | error-box | 重放应用错误 → 区分查看器失败 | widgets.ErrorWidget |
| C70 | avatar | 图片解码失败 → 后备子项 | material.CircleAvatar |
| C71 | badge | 比较 0、计数溢出和镜像 → 标签和偏移 | material.Badge |
| C72 | chip | 选择后删除 → 独立操作 | material.ActionChip, material.Chip, material.ChoiceChip, material.FilterChip, material.InputChip, material.RawChip |
| C73 | icon | 动画中镜像 → 方向和帧 | cupertino.CupertinoListTileChevron, material.AnimatedIcon, material.BackButtonIcon, material.CloseButtonIcon, material.DrawerButtonIcon, material.EndDrawerButtonIcon |
| C74 | brand-logo | 调整装饰尺寸 → 比例和裁剪 | painting.FlutterLogoDecoration, widgets.FlutterLogo |
| C75 | corner-ribbon | 切换构建模式 → 角落位置与可见性 | widgets.Banner, widgets.BannerPainter, widgets.CheckedModeBanner |
| C76 | card | 改变间距 → 接缝和阴影 | material.Card, material.MergeableMaterial |
| C77 | surface | 变色时按下 → 墨迹顺序 | material.Material |
| C78 | divider | 比较 0 和正厚度 → 物理线宽 | material.Divider, material.VerticalDivider |
| C79 | grid-paper | 缩放网格 → 主次线 | widgets.GridPaper |
| C80 | placeholder-box | 更改约束 → 区分源占位符 | widgets.Placeholder |
| C81 | scrollbar | 长短内容下拖动 → 滑块偏移 | cupertino.CupertinoScrollbar, material.Scrollbar, widgets.RawScrollbar |
| C82 | license-page | 打开详情并返回 → 条目和滚动位置 | material.LicensePage |
