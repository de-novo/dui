English | [简体中文](../zh-CN/flutter-args-widgets-e-k.md) | [한국어](../ko/flutter-args-widgets-e-k.md)

# Flutter arguments · `widgets E–K`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## widgets · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`EdgeDraggingAutoScroller.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable_helpers.dart#L157) | `C L157C3` | `P scrollable ScrollableState` · `n onScrollViewScrolled VoidCallback void Function()? F001` · `N velocityScalar double` | — |
| `EdgeDraggingAutoScroller.startAutoScrollIfNecessary` | `M L205C3` | `P dragTarget Rect` | `a228C5` |
| `EdgeDraggingAutoScroller.stopAutoScroll` | `M L232C3` | — | — |
| [`EdgeInsetsGeometryTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L121) | `C L121C3` | `n begin EdgeInsetsGeometry? ↑∅` · `n end EdgeInsetsGeometry? ↑∅` | — |
| `EdgeInsetsGeometryTween.lerp` | `M L127C3` | `P t double` | — |
| [`EdgeInsetsTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L99) | `C L99C3` | `n begin EdgeInsets? ↑∅` · `n end EdgeInsets? ↑∅` | — |
| `EdgeInsetsTween.lerp` | `M L105C3` | `P t double` | — |
| [`EditableText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L840) | <a id="args-editabletext"></a> `C L840C3` | `n key Key? ↑∅` · `N controller TextEditingController` · `N focusNode FocusNode` · `n readOnly bool =false` · `n obscuringCharacter String ="•"` · `n obscureText bool =false` · `n autocorrect bool?` · `n smartDashesType SmartDashesType?` · `n smartQuotesType SmartQuotesType?` · `n enableSuggestions bool =true` · `N style TextStyle` · `n strutStyle StrutStyle?` · `N cursorColor Color` · `N backgroundCursorColor Color` · `n textAlign TextAlign =TextAlign.start` · `n textDirection TextDirection?` · `n locale Locale?` · `nd textScaleFactor double?` · `n textScaler TextScaler?` · `n maxLines int? =1` · `n minLines int?` · `n expands bool =false` · `n forceLine bool =true` · `n textHeightBehavior TextHeightBehavior?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n autofocus bool =false` · `n showCursor bool?` · `n showSelectionHandles bool =false` · `n selectionColor Color?` · `n selectionControls TextSelectionControls?` · `n keyboardType TextInputType?` · `n textInputAction TextInputAction?` · `n textCapitalization TextCapitalization =TextCapitalization.none` · `n onChanged ValueChanged void Function(String)? F006` · `n onEditingComplete VoidCallback void Function()? F001` · `n onSubmitted ValueChanged void Function(String)? F006` · `n onAppPrivateCommand AppPrivateCommandCallback void Function(String, Map<String, dynamic>)? F111` · `n onSelectionChanged SelectionChangedCallback void Function(TextSelection, SelectionChangedCause?)? F113` · `n onSelectionHandleTapped VoidCallback void Function()? F001` · `n groupId Object =type EditableText` · `n onTapOutside TapRegionCallback void Function(PointerDownEvent)? F011` · `n onTapUpOutside TapRegionUpCallback void Function(PointerUpEvent)? F021` · `n inputFormatters List<TextInputFormatter>?` · `n mouseCursor MouseCursor?` · `n rendererIgnoresPointer bool =false` · `n cursorWidth double =2.0` · `n cursorHeight double?` · `n cursorRadius Radius?` · `n cursorOpacityAnimates bool =false` · `n cursorOffset Offset?` · `n paintCursorAboveText bool =false` · `n selectionHeightStyle BoxHeightStyle?` · `n selectionWidthStyle BoxWidthStyle?` · `n scrollPadding EdgeInsets =EdgeInsets.all(20.0)` · `n keyboardAppearance Brightness =Brightness.light` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n enableInteractiveSelection bool?` · `n selectAllOnFocus bool?` · `n scrollController ScrollController?` · `n scrollPhysics ScrollPhysics?` · `n autocorrectionTextRectColor Color?` · `nd toolbarOptions ToolbarOptions?` · `n autofillHints Iterable<String>? =list[]` · `n autofillClient AutofillClient?` · `n clipBehavior Clip =Clip.hardEdge` · `n restorationId String?` · `n scrollBehavior ScrollBehavior?` · `nd scribbleEnabled bool =true` · `n stylusHandwritingEnabled bool =defaultStylusHandwritingEnabled→true` · `n enableIMEPersonalizedLearning bool =true` · `n contentInsertionConfiguration ContentInsertionConfiguration?` · `n contextMenuBuilder EditableTextContextMenuBuilder Widget Function(BuildContext, EditableTextState)? F018` · `n spellCheckConfiguration SpellCheckConfiguration?` · `n magnifierConfiguration TextMagnifierConfiguration =TextMagnifierConfiguration.disabled` · `n undoController UndoHistoryController?` · `n hintLocales List<Locale>?` · `n enableInlinePrediction bool?` | `a944C8 a950C8 a951C8 a955C8 a959C8 a982C8` |
| `EditableText.getEditableButtonItems` | `Ms L2179C3` | `N clipboardStatus ClipboardStatus?` · `N onCopy VoidCallback void Function()? F001` · `N onCut VoidCallback void Function()? F001` · `N onPaste VoidCallback void Function()? F001` · `N onSelectAll VoidCallback void Function()? F001` · `N onLookUp VoidCallback void Function()? F001` · `N onSearchWeb VoidCallback void Function()? F001` · `N onShare VoidCallback void Function()? F001` · `N onLiveTextInput VoidCallback void Function()? F001` | — |
| `EditableText.createState` | `M L2426C3` | — | — |
| `EditableText.debugFillProperties` | `M L2429C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`EditableTextState.copySelection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2815) | `M L2815C3` | `P cause SelectionChangedCause` | — |
| `EditableTextState.cutSelection` | `M L2850C3` | `P cause SelectionChangedCause` | — |
| `EditableTextState.pasteText` | `M L2893C3` | `P cause SelectionChangedCause` | — |
| `EditableTextState.selectAll` | `M L2948C3` | `P cause SelectionChangedCause` | — |
| `EditableTextState.lookUpSelection` | `M L2987C3` | `P cause SelectionChangedCause` | `a2994C5` |
| `EditableTextState.searchWebForSelection` | `M L3003C3` | `P cause SelectionChangedCause` | `a3011C5` |
| `EditableTextState.shareSelection` | `M L3022C3` | `P cause SelectionChangedCause` | `a3030C5` |
| `EditableTextState.findSuggestionSpanAtCursorIndex` | `M L3065C3` | `P cursorIndex int` | — |
| `EditableTextState.buttonItemsForToolbarOptions` | `Md L3168C3` | `p targetPlatform TargetPlatform?` | — |
| `EditableTextState.getGlyphHeights` | `M L3210C3` | — | — |
| `EditableTextState.initState` | `Mp L3355C3` | — | — |
| `EditableTextState.didChangeDependencies` | `Mp L3398C3` | — | — |
| `EditableTextState.didUpdateWidget` | `Mp L3483C3` | `P oldWidget EditableText` | — |
| `EditableTextState.dispose` | `Mp L3655C3` | — | `a3664C5 a3683C5` |
| `EditableTextState.updateEditingValue` | `M L3702C3` | `P value TextEditingValue` | — |
| `EditableTextState.performAction` | `M L3787C3` | `P action TextInputAction` | — |
| `EditableTextState.performPrivateCommand` | `M L3816C3` | `P action String` · `P data Map<String, dynamic>` | — |
| `EditableTextState.insertContent` | `M L3821C3` | `P content KeyboardInsertedContent` | `a3823C5` |
| `EditableTextState.updateFloatingCursor` | `M L3847C3` | `P point RawFloatingCursorPoint` | — |
| `EditableTextState.beginBatchEdit` | `M L4042C3` | — | — |
| `EditableTextState.endBatchEdit` | `M L4052C3` | — | `a4059C5` |
| `EditableTextState.didChangeInputControl` | `M L4246C3` | `P oldControl TextInputControl?` · `P newControl TextInputControl?` | — |
| `EditableTextState.onFocusReceived` | `M L4254C3` | — | — |
| `EditableTextState.connectionClosed` | `M L4263C3` | — | — |
| `EditableTextState.requestKeyboard` | `M L4290C3` | — | — |
| `EditableTextState.didChangeMetrics` | `M L4690C3` | — | — |
| `EditableTextState.userUpdateTextEditingValue` | `M L5196C3` | `P value TextEditingValue` · `P cause SelectionChangedCause?` | — |
| `EditableTextState.bringIntoView` | `M L5230C3` | `P position TextPosition` | — |
| `EditableTextState.showToolbar` | `M L5239C3` | — | — |
| `EditableTextState.hideToolbar` | `M L5274C3` | `p hideHandles bool =true` | — |
| `EditableTextState.toggleToolbar` | `M L5287C3` | `p hideHandles bool =true` | — |
| `EditableTextState.showSpellCheckSuggestionsToolbar` | `M L5297C3` | — | `a5313C5` |
| `EditableTextState.showMagnifier` | `M L5326C3` | `P positionToShow Offset` | — |
| `EditableTextState.hideMagnifier` | `M L5346C3` | — | — |
| `EditableTextState.insertTextPlaceholder` | `M L5362C3` | `P size Size` | — |
| `EditableTextState.removeTextPlaceholder` | `M L5377C3` | — | — |
| `EditableTextState.performSelector` | `M L5388C3` | `P selectorName String` | — |
| `EditableTextState.autofill` | `M L5444C3` | `P value TextEditingValue` | — |
| `EditableTextState.showAutocorrectionPromptRect` | `M L5450C3` | `P start int` · `P end int` | — |
| `EditableTextState.build` | `Mp L5875C3` | `P context BuildContext` | `a5878C5` |
| `EditableTextState.buildTextSpan` | `M L6082C3` | — | `a6138C7` |
| [`EditableTextTapOutsideIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L394) | `C L394C3` | `N focusNode FocusNode` · `N pointerDownEvent PointerDownEvent` | — |
| [`EditableTextTapUpOutsideIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L430) | `C L430C3` | `N focusNode FocusNode` · `N pointerUpEvent PointerUpEvent` | — |
| [`Element.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3576) | `C L3576C3` | `P widget Widget` | `a3580C5` |
| `Element.==` | `M L3586C3` | `P other Object` | — |
| `Element.reassemble` | `Mp L3743C3` | — | — |
| `Element.describeMissingAncestor` | `M L3832C3` | `N expectedAncestorType Type` | — |
| `Element.describeElements` | `Ms L3862C3` | `P name String` · `P elements Iterable<Element>` | — |
| `Element.describeElement` | `M L3873C3` | `P name String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.errorProperty` | — |
| `Element.describeWidget` | `M L3881C3` | `P name String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.errorProperty` | — |
| `Element.describeOwnershipChain` | `M L3889C3` | `P name String` | — |
| `Element.visitChildren` | `M L3901C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `Element.debugVisitOnstageChildren` | `M L3913C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `Element.visitChildElements` | `M L3935C3` | `P visitor ElementVisitor void Function(Element) F015` | `a3938C5 t!+3942C7` |
| `Element.updateChild` | `Mp L3955C3` | `P child Element?` · `P newWidget Widget?` · `P newSlot Object?` | `a4026C7 a4047C11 a4059C9 a4060C9 a4067C9 a4080C5 a!+4086C9` |
| `Element.updateChildren` | `Mp L4095C3` | `P oldChildren List<Element>` · `P newWidgets List<Widget>` · `n forgottenChildren Set<Element>?` · `n slots List<Object?>?` | `a4149C5 a4205C7 a4214C7 a4225C7 a4240C9 a4272C7 a4278C7 a4279C7 a4290C5 a4291C5 a4292C5 a4299C7 a4300C7 a4302C7 a4308C7 a4309C7 a4324C5` |
| `Element.mount` | `M L4328C3` | `P parent Element?` · `P newSlot Object?` | `a4347C5 a4351C5 a4355C5 a4359C5 a4371C5` |
| `Element.update` | `M L4385C3` | `P newWidget Widget` | `a4396C5 a4406C5` |
| `Element.updateSlotForChild` | `Mp L4414C3` | `P child Element` · `P newSlot Object?` | `a4421C5 a4422C5` |
| `Element.updateSlot` | `Mp L4434C3` | `P newSlot Object?` | `a4439C5 a4440C5 a4441C5` |
| `Element.detachRenderObject` | `M L4468C3` | — | — |
| `Element.attachRenderObject` | `M L4483C3` | `P newSlot Object?` | `a4492C5` |
| `Element.inflateWidget` | `Mp L4554C3` | `P newWidget Widget` · `P newSlot Object?` | `a4578C7 a4593C7 a4599C11 a4602C11 a4606C11` |
| `Element.deactivateChild` | `Mp L4634C3` | `P child Element` | `a4651C5 a4655C5` |
| `Element.forgetChild` | `Mp L4705C3` | `P child Element` | `a4727C5` |
| `Element.activate` | `M L4759C3` | — | `a4773C5 a4774C5` |
| `Element.deactivate` | `M L4792C3` | — | `a4816C5 a4817C5` |
| `Element.debugDeactivated` | `M L4842C3` | — | `a4847C5` |
| `Element.unmount` | `M L4850C3` | — | `a4870C5 a4871C5 a4872C5 a4873C5` |
| `Element.debugExpectsRenderObjectForSlot` | `M L4886C3` | `P slot Object?` | — |
| `Element.findRenderObject` | `M L4913C3` | — | `a4915C5 t!+4917C9` |
| `Element.doesDependOnInheritedElement` | `Mp L5085C3` | `P ancestor InheritedElement` | — |
| `Element.dependOnInheritedElement` | `M L5091C3` | `P ancestor InheritedElement` · `n aspect Object?` | — |
| `Element.dependOnInheritedWidgetOfExactType` | `M L5098C3` | `n aspect Object?` | `a5100C5` |
| `Element.getInheritedWidgetOfExactType` | `M L5109C3` | — | — |
| `Element.getElementForInheritedWidgetOfExactType` | `M L5114C3` | — | `a5116C5` |
| `Element.attachNotificationTree` | `Mp L5120C3` | — | — |
| `Element.findAncestorWidgetOfExactType` | `M L5139C3` | — | `a5141C5` |
| `Element.findAncestorStateOfType` | `M L5149C3` | — | `a5151C5` |
| `Element.findRootAncestorStateOfType` | `M L5163C3` | — | `a5165C5` |
| `Element.findAncestorRenderObjectOfType` | `M L5177C3` | — | `a5179C5` |
| `Element.visitAncestorElements` | `M L5190C3` | `P visitor ConditionalElementVisitor bool Function(Element) F099` | `a5192C5` |
| `Element.didChangeDependencies` | `M L5199C3` | — | `a5209C5 a5210C5` |
| `Element.debugGetCreatorChain` | `M L5238C3` | `P limit int` | — |
| `Element.debugGetDiagnosticChain` | `M L5254C3` | — | — |
| `Element.dispatchNotification` | `M L5268C3` | `P notification Notification` | — |
| `Element.toStringShort` | `M L5273C3` | — | — |
| `Element.toDiagnosticsNode` | `M L5277C3` | `n name String?` · `n style DiagnosticsTreeStyle?` | — |
| `Element.debugFillProperties` | `M L5282C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `Element.debugDescribeChildren` | `M L5324C3` | — | — |
| `Element.markNeedsBuild` | `M L5350C3` | — | `a5358C5 a5362C5 a5363C5 a5364C5 a!+5366C9 a!+5367C9 t!+5391C9 t!+5393C9` |
| `Element.rebuild` | `M L5411C3` | `n force bool =false` | `a5522C5 a5526C5 a5538C5 a5539C5 a5541C5 a5549C7 a!+5551C9 a5556C5` |
| `Element.performRebuild` | `Mp L5559C3` | — | — |
| [`EmptyTextSelectionControls.getHandleSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L283) | `M L283C3` | `P textLineHeight double` | — |
| `EmptyTextSelectionControls.buildToolbar` | `M L286C3` | `P context BuildContext` · `P globalEditableRegion Rect` · `P textLineHeight double` · `P selectionMidpoint Offset` · `P endpoints List<TextSelectionPoint>` · `P delegate TextSelectionDelegate` · `P clipboardStatus ValueListenable<ClipboardStatus>?` · `P lastSecondaryTapDownPosition Offset?` | — |
| `EmptyTextSelectionControls.buildHandle` | `M L298C3` | `P context BuildContext` · `P type TextSelectionHandleType` · `P textLineHeight double` · `p onTap VoidCallback void Function()? F001` | — |
| `EmptyTextSelectionControls.getHandleAnchor` | `M L308C3` | `P type TextSelectionHandleType` · `P textLineHeight double` | — |
| [`EnableWidgetInspectorScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L3102) | <a id="args-enablewidgetinspectorscope"></a> `C L3102C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `EnableWidgetInspectorScope.createElement` | `M L3105C3` | — | — |
| [`ErrorWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5632) | <a id="args-errorwidget"></a> `C L5632C3` | `P exception Object` | — |
| `ErrorWidget.withDetails` | `C L5646C3` | `n message String =""` · `n error FlutterError?` | — |
| `ErrorWidget.createRenderObject` | `M L5714C3` | `P context BuildContext` | — |
| `ErrorWidget.debugFillProperties` | `M L5717C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`EvaluationResult.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L91) | `Cu L91C3` | `P violations List<Violation>` | — |
| [`ExcludeFocus.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L959) | <a id="args-excludefocus"></a> `C L959C3` | `n key Key? ↑∅` · `n excluding bool =true` · `N child Widget` | — |
| `ExcludeFocus.build` | `M L988C3` | `P context BuildContext` | — |
| [`ExcludeFocusTraversal.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2540) | <a id="args-excludefocustraversal"></a> `C L2540C3` | `n key Key? ↑∅` · `n excluding bool =true` · `N child Widget` | — |
| `ExcludeFocusTraversal.build` | `M L2564C3` | `P context BuildContext` | — |
| [`ExcludeSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8047) | <a id="args-excludesemantics"></a> `C L8047C3` | `n key Key? ↑∅` · `n excluding bool =true` · `n child Widget? ↑∅` | — |
| `ExcludeSemantics.createRenderObject` | `M L8053C3` | `P context BuildContext` | — |
| `ExcludeSemantics.updateRenderObject` | `M L8057C3` | `P context BuildContext` · `P renderObject RenderExcludeSemantics` | — |
| `ExcludeSemantics.debugFillProperties` | `M L8062C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Expanded.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6040) | <a id="args-expanded"></a> `C L6040C3` | `n key Key? ↑∅` · `n flex int ↑=1` · `N child Widget` | — |
| [`ExpandSelectionToDocumentBoundaryIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L158) | `C L158C3` | `N forward bool` | — |
| [`ExpandSelectionToLineBreakIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L175) | `C L175C3` | `N forward bool` | — |
| [`Expansible.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/expansible.dart#L248) | <a id="args-expansible"></a> `C L248C3` | `n key Key? ↑∅` · `N headerBuilder ExpansibleComponentBuilder Widget Function(BuildContext, Animation<double>) F066` · `N bodyBuilder ExpansibleComponentBuilder Widget Function(BuildContext, Animation<double>) F066` · `N controller ExpansibleController` · `n expansibleBuilder ExpansibleBuilder Widget Function(BuildContext, Widget, Widget, Animation<double>) F265 =fn Expansible._defaultExpansibleBuilder` · `n animationStyle AnimationStyle?` · `nd duration Duration =Duration(milliseconds 200)` · `nd curve Curve =Curves.ease` · `nd reverseCurve Curve?` · `n maintainState bool =true` | — |
| `Expansible.createState` | `M L366C3` | — | — |
| [`ExpansibleController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/expansible.dart#L70) | `C L70C3` | — | — |
| `ExpansibleController.expand` | `M L97C3` | — | — |
| `ExpansibleController.collapse` | `M L116C3` | — | — |
| `ExpansibleController.toggle` | `M L135C3` | — | — |
| `ExpansibleController.of` | `Ms L150C3` | `P context BuildContext` | `a163C5 t!+165C9` |
| `ExpansibleController.maybeOf` | `Ms L195C3` | `P context BuildContext` | — |
| [`ExtendSelectionByCharacterIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L113) | `C L113C3` | `N forward bool` · `N collapseSelection bool` | — |
| [`ExtendSelectionToDocumentBoundaryIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L256) | `C L256C3` | `N forward bool` · `N collapseSelection bool` | — |
| [`ExtendSelectionToLineBreakIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L188) | `C L188C3` | `N forward bool` · `N collapseSelection bool` · `n collapseAtReversal bool =false` · `n continuesAtWrap bool =false` | `a194C8` |
| [`ExtendSelectionToNextParagraphBoundaryIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L224) | `C L224C3` | `N forward bool` · `N collapseSelection bool` | — |
| [`ExtendSelectionToNextParagraphBoundaryOrCaretLocationIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L243) | `C L243C3` | `N forward bool` | — |
| [`ExtendSelectionToNextWordBoundaryIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L122) | `C L122C3` | `N forward bool` · `N collapseSelection bool` | — |
| [`ExtendSelectionToNextWordBoundaryOrCaretLocationIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L142) | `C L142C3` | `N forward bool` | — |
| [`ExtendSelectionVerticallyToAdjacentLineIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L202) | `C L202C3` | `N forward bool` · `N collapseSelection bool` | — |
| [`ExtendSelectionVerticallyToAdjacentPageIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L213) | `C L213C3` | `N forward bool` · `N collapseSelection bool` | — |

## widgets · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FadeInImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L93) | <a id="args-fadeinimage"></a> `C L93C3` | `n key Key? ↑∅` · `N placeholder ImageProvider<Object>` · `n placeholderErrorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `N image ImageProvider<Object>` · `n imageErrorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n excludeFromSemantics bool =false` · `n imageSemanticLabel String?` · `n fadeOutDuration Duration?` · `n fadeOutCurve Curve?` · `n fadeInDuration Duration =Duration(milliseconds 700)` · `n fadeInCurve Curve =Curves.easeIn` · `n color Color?` · `n colorBlendMode BlendMode?` · `n placeholderColor Color?` · `n placeholderColorBlendMode BlendMode?` · `n width double?` · `n height double?` · `n fit BoxFit?` · `n placeholderFit BoxFit?` · `n filterQuality FilterQuality =FilterQuality.medium` · `n placeholderFilterQuality FilterQuality?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n matchTextDirection bool =false` · `n transition FadeInImageTransition =FadeInImageTransition.sequential` | `a138C8` |
| `FadeInImage.memoryNetwork` | `C L148C3` | `n key Key? ↑∅` · `N placeholder Uint8List` · `n placeholderErrorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `N image String` · `n imageErrorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n placeholderScale double =1.0` · `n imageScale double =1.0` · `n excludeFromSemantics bool =false` · `n imageSemanticLabel String?` · `n fadeOutDuration Duration?` · `n fadeOutCurve Curve?` · `n fadeInDuration Duration =Duration(milliseconds 700)` · `n fadeInCurve Curve =Curves.easeIn` · `n width double?` · `n height double?` · `n fit BoxFit?` · `n color Color?` · `n colorBlendMode BlendMode?` · `n placeholderColor Color?` · `n placeholderColorBlendMode BlendMode?` · `n placeholderFit BoxFit?` · `n filterQuality FilterQuality =FilterQuality.medium` · `n placeholderFilterQuality FilterQuality?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n matchTextDirection bool =false` · `n transition FadeInImageTransition =FadeInImageTransition.sequential` · `n placeholderCacheWidth int?` · `n placeholderCacheHeight int?` · `n imageCacheWidth int?` · `n imageCacheHeight int?` · `n useLogicalCacheSize bool =false` | `a212C8` |
| `FadeInImage.assetNetwork` | `C L234C3` | `n key Key? ↑∅` · `N placeholder String` · `n placeholderErrorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `N image String` · `n imageErrorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n bundle AssetBundle?` · `n placeholderScale double?` · `n imageScale double =1.0` · `n excludeFromSemantics bool =false` · `n imageSemanticLabel String?` · `n fadeOutDuration Duration?` · `n fadeOutCurve Curve?` · `n fadeInDuration Duration =Duration(milliseconds 700)` · `n fadeInCurve Curve =Curves.easeIn` · `n width double?` · `n height double?` · `n fit BoxFit?` · `n color Color?` · `n colorBlendMode BlendMode?` · `n placeholderColor Color?` · `n placeholderColorBlendMode BlendMode?` · `n placeholderFit BoxFit?` · `n filterQuality FilterQuality =FilterQuality.medium` · `n placeholderFilterQuality FilterQuality?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n matchTextDirection bool =false` · `n transition FadeInImageTransition =FadeInImageTransition.sequential` · `n placeholderCacheWidth int?` · `n placeholderCacheHeight int?` · `n imageCacheWidth int?` · `n imageCacheHeight int?` · `n useLogicalCacheSize bool =false` | `a303C8` |
| `FadeInImage.createState` | `M L542C3` | — | — |
| [`FadeTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L589) | <a id="args-fadetransition"></a> `C L589C3` | `n key Key? ↑∅` · `N opacity Animation<double>` · `n alwaysIncludeSemantics bool =false` · `n child Widget? ↑∅` | — |
| `FadeTransition.createRenderObject` | `M L615C3` | `P context BuildContext` | — |
| `FadeTransition.updateRenderObject` | `M L620C3` | `P context BuildContext` · `P renderObject RenderAnimatedOpacity` | — |
| `FadeTransition.debugFillProperties` | `M L627C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FadeUpwardsPageTransitionsBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_transitions_builder.dart#L146) | `C L146C3` | — | — |
| `FadeUpwardsPageTransitionsBuilder.buildTransitions` | `M L149C3` | `P route PageRoute<T>?` · `P context BuildContext?` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>?` · `P child Widget` | — |
| [`Feedback.forTap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/feedback.dart#L83) | `Ms L83C3` | `P context BuildContext` | — |
| `Feedback.wrapForTap` | `Ms L105C3` | `P callback GestureTapCallback void Function()? F001` · `P context BuildContext` | — |
| `Feedback.forLongPress` | `Ms L125C3` | `P context BuildContext` | — |
| `Feedback.wrapForLongPress` | `Ms L154C3` | `P callback GestureLongPressCallback void Function()? F001` · `P context BuildContext` | — |
| [`FittedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2123) | <a id="args-fittedbox"></a> `C L2123C3` | `n key Key? ↑∅` · `n fit BoxFit =BoxFit.contain` · `n alignment AlignmentGeometry =Alignment.center` · `n clipBehavior Clip =Clip.none` · `n child Widget? ↑∅` | — |
| `FittedBox.createRenderObject` | `M L2156C3` | `P context BuildContext` | — |
| `FittedBox.updateRenderObject` | `M L2166C3` | `P context BuildContext` · `P renderObject RenderFittedBox` | — |
| `FittedBox.debugFillProperties` | `M L2175C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FixedExtentMetrics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L332) | `C L332C3` | `N minScrollExtent double?` · `N maxScrollExtent double?` · `N pixels double?` · `N viewportDimension double?` · `N axisDirection AxisDirection` · `N itemIndex int` · `N devicePixelRatio double` | — |
| `FixedExtentMetrics.copyWith` | `M L344C3` | `n minScrollExtent double?` · `n maxScrollExtent double?` · `n pixels double?` · `n viewportDimension double?` · `n axisDirection AxisDirection?` · `n itemIndex int?` · `n devicePixelRatio double?` | — |
| [`FixedExtentScrollController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L231) | `C L231C3` | `n initialItem int =0` · `n keepScrollOffset bool ↑=true` · `n debugLabel String? ↑∅` · `n onAttach ScrollControllerCallback void Function(ScrollPosition)? F038 ↑∅` · `n onDetach ScrollControllerCallback void Function(ScrollPosition)? F038 ↑∅` | — |
| `FixedExtentScrollController.animateToItem` | `M L273C3` | `P itemIndex int` · `N duration Duration` · `N curve Curve` | — |
| `FixedExtentScrollController.jumpToItem` | `M L294C3` | `P itemIndex int` | — |
| `FixedExtentScrollController.createScrollPosition` | `M L305C3` | `P physics ScrollPhysics` · `P context ScrollContext` · `P oldPosition ScrollPosition?` | — |
| [`FixedExtentScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L482) | `C L482C3` | `n parent ScrollPhysics? ↑∅` | — |
| `FixedExtentScrollPhysics.applyTo` | `M L485C3` | `P ancestor ScrollPhysics?` | — |
| `FixedExtentScrollPhysics.createBallisticSimulation` | `M L490C3` | `P position ScrollMetrics` · `P velocity double` | `a492C5` |
| [`FixedScrollMetrics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_metrics.dart#L177) | `C L177C3` | `N minScrollExtent double?` · `N maxScrollExtent double?` · `N pixels double?` · `N viewportDimension double?` · `N axisDirection AxisDirection` · `N devicePixelRatio double` | — |
| `FixedScrollMetrics.toString` | `M L218C3` | — | — |
| [`Flex.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5314) | <a id="args-flex"></a> `C L5314C3` | `n key Key? ↑∅` · `N direction Axis` · `n mainAxisAlignment MainAxisAlignment =MainAxisAlignment.start` · `n mainAxisSize MainAxisSize =MainAxisSize.max` · `n crossAxisAlignment CrossAxisAlignment =CrossAxisAlignment.center` · `n textDirection TextDirection?` · `n verticalDirection VerticalDirection =VerticalDirection.down` · `n textBaseline TextBaseline?` · `n clipBehavior Clip =Clip.none` · `n spacing double =0.0` · `n children List<Widget> ↑=list[]` | `a5338C8` |
| `Flex.getEffectiveTextDirection` | `Mp L5458C3` | `P context BuildContext` | — |
| `Flex.createRenderObject` | `M L5478C3` | `P context BuildContext` | — |
| `Flex.updateRenderObject` | `M L5493C3` | `P context BuildContext` · `P renderObject RenderFlex` | — |
| `Flex.debugFillProperties` | `M L5507C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Flexible.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5949) | <a id="args-flexible"></a> `C L5949C3` | `n key Key? ↑∅` · `n flex int =1` · `n fit FlexFit =FlexFit.loose` · `N child Widget` | — |
| `Flexible.applyParentData` | `M L5970C3` | `P renderObject RenderObject` | `a5972C5` |
| `Flexible.debugFillProperties` | `M L5994C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Flow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6375) | <a id="args-flow"></a> `C L6375C3` | `n key Key? ↑∅` · `N delegate FlowDelegate` · `n children List<Widget> =list[]` · `n clipBehavior Clip =Clip.hardEdge` | — |
| `Flow.unwrapped` | `C L6387C3` | `n key Key? ↑∅` · `N delegate FlowDelegate` · `n children List<Widget> ↑=list[]` · `n clipBehavior Clip =Clip.hardEdge` | — |
| `Flow.createRenderObject` | `M L6407C3` | `P context BuildContext` | — |
| `Flow.updateRenderObject` | `M L6411C3` | `P context BuildContext` · `P renderObject RenderFlow` | — |
| [`FlutterLogo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/flutter_logo.dart#L26) | <a id="args-flutterlogo"></a> `C L26C3` | `n key Key? ↑∅` · `n size double?` · `n textColor Color =Color(4285887861)` · `n style FlutterLogoStyle =FlutterLogoStyle.markOnly` · `n duration Duration =Duration(milliseconds 750)` · `n curve Curve =Curves.fastOutSlowIn` | — |
| `FlutterLogo.build` | `M L68C3` | `P context BuildContext` | — |
| [`Focus.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L127) | <a id="args-focus"></a> `C L127C3` | `n key Key? ↑∅` · `N child Widget` · `n focusNode FocusNode?` · `n parentNode FocusNode?` · `n autofocus bool =false` · `n onFocusChange ValueChanged void Function(bool)? F002` · `n onKeyEvent FocusOnKeyEventCallback KeyEventResult Function(FocusNode, KeyEvent)? F055` · `nd onKey FocusOnKeyCallback KeyEventResult Function(FocusNode, RawKeyEvent)? F056` · `n canRequestFocus bool?` · `n skipTraversal bool?` · `n descendantsAreFocusable bool?` · `n descendantsAreTraversable bool?` · `n includeSemantics bool =true` · `n debugLabel String?` | — |
| `Focus.withExternalFocusNode` | `F L149C3` | `n key Key? →∅` · `N child Widget` · `N focusNode FocusNode` · `n parentNode FocusNode? →∅` · `n autofocus bool →=false` · `n onFocusChange ValueChanged void Function(bool)? F002 →∅` · `n includeSemantics bool →=true` | — |
| `Focus.of` | `Ms L384C3` | `P context BuildContext` · `n scopeOk bool =false` · `n createDependency bool =true` | `a403C5 t!+405C9 a416C5 t!+418C9` |
| `Focus.maybeOf` | `Ms L434C3` | `P context BuildContext` · `n scopeOk bool =false` · `n createDependency bool =true` | — |
| `Focus.isAt` | `Ms L467C3` | `P context BuildContext` | — |
| `Focus.debugFillProperties` | `M L481C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `Focus.createState` | `M L515C3` | — | — |
| [`FocusableActionDetector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1172) | <a id="args-focusableactiondetector"></a> `C L1172C3` | `n key Key? ↑∅` · `n enabled bool =true` · `n focusNode FocusNode?` · `n autofocus bool =false` · `n descendantsAreFocusable bool =true` · `n descendantsAreTraversable bool =true` · `n skipTraversal bool?` · `n shortcuts Map<ShortcutActivator, Intent>?` · `n actions Map<Type, Action<Intent>>?` · `n onShowFocusHighlight ValueChanged void Function(bool)? F002` · `n onShowHoverHighlight ValueChanged void Function(bool)? F002` · `n onFocusChange ValueChanged void Function(bool)? F002` · `n mouseCursor MouseCursor =MouseCursor.defer` · `n includeFocusSemantics bool =true` · `N child Widget` | — |
| `FocusableActionDetector.createState` | `M L1254C3` | — | — |
| [`FocusAttachment.detach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L219) | `M L219C3` | — | `a224C5 a239C7 a243C7 a248C5` |
| `FocusAttachment.reparent` | `M L251C3` | `n parent FocusNode?` | `a275C7` |
| [`FocusManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1642) | `C L1642C3` | — | — |
| `FocusManager.registerGlobalHandlers` | `M L1681C3` | — | — |
| `FocusManager.dispose` | `M L1692C3` | — | — |
| `FocusManager.addHighlightModeListener` | `M L1754C3` | `P listener ValueChanged void Function(FocusHighlightMode) F160` | — |
| `FocusManager.removeHighlightModeListener` | `M L1759C3` | `P listener ValueChanged void Function(FocusHighlightMode) F160` | — |
| `FocusManager.addEarlyKeyEventHandler` | `M L1764C3` | `P handler OnKeyEventCallback KeyEventResult Function(KeyEvent) F064` | — |
| `FocusManager.removeEarlyKeyEventHandler` | `M L1788C3` | `P handler OnKeyEventCallback KeyEventResult Function(KeyEvent) F064` | — |
| `FocusManager.addLateKeyEventHandler` | `M L1803C3` | `P handler OnKeyEventCallback KeyEventResult Function(KeyEvent) F064` | — |
| `FocusManager.removeLateKeyEventHandler` | `M L1828C3` | `P handler OnKeyEventCallback KeyEventResult Function(KeyEvent) F064` | — |
| `FocusManager.applyFocusChangesIfNeeded` | `M L1947C3` | — | `a1965C5 a1983C5 a1997C5 a1999C7 a2010C5 a2015C5` |
| `FocusManager.listenToApplicationLifecycleChangesIfSupported` | `Mt L2023C3` | — | — |
| `FocusManager.debugDescribeChildren` | `M L2045C3` | — | — |
| `FocusManager.debugFillProperties` | `M L2050C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FocusNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L457) | `C L457C3` | `n debugLabel String?` · `nd onKey FocusOnKeyCallback KeyEventResult Function(FocusNode, RawKeyEvent)? F056` · `n onKeyEvent FocusOnKeyEventCallback KeyEventResult Function(FocusNode, KeyEvent)? F055` · `n skipTraversal bool =false` · `n canRequestFocus bool =true` · `n descendantsAreFocusable bool =true` · `n descendantsAreTraversable bool =true` | — |
| `FocusNode.unfocus` | `M L877C3` | `n disposition UnfocusDisposition =UnfocusDisposition.scope` | `a958C5` |
| `FocusNode.consumeKeyboardToken` | `M L969C3` | — | — |
| `FocusNode.attach` | `M L1090C3` | `P context BuildContext?` · `n onKeyEvent FocusOnKeyEventCallback KeyEventResult Function(FocusNode, KeyEvent)? F055` · `nd onKey FocusOnKeyCallback KeyEventResult Function(FocusNode, RawKeyEvent)? F056` | — |
| `FocusNode.dispose` | `M L1120C3` | — | — |
| `FocusNode.requestFocus` | `M L1139C3` | `p node FocusNode?` | `a1163C7` |
| `FocusNode.nextFocus` | `M L1240C3` | — | — |
| `FocusNode.previousFocus` | `M L1246C3` | — | — |
| `FocusNode.focusInDirection` | `M L1252C3` | `P direction TraversalDirection` | — |
| `FocusNode.debugFillProperties` | `M L1259C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `FocusNode.debugDescribeChildren` | `M L1305C3` | — | — |
| `FocusNode.toStringShort` | `M L1313C3` | — | — |
| [`FocusOrder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1792) | `C L1792C3` | — | — |
| `FocusOrder.lexical` | `F L1796C3` | `P order String` | — |
| `FocusOrder.numeric` | `F L1799C3` | `P order double` | — |
| `FocusOrder.compareTo` | `M L1802C3` | `P other FocusOrder` | `a1816C5` |
| `FocusOrder.doCompare` | `Map L1824C3` | `P other FocusOrder` | — |
| [`FocusScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L801) | <a id="args-focusscope"></a> `C L801C3` | `n key Key? ↑∅` · `n node FocusScopeNode?` · `n parentNode FocusNode? ↑∅` · `N child Widget` · `n autofocus bool ↑=false` · `n onFocusChange ValueChanged void Function(bool)? F002 ↑∅` · `n canRequestFocus bool? ↑∅` · `n skipTraversal bool? ↑∅` · `n onKeyEvent FocusOnKeyEventCallback KeyEventResult Function(FocusNode, KeyEvent)? F055 ↑∅` · `n onKey FocusOnKeyCallback KeyEventResult Function(FocusNode, RawKeyEvent)? F056 ↑∅` · `n debugLabel String? ↑∅` · `n includeSemantics bool ↑=true` · `n descendantsAreFocusable bool? ↑∅` · `n descendantsAreTraversable bool? ↑∅` | — |
| `FocusScope.withExternalFocusNode` | `F L819C3` | `n key Key? →∅` · `N child Widget` · `N focusScopeNode FocusScopeNode` · `n parentNode FocusNode? →∅` · `n autofocus bool →=false` · `n includeSemantics bool →=true` · `n onFocusChange ValueChanged void Function(bool)? F002 →∅` | — |
| `FocusScope.of` | `Ms L832C3` | `P context BuildContext` · `n createDependency bool =true` | — |
| `FocusScope.createState` | `M L848C3` | — | — |
| [`FocusScopeNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1352) | `C L1352C3` | `n debugLabel String? ↑∅` · `n onKeyEvent FocusOnKeyEventCallback KeyEventResult Function(FocusNode, KeyEvent)? F055 ↑∅` · `nd onKey FocusOnKeyCallback KeyEventResult Function(FocusNode, RawKeyEvent)? F056 ↑∅` · `n skipTraversal bool ↑=false` · `n canRequestFocus bool ↑=true` · `n traversalEdgeBehavior TraversalEdgeBehavior =TraversalEdgeBehavior.closedLoop` · `n directionalTraversalEdgeBehavior TraversalEdgeBehavior =TraversalEdgeBehavior.stop` | — |
| `FocusScopeNode.setFirstFocus` | `M L1444C3` | `P scope FocusScopeNode` | `a1450C5 a1451C5 a1457C5` |
| `FocusScopeNode.autofocus` | `M L1468C3` | `P node FocusNode` | `a1485C5 a1486C5` |
| `FocusScopeNode.requestScopeFocus` | `M L1491C3` | — | — |
| `FocusScopeNode.debugFillProperties` | `M L1523C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FocusTraversalGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2100) | <a id="args-focustraversalgroup"></a> `C L2100C3` | `n key Key? ↑∅` · `n policy FocusTraversalPolicy?` · `n descendantsAreFocusable bool =true` · `n descendantsAreTraversable bool =true` · `n onFocusNodeCreated void Function(FocusNode)? F303` · `n parentNode FocusNode?` · `N child Widget` | — |
| `FocusTraversalGroup.maybeOfNode` | `Ms L2155C3` | `P node FocusNode` | — |
| `FocusTraversalGroup.of` | `Ms L2188C3` | `P context BuildContext` | `a2217C5 t!+2219C9` |
| `FocusTraversalGroup.maybeOf` | `Ms L2236C3` | `P context BuildContext` | — |
| `FocusTraversalGroup.createState` | `M L2258C3` | — | — |
| `FocusTraversalGroup.debugFillProperties` | `M L2261C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FocusTraversalOrder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2004) | <a id="args-focustraversalorder"></a> `C L2004C3` | `n key Key? ↑∅` · `N order FocusOrder` · `N child Widget` | — |
| `FocusTraversalOrder.of` | `Ms L2011C3` | `P context BuildContext` | `a2022C5 t!+2024C9` |
| `FocusTraversalOrder.maybeOf` | `Ms L2038C3` | `P context BuildContext` | — |
| `FocusTraversalOrder.updateShouldNotify` | `M L2053C3` | `P oldWidget InheritedWidget` | — |
| `FocusTraversalOrder.debugFillProperties` | `M L2056C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FocusTraversalPolicy.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L186) | `C L186C3` | `n requestFocusCallback TraversalRequestFocusCallback void Function(FocusNode, {double? alignment, ScrollPositionAlignmentPolicy? alignmentPolicy, Curve? curve, Duration? duration})? F061` | — |
| `FocusTraversalPolicy.defaultTraversalRequestFocusCallback` | `Ms L202C3` | `P node FocusNode` · `n alignmentPolicy ScrollPositionAlignmentPolicy?` · `n alignment double?` · `n duration Duration?` · `n curve Curve?` | — |
| `FocusTraversalPolicy.findFirstFocus` | `M L276C3` | `P currentNode FocusNode` · `n ignoreCurrentFocus bool =false` | — |
| `FocusTraversalPolicy.findLastFocus` | `M L302C3` | `P currentNode FocusNode` · `n ignoreCurrentFocus bool =false` | — |
| `FocusTraversalPolicy.findFirstFocusInDirection` | `Ma L352C3` | `P currentNode FocusNode` · `P direction TraversalDirection` | — |
| `FocusTraversalPolicy.invalidateScopeData` | `M L360C3` | `P node FocusScopeNode` | — |
| `FocusTraversalPolicy.changedScope` | `M L371C3` | `n node FocusNode?` · `n oldScope FocusScopeNode?` | — |
| `FocusTraversalPolicy.next` | `M L381C3` | `P currentNode FocusNode` | — |
| `FocusTraversalPolicy.previous` | `M L391C3` | `P currentNode FocusNode` | — |
| `FocusTraversalPolicy.inDirection` | `Ma L401C3` | `P currentNode FocusNode` · `P direction TraversalDirection` | — |
| `FocusTraversalPolicy.sortDescendants` | `Map L411C3` | `P descendants Iterable<FocusNode>` · `P currentNode FocusNode` | — |
| [`Form.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L61) | <a id="args-form"></a> `C L61C3` | `n key Key? ↑∅` · `N child Widget` · `n canPop bool?` · `nd onPopInvoked PopInvokedCallback void Function(bool)? F002` · `n onPopInvokedWithResult PopInvokedWithResultCallback void Function(bool, Object?)? F328` · `nd onWillPop WillPopCallback Future<bool> Function()? F120` · `n onChanged VoidCallback void Function()? F001` · `n autovalidateMode AutovalidateMode?` | `a80C8 a84C8` |
| `Form.maybeOf` | `Ms L89C3` | `P context BuildContext` | — |
| `Form.of` | `Ms L111C3` | `P context BuildContext` | `a133C5 t!+135C9` |
| `Form.createState` | `M L231C3` | — | — |
| [`FormField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L517) | <a id="args-formfield"></a> `C L517C3` | `n key Key? ↑∅` · `N builder FormFieldBuilder Widget Function(FormFieldState<T>) F269` · `n onSaved FormFieldSetter void Function(T?)? F012` · `n onReset VoidCallback void Function()? F001` · `n forceErrorText String?` · `n validator FormFieldValidator String? Function(T?)? F089` · `n errorBuilder FormFieldErrorBuilder Widget Function(BuildContext, String)? F067` · `n initialValue T?` · `n enabled bool =true` · `n autovalidateMode AutovalidateMode?` · `n restorationId String?` | — |
| `FormField.createState` | `M L630C3` | — | — |
| [`FormFieldState.save`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L681) | `M L681C3` | — | — |
| `FormFieldState.reset` | `M L686C3` | — | — |
| `FormFieldState.clearError` | `M L696C3` | — | — |
| `FormFieldState.validate` | `M L712C3` | — | — |
| `FormFieldState.didChange` | `M L745C3` | `P value T?` | — |
| `FormFieldState.setValue` | `Mp L759C3` | `P value T?` | — |
| `FormFieldState.restoreState` | `Mp L775C3` | `P oldBucket RestorationBucket?` · `P initialRestore bool` | — |
| `FormFieldState.deactivate` | `Mp L782C3` | — | — |
| `FormFieldState.initState` | `Mp L789C3` | — | — |
| `FormFieldState.didUpdateWidget` | `Mp L796C3` | `P oldWidget FormField<T>` | — |
| `FormFieldState.didChangeDependencies` | `Mp L805C3` | — | — |
| `FormFieldState.dispose` | `Mp L826C3` | — | — |
| `FormFieldState.wrapWithSemantics` | `Mp L859C3` | `P child Widget` | — |
| `FormFieldState.wrapWithFocus` | `Mp L877C3` | `P child Widget` | — |
| `FormFieldState.build` | `Mp L907C3` | `P context BuildContext` | — |
| [`FormState.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L275) | `Mp L275C3` | `P context BuildContext` | — |
| `FormState.save` | `M L317C3` | — | — |
| `FormState.reset` | `M L324C3` | — | — |
| `FormState.clearError` | `M L339C3` | — | — |
| `FormState.validate` | `M L352C3` | — | — |
| `FormState.validateGranularly` | `M L366C3` | — | — |
| [`FractionallySizedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3269) | <a id="args-fractionallysizedbox"></a> `C L3269C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry =Alignment.center` · `n widthFactor double?` · `n heightFactor double?` · `n child Widget? ↑∅` | `a3279C8 a3280C8` |
| `FractionallySizedBox.createRenderObject` | `M L3326C3` | `P context BuildContext` | — |
| `FractionallySizedBox.updateRenderObject` | `M L3336C3` | `P context BuildContext` · `P renderObject RenderFractionallySizedOverflowBox` | — |
| `FractionallySizedBox.debugFillProperties` | `M L3345C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FractionalTranslation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2201) | <a id="args-fractionaltranslation"></a> `C L2201C3` | `n key Key? ↑∅` · `N translation Offset` · `n transformHitTests bool =true` · `n child Widget? ↑∅` | — |
| `FractionalTranslation.createRenderObject` | `M L2218C3` | `P context BuildContext` | — |
| `FractionalTranslation.updateRenderObject` | `M L2226C3` | `P context BuildContext` · `P renderObject RenderFractionalTranslation` | — |
| [`FutureBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L537) | <a id="args-futurebuilder"></a> `C L537C3` | `n key Key? ↑∅` · `N future Future<T>?` · `n initialData T?` · `N builder AsyncWidgetBuilder Widget Function(BuildContext, AsyncSnapshot<T>) F137` | — |
| `FutureBuilder.createState` | `M L590C3` | — | — |

