English | [简体中文](../zh-CN/flutter-scenarios.md) | [한국어](../ko/flutter-scenarios.md)

# Flutter mobile scenarios

Add the [boundary cases](flutter-boundaries.md) when varying one input or testing failure behavior.

Repeat relevant cases with the [package and locale variations](flutter-packages.md), including L01–L05.

Use the [audit](flutter-audit.md) and [control bindings](../../rules/controls/bindings.v1.json). These 82 cases group 186 bindings by kind. Of these, 179 match classes, 5 named constructors and 2 search appearances. All cases await execution. Apply each action only where the real app exposes it. Record missing evidence instead of dropping a case.

## Evidence for every case

Record the revision, app entry, platform, locale, fonts, pixel ratio, clock, seed and supplied responses. Observe initial state, action, first frame, settled state and reload. Run at 390×844 and 1440×920 logical pixels where available. Vary light and dark, text scaling and direction separately. Label unsupported windows. Keep iOS and Android results separate.

Keep node, part, order, unit, state and origin through conversion. Compare independent app output with shared layout and GPUI. Require exact action order, values and accessibility results. Freeze geometry and pixel tolerances before running. A missing observation stays unverified. Preserve unsupported winners in `unmodeledStyle`. Record a reason for unrenderable cells.

## Connected flows

- C08 → C42 → C01. Start off. Tap the row and switch separately. Accept one change, reject another, then disable and retry. Compare proposed, committed and spoken values. Fail on duplicate saves or a change while disabled.

- C13 → C19 → C01. Start empty. Compose Korean text, commit, select, delete and submit. Repeat read-only. Compare composing range, selection, caret, focus and callbacks. Report unavailable IME evidence separately.

- C41 → C22 → C27. Scroll a keyed list, refresh, reorder and open a sheet. Drag inside the list and at its top. Dismiss, change theme, enlarge text and reload. Compare retained item identity and focus. Reject stale results after rapid saves.

## Case index

