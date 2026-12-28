English | [简体中文](../zh-CN/flutter-widget-paths.md) | [한국어](../ko/flutter-widget-paths.md)

# Flutter widget inputs that reach a different path

[Compare the field paths and later closure analysis](flutter-registry-storage.md).

[Widget lookup](flutter-widget-lookup.md) · [Counts and examples](flutter-widget-counts.md) · [Forwarded inputs](flutter-widget-paths.md) · [Name exceptions](flutter-widget-exceptions.md) · [Comparisons](flutter-widget-comparisons.md)

Use this table when a public constructor label lacks a matching style receiver on its own widget. The [source graph](flutter-values.md) finds another registered field for `337` positions on `51` widgets. Click a constructor for its source and a path for the [field and model comparison](flutter-widget-fields.md).

- `super` · `140` positions match a registered declaring field through a super formal. `direct` · `108` more match by another unchanged pass. Both can also have expression dependencies.
- `expr` · `89` more require an expression to reach a registered field. The rightmost column lists additional reachable paths after removing the direct ones. A nested argument, closure or branch can be conditional. Inspect the actual receiver, selected value and invocation before mapping.
- Group constructors only when the owner, caller label, first match and both path sets agree. There are `259` groups for `247` owner and label combinations. Expand all constructor names, including `new` for unnamed constructors, to recover the `337` positions.

## Look up an input