## widgets · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`GestureDetector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L225) | <a id="args-gesturedetector"></a> `C L225C3` | `n key Key? ↑∅` · `n child Widget?` · `n onTapDown GestureTapDownCallback void Function(TapDownDetails)? F022` · `n onTapUp GestureTapUpCallback void Function(TapUpDetails)? F044` · `n onTap GestureTapCallback void Function()? F001` · `n onTapMove GestureTapMoveCallback void Function(TapMoveDetails)? F325` · `n onTapCancel GestureTapCancelCallback void Function()? F001` · `n onSecondaryTap GestureTapCallback void Function()? F001` · `n onSecondaryTapDown GestureTapDownCallback void Function(TapDownDetails)? F022` · `n onSecondaryTapUp GestureTapUpCallback void Function(TapUpDetails)? F044` · `n onSecondaryTapCancel GestureTapCancelCallback void Function()? F001` · `n onTertiaryTapDown GestureTapDownCallback void Function(TapDownDetails)? F022` · `n onTertiaryTapUp GestureTapUpCallback void Function(TapUpDetails)? F044` · `n onTertiaryTapCancel GestureTapCancelCallback void Function()? F001` · `n onDoubleTapDown GestureTapDownCallback void Function(TapDownDetails)? F022` · `n onDoubleTap GestureTapCallback void Function()? F001` · `n onDoubleTapCancel GestureTapCancelCallback void Function()? F001` · `n onLongPressDown GestureLongPressDownCallback void Function(LongPressDownDetails)? F105` · `n onLongPressCancel GestureLongPressCancelCallback void Function()? F001` · `n onLongPress GestureLongPressCallback void Function()? F001` · `n onLongPressStart GestureLongPressStartCallback void Function(LongPressStartDetails)? F073` · `n onLongPressMoveUpdate GestureLongPressMoveUpdateCallback void Function(LongPressMoveUpdateDetails)? F072` · `n onLongPressUp GestureLongPressUpCallback void Function()? F001` · `n onLongPressEnd GestureLongPressEndCallback void Function(LongPressEndDetails)? F071` · `n onSecondaryLongPressDown GestureLongPressDownCallback void Function(LongPressDownDetails)? F105` · `n onSecondaryLongPressCancel GestureLongPressCancelCallback void Function()? F001` · `n onSecondaryLongPress GestureLongPressCallback void Function()? F001` · `n onSecondaryLongPressStart GestureLongPressStartCallback void Function(LongPressStartDetails)? F073` · `n onSecondaryLongPressMoveUpdate GestureLongPressMoveUpdateCallback void Function(LongPressMoveUpdateDetails)? F072` · `n onSecondaryLongPressUp GestureLongPressUpCallback void Function()? F001` · `n onSecondaryLongPressEnd GestureLongPressEndCallback void Function(LongPressEndDetails)? F071` · `n onTertiaryLongPressDown GestureLongPressDownCallback void Function(LongPressDownDetails)? F105` · `n onTertiaryLongPressCancel GestureLongPressCancelCallback void Function()? F001` · `n onTertiaryLongPress GestureLongPressCallback void Function()? F001` · `n onTertiaryLongPressStart GestureLongPressStartCallback void Function(LongPressStartDetails)? F073` · `n onTertiaryLongPressMoveUpdate GestureLongPressMoveUpdateCallback void Function(LongPressMoveUpdateDetails)? F072` · `n onTertiaryLongPressUp GestureLongPressUpCallback void Function()? F001` · `n onTertiaryLongPressEnd GestureLongPressEndCallback void Function(LongPressEndDetails)? F071` · `n onVerticalDragDown GestureDragDownCallback void Function(DragDownDetails)? F104` · `n onVerticalDragStart GestureDragStartCallback void Function(DragStartDetails)? F050` · `n onVerticalDragUpdate GestureDragUpdateCallback void Function(DragUpdateDetails)? F020` · `n onVerticalDragEnd GestureDragEndCallback void Function(DragEndDetails)? F060` · `n onVerticalDragCancel GestureDragCancelCallback void Function()? F001` · `n onHorizontalDragDown GestureDragDownCallback void Function(DragDownDetails)? F104` · `n onHorizontalDragStart GestureDragStartCallback void Function(DragStartDetails)? F050` · `n onHorizontalDragUpdate GestureDragUpdateCallback void Function(DragUpdateDetails)? F020` · `n onHorizontalDragEnd GestureDragEndCallback void Function(DragEndDetails)? F060` · `n onHorizontalDragCancel GestureDragCancelCallback void Function()? F001` · `n onForcePressStart GestureForcePressStartCallback void Function(ForcePressDetails)? F051` · `n onForcePressPeak GestureForcePressPeakCallback void Function(ForcePressDetails)? F051` · `n onForcePressUpdate GestureForcePressUpdateCallback void Function(ForcePressDetails)? F051` · `n onForcePressEnd GestureForcePressEndCallback void Function(ForcePressDetails)? F051` · `n onPanDown GestureDragDownCallback void Function(DragDownDetails)? F104` · `n onPanStart GestureDragStartCallback void Function(DragStartDetails)? F050` · `n onPanUpdate GestureDragUpdateCallback void Function(DragUpdateDetails)? F020` · `n onPanEnd GestureDragEndCallback void Function(DragEndDetails)? F060` · `n onPanCancel GestureDragCancelCallback void Function()? F001` · `n onScaleStart GestureScaleStartCallback void Function(ScaleStartDetails)? F109` · `n onScaleUpdate GestureScaleUpdateCallback void Function(ScaleUpdateDetails)? F110` · `n onScaleEnd GestureScaleEndCallback void Function(ScaleEndDetails)? F108` · `n behavior HitTestBehavior?` · `n excludeFromSemantics bool =false` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n trackpadScrollCausesScale bool =false` · `n trackpadScrollToScaleFactor Offset =kDefaultTrackpadScrollToScaleFactor` · `n supportedDevices Set<PointerDeviceKind>?` | `a305C8 t!+318C14 t!+328C14` |
| `GestureDetector.build` | `M L1049C3` | `P context BuildContext` | — |
| `GestureDetector.debugFillProperties` | `M L1272C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`GestureRecognizerFactory.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L72) | `C L72C3` | — | — |
| `GestureRecognizerFactory.constructor` | `Ma L76C3` | — | — |
| `GestureRecognizerFactory.initializer` | `Ma L79C3` | `P instance T` | — |
| [`GestureRecognizerFactoryWithHandlers.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L107) | `C L107C3` | `P _constructor GestureRecognizerFactoryConstructor T Function() F065` · `P _initializer GestureRecognizerFactoryInitializer void Function(T) F077` | — |
| `GestureRecognizerFactoryWithHandlers.constructor` | `M L114C3` | — | — |
| `GestureRecognizerFactoryWithHandlers.initializer` | `M L117C3` | `P instance T` | — |
| [`getAxisDirectionFromAxisReverseAndDirectionality`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4554) | `T L4554C1` | `P context BuildContext` · `P axis Axis` · `P reverse bool` | `a+4580C7` |
| [`GlobalKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L161) | `F L161C3` | `n debugLabel String?` | — |
| `GlobalKey.constructor` | `C L168C3` | — | — |
| [`GlobalObjectKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L247) | `C L247C3` | `P value Object` | — |
| `GlobalObjectKey.==` | `M L253C3` | `P other Object` | — |
| `GlobalObjectKey.toString` | `M L264C3` | — | — |
| [`GlowingOverscrollIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overscroll_indicator.dart#L86) | <a id="args-glowingoverscrollindicator"></a> `C L86C3` | `n key Key? ↑∅` · `n showLeading bool =true` · `n showTrailing bool =true` · `N axisDirection AxisDirection` · `N color Color` · `n notificationPredicate ScrollNotificationPredicate bool Function(ScrollNotification) F042 =fn defaultScrollNotificationPredicate` · `n child Widget?` | — |
| `GlowingOverscrollIndicator.createState` | `M L157C3` | — | — |
| `GlowingOverscrollIndicator.debugFillProperties` | `M L160C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`GridPaper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/grid_paper.dart#L64) | <a id="args-gridpaper"></a> `C L64C3` | `n key Key? ↑∅` · `n color Color =Color(2143545587)` · `n interval double =100.0` · `n divisions int =2` · `n subdivisions int =5` · `n child Widget?` | `a72C8 a76C8` |
| `GridPaper.build` | `M L118C3` | `P context BuildContext` | — |
| [`GridView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1998) | <a id="args-gridview"></a> `C L1998C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `N gridDelegate SliverGridDelegate` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n children List<Widget> =list[]` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `GridView.builder` | `C L2040C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `N gridDelegate SliverGridDelegate` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `GridView.custom` | `C L2102C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `N gridDelegate SliverGridDelegate` · `N childrenDelegate SliverChildDelegate` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n semanticChildCount int? ↑∅` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `GridView.count` | `C L2132C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `N crossAxisCount int` · `n mainAxisSpacing double =0.0` · `n crossAxisSpacing double =0.0` · `n childAspectRatio double =1.0` · `n mainAxisExtent double?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n children List<Widget> =list[]` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `GridView.extent` | `C L2191C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `N maxCrossAxisExtent double` · `n mainAxisSpacing double =0.0` · `n crossAxisSpacing double =0.0` · `n childAspectRatio double =1.0` · `n mainAxisExtent double?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n children List<Widget> =list[]` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `GridView.buildChildLayout` | `M L2264C3` | `P context BuildContext` | — |

## widgets · H

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Hero.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L171) | <a id="args-hero"></a> `C L171C3` | `n key Key? ↑∅` · `N tag Object` · `n createRectTween CreateRectTween Tween<Rect?> Function(Rect?, Rect?)? F135` · `n flightShuttleBuilder HeroFlightShuttleBuilder Widget Function(BuildContext, Animation<double>, HeroFlightDirection, BuildContext, BuildContext)? F241` · `n placeholderBuilder HeroPlaceholderBuilder Widget Function(BuildContext, Size, Widget)? F255` · `n transitionOnUserGestures bool =false` · `n curve Curve =Curves.fastOutSlowIn` · `n reverseCurve Curve?` · `N child Widget` | — |
| `Hero.createState` | `M L345C3` | — | — |
| `Hero.debugFillProperties` | `M L348C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`HeroController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L830) | `C L830C3` | `n createRectTween CreateRectTween Tween<Rect?> Function(Rect?, Rect?)? F135` | `a835C5` |
| `HeroController.didChangeTop` | `M L847C3` | `P topRoute Route<dynamic>` · `P previousTopRoute Route<dynamic>?` | `a849C5 a850C5` |
| `HeroController.didStartUserGesture` | `M L865C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | `a867C5` |
| `HeroController.didStopUserGesture` | `M L875C3` | — | — |
| `HeroController.dispose` | `M L1092C3` | — | `a1095C5` |
| [`HeroControllerScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L853) | <a id="args-herocontrollerscope"></a> `C L853C3` | `n key Key? ↑∅` · `N controller HeroController` · `N child Widget` | — |
| `HeroControllerScope.none` | `C L860C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `HeroControllerScope.maybeOf` | `Ms L867C3` | `P context BuildContext` | — |
| `HeroControllerScope.of` | `Ms L883C3` | `P context BuildContext` | `a898C5 t!+900C9` |
| `HeroControllerScope.updateShouldNotify` | `M L916C3` | `P oldWidget HeroControllerScope` | — |
| [`HeroMode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L1112) | <a id="args-heromode"></a> `C L1112C3` | `n key Key? ↑∅` · `N child Widget` · `n enabled bool =true` | — |
| `HeroMode.build` | `M L1126C3` | `P context BuildContext` | — |
| `HeroMode.debugFillProperties` | `M L1129C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`HoldScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L222) | `C L222C3` | `N delegate ScrollActivityDelegate` · `n onHoldCanceled VoidCallback void Function()? F001` | — |
| `HoldScrollActivity.cancel` | `M L238C3` | — | — |
| `HoldScrollActivity.dispose` | `M L243C3` | — | — |
| [`HtmlElementView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L654) | <a id="args-htmlelementview"></a> `C L654C3` | `n key Key? ↑∅` · `N viewType String` · `n onPlatformViewCreated PlatformViewCreatedCallback void Function(int)? F004` · `n creationParams Object?` · `n hitTestBehavior PlatformViewHitTestBehavior =PlatformViewHitTestBehavior.opaque` | — |
| `HtmlElementView.fromTagName` | `F L665C3` | `n key Key?` · `N tagName String` · `n isVisible bool =true` · `n onElementCreated ElementCreatedCallback void Function(Object)? F308` · `n hitTestBehavior PlatformViewHitTestBehavior =PlatformViewHitTestBehavior.opaque` | — |
| `HtmlElementView.build` | `M L707C3` | `P context BuildContext` | — |

## widgets · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Icon.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L75) | <a id="args-icon"></a> `C L75C3` | `P icon IconData?` · `n key Key? ↑∅` · `n size double?` · `n fill double?` · `n weight double?` · `n grade double?` · `n opticalSize double?` · `n color Color?` · `n shadows List<Shadow>?` · `n semanticLabel String?` · `n textDirection TextDirection?` · `n applyTextScaling bool?` · `n blendMode BlendMode?` · `n fontWeight FontWeight?` | `a91C8 a92C8 a93C8` |
| `Icon.build` | `M L260C3` | `P context BuildContext` | `a262C5` |
| `Icon.debugFillProperties` | `M L359C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IconData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_data.dart#L25) | `C L25C3` | `P codePoint int` · `n fontFamily String?` · `n fontPackage String?` · `n matchTextDirection bool =false` · `n fontFamilyFallback List<String>?` | — |
| `IconData.==` | `M L89C3` | `P other Object` | — |
| `IconData.toString` | `M L113C3` | — | — |
| [`IconDataProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_data.dart#L119) | `C L119C3` | `P name String` · `P value IconData?` · `n ifNull String? ↑∅` · `n showName bool ↑=true` · `n style DiagnosticsTreeStyle ↑=DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `IconDataProperty.toJsonMap` | `M L129C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| [`IconTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme.dart#L25) | <a id="args-icontheme"></a> `C L25C3` | `n key Key? ↑∅` · `N data IconThemeData` · `N child Widget` | — |
| `IconTheme.merge` | `Ms L28C3` | `n key Key?` · `N data IconThemeData` · `N child Widget` | — |
| `IconTheme.of` | `Ms L45C3` | `P context BuildContext` | — |
| `IconTheme.updateShouldNotify` | `M L87C3` | `P oldWidget IconTheme` | — |
| `IconTheme.wrap` | `M L90C3` | `P context BuildContext` · `P child Widget` | — |
| `IconTheme.debugFillProperties` | `M L95C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IconThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme_data.dart#L28) | `C L28C3` | `n size double?` · `n fill double?` · `n weight double?` · `n grade double?` · `n opticalSize double?` · `n color Color?` · `n opacity double?` · `n shadows List<Shadow>?` · `n applyTextScaling bool?` | `a42C8 a43C8 a44C8` |
| `IconThemeData.fallback` | `C L46C3` | — | — |
| `IconThemeData.copyWith` | `M L61C3` | `n size double?` · `n fill double?` · `n weight double?` · `n grade double?` · `n opticalSize double?` · `n color Color?` · `n opacity double?` · `n shadows List<Shadow>?` · `n applyTextScaling bool?` | — |
| `IconThemeData.merge` | `M L87C3` | `P other IconThemeData?` | — |
| `IconThemeData.resolve` | `M L107C3` | `P context BuildContext` | — |
| `IconThemeData.lerp` | `Ms L182C3` | `P a IconThemeData?` · `P b IconThemeData?` · `P t double` | — |
| `IconThemeData.==` | `M L202C3` | `P other Object` | — |
| `IconThemeData.debugFillProperties` | `M L232C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IdleScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L182) | `C L182C3` | `P delegate ScrollActivityDelegate` | — |
| `IdleScrollActivity.applyNewDimensions` | `M L185C3` | — | — |
| [`IgnoreBaseline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3959) | <a id="args-ignorebaseline"></a> `C L3959C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `IgnoreBaseline.createRenderObject` | `M L3962C3` | `P context BuildContext` | — |
| [`IgnorePointer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7657) | <a id="args-ignorepointer"></a> `C L7657C3` | `n key Key? ↑∅` · `n ignoring bool =true` · `n child Widget? ↑∅` | — |
| `IgnorePointer.createRenderObject` | `M L7670C3` | `P context BuildContext` | — |
| `IgnorePointer.updateRenderObject` | `M L7675C3` | `P context BuildContext` · `P renderObject RenderIgnorePointer` | — |
| `IgnorePointer.debugFillProperties` | `M L7680C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Image.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L354) | <a id="args-image"></a> `C L354C3` | `n key Key? ↑∅` · `N image ImageProvider<Object>` · `n frameBuilder ImageFrameBuilder Widget Function(BuildContext, Widget, int?, bool)? F057` · `n loadingBuilder ImageLoadingBuilder Widget Function(BuildContext, Widget, ImageChunkEvent?)? F142` · `n errorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n semanticLabel String?` · `n excludeFromSemantics bool =false` · `n width double?` · `n height double?` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n gaplessPlayback bool =false` · `n isAntiAlias bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` | — |
| `Image.network` | `C L392C3` | `P src String` · `n key Key? ↑∅` · `n scale double =1.0` · `n frameBuilder ImageFrameBuilder Widget Function(BuildContext, Widget, int?, bool)? F057` · `n loadingBuilder ImageLoadingBuilder Widget Function(BuildContext, Widget, ImageChunkEvent?)? F142` · `n errorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n semanticLabel String?` · `n excludeFromSemantics bool =false` · `n width double?` · `n height double?` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n gaplessPlayback bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` · `n isAntiAlias bool =false` · `n headers Map<String, String>?` · `n cacheWidth int?` · `n cacheHeight int?` · `n useLogicalCacheSize bool =false` · `n webHtmlElementStrategy WebHtmlElementStrategy =WebHtmlElementStrategy.never` | `a498C8 a499C8` |
| `Image.file` | `C L501C3` | `P file File` · `n key Key? ↑∅` · `n scale double =1.0` · `n frameBuilder ImageFrameBuilder Widget Function(BuildContext, Widget, int?, bool)? F057` · `n errorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n semanticLabel String?` · `n excludeFromSemantics bool =false` · `n width double?` · `n height double?` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n gaplessPlayback bool =false` · `n isAntiAlias bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` · `n cacheWidth int?` · `n cacheHeight int?` · `n useLogicalCacheSize bool =false` | `a563C8 a575C8 a576C8` |
| `Image.asset` | `C L587C3` | `P name String` · `n key Key? ↑∅` · `n bundle AssetBundle?` · `n frameBuilder ImageFrameBuilder Widget Function(BuildContext, Widget, int?, bool)? F057` · `n errorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n semanticLabel String?` · `n excludeFromSemantics bool =false` · `n scale double?` · `n width double?` · `n height double?` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n gaplessPlayback bool =false` · `n isAntiAlias bool =false` · `n package String?` · `n filterQuality FilterQuality =FilterQuality.medium` · `n cacheWidth int?` · `n cacheHeight int?` · `n useLogicalCacheSize bool =false` | `a745C8 a746C8` |
| `Image.memory` | `C L748C3` | `P bytes Uint8List` · `n key Key? ↑∅` · `n scale double =1.0` · `n frameBuilder ImageFrameBuilder Widget Function(BuildContext, Widget, int?, bool)? F057` · `n errorBuilder ImageErrorWidgetBuilder Widget Function(BuildContext, Object, StackTrace?)? F019` · `n semanticLabel String?` · `n excludeFromSemantics bool =false` · `n width double?` · `n height double?` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n gaplessPlayback bool =false` · `n isAntiAlias bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` · `n cacheWidth int?` · `n cacheHeight int?` · `n useLogicalCacheSize bool =false` | `a812C8 a813C8` |
| `Image.createState` | `M L1119C3` | — | — |
| `Image.debugFillProperties` | `M L1122C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ImageFiltered.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image_filter.dart#L40) | <a id="args-imagefiltered"></a> `C L40C3` | `n key Key? ↑∅` · `N imageFilter ImageFilter` · `n child Widget? ↑∅` · `n enabled bool =true` | — |
| `ImageFiltered.createRenderObject` | `M L53C3` | `P context BuildContext` | — |
| `ImageFiltered.updateRenderObject` | `M L57C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| `ImageFiltered.debugFillProperties` | `M L64C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ImageIcon.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image_icon.dart#L26) | <a id="args-imageicon"></a> `C L26C3` | `P image ImageProvider<Object>?` · `n key Key? ↑∅` · `n size double?` · `n color Color?` · `n semanticLabel String?` · `n useOriginalColors bool =false` | `a36C8` |
| `ImageIcon.build` | `M L90C3` | `P context BuildContext` | — |
| `ImageIcon.debugFillProperties` | `M L122C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ImgElementPlatformView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_web.dart#L23) | `Cu L23C3` | `P src String?` · `n key Key? ↑∅` | — |
| `ImgElementPlatformView.build` | `Mu L54C3` | `P context BuildContext` | — |
| [`ImplicitlyAnimatedWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L285) | `C L285C3` | `n key Key? ↑∅` · `n curve Curve =Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001` | — |
| `ImplicitlyAnimatedWidget.createState` | `Ma L305C3` | — | — |
| `ImplicitlyAnimatedWidget.debugFillProperties` | `M L308C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ImplicitlyAnimatedWidgetState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L375) | `Mp L375C3` | — | — |
| `ImplicitlyAnimatedWidgetState.didUpdateWidget` | `Mp L388C3` | `P oldWidget T` | — |
| `ImplicitlyAnimatedWidgetState.dispose` | `Mp L416C3` | — | — |
| `ImplicitlyAnimatedWidgetState.forEachTween` | `Map L446C3` | `P visitor TweenVisitor Tween<dynamic>? Function(Tween<dynamic>?, dynamic, Tween<dynamic> Function(dynamic)) F237` | — |
| `ImplicitlyAnimatedWidgetState.didUpdateTweens` | `Mp L523C3` | — | — |
| [`IndexedSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8102) | <a id="args-indexedsemantics"></a> `C L8102C3` | `n key Key? ↑∅` · `N index int` · `n child Widget? ↑∅` | — |
| `IndexedSemantics.createRenderObject` | `M L8108C3` | `P context BuildContext` | — |
| `IndexedSemantics.updateRenderObject` | `M L8112C3` | `P context BuildContext` · `P renderObject RenderIndexedSemantics` | — |
| `IndexedSemantics.debugFillProperties` | `M L8117C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IndexedSlot.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7440) | `C L7440C3` | `P index int` · `P value T` | — |
| `IndexedSlot.==` | `M L7450C3` | `P other Object` | — |
| [`IndexedStack.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L42) | <a id="args-indexedstack"></a> `C L42C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry =AlignmentDirectional.topStart` · `n textDirection TextDirection?` · `n clipBehavior Clip =Clip.hardEdge` · `n sizing StackFit =StackFit.loose` · `n index int? =0` · `n children List<Widget> =list[]` | — |
| `IndexedStack.build` | `M L90C3` | `P context BuildContext` | — |
| [`InheritedElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6271) | `C L6271C3` | `P widget InheritedWidget` | — |
| `InheritedElement.debugDeactivated` | `M L6284C3` | — | `a6286C5` |
| `InheritedElement.getDependencies` | `Mp L6290C3` | `P dependent Element` | — |
| `InheritedElement.setDependencies` | `Mp L6319C3` | `P dependent Element` · `P value Object?` | — |
| `InheritedElement.updateDependencies` | `Mp L6352C3` | `P dependent Element` · `P aspect Object?` | — |
| `InheritedElement.notifyDependent` | `Mp L6379C3` | `P oldWidget InheritedWidget` · `P dependent Element` | — |
| `InheritedElement.removeDependent` | `Mp L6400C3` | `P dependent Element` | — |
| `InheritedElement.updated` | `M L6413C3` | `P oldWidget InheritedWidget` | — |
| `InheritedElement.notifyClients` | `M L6426C3` | `P oldWidget InheritedWidget` | `a6439C5 a6441C7 a6450C7` |
| [`InheritedModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_model.dart#L122) | `C L122C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `InheritedModel.createElement` | `M L127C3` | — | — |
| `InheritedModel.updateShouldNotifyDependent` | `Map L130C3` | `P oldWidget InheritedModel<T>` · `P dependencies Set<T>` | — |
| `InheritedModel.isSupportedAspect` | `Mp L135C3` | `P aspect Object` | — |
| `InheritedModel.inheritFrom` | `Ms L177C3` | `P context BuildContext` · `n aspect Object?` | `a213C5` |
| [`InheritedModelElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_model.dart#L220) | `C L220C3` | `P widget InheritedModel<T>` | — |
| `InheritedModelElement.updateDependencies` | `M L223C3` | `P dependent Element` · `P aspect Object?` | `a242C5` |
| `InheritedModelElement.notifyDependent` | `M L250C3` | `P oldWidget InheritedModel<T>` · `P dependent Element` | — |
| [`InheritedNotifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_notifier.dart#L66) | `C L66C3` | `n key Key? ↑∅` · `n notifier T?` · `N child Widget` | — |
| `InheritedNotifier.updateShouldNotify` | `M L84C3` | `P oldWidget InheritedNotifier<T>` | — |
| `InheritedNotifier.createElement` | `M L89C3` | — | — |
| [`InheritedTheme.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_theme.dart#L37) | `C L37C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `InheritedTheme.wrap` | `Ma L42C3` | `P context BuildContext` · `P child Widget` | — |
| `InheritedTheme.captureAll` | `Ms L53C3` | `P context BuildContext` · `P child Widget` · `n to BuildContext?` | — |
| `InheritedTheme.capture` | `Ms L70C3` | `N from BuildContext` · `N to BuildContext?` | `a96C5 a+102C9 a121C5` |
| [`InheritedWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1861) | `C L1861C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `InheritedWidget.createElement` | `M L1865C3` | — | — |
| `InheritedWidget.updateShouldNotify` | `Map L1868C3` | `P oldWidget InheritedWidget` | — |
| [`InspectorButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L3167) | `C L3167C3` | `n key Key? ↑∅` · `N onPressed VoidCallback void Function() F003` · `N semanticsLabel String` · `N icon IconData` · `n buttonKey GlobalKey<State<StatefulWidget>>?` · `N variant InspectorButtonVariant` · `n toggledOn bool?` | — |
| `InspectorButton.filled` | `C L3180C3` | `n key Key? ↑∅` · `N onPressed VoidCallback void Function() F003` · `N semanticsLabel String` · `N icon IconData` · `n buttonKey GlobalKey<State<StatefulWidget>>?` | — |
| `InspectorButton.toggle` | `C L3192C3` | `n key Key? ↑∅` · `N onPressed VoidCallback void Function() F003` · `N semanticsLabel String` · `N icon IconData` · `n toggledOn bool =true` | — |
| `InspectorButton.iconOnly` | `C L3205C3` | `n key Key? ↑∅` · `N onPressed VoidCallback void Function() F003` · `N semanticsLabel String` · `N icon IconData` | — |
| `InspectorButton.foregroundColor` | `Ma L3260C3` | `P context BuildContext` | — |
| `InspectorButton.backgroundColor` | `Ma L3263C3` | `P context BuildContext` | — |
| `InspectorButton.build` | `Ma L3266C3` | `P context BuildContext` | — |
| [`InspectorReferenceData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L723) | `C L723C3` | `P object Object` · `P id String` | — |
| [`InspectorSelection.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L3272) | `C L3272C3` | — | — |
| `InspectorSelection.clear` | `M L3298C3` | — | — |
| `InspectorSelection.clearCandidates` | `M L3305C3` | — | — |
| [`InspectorSerializationDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L4411) | `C L4411C3` | `n groupName String?` · `n summaryTree bool =false` · `n maxDescendantsTruncatableNode int =-1` · `n expandPropertyValues bool =true` · `n subtreeDepth int =1` · `n includeProperties bool =false` · `N service WidgetInspectorService` · `n addAdditionalPropertiesCallback Map<String, Object>? Function(DiagnosticsNode, InspectorSerializationDelegate)? F212` · `n inDisableWidgetInspectorScope bool =false` | — |
| `InspectorSerializationDelegate.additionalNodeProperties` | `M L4466C3` | `P node DiagnosticsNode` · `n fullDetails bool =true` | — |
| `InspectorSerializationDelegate.delegateForNode` | `M L4493C3` | `P node DiagnosticsNode` | — |
| `InspectorSerializationDelegate.filterChildren` | `M L4505C3` | `P nodes List<DiagnosticsNode>` · `P owner DiagnosticsNode` | — |
| `InspectorSerializationDelegate.filterProperties` | `M L4510C3` | `P nodes List<DiagnosticsNode>` · `P owner DiagnosticsNode` | — |
| `InspectorSerializationDelegate.truncateNodesList` | `M L4518C3` | `P nodes List<DiagnosticsNode>` · `P owner DiagnosticsNode?` | — |
| `InspectorSerializationDelegate.copyWith` | `M L4528C3` | `n subtreeDepth int?` · `n includeProperties bool?` · `n expandPropertyValues bool?` · `n inDisableWidgetInspectorScope bool?` | — |
| [`Intent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L65) | `C L65C3` | — | — |
| [`intentForMacOSSelector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/default_text_editing_shortcuts.dart#L1029) | `T L1029C1` | `P selectorName String` | — |
| [`InteractiveViewer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L68) | <a id="args-interactiveviewer"></a> `C L68C3` | `n key Key? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n panAxis PanAxis =PanAxis.free` · `n boundaryMargin EdgeInsets =EdgeInsets.zero` · `n constrained bool =true` · `n maxScale double =2.5` · `n minScale double =0.8` · `n interactionEndFrictionCoefficient double =_kDrag→0.0000135` · `n onInteractionEnd GestureScaleEndCallback void Function(ScaleEndDetails)? F108` · `n onInteractionStart GestureScaleStartCallback void Function(ScaleStartDetails)? F109` · `n onInteractionUpdate GestureScaleUpdateCallback void Function(ScaleUpdateDetails)? F110` · `n panEnabled bool =true` · `n scaleEnabled bool =true` · `n scaleFactor double =kDefaultMouseScrollToScaleFactor→200.0` · `n transformationController TransformationController?` · `n alignment Alignment?` · `n trackpadScrollCausesScale bool =false` · `N child Widget` | `a90C8 a91C8 a92C8 a93C8 a94C8 a95C8 a98C8` |
| `InteractiveViewer.builder` | `C L107C3` | `n key Key? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n panAxis PanAxis =PanAxis.free` · `n boundaryMargin EdgeInsets =EdgeInsets.zero` · `n maxScale double =2.5` · `n minScale double =0.8` · `n interactionEndFrictionCoefficient double =_kDrag→0.0000135` · `n onInteractionEnd GestureScaleEndCallback void Function(ScaleEndDetails)? F108` · `n onInteractionStart GestureScaleStartCallback void Function(ScaleStartDetails)? F109` · `n onInteractionUpdate GestureScaleUpdateCallback void Function(ScaleUpdateDetails)? F110` · `n panEnabled bool =true` · `n scaleEnabled bool =true` · `n scaleFactor double =200.0` · `n transformationController TransformationController?` · `n alignment Alignment?` · `n trackpadScrollCausesScale bool =false` · `N builder InteractiveViewerWidgetBuilder Widget Function(BuildContext, Quad) F250` | `a134C8 a135C8 a136C8 a137C8 a138C8 a139C8 a142C8` |
| `InteractiveViewer.getNearestPointOnLine` | `Mst L394C3` | `P point Vector3` · `P l1 Vector3` · `P l2 Vector3` | — |
| `InteractiveViewer.getAxisAlignedBoundingBox` | `Mst L413C3` | `P quad Quad` | — |
| `InteractiveViewer.pointIsInside` | `Mst L440C3` | `P point Vector3` · `P quad Quad` | — |
| `InteractiveViewer.getNearestPointInside` | `Mst L457C3` | `P point Vector3` · `P quad Quad` | — |
| `InteractiveViewer.createState` | `M L488C3` | — | — |
| [`IntrinsicHeight.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3902) | <a id="args-intrinsicheight"></a> `C L3902C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `IntrinsicHeight.createRenderObject` | `M L3907C3` | `P context BuildContext` | — |
| [`IntrinsicWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3827) | <a id="args-intrinsicwidth"></a> `C L3827C3` | `n key Key? ↑∅` · `n stepWidth double?` · `n stepHeight double?` · `n child Widget? ↑∅` | `a3831C7 a3832C7` |
| `IntrinsicWidth.createRenderObject` | `M L3857C3` | `P context BuildContext` | — |
| `IntrinsicWidth.updateRenderObject` | `M L3862C3` | `P context BuildContext` · `P renderObject RenderIntrinsicWidth` | — |
| [`IOSSystemContextMenuItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L245) | `C L245C3` | — | — |
| `IOSSystemContextMenuItem.getData` | `Ma L253C3` | `P localizations WidgetsLocalizations` | — |
| `IOSSystemContextMenuItem.==` | `M L259C3` | `P other Object` | — |
| [`IOSSystemContextMenuItemCopy.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L285) | `C L285C3` | — | — |
| `IOSSystemContextMenuItemCopy.getData` | `M L288C3` | `P localizations WidgetsLocalizations` | — |
| [`IOSSystemContextMenuItemCustom.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L515) | `C L515C3` | `N title String` · `N onPressed VoidCallback void Function() F003` | — |
| `IOSSystemContextMenuItemCustom.getData` | `M L524C3` | `P localizations WidgetsLocalizations` | — |
| `IOSSystemContextMenuItemCustom.==` | `M L532C3` | `P other Object` | — |
| `IOSSystemContextMenuItemCustom.debugFillProperties` | `M L542C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IOSSystemContextMenuItemCut.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L308) | `C L308C3` | — | — |
| `IOSSystemContextMenuItemCut.getData` | `M L311C3` | `P localizations WidgetsLocalizations` | — |
| [`IOSSystemContextMenuItemLiveText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L485) | `C L485C3` | — | — |
| `IOSSystemContextMenuItemLiveText.getData` | `M L488C3` | `P localizations WidgetsLocalizations` | — |
| [`IOSSystemContextMenuItemLookUp.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L381) | `C L381C3` | `n title String?` | — |
| `IOSSystemContextMenuItemLookUp.getData` | `M L387C3` | `P localizations WidgetsLocalizations` | — |
| `IOSSystemContextMenuItemLookUp.debugFillProperties` | `M L392C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IOSSystemContextMenuItemPaste.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L331) | `C L331C3` | — | — |
| `IOSSystemContextMenuItemPaste.getData` | `M L334C3` | `P localizations WidgetsLocalizations` | — |
| [`IOSSystemContextMenuItemSearchWeb.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L417) | `C L417C3` | `n title String?` | — |
| `IOSSystemContextMenuItemSearchWeb.getData` | `M L423C3` | `P localizations WidgetsLocalizations` | — |
| `IOSSystemContextMenuItemSearchWeb.debugFillProperties` | `M L430C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IOSSystemContextMenuItemSelectAll.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L354) | `C L354C3` | — | — |
| `IOSSystemContextMenuItemSelectAll.getData` | `M L357C3` | `P localizations WidgetsLocalizations` | — |
| [`IOSSystemContextMenuItemShare.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L455) | `C L455C3` | `n title String?` | — |
| `IOSSystemContextMenuItemShare.getData` | `M L461C3` | `P localizations WidgetsLocalizations` | — |
| `IOSSystemContextMenuItemShare.debugFillProperties` | `M L466C3` | `P properties DiagnosticPropertiesBuilder` | — |

## widgets · K

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`KeepAlive.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1559) | <a id="args-keepalive"></a> `C L1559C3` | `n key Key? ↑∅` · `N keepAlive bool` · `N child Widget` | — |
| `KeepAlive.applyParentData` | `M L1567C3` | `P renderObject RenderObject` | `a1569C5` |
| `KeepAlive.debugCanApplyOutOfTurn` | `M L1584C3` | — | — |
| `KeepAlive.debugFillProperties` | `M L1596C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`KeepAliveHandle.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/automatic_keep_alive.dart#L367) | `M L367C3` | — | — |
| [`KeepAliveNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/automatic_keep_alive.dart#L341) | `C L341C3` | `P handle Listenable` | — |
| [`KeyboardListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/keyboard_listener.dart#L32) | <a id="args-keyboardlistener"></a> `C L32C3` | `n key Key? ↑∅` · `N focusNode FocusNode` · `n autofocus bool =false` · `n includeSemantics bool =true` · `n onKeyEvent ValueChanged void Function(KeyEvent)? F306` · `N child Widget` | — |
| `KeyboardListener.build` | `M L65C3` | `P context BuildContext` | — |
| `KeyboardListener.debugFillProperties` | `M L79C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`KeyedSubtree.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8128) | <a id="args-keyedsubtree"></a> `C L8128C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `KeyedSubtree.wrap` | `C L8134C3` | `P child Widget` · `P childIndex int` | — |
| `KeyedSubtree.ensureUniqueKeysForList` | `Ms L8143C3` | `P items List<Widget>` · `n baseIndex int =0` | `a8154C5` |
| `KeyedSubtree.build` | `M L8158C3` | `P context BuildContext` | — |
| [`KeySet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L52) | `C L52C3` | `P key1 T` · `p key2 T?` · `p key3 T?` · `p key4 T?` | `a61C7 a68C7 a75C7 a80C5` |
| `KeySet.fromSet` | `C L86C3` | `P keys Set<T>` | `a91C33` |
| `KeySet.==` | `M L97C3` | `P other Object` | — |