| ID | Kind | Action→evidence | Bindings |
|---|---|---|---|
| C01 | button | Tap, hold and cancel → callback counts | cupertino.CupertinoButton, material.ElevatedButton, material.FilledButton, material.MaterialButton, material.OutlinedButton, material.SnackBarAction, material.TextButton |
| C02 | icon-button | Focus then disable → accessible name and action | material.CloseButton, material.DrawerButton, material.EndDrawerButton, material.ExpandIcon, material.IconButton |
| C03 | floating-action-button | Scroll and open keyboard → hit bounds | material.FloatingActionButton |
| C04 | back-button | Pop twice → root handling and focus | cupertino.CupertinoNavigationBarBackButton, material.BackButton |
| C05 | dialog-action | Choose normal or destructive action → result | cupertino.CupertinoDialogAction |
| C06 | sheet-action | Cancel then choose → distinct results | cupertino.CupertinoActionSheetAction |
| C07 | checkbox | Cycle three states → mixed semantics | cupertino.CupertinoCheckbox, material.Checkbox |
| C08 | switch | Accept or reject a toggle → committed value | cupertino.CupertinoSwitch, material.Switch |
| C09 | radio-button | Reselect in group → deselection policy | cupertino.CupertinoRadio, material.Radio |
| C10 | segmented-control | Clear last selection → allowed set | cupertino.CupertinoSegmentedControl, cupertino.CupertinoSlidingSegmentedControl, material.SegmentedButton, material.ToggleButtons |
| C11 | slider | Drag to both endpoints → step and thumb | cupertino.CupertinoSlider, material.Slider |
| C12 | range-slider | Cross thumbs → ordered endpoints | material.RangeSlider |
| C13 | text-field | Compose, select and delete → text and caret | cupertino.CupertinoTextField, cupertino.CupertinoTextField.borderless, material.InputDatePickerFormField, material.InputDecorator, material.TextField, material.TextFormField |
| C14 | autocomplete-field | Reverse response order → chosen suggestion | material.Autocomplete |
| C15 | search-field | Clear then cancel → text and focus | cupertino.CupertinoSearchTextField, material.SearchAnchor.bar, material.SearchBar |
| C16 | search-view | Open docked and full screen → anchor on return | SearchAnchor.docked, SearchAnchor.full-screen, material.SearchDelegate |
| C17 | text-label | Narrow and enlarge → lines and ellipsis | material.SelectableText, widgets.Text |
| C18 | text-magnifier | Drag to screen edge → magnifier position | cupertino.CupertinoMagnifier, cupertino.CupertinoTextMagnifier, material.Magnifier, material.TextMagnifier |
| C19 | text-selection-toolbar | Toggle read-only → available edit commands | cupertino.CupertinoAdaptiveTextSelectionToolbar, cupertino.CupertinoDesktopTextSelectionToolbar, cupertino.CupertinoSpellCheckSuggestionsToolbar, cupertino.CupertinoSpellCheckSuggestionsToolbar.editableText, cupertino.CupertinoTextSelectionToolbar, material.AdaptiveTextSelectionToolbar, material.DesktopTextSelectionToolbar, material.SpellCheckSuggestionsToolbar, material.SpellCheckSuggestionsToolbar.editableText, material.TextSelectionToolbar, widgets.SystemContextMenu |
| C20 | progress-bar | Compare omission, 0, midrange, 1 and outliers → track | cupertino.CupertinoLinearActivityIndicator, material.LinearProgressIndicator |
| C21 | progress-ring | Freeze rotation → frame and progress semantics | cupertino.CupertinoActivityIndicator, material.CircularProgressIndicator |
| C22 | refresh-indicator | Cancel then refresh → completion and offset | cupertino.CupertinoSliverRefreshControl, material.RefreshIndicator, material.RefreshProgressIndicator |
| C23 | alert-dialog | Tap barrier and confirm separately → dismissal | cupertino.CupertinoAlertDialog, material.AlertDialog |
| C24 | about-dialog | Open licenses and return → retained metadata | material.AboutDialog |
| C25 | dialog | Enlarge text and select last item → result | material.Dialog, material.SimpleDialog |
| C26 | action-sheet | Scroll then cancel → fixed action area | cupertino.CupertinoActionSheet |
| C27 | bottom-sheet | Drag at top and mid-list → gesture owner | cupertino.CupertinoSheetRoute, material.BottomSheet, material.ModalBottomSheetRoute |
| C28 | popover | Change contrast → clipping and backdrop | cupertino.CupertinoPopupSurface |
| C29 | menu | Open nested menu at edge → placement and closing | cupertino.CupertinoContextMenu, cupertino.CupertinoMenuAnchor, material.MenuAnchor |
| C30 | menu-bar | Move focus then activate → command count | material.MenuBar, widgets.PlatformMenuBar |
| C31 | menu-button | Cancel and reopen → chosen value | material.PopupMenuButton |
| C32 | menu-item | Tap checked and disabled items → actions | cupertino.CupertinoContextMenuAction, cupertino.CupertinoMenuItem, material.CheckboxMenuButton, material.CheckedPopupMenuItem, material.DropdownMenuItem, material.MenuItemButton, material.PopupMenuItem, material.SimpleDialogOption |
| C33 | menu-separator | Traverse divider → no selection event | cupertino.CupertinoMenuDivider, material.PopupMenuDivider |
| C34 | drop-down-button | Duplicate selected value → assertion conditions | material.DropdownButton |
| C35 | drop-down-list | Select and reset form → value and errors | material.DropdownButtonFormField, material.DropdownMenu, material.DropdownMenuFormField |
| C36 | calendar | Change month → leap day and blocked dates | material.CalendarDatePicker, material.YearPicker |
| C37 | date-picker | Try both bounds then cancel → result | cupertino.CupertinoDatePicker, material.DatePickerDialog, material.DateRangePickerDialog |
| C38 | time-picker | Cross midnight → distinguish time from duration | cupertino.CupertinoTimerPicker, material.TimePickerDialog |
| C39 | picker-wheel | Fling and stop → final index | cupertino.CupertinoPicker, widgets.ListWheelScrollView |
| C40 | picker-overlay | Scale text → overlay alignment | cupertino.CupertinoPickerDefaultSelectionOverlay |
| C41 | list | Reorder by key → retained item state | material.ReorderableListView |
| C42 | list-row | Tap row and child separately → event count | cupertino.CupertinoFormRow, cupertino.CupertinoListTile, cupertino.CupertinoTextFormFieldRow, material.AboutListTile, material.CheckboxListTile, material.ListTile, material.RadioListTile, material.SwitchListTile |
| C43 | list-section | Remove a row → section edges | cupertino.CupertinoFormSection, cupertino.CupertinoListSection |
| C44 | panel-list | Expand two panels → concurrent open IDs | material.ExpansionPanelList, material.ExpansionPanelList.radio |
| C45 | expander | Collapse and reopen → retained input | cupertino.CupertinoExpansionTile, material.ExpansionTile |
| C46 | grid-cell | Constrain title width → icon bounds | material.GridTileBar |
| C47 | table | Sort and change page → selected row keys | material.DataTable, material.PaginatedDataTable |
| C48 | carousel | Reverse swipe → visible card extent | material.CarouselView |
| C49 | navigation-bar | Collapse header → title and top inset | cupertino.CupertinoNavigationBar, cupertino.CupertinoSliverNavigationBar, material.AppBar, material.FlexibleSpaceBar, material.SliverAppBar |
| C50 | navigation-drawer | Open then go back → drawer and focus | material.Drawer, material.NavigationDrawer |
| C51 | navigation-drawer-header | Change top inset → header padding | material.DrawerHeader |
| C52 | navigation-drawer-item | Reselect destination → route count | material.NavigationDrawerDestination |
| C53 | navigation-indicator | Freeze selection change → indicator position | material.NavigationIndicator |
| C54 | navigation-rail | Expand rail → label positions | material.NavigationRail |
| C55 | navigation-rail-item | Focus another item → selection remains distinct | material.NavigationRailDestination |
| C56 | toolbar | Move floating button → notch and hit area | material.BottomAppBar |
| C57 | classic-tab-bar | Switch endpoints → labels and tint | material.BottomNavigationBar |
| C58 | tab | Change direction → text and icon placement | material.Tab |
| C59 | tab-bar | Select last and invalid index → bounds | cupertino.CupertinoTabBar, material.NavigationBar |
| C60 | tab-bar-item | Select and scale → icon and semantics | material.NavigationDestination |
| C61 | tab-strip | Alternate swipe and tap → controller index | material.TabBar |
| C62 | page | Rotate with keyboard open → body and insets | cupertino.CupertinoPageScaffold, cupertino.CupertinoTabScaffold, material.Scaffold |
| C63 | page-indicator | Interrupt page motion → selected dot | material.TabPageSelector, material.TabPageSelectorIndicator |
| C64 | step | Resolve error → icon and status | material.Step |
| C65 | step-list | Go forward and back → retained fields | material.Stepper |
| C66 | snack-bar | Queue and dismiss → order and close reason | material.SnackBar |
| C67 | message-bar | Close after scrolling → restored body height | material.MaterialBanner |
| C68 | tooltip | Hold and release → timing and announcement | material.Tooltip |
| C69 | error-box | Replay app error → distinguish viewer failure | widgets.ErrorWidget |
| C70 | avatar | Fail image decode → fallback child | material.CircleAvatar |
| C71 | badge | Compare 0, overflow and mirroring → label and offset | material.Badge |
| C72 | chip | Select then delete → separate actions | material.ActionChip, material.Chip, material.ChoiceChip, material.FilterChip, material.InputChip, material.RawChip |
| C73 | icon | Mirror mid-animation → direction and frame | cupertino.CupertinoListTileChevron, material.AnimatedIcon, material.BackButtonIcon, material.CloseButtonIcon, material.DrawerButtonIcon, material.EndDrawerButtonIcon |
| C74 | brand-logo | Resize decoration → aspect and clip | painting.FlutterLogoDecoration, widgets.FlutterLogo |
| C75 | corner-ribbon | Change build mode → corner and visibility | widgets.Banner, widgets.BannerPainter, widgets.CheckedModeBanner |
| C76 | card | Change spacing → seams and shadows | material.Card, material.MergeableMaterial |
| C77 | surface | Press during color change → ink order | material.Material |
| C78 | divider | Compare 0 and positive thickness → physical line | material.Divider, material.VerticalDivider |
| C79 | grid-paper | Scale grid → major and minor lines | widgets.GridPaper |
| C80 | placeholder-box | Change constraints → distinguish source placeholder | widgets.Placeholder |
| C81 | scrollbar | Drag with short and long content → thumb offset | cupertino.CupertinoScrollbar, material.Scrollbar, widgets.RawScrollbar |
| C82 | license-page | Open detail and return → entries and scroll position | material.LicensePage |