[`AdaptiveTextSelectionToolbar`](#adaptivetextselectiontoolbar) · [`AnimatedContainer`](#animatedcontainer) · [`AnimatedPositioned`](#animatedpositioned) · [`BackButton`](#backbutton) · [`Badge`](#badge) · [`ButtonTheme`](#buttontheme) · [`Center`](#center) · [`CheckedPopupMenuItem`](#checkedpopupmenuitem) · [`CloseButton`](#closebutton) · [`Column`](#column) · [`Container`](#container) · [`CupertinoAdaptiveTextSelectionToolbar`](#cupertinoadaptivetextselectiontoolbar) · [`CupertinoListSection`](#cupertinolistsection) · [`CupertinoScrollbar`](#cupertinoscrollbar) · [`CupertinoSpellCheckSuggestionsToolbar`](#cupertinospellchecksuggestionstoolbar) · [`CupertinoTextFormFieldRow`](#cupertinotextformfieldrow) · [`CustomScrollView`](#customscrollview) · [`DesktopTextSelectionToolbarButton`](#desktoptextselectiontoolbarbutton) · [`DrawerButton`](#drawerbutton) · [`DropdownButtonFormField`](#dropdownbuttonformfield) · [`DropdownMenuFormField`](#dropdownmenuformfield) · [`EditableText`](#editabletext) · [`ElevatedButton`](#elevatedbutton) · [`EndDrawerButton`](#enddrawerbutton) · [`Expanded`](#expanded) · [`FadeInImage`](#fadeinimage) · [`FilledButton`](#filledbutton) · [`GridView`](#gridview) · [`Image`](#image) · [`Ink`](#ink) · [`InkWell`](#inkwell) · [`ListView`](#listview) · [`Localizations`](#localizations) · [`LongPressDraggable`](#longpressdraggable) · [`MediaQuery`](#mediaquery) · [`NestedScrollViewViewport`](#nestedscrollviewviewport) · [`OutlinedButton`](#outlinedbutton) · [`Positioned`](#positioned) · [`RefreshProgressIndicator`](#refreshprogressindicator) · [`RotationTransition`](#rotationtransition) · [`Row`](#row) · [`ScaleTransition`](#scaletransition) · [`SearchAnchor`](#searchanchor) · [`SizedBox`](#sizedbox) · [`SliverGrid`](#slivergrid) · [`SpellCheckSuggestionsToolbar`](#spellchecksuggestionstoolbar) · [`SystemContextMenu`](#systemcontextmenu) · [`TableRowInkWell`](#tablerowinkwell) · [`TextButton`](#textbutton) · [`TextFormField`](#textformfield) · [`Transform`](#transform)

<a id="adaptivetextselectiontoolbar"></a>

### [`AdaptiveTextSelectionToolbar`](flutter-widget-lookup.md#adaptivetextselectiontoolbar) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L132) | `editableTextState` | `expr` | – | [`material.AdaptiveTextSelectionToolbar.anchors`](flutter-widget-fields.md#receiver-material-adaptivetextselectiontoolbar-anchors) |
| [`selectableRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L172) | `selectableRegionState` | `expr` | – | [`material.AdaptiveTextSelectionToolbar.anchors`](flutter-widget-fields.md#receiver-material-adaptivetextselectiontoolbar-anchors) |

<a id="animatedcontainer"></a>

### [`AnimatedContainer`](flutter-widget-lookup.md#animatedcontainer) · 3

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L608) | `color` | `direct` | [`painting.BoxDecoration.color`](flutter-widget-fields.md#receiver-painting-boxdecoration-color) | [`widgets.AnimatedContainer.decoration`](flutter-widget-fields.md#receiver-widgets-animatedcontainer-decoration) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L608) | `width` | `expr` | – | [`rendering.BoxConstraints.maxWidth`](flutter-widget-fields.md#receiver-rendering-boxconstraints-maxwidth) · [`rendering.BoxConstraints.minWidth`](flutter-widget-fields.md#receiver-rendering-boxconstraints-minwidth) · [`widgets.AnimatedContainer.constraints`](flutter-widget-fields.md#receiver-widgets-animatedcontainer-constraints) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L608) | `height` | `expr` | – | [`rendering.BoxConstraints.maxHeight`](flutter-widget-fields.md#receiver-rendering-boxconstraints-maxheight) · [`rendering.BoxConstraints.minHeight`](flutter-widget-fields.md#receiver-rendering-boxconstraints-minheight) · [`widgets.AnimatedContainer.constraints`](flutter-widget-fields.md#receiver-widgets-animatedcontainer-constraints) |

<a id="animatedpositioned"></a>

### [`AnimatedPositioned`](flutter-widget-lookup.md#animatedpositioned) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`fromRect`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1151) | `rect` | `expr` | – | [`widgets.AnimatedPositioned.height`](flutter-widget-fields.md#receiver-widgets-animatedpositioned-height) · [`widgets.AnimatedPositioned.left`](flutter-widget-fields.md#receiver-widgets-animatedpositioned-left) · [`widgets.AnimatedPositioned.top`](flutter-widget-fields.md#receiver-widgets-animatedpositioned-top) · [`widgets.AnimatedPositioned.width`](flutter-widget-fields.md#receiver-widgets-animatedpositioned-width) |

<a id="backbutton"></a>

### [`BackButton`](flutter-widget-lookup.md#backbutton) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L191) | `color` | `super` | [`material.IconButton.color`](flutter-widget-fields.md#receiver-material-iconbutton-color) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L191) | `style` | `super` | [`material.IconButton.style`](flutter-widget-fields.md#receiver-material-iconbutton-style) | – |

<a id="badge"></a>

### [`Badge`](flutter-widget-lookup.md#badge) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L60) | `count` | `expr` | – | [`widgets.Text.data`](flutter-widget-fields.md#receiver-widgets-text-data) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L60) | `maxCount` | `expr` | – | [`widgets.Text.data`](flutter-widget-fields.md#receiver-widgets-text-data) |

<a id="buttontheme"></a>

### [`ButtonTheme`](flutter-widget-lookup.md#buttontheme) · 15

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `textTheme` | `direct` | [`material.ButtonThemeData.textTheme`](flutter-widget-fields.md#receiver-material-buttonthemedata-texttheme) | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `layoutBehavior` | `direct` | [`material.ButtonThemeData.layoutBehavior`](flutter-widget-fields.md#receiver-material-buttonthemedata-layoutbehavior) | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `minWidth` | `direct` | [`material.ButtonThemeData.minWidth`](flutter-widget-fields.md#receiver-material-buttonthemedata-minwidth) | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `height` | `direct` | [`material.ButtonThemeData.height`](flutter-widget-fields.md#receiver-material-buttonthemedata-height) | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `padding` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `shape` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `alignedDropdown` | `direct` | [`material.ButtonThemeData.alignedDropdown`](flutter-widget-fields.md#receiver-material-buttonthemedata-aligneddropdown) | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `buttonColor` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `disabledColor` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `focusColor` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `hoverColor` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `highlightColor` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `splashColor` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `colorScheme` | `direct` | [`material.ButtonThemeData.colorScheme`](flutter-widget-fields.md#receiver-material-buttonthemedata-colorscheme) | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L81) | `materialTapTargetSize` | `expr` | – | [`material.ButtonTheme.data`](flutter-widget-fields.md#receiver-material-buttontheme-data) |

<a id="center"></a>

### [`Center`](flutter-widget-lookup.md#center) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2582) | `widthFactor` | `super` | [`widgets.Align.widthFactor`](flutter-widget-fields.md#receiver-widgets-align-widthfactor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2582) | `heightFactor` | `super` | [`widgets.Align.heightFactor`](flutter-widget-fields.md#receiver-widgets-align-heightfactor) | – |

<a id="checkedpopupmenuitem"></a>

### [`CheckedPopupMenuItem`](flutter-widget-lookup.md#checkedpopupmenuitem) · 3

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L549) | `padding` | `super` | [`material.PopupMenuItem.padding`](flutter-widget-fields.md#receiver-material-popupmenuitem-padding) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L549) | `height` | `super` | [`material.PopupMenuItem.height`](flutter-widget-fields.md#receiver-material-popupmenuitem-height) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L549) | `labelTextStyle` | `super` | [`material.PopupMenuItem.labelTextStyle`](flutter-widget-fields.md#receiver-material-popupmenuitem-labeltextstyle) | – |

<a id="closebutton"></a>

### [`CloseButton`](flutter-widget-lookup.md#closebutton) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L261) | `color` | `super` | [`material.IconButton.color`](flutter-widget-fields.md#receiver-material-iconbutton-color) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L261) | `style` | `super` | [`material.IconButton.style`](flutter-widget-fields.md#receiver-material-iconbutton-style) | – |

<a id="column"></a>

### [`Column`](flutter-widget-lookup.md#column) · 7

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `mainAxisAlignment` | `super` | [`widgets.Flex.mainAxisAlignment`](flutter-widget-fields.md#receiver-widgets-flex-mainaxisalignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `mainAxisSize` | `super` | [`widgets.Flex.mainAxisSize`](flutter-widget-fields.md#receiver-widgets-flex-mainaxissize) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `crossAxisAlignment` | `super` | [`widgets.Flex.crossAxisAlignment`](flutter-widget-fields.md#receiver-widgets-flex-crossaxisalignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `textDirection` | `super` | [`widgets.Flex.textDirection`](flutter-widget-fields.md#receiver-widgets-flex-textdirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `verticalDirection` | `super` | [`widgets.Flex.verticalDirection`](flutter-widget-fields.md#receiver-widgets-flex-verticaldirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `textBaseline` | `super` | [`widgets.Flex.textBaseline`](flutter-widget-fields.md#receiver-widgets-flex-textbaseline) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | `spacing` | `super` | [`widgets.Flex.spacing`](flutter-widget-fields.md#receiver-widgets-flex-spacing) | – |

<a id="container"></a>

### [`Container`](flutter-widget-lookup.md#container) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L247) | `width` | `expr` | – | [`rendering.BoxConstraints.maxWidth`](flutter-widget-fields.md#receiver-rendering-boxconstraints-maxwidth) · [`rendering.BoxConstraints.minWidth`](flutter-widget-fields.md#receiver-rendering-boxconstraints-minwidth) · [`widgets.Container.constraints`](flutter-widget-fields.md#receiver-widgets-container-constraints) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L247) | `height` | `expr` | – | [`rendering.BoxConstraints.maxHeight`](flutter-widget-fields.md#receiver-rendering-boxconstraints-maxheight) · [`rendering.BoxConstraints.minHeight`](flutter-widget-fields.md#receiver-rendering-boxconstraints-minheight) · [`widgets.Container.constraints`](flutter-widget-fields.md#receiver-widgets-container-constraints) |

<a id="cupertinoadaptivetextselectiontoolbar"></a>

### [`CupertinoAdaptiveTextSelectionToolbar`](flutter-widget-lookup.md#cupertinoadaptivetextselectiontoolbar) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L118) | `editableTextState` | `expr` | – | [`cupertino.CupertinoAdaptiveTextSelectionToolbar.anchors`](flutter-widget-fields.md#receiver-cupertino-cupertinoadaptivetextselectiontoolbar-anchors) |

<a id="cupertinolistsection"></a>

### [`CupertinoListSection`](flutter-widget-lookup.md#cupertinolistsection) · 3

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L185) · [`insetGrouped`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L252) | `hasLeading` | `expr` | – | [`cupertino.CupertinoListSection.additionalDividerMargin`](flutter-widget-fields.md#receiver-cupertino-cupertinolistsection-additionaldividermargin) |
| [`insetGrouped`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L252) | `header` | `expr` | – | [`cupertino.CupertinoListSection.margin`](flutter-widget-fields.md#receiver-cupertino-cupertinolistsection-margin) |

<a id="cupertinoscrollbar"></a>

### [`CupertinoScrollbar`](flutter-widget-lookup.md#cupertinoscrollbar) · 5

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L72) | `thumbVisibility` | `expr` | – | [`widgets.RawScrollbar.thumbVisibility`](flutter-widget-fields.md#receiver-widgets-rawscrollbar-thumbvisibility) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L72) | `thickness` | `super` | [`widgets.RawScrollbar.thickness`](flutter-widget-fields.md#receiver-widgets-rawscrollbar-thickness) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L72) | `radius` | `super` | [`widgets.RawScrollbar.radius`](flutter-widget-fields.md#receiver-widgets-rawscrollbar-radius) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L72) | `scrollbarOrientation` | `super` | [`widgets.RawScrollbar.scrollbarOrientation`](flutter-widget-fields.md#receiver-widgets-rawscrollbar-scrollbarorientation) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L72) | `mainAxisMargin` | `super` | [`widgets.RawScrollbar.mainAxisMargin`](flutter-widget-fields.md#receiver-widgets-rawscrollbar-mainaxismargin) | – |

<a id="cupertinospellchecksuggestionstoolbar"></a>

### [`CupertinoSpellCheckSuggestionsToolbar`](flutter-widget-lookup.md#cupertinospellchecksuggestionstoolbar) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/spell_check_suggestions_toolbar.dart#L38) | `editableTextState` | `expr` | – | [`cupertino.CupertinoSpellCheckSuggestionsToolbar.anchors`](flutter-widget-fields.md#receiver-cupertino-cupertinospellchecksuggestionstoolbar-anchors) |

<a id="cupertinotextformfieldrow"></a>

### [`CupertinoTextFormFieldRow`](flutter-widget-lookup.md#cupertinotextformfieldrow) · 18

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `decoration` | `direct` | [`cupertino.CupertinoTextField.decoration`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-decoration) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `style` | `direct` | [`cupertino.CupertinoTextField.style`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `strutStyle` | `direct` | [`cupertino.CupertinoTextField.strutStyle`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-strutstyle) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `textDirection` | `direct` | [`cupertino.CupertinoTextField.textDirection`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-textdirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `textAlign` | `direct` | [`cupertino.CupertinoTextField.textAlign`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-textalign) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `textAlignVertical` | `direct` | [`cupertino.CupertinoTextField.textAlignVertical`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-textalignvertical) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `showCursor` | `direct` | [`cupertino.CupertinoTextField.showCursor`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-showcursor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `obscuringCharacter` | `direct` | [`cupertino.CupertinoTextField.obscuringCharacter`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-obscuringcharacter) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `obscureText` | `direct` | [`cupertino.CupertinoTextField.obscureText`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-obscuretext) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `maxLines` | `direct` | [`cupertino.CupertinoTextField.maxLines`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-maxlines) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `minLines` | `direct` | [`cupertino.CupertinoTextField.minLines`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-minlines) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `expands` | `direct` | [`cupertino.CupertinoTextField.expands`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-expands) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `cursorWidth` | `direct` | [`cupertino.CupertinoTextField.cursorWidth`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-cursorwidth) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `cursorHeight` | `direct` | [`cupertino.CupertinoTextField.cursorHeight`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-cursorheight) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `cursorColor` | `direct` | [`cupertino.CupertinoTextField.cursorColor`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-cursorcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `placeholderStyle` | `direct` | [`cupertino.CupertinoTextField.placeholderStyle`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-placeholderstyle) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `selectionHeightStyle` | `expr` | – | [`cupertino.CupertinoTextField.selectionHeightStyle`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-selectionheightstyle) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L83) | `selectionWidthStyle` | `expr` | – | [`cupertino.CupertinoTextField.selectionWidthStyle`](flutter-widget-fields.md#receiver-cupertino-cupertinotextfield-selectionwidthstyle) |

<a id="customscrollview"></a>

### [`CustomScrollView`](flutter-widget-lookup.md#customscrollview) · 8

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `scrollDirection` | `super` | [`widgets.ScrollView.scrollDirection`](flutter-widget-fields.md#receiver-widgets-scrollview-scrolldirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `reverse` | `super` | [`widgets.ScrollView.reverse`](flutter-widget-fields.md#receiver-widgets-scrollview-reverse) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `primary` | `super` | [`widgets.ScrollView.primary`](flutter-widget-fields.md#receiver-widgets-scrollview-primary) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `shrinkWrap` | `super` | [`widgets.ScrollView.shrinkWrap`](flutter-widget-fields.md#receiver-widgets-scrollview-shrinkwrap) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `center` | `super` | [`widgets.ScrollView.center`](flutter-widget-fields.md#receiver-widgets-scrollview-center) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `anchor` | `super` | [`widgets.ScrollView.anchor`](flutter-widget-fields.md#receiver-widgets-scrollview-anchor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `paintOrder` | `super` | [`widgets.ScrollView.paintOrder`](flutter-widget-fields.md#receiver-widgets-scrollview-paintorder) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | `clipBehavior` | `super` | [`widgets.ScrollView.clipBehavior`](flutter-widget-fields.md#receiver-widgets-scrollview-clipbehavior) | – |

<a id="desktoptextselectiontoolbarbutton"></a>

### [`DesktopTextSelectionToolbarButton`](flutter-widget-lookup.md#desktoptextselectiontoolbarbutton) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/desktop_text_selection_toolbar_button.dart#L30) | `context` | `expr` | – | [`widgets.Text.style`](flutter-widget-fields.md#receiver-widgets-text-style) |
| [`text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/desktop_text_selection_toolbar_button.dart#L30) | `text` | `direct` | [`widgets.Text.data`](flutter-widget-fields.md#receiver-widgets-text-data) | – |

<a id="drawerbutton"></a>

### [`DrawerButton`](flutter-widget-lookup.md#drawerbutton) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L323) | `color` | `super` | [`material.IconButton.color`](flutter-widget-fields.md#receiver-material-iconbutton-color) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L323) | `style` | `super` | [`material.IconButton.style`](flutter-widget-fields.md#receiver-material-iconbutton-style) | – |

<a id="dropdownbuttonformfield"></a>

### [`DropdownButtonFormField`](flutter-widget-lookup.md#dropdownbuttonformfield) · 14

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `elevation` | `direct` | [`material.DropdownButton.elevation`](flutter-widget-fields.md#receiver-material-dropdownbutton-elevation) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `style` | `direct` | [`material.DropdownButton.style`](flutter-widget-fields.md#receiver-material-dropdownbutton-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `iconDisabledColor` | `direct` | [`material.DropdownButton.iconDisabledColor`](flutter-widget-fields.md#receiver-material-dropdownbutton-icondisabledcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `iconEnabledColor` | `direct` | [`material.DropdownButton.iconEnabledColor`](flutter-widget-fields.md#receiver-material-dropdownbutton-iconenabledcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `iconSize` | `direct` | [`material.DropdownButton.iconSize`](flutter-widget-fields.md#receiver-material-dropdownbutton-iconsize) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `isDense` | `direct` | [`material.DropdownButton.isDense`](flutter-widget-fields.md#receiver-material-dropdownbutton-isdense) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `isExpanded` | `direct` | [`material.DropdownButton.isExpanded`](flutter-widget-fields.md#receiver-material-dropdownbutton-isexpanded) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `itemHeight` | `direct` | [`material.DropdownButton.itemHeight`](flutter-widget-fields.md#receiver-material-dropdownbutton-itemheight) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `focusColor` | `direct` | [`material.DropdownButton.focusColor`](flutter-widget-fields.md#receiver-material-dropdownbutton-focuscolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `dropdownColor` | `direct` | [`material.DropdownButton.dropdownColor`](flutter-widget-fields.md#receiver-material-dropdownbutton-dropdowncolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `menuMaxHeight` | `direct` | [`material.DropdownButton.menuMaxHeight`](flutter-widget-fields.md#receiver-material-dropdownbutton-menumaxheight) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `alignment` | `direct` | [`material.DropdownButton.alignment`](flutter-widget-fields.md#receiver-material-dropdownbutton-alignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `borderRadius` | `direct` | [`material.DropdownButton.borderRadius`](flutter-widget-fields.md#receiver-material-dropdownbutton-borderradius) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1793) | `padding` | `direct` | [`material.DropdownButton.padding`](flutter-widget-fields.md#receiver-material-dropdownbutton-padding) | – |

<a id="dropdownmenuformfield"></a>

### [`DropdownMenuFormField`](flutter-widget-lookup.md#dropdownmenuformfield) · 10

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `width` | `direct` | [`material.DropdownMenu.width`](flutter-widget-fields.md#receiver-material-dropdownmenu-width) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `menuHeight` | `direct` | [`material.DropdownMenu.menuHeight`](flutter-widget-fields.md#receiver-material-dropdownmenu-menuheight) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `showTrailingIcon` | `direct` | [`material.DropdownMenu.showTrailingIcon`](flutter-widget-fields.md#receiver-material-dropdownmenu-showtrailingicon) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `textStyle` | `direct` | [`material.DropdownMenu.textStyle`](flutter-widget-fields.md#receiver-material-dropdownmenu-textstyle) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `textAlign` | `direct` | [`material.DropdownMenu.textAlign`](flutter-widget-fields.md#receiver-material-dropdownmenu-textalign) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `menuStyle` | `direct` | [`material.DropdownMenu.menuStyle`](flutter-widget-fields.md#receiver-material-dropdownmenu-menustyle) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `expandedInsets` | `direct` | [`material.DropdownMenu.expandedInsets`](flutter-widget-fields.md#receiver-material-dropdownmenu-expandedinsets) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `alignmentOffset` | `direct` | [`material.DropdownMenu.alignmentOffset`](flutter-widget-fields.md#receiver-material-dropdownmenu-alignmentoffset) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `maxLines` | `direct` | [`material.DropdownMenu.maxLines`](flutter-widget-fields.md#receiver-material-dropdownmenu-maxlines) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L32) | `cursorHeight` | `direct` | [`material.DropdownMenu.cursorHeight`](flutter-widget-fields.md#receiver-material-dropdownmenu-cursorheight) | – |

<a id="editabletext"></a>

### [`EditableText`](flutter-widget-lookup.md#editabletext) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L840) | `readOnly` | `expr` | – | [`widgets.EditableText.showCursor`](flutter-widget-fields.md#receiver-widgets-editabletext-showcursor) |

<a id="elevatedbutton"></a>

### [`ElevatedButton`](flutter-widget-lookup.md#elevatedbutton) · 4

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevated_button.dart#L70) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevated_button.dart#L85) | `style` | `super` | [`material.ButtonStyleButton.style`](flutter-widget-fields.md#receiver-material-buttonstylebutton-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevated_button.dart#L70) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevated_button.dart#L85) | `clipBehavior` | `super` | [`material.ButtonStyleButton.clipBehavior`](flutter-widget-fields.md#receiver-material-buttonstylebutton-clipbehavior) | – |

<a id="enddrawerbutton"></a>

### [`EndDrawerButton`](flutter-widget-lookup.md#enddrawerbutton) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L385) | `color` | `super` | [`material.IconButton.color`](flutter-widget-fields.md#receiver-material-iconbutton-color) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart#L385) | `style` | `super` | [`material.IconButton.style`](flutter-widget-fields.md#receiver-material-iconbutton-style) | – |

<a id="expanded"></a>

### [`Expanded`](flutter-widget-lookup.md#expanded) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6040) | `flex` | `super` | [`widgets.Flexible.flex`](flutter-widget-fields.md#receiver-widgets-flexible-flex) | – |

<a id="fadeinimage"></a>

### [`FadeInImage`](flutter-widget-lookup.md#fadeinimage) · 10

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L148) | `placeholderScale` | `direct` | [`painting.MemoryImage.scale`](flutter-widget-fields.md#receiver-painting-memoryimage-scale) | – |
| [`memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L148) · [`assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L234) | `imageScale` | `expr` | – | [`widgets.FadeInImage.image`](flutter-widget-fields.md#receiver-widgets-fadeinimage-image) |
| [`memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L148) · [`assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L234) | `imageCacheWidth` | `expr` | – | [`widgets.FadeInImage.image`](flutter-widget-fields.md#receiver-widgets-fadeinimage-image) |
| [`memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L148) · [`assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L234) | `imageCacheHeight` | `expr` | – | [`widgets.FadeInImage.image`](flutter-widget-fields.md#receiver-widgets-fadeinimage-image) |
| [`memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L148) · [`assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L234) | `useLogicalCacheSize` | `expr` | – | [`widgets.FadeInImage.image`](flutter-widget-fields.md#receiver-widgets-fadeinimage-image) |
| [`assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L234) | `placeholderScale` | `direct` | [`painting.ExactAssetImage.scale`](flutter-widget-fields.md#receiver-painting-exactassetimage-scale) | – |

<a id="filledbutton"></a>

### [`FilledButton`](flutter-widget-lookup.md#filledbutton) · 8

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L80) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L96) · [`tonal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L133) · [`tonalIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L154) | `style` | `super` | [`material.ButtonStyleButton.style`](flutter-widget-fields.md#receiver-material-buttonstylebutton-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L80) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L96) · [`tonal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L133) · [`tonalIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L154) | `clipBehavior` | `super` | [`material.ButtonStyleButton.clipBehavior`](flutter-widget-fields.md#receiver-material-buttonstylebutton-clipbehavior) | – |

<a id="gridview"></a>

### [`GridView`](flutter-widget-lookup.md#gridview) · 40

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2040) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2102) · [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) · [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `scrollDirection` | `super` | [`widgets.ScrollView.scrollDirection`](flutter-widget-fields.md#receiver-widgets-scrollview-scrolldirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2040) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2102) · [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) · [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `reverse` | `super` | [`widgets.ScrollView.reverse`](flutter-widget-fields.md#receiver-widgets-scrollview-reverse) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2040) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2102) · [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) · [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `primary` | `super` | [`widgets.ScrollView.primary`](flutter-widget-fields.md#receiver-widgets-scrollview-primary) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2040) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2102) · [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) · [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `shrinkWrap` | `super` | [`widgets.ScrollView.shrinkWrap`](flutter-widget-fields.md#receiver-widgets-scrollview-shrinkwrap) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2040) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2102) · [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) · [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `padding` | `super` | [`widgets.BoxScrollView.padding`](flutter-widget-fields.md#receiver-widgets-boxscrollview-padding) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2040) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2102) · [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) · [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `clipBehavior` | `super` | [`widgets.ScrollView.clipBehavior`](flutter-widget-fields.md#receiver-widgets-scrollview-clipbehavior) | – |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) | `crossAxisCount` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-crossaxiscount) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) | `mainAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.mainAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-mainaxisspacing) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) | `crossAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-crossaxisspacing) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) | `childAspectRatio` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.childAspectRatio`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-childaspectratio) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2132) | `mainAxisExtent` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.mainAxisExtent`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-mainaxisextent) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `maxCrossAxisExtent` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.maxCrossAxisExtent`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-maxcrossaxisextent) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `mainAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-mainaxisspacing) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `crossAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.crossAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-crossaxisspacing) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `childAspectRatio` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-childaspectratio) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L2191) | `mainAxisExtent` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-mainaxisextent) | [`widgets.GridView.gridDelegate`](flutter-widget-fields.md#receiver-widgets-gridview-griddelegate) |

<a id="image"></a>

### [`Image`](flutter-widget-lookup.md#image) · 24

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) | `src` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) | `scale` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) | `headers` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) · [`file`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L501) · [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) · [`memory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L748) | `cacheWidth` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) · [`file`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L501) · [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) · [`memory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L748) | `cacheHeight` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) · [`file`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L501) · [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) · [`memory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L748) | `useLogicalCacheSize` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`network`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L392) | `webHtmlElementStrategy` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`file`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L501) | `file` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`file`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L501) | `scale` | `direct` | [`painting.FileImage.scale`](flutter-widget-fields.md#receiver-painting-fileimage-scale) | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) | `name` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) | `bundle` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) | `scale` | `direct` | [`painting.ExactAssetImage.scale`](flutter-widget-fields.md#receiver-painting-exactassetimage-scale) | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L587) | `package` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`memory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L748) | `bytes` | `expr` | – | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |
| [`memory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L748) | `scale` | `direct` | [`painting.MemoryImage.scale`](flutter-widget-fields.md#receiver-painting-memoryimage-scale) | [`widgets.Image.image`](flutter-widget-fields.md#receiver-widgets-image-image) |

<a id="ink"></a>

### [`Ink`](flutter-widget-lookup.md#ink) · 9

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L139) | `color` | `direct` | [`painting.BoxDecoration.color`](flutter-widget-fields.md#receiver-painting-boxdecoration-color) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `image` | `direct` | [`painting.DecorationImage.image`](flutter-widget-fields.md#receiver-painting-decorationimage-image) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `onImageError` | `expr` | – | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `colorFilter` | `direct` | [`painting.DecorationImage.colorFilter`](flutter-widget-fields.md#receiver-painting-decorationimage-colorfilter) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `fit` | `direct` | [`painting.DecorationImage.fit`](flutter-widget-fields.md#receiver-painting-decorationimage-fit) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `alignment` | `direct` | [`painting.DecorationImage.alignment`](flutter-widget-fields.md#receiver-painting-decorationimage-alignment) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `centerSlice` | `direct` | [`painting.DecorationImage.centerSlice`](flutter-widget-fields.md#receiver-painting-decorationimage-centerslice) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `repeat` | `direct` | [`painting.DecorationImage.repeat`](flutter-widget-fields.md#receiver-painting-decorationimage-repeat) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |
| [`image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L168) | `matchTextDirection` | `direct` | [`painting.DecorationImage.matchTextDirection`](flutter-widget-fields.md#receiver-painting-decorationimage-matchtextdirection) | [`material.Ink.decoration`](flutter-widget-fields.md#receiver-material-ink-decoration) · [`painting.BoxDecoration.image`](flutter-widget-fields.md#receiver-painting-boxdecoration-image) |

<a id="inkwell"></a>

### [`InkWell`](flutter-widget-lookup.md#inkwell) · 8

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `focusColor` | `super` | [`material.InkResponse.focusColor`](flutter-widget-fields.md#receiver-material-inkresponse-focuscolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `hoverColor` | `super` | [`material.InkResponse.hoverColor`](flutter-widget-fields.md#receiver-material-inkresponse-hovercolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `highlightColor` | `super` | [`material.InkResponse.highlightColor`](flutter-widget-fields.md#receiver-material-inkresponse-highlightcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `overlayColor` | `super` | [`material.InkResponse.overlayColor`](flutter-widget-fields.md#receiver-material-inkresponse-overlaycolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `splashColor` | `super` | [`material.InkResponse.splashColor`](flutter-widget-fields.md#receiver-material-inkresponse-splashcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `radius` | `super` | [`material.InkResponse.radius`](flutter-widget-fields.md#receiver-material-inkresponse-radius) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `borderRadius` | `super` | [`material.InkResponse.borderRadius`](flutter-widget-fields.md#receiver-material-inkresponse-borderradius) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1509) | `customBorder` | `super` | [`material.InkResponse.customBorder`](flutter-widget-fields.md#receiver-material-inkresponse-customborder) | – |

<a id="listview"></a>

### [`ListView`](flutter-widget-lookup.md#listview) · 24

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) · [`separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `scrollDirection` | `super` | [`widgets.ScrollView.scrollDirection`](flutter-widget-fields.md#receiver-widgets-scrollview-scrolldirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) · [`separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `reverse` | `super` | [`widgets.ScrollView.reverse`](flutter-widget-fields.md#receiver-widgets-scrollview-reverse) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) · [`separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `primary` | `super` | [`widgets.ScrollView.primary`](flutter-widget-fields.md#receiver-widgets-scrollview-primary) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) · [`separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `shrinkWrap` | `super` | [`widgets.ScrollView.shrinkWrap`](flutter-widget-fields.md#receiver-widgets-scrollview-shrinkwrap) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) · [`separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `padding` | `super` | [`widgets.BoxScrollView.padding`](flutter-widget-fields.md#receiver-widgets-boxscrollview-padding) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) · [`builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1371) · [`separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1457) · [`custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1597) | `clipBehavior` | `super` | [`widgets.ScrollView.clipBehavior`](flutter-widget-fields.md#receiver-widgets-scrollview-clipbehavior) | – |

<a id="localizations"></a>

### [`Localizations`](flutter-widget-lookup.md#localizations) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`override`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L493) | `context` | `expr` | – | [`widgets.Localizations.locale`](flutter-widget-fields.md#receiver-widgets-localizations-locale) |

<a id="longpressdraggable"></a>

### [`LongPressDraggable`](flutter-widget-lookup.md#longpressdraggable) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L411) | `data` | `super` | [`widgets.Draggable.data`](flutter-widget-fields.md#receiver-widgets-draggable-data) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L411) | `axis` | `super` | [`widgets.Draggable.axis`](flutter-widget-fields.md#receiver-widgets-draggable-axis) | – |

<a id="mediaquery"></a>

### [`MediaQuery`](flutter-widget-lookup.md#mediaquery) · 15

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`removePadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1313) · [`removeViewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1351) · [`removeViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1387) | `context` | `expr` | – | [`widgets.MediaQuery.data`](flutter-widget-fields.md#receiver-widgets-mediaquery-data) |
| [`removePadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1313) · [`removeViewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1351) · [`removeViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1387) | `removeLeft` | `expr` | – | [`widgets.MediaQuery.data`](flutter-widget-fields.md#receiver-widgets-mediaquery-data) |
| [`removePadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1313) · [`removeViewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1351) · [`removeViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1387) | `removeTop` | `expr` | – | [`widgets.MediaQuery.data`](flutter-widget-fields.md#receiver-widgets-mediaquery-data) |
| [`removePadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1313) · [`removeViewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1351) · [`removeViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1387) | `removeRight` | `expr` | – | [`widgets.MediaQuery.data`](flutter-widget-fields.md#receiver-widgets-mediaquery-data) |
| [`removePadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1313) · [`removeViewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1351) · [`removeViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1387) | `removeBottom` | `expr` | – | [`widgets.MediaQuery.data`](flutter-widget-fields.md#receiver-widgets-mediaquery-data) |

<a id="nestedscrollviewviewport"></a>

### [`NestedScrollViewViewport`](flutter-widget-lookup.md#nestedscrollviewviewport) · 6

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | `axisDirection` | `super` | [`widgets.Viewport.axisDirection`](flutter-widget-fields.md#receiver-widgets-viewport-axisdirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | `crossAxisDirection` | `super` | [`widgets.Viewport.crossAxisDirection`](flutter-widget-fields.md#receiver-widgets-viewport-crossaxisdirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | `anchor` | `super` | [`widgets.Viewport.anchor`](flutter-widget-fields.md#receiver-widgets-viewport-anchor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | `offset` | `super` | [`widgets.Viewport.offset`](flutter-widget-fields.md#receiver-widgets-viewport-offset) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | `center` | `super` | [`widgets.Viewport.center`](flutter-widget-fields.md#receiver-widgets-viewport-center) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | `clipBehavior` | `super` | [`widgets.Viewport.clipBehavior`](flutter-widget-fields.md#receiver-widgets-viewport-clipbehavior) | – |

<a id="outlinedbutton"></a>

### [`OutlinedButton`](flutter-widget-lookup.md#outlinedbutton) · 4

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/outlined_button.dart#L74) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/outlined_button.dart#L89) | `style` | `super` | [`material.ButtonStyleButton.style`](flutter-widget-fields.md#receiver-material-buttonstylebutton-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/outlined_button.dart#L74) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/outlined_button.dart#L89) | `clipBehavior` | `super` | [`material.ButtonStyleButton.clipBehavior`](flutter-widget-fields.md#receiver-material-buttonstylebutton-clipbehavior) | – |

<a id="positioned"></a>

### [`Positioned`](flutter-widget-lookup.md#positioned) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`fromRect`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4939) | `rect` | `expr` | – | [`widgets.Positioned.height`](flutter-widget-fields.md#receiver-widgets-positioned-height) · [`widgets.Positioned.left`](flutter-widget-fields.md#receiver-widgets-positioned-left) · [`widgets.Positioned.top`](flutter-widget-fields.md#receiver-widgets-positioned-top) · [`widgets.Positioned.width`](flutter-widget-fields.md#receiver-widgets-positioned-width) |
| [`fromRelativeRect`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4952) | `rect` | `expr` | – | [`widgets.Positioned.bottom`](flutter-widget-fields.md#receiver-widgets-positioned-bottom) · [`widgets.Positioned.left`](flutter-widget-fields.md#receiver-widgets-positioned-left) · [`widgets.Positioned.right`](flutter-widget-fields.md#receiver-widgets-positioned-right) · [`widgets.Positioned.top`](flutter-widget-fields.md#receiver-widgets-positioned-top) |

<a id="refreshprogressindicator"></a>

### [`RefreshProgressIndicator`](flutter-widget-lookup.md#refreshprogressindicator) · 5

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L1303) | `color` | `super` | [`material.CircularProgressIndicator.color`](flutter-widget-fields.md#receiver-material-circularprogressindicator-color) · [`material.LinearProgressIndicator.color`](flutter-widget-fields.md#receiver-material-linearprogressindicator-color) · [`material.ProgressIndicator.color`](flutter-widget-fields.md#receiver-material-progressindicator-color) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L1303) | `valueColor` | `super` | [`material.CircularProgressIndicator.valueColor`](flutter-widget-fields.md#receiver-material-circularprogressindicator-valuecolor) · [`material.LinearProgressIndicator.valueColor`](flutter-widget-fields.md#receiver-material-linearprogressindicator-valuecolor) · [`material.ProgressIndicator.valueColor`](flutter-widget-fields.md#receiver-material-progressindicator-valuecolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L1303) | `strokeWidth` | `super` | [`material.CircularProgressIndicator.strokeWidth`](flutter-widget-fields.md#receiver-material-circularprogressindicator-strokewidth) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L1303) | `strokeAlign` | `super` | [`material.CircularProgressIndicator.strokeAlign`](flutter-widget-fields.md#receiver-material-circularprogressindicator-strokealign) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L1303) | `strokeCap` | `super` | [`material.CircularProgressIndicator.strokeCap`](flutter-widget-fields.md#receiver-material-circularprogressindicator-strokecap) | – |

<a id="rotationtransition"></a>

### [`RotationTransition`](flutter-widget-lookup.md#rotationtransition) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L392) | `alignment` | `super` | [`widgets.MatrixTransition.alignment`](flutter-widget-fields.md#receiver-widgets-matrixtransition-alignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L392) | `filterQuality` | `super` | [`widgets.MatrixTransition.filterQuality`](flutter-widget-fields.md#receiver-widgets-matrixtransition-filterquality) | – |

<a id="row"></a>

### [`Row`](flutter-widget-lookup.md#row) · 7

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `mainAxisAlignment` | `super` | [`widgets.Flex.mainAxisAlignment`](flutter-widget-fields.md#receiver-widgets-flex-mainaxisalignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `mainAxisSize` | `super` | [`widgets.Flex.mainAxisSize`](flutter-widget-fields.md#receiver-widgets-flex-mainaxissize) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `crossAxisAlignment` | `super` | [`widgets.Flex.crossAxisAlignment`](flutter-widget-fields.md#receiver-widgets-flex-crossaxisalignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `textDirection` | `super` | [`widgets.Flex.textDirection`](flutter-widget-fields.md#receiver-widgets-flex-textdirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `verticalDirection` | `super` | [`widgets.Flex.verticalDirection`](flutter-widget-fields.md#receiver-widgets-flex-verticaldirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `textBaseline` | `super` | [`widgets.Flex.textBaseline`](flutter-widget-fields.md#receiver-widgets-flex-textbaseline) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | `spacing` | `super` | [`widgets.Flex.spacing`](flutter-widget-fields.md#receiver-widgets-flex-spacing) | – |

<a id="scaletransition"></a>

### [`ScaleTransition`](flutter-widget-lookup.md#scaletransition) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L351) | `alignment` | `super` | [`widgets.MatrixTransition.alignment`](flutter-widget-fields.md#receiver-widgets-matrixtransition-alignment) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L351) | `filterQuality` | `super` | [`widgets.MatrixTransition.filterQuality`](flutter-widget-fields.md#receiver-widgets-matrixtransition-filterquality) | – |

<a id="searchanchor"></a>

### [`SearchAnchor`](flutter-widget-lookup.md#searchanchor) · 12

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barElevation` | `direct` | [`material.SearchBar.elevation`](flutter-widget-fields.md#receiver-material-searchbar-elevation) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barBackgroundColor` | `direct` | [`material.SearchBar.backgroundColor`](flutter-widget-fields.md#receiver-material-searchbar-backgroundcolor) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barOverlayColor` | `direct` | [`material.SearchBar.overlayColor`](flutter-widget-fields.md#receiver-material-searchbar-overlaycolor) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barSide` | `direct` | [`material.SearchBar.side`](flutter-widget-fields.md#receiver-material-searchbar-side) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barShape` | `direct` | [`material.SearchBar.shape`](flutter-widget-fields.md#receiver-material-searchbar-shape) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barPadding` | `expr` | – | [`material.SearchBar.padding`](flutter-widget-fields.md#receiver-material-searchbar-padding) |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barTextStyle` | `direct` | [`material.SearchBar.textStyle`](flutter-widget-fields.md#receiver-material-searchbar-textstyle) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `barHintStyle` | `direct` | [`material.SearchBar.hintStyle`](flutter-widget-fields.md#receiver-material-searchbar-hintstyle) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `viewHeaderHeight` | `direct` | [`material.SearchAnchor.headerHeight`](flutter-widget-fields.md#receiver-material-searchanchor-headerheight) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `viewHeaderTextStyle` | `direct` | [`material.SearchAnchor.headerTextStyle`](flutter-widget-fields.md#receiver-material-searchanchor-headertextstyle) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `viewHeaderHintStyle` | `direct` | [`material.SearchAnchor.headerHintStyle`](flutter-widget-fields.md#receiver-material-searchanchor-headerhintstyle) | – |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L164) | `constraints` | `direct` | [`material.SearchBar.constraints`](flutter-widget-fields.md#receiver-material-searchbar-constraints) | – |

<a id="sizedbox"></a>

### [`SizedBox`](flutter-widget-lookup.md#sizedbox) · 2

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`fromSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2801) | `size` | `expr` | – | [`widgets.SizedBox.height`](flutter-widget-fields.md#receiver-widgets-sizedbox-height) · [`widgets.SizedBox.width`](flutter-widget-fields.md#receiver-widgets-sizedbox-width) |
| [`square`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2806) | `dimension` | `direct` | [`widgets.SizedBox.height`](flutter-widget-fields.md#receiver-widgets-sizedbox-height) · [`widgets.SizedBox.width`](flutter-widget-fields.md#receiver-widgets-sizedbox-width) | – |

<a id="slivergrid"></a>

### [`SliverGrid`](flutter-widget-lookup.md#slivergrid) · 8

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L790) | `crossAxisCount` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-crossaxiscount) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L790) | `mainAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.mainAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-mainaxisspacing) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L790) | `crossAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-crossaxisspacing) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L790) | `childAspectRatio` | `direct` | [`rendering.SliverGridDelegateWithFixedCrossAxisCount.childAspectRatio`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithfixedcrossaxiscount-childaspectratio) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L814) | `maxCrossAxisExtent` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.maxCrossAxisExtent`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-maxcrossaxisextent) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L814) | `mainAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-mainaxisspacing) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L814) | `crossAxisSpacing` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.crossAxisSpacing`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-crossaxisspacing) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |
| [`extent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L814) | `childAspectRatio` | `direct` | [`rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio`](flutter-widget-fields.md#receiver-rendering-slivergriddelegatewithmaxcrossaxisextent-childaspectratio) | [`widgets.SliverGrid.gridDelegate`](flutter-widget-fields.md#receiver-widgets-slivergrid-griddelegate) |

<a id="spellchecksuggestionstoolbar"></a>

### [`SpellCheckSuggestionsToolbar`](flutter-widget-lookup.md#spellchecksuggestionstoolbar) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/spell_check_suggestions_toolbar.dart#L40) | `editableTextState` | `expr` | – | [`material.SpellCheckSuggestionsToolbar.anchor`](flutter-widget-fields.md#receiver-material-spellchecksuggestionstoolbar-anchor) |

<a id="systemcontextmenu"></a>

### [`SystemContextMenu`](flutter-widget-lookup.md#systemcontextmenu) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L67) | `editableTextState` | `expr` | – | [`widgets.SystemContextMenu.anchor`](flutter-widget-fields.md#receiver-widgets-systemcontextmenu-anchor) |

<a id="tablerowinkwell"></a>

### [`TableRowInkWell`](flutter-widget-lookup.md#tablerowinkwell) · 1

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L1279) | `overlayColor` | `super` | [`material.InkResponse.overlayColor`](flutter-widget-fields.md#receiver-material-inkresponse-overlaycolor) | – |

<a id="textbutton"></a>

### [`TextButton`](flutter-widget-lookup.md#textbutton) · 4

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_button.dart#L82) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_button.dart#L98) | `style` | `super` | [`material.ButtonStyleButton.style`](flutter-widget-fields.md#receiver-material-buttonstylebutton-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_button.dart#L82) · [`icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_button.dart#L98) | `clipBehavior` | `super` | [`material.ButtonStyleButton.clipBehavior`](flutter-widget-fields.md#receiver-material-buttonstylebutton-clipbehavior) | – |

<a id="textformfield"></a>

### [`TextFormField`](flutter-widget-lookup.md#textformfield) · 19

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `style` | `direct` | [`material.TextField.style`](flutter-widget-fields.md#receiver-material-textfield-style) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `strutStyle` | `direct` | [`material.TextField.strutStyle`](flutter-widget-fields.md#receiver-material-textfield-strutstyle) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `textDirection` | `direct` | [`material.TextField.textDirection`](flutter-widget-fields.md#receiver-material-textfield-textdirection) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `textAlign` | `direct` | [`material.TextField.textAlign`](flutter-widget-fields.md#receiver-material-textfield-textalign) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `textAlignVertical` | `direct` | [`material.TextField.textAlignVertical`](flutter-widget-fields.md#receiver-material-textfield-textalignvertical) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `showCursor` | `direct` | [`material.TextField.showCursor`](flutter-widget-fields.md#receiver-material-textfield-showcursor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `obscuringCharacter` | `direct` | [`material.TextField.obscuringCharacter`](flutter-widget-fields.md#receiver-material-textfield-obscuringcharacter) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `obscureText` | `direct` | [`material.TextField.obscureText`](flutter-widget-fields.md#receiver-material-textfield-obscuretext) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `maxLines` | `direct` | [`material.TextField.maxLines`](flutter-widget-fields.md#receiver-material-textfield-maxlines) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `minLines` | `direct` | [`material.TextField.minLines`](flutter-widget-fields.md#receiver-material-textfield-minlines) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `expands` | `direct` | [`material.TextField.expands`](flutter-widget-fields.md#receiver-material-textfield-expands) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `cursorWidth` | `direct` | [`material.TextField.cursorWidth`](flutter-widget-fields.md#receiver-material-textfield-cursorwidth) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `cursorHeight` | `direct` | [`material.TextField.cursorHeight`](flutter-widget-fields.md#receiver-material-textfield-cursorheight) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `cursorRadius` | `direct` | [`material.TextField.cursorRadius`](flutter-widget-fields.md#receiver-material-textfield-cursorradius) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `cursorColor` | `direct` | [`material.TextField.cursorColor`](flutter-widget-fields.md#receiver-material-textfield-cursorcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `cursorErrorColor` | `direct` | [`material.TextField.cursorErrorColor`](flutter-widget-fields.md#receiver-material-textfield-cursorerrorcolor) | – |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `selectionHeightStyle` | `expr` | – | [`material.TextField.selectionHeightStyle`](flutter-widget-fields.md#receiver-material-textfield-selectionheightstyle) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `selectionWidthStyle` | `expr` | – | [`material.TextField.selectionWidthStyle`](flutter-widget-fields.md#receiver-material-textfield-selectionwidthstyle) |
| [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L99) | `clipBehavior` | `direct` | [`material.TextField.clipBehavior`](flutter-widget-fields.md#receiver-material-textfield-clipbehavior) | – |

<a id="transform"></a>

### [`Transform`](flutter-widget-lookup.md#transform) · 7

| Constructor | Input | First | Direct | Expression |
| --- | --- | --- | --- | --- |
| [`rotate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1611) | `angle` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
| [`translate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1647) | `offset` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
| [`scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1676) | `scale` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
| [`scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1676) | `scaleX` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
| [`scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1676) | `scaleY` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
| [`flip`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1734) | `flipX` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
| [`flip`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1734) | `flipY` | `expr` | – | [`widgets.Transform.transform`](flutter-widget-fields.md#receiver-widgets-transform-transform) |
