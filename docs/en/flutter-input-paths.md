English | [简体中文](../zh-CN/flutter-input-paths.md) | [한국어](../ko/flutter-input-paths.md)

# Flutter input position lookup

[All SDK checks and non-constructor failures](flutter-guards.md)

[Follow a position to its constructor conditions](flutter-predicates.md)

[Omission and null](flutter-input-defaults.md) · [Value checks](flutter-input-probes.md) · [Call signatures](flutter-arguments.md) · [SDK declarations](flutter-records.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Choose the declaring library, then search by owner, argument name and position. For an inherited member start with the [public receiver](flutter-access-paths.md). For a setter distinguish assignment from an identically named getter. The tables pair 23,623 listed positions with 571 additional member setter inputs. The 2 library setter inputs are already in the first count.

Try [`sdk26086.3`](../evidence/flutter/3.50.4/inputs/material-06.tsv), `Switch.new.onChanged`. The caller must provide this named argument and can explicitly pass null. When present, its [signature parts](../evidence/flutter/3.50.4/nested/material-06.tsv) require a positional `bool` and return `void`. Use the [field and consumer](flutter-operation-cases.md) before inferring a state change.

## Positions and type parts

Files are ordered within each library by declaration name ignoring case, then by site and ordinal. The bounds include both ends. Each callable stays in one file. A dash under the type link means there are no nested parts.

| Table | Types | First | Last | Inputs | Ctor | Nested |
| --- | --- | --- | --- | --- | --- | --- |
| [`animation`](../evidence/flutter/3.50.4/inputs/animation.tsv) | [Parts](../evidence/flutter/3.50.4/nested/animation.tsv) | `animation.AlwaysStoppedAnimation.addListener` | `animation.TweenSequenceItem.new` | 183 | 92 | 62 |
| [`cupertino-01`](../evidence/flutter/3.50.4/inputs/cupertino-01.tsv) | [Parts](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) | `cupertino.createCupertinoColorProperty` | `cupertino.CupertinoThemeData.debugFillProperties` | 1197 | 968 | 342 |
| [`cupertino-02`](../evidence/flutter/3.50.4/inputs/cupertino-02.tsv) | [Parts](../evidence/flutter/3.50.4/nested/cupertino-02.tsv) | `cupertino.CupertinoThemeData.new` | `cupertino.showCupertinoSheet` | 116 | 46 | 19 |
| [`dart-ui`](../evidence/flutter/3.50.4/inputs/dart-ui.tsv) | [Parts](../evidence/flutter/3.50.4/nested/dart-ui.tsv) | `dart:ui.AccessibilityFeatures.==` | `dart:ui.ViewFocusEvent.new` | 1074 | 393 | 121 |
| [`foundation`](../evidence/flutter/3.50.4/inputs/foundation.tsv) | [Parts](../evidence/flutter/3.50.4/nested/foundation.tsv) | `foundation.AbstractNode.adoptChild` | `foundation.WriteBuffer.putUint8List` | 498 | 239 | 135 |
| [`gestures`](../evidence/flutter/3.50.4/inputs/gestures.tsv) | [Parts](../evidence/flutter/3.50.4/nested/gestures.tsv) | `gestures.BaseTapAndDragGestureRecognizer.acceptGesture` | `gestures.VerticalMultiDragGestureRecognizer.new` | 772 | 485 | 107 |
| [`material-01`](../evidence/flutter/3.50.4/inputs/material-01.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-01.tsv) | `material.AboutDialog.adaptive` | `material.Chip.build` | 1191 | 811 | 214 |
| [`material-02`](../evidence/flutter/3.50.4/inputs/material-02.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-02.tsv) | `material.Chip.new` | `material.DropdownButton.new` | 1199 | 817 | 121 |
| [`material-03`](../evidence/flutter/3.50.4/inputs/material-03.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-03.tsv) | `material.DropdownButtonFormField.new` | `material.InputChip.build` | 1170 | 790 | 243 |
| [`material-04`](../evidence/flutter/3.50.4/inputs/material-04.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-04.tsv) | `material.InputChip.new` | `material.NavigationRail.new` | 1199 | 717 | 204 |
| [`material-05`](../evidence/flutter/3.50.4/inputs/material-05.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-05.tsv) | `material.NavigationRailDestination.new` | `material.SearchAnchor.bar` | 1173 | 651 | 271 |
| [`material-06`](../evidence/flutter/3.50.4/inputs/material-06.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-06.tsv) | `material.SearchAnchor.new` | `material.Tab.new` | 1197 | 694 | 285 |
| [`material-07`](../evidence/flutter/3.50.4/inputs/material-07.tsv) | [Parts](../evidence/flutter/3.50.4/nested/material-07.tsv) | `material.TabBar.new` | `material.ZoomPageTransitionsBuilder.new` | 1135 | 725 | 173 |
| [`painting-01`](../evidence/flutter/3.50.4/inputs/painting-01.tsv) | [Parts](../evidence/flutter/3.50.4/nested/painting-01.tsv) | `painting.Accumulator.increment` | `painting.TextPainter.computeDistanceToActualBaseline` | 1193 | 359 | 192 |
| [`painting-02`](../evidence/flutter/3.50.4/inputs/painting-02.tsv) | [Parts](../evidence/flutter/3.50.4/nested/painting-02.tsv) | `painting.TextPainter.computeMaxIntrinsicWidth` | `painting.WordBoundary.getTextBoundaryAt` | 221 | 57 | 25 |
| [`physics`](../evidence/flutter/3.50.4/inputs/physics.tsv) | — | `physics.BoundedFrictionSimulation.isDone` | `physics.Tolerance.new` | 70 | 46 | 0 |
| [`rendering-01`](../evidence/flutter/3.50.4/inputs/rendering-01.tsv) | [Parts](../evidence/flutter/3.50.4/nested/rendering-01.tsv) | `rendering.AlignmentGeometryTween.lerp` | `rendering.RenderIntrinsicHeight.new` | 1200 | 320 | 150 |
| [`rendering-02`](../evidence/flutter/3.50.4/inputs/rendering-02.tsv) | [Parts](../evidence/flutter/3.50.4/nested/rendering-02.tsv) | `rendering.RenderIntrinsicWidth.computeDryBaseline` | `rendering.SliverGridLayout.getMinChildIndexForScrollOffset` | 1200 | 319 | 143 |
| [`rendering-03`](../evidence/flutter/3.50.4/inputs/rendering-03.tsv) | [Parts](../evidence/flutter/3.50.4/nested/rendering-03.tsv) | `rendering.SliverGridRegularTileLayout.computeMaxScrollOffset` | `rendering.ViewportOffset.moveTo` | 110 | 44 | 12 |
| [`scheduler`](../evidence/flutter/3.50.4/inputs/scheduler.tsv) | [Parts](../evidence/flutter/3.50.4/nested/scheduler.tsv) | `scheduler.debugAssertAllSchedulerVarsUnset` | `scheduler.timeDilation` | 43 | 3 | 27 |
| [`semantics`](../evidence/flutter/3.50.4/inputs/semantics.tsv) | [Parts](../evidence/flutter/3.50.4/nested/semantics.tsv) | `semantics.AnnounceSemanticsEvent.new` | `semantics.TooltipSemanticsEvent.new` | 310 | 145 | 90 |
| [`services`](../evidence/flutter/3.50.4/inputs/services.tsv) | [Parts](../evidence/flutter/3.50.4/nested/services.tsv) | `services.AndroidMotionEvent.new` | `services.UndoManagerClient.handlePlatformUndo` | 742 | 258 | 110 |
| [`web`](../evidence/flutter/3.50.4/inputs/web.tsv) | [Parts](../evidence/flutter/3.50.4/nested/web.tsv) | `web.dart.Console.debug` | `web.dart.XMLHttpRequest.setRequestHeader` | 33 | 0 | 1 |
| [`widget_previews`](../evidence/flutter/3.50.4/inputs/widget_previews.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widget_previews.tsv) | `widget_previews.MultiPreviewThemeData.apply` | `widget_previews.PreviewThemeData.apply` | 19 | 14 | 19 |
| [`widgets-01`](../evidence/flutter/3.50.4/inputs/widgets-01.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widgets-01.tsv) | `widgets.AbsorbPointer.createRenderObject` | `widgets.EditableText.getEditableButtonItems` | 1153 | 713 | 254 |
| [`widgets-02`](../evidence/flutter/3.50.4/inputs/widgets-02.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widgets-02.tsv) | `widgets.EditableText.new` | `widgets.intentForMacOSSelector` | 1196 | 849 | 429 |
| [`widgets-03`](../evidence/flutter/3.50.4/inputs/widgets-03.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widgets-03.tsv) | `widgets.InteractiveViewer.builder` | `widgets.PageTransitionsBuilder.buildTransitions` | 1190 | 557 | 384 |
| [`widgets-04`](../evidence/flutter/3.50.4/inputs/widgets-04.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widgets-04.tsv) | `widgets.PageView.builder` | `widgets.ScrollNotification.debugFillDescription` | 1199 | 654 | 290 |
| [`widgets-05`](../evidence/flutter/3.50.4/inputs/widgets-05.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widgets-05.tsv) | `widgets.ScrollNotification.new` | `widgets.Text.new` | 1193 | 731 | 325 |
| [`widgets-06`](../evidence/flutter/3.50.4/inputs/widgets-06.tsv) | [Parts](../evidence/flutter/3.50.4/nested/widgets-06.tsv) | `widgets.Text.rich` | `widgets.Wrap.updateRenderObject` | 1018 | 471 | 404 |
| Σ | — | — | — | 24194 | 12968 | 5152 |

## Join columns

| Keys | How to follow them |
| --- | --- |
| `key` · `owner` · `kind` · `ordinal` · `name` | The SDK callable ID, dot, one-based position in declaration order. Keep the exact argument spelling. The ordinal identifies a declaration position even for named arguments. |
| `site` · `source` | [File position](flutter-record-fields.md) and original parameter ID if present. 12,398 of the 12,968 constructor positions have their own ID. The other 570 initialize private fields, including 539 named arguments and 31 positional arguments. Keep their public call positions. |
| `form` · `binding` · `required` | Constructor formals comprise `this` 8,333, `super` 2,500 and `other` 2,135. Keep `formal` for other calls and `write` for setters. `named` and `position` describe binding. `1` means required. |
| `type` · `outer` · `typeSource` · `bound` | Analyzer display, outer type kind, source for classes and enums, and any supplied generic bound. Use `sdk`, `x` and file references as in the [access table](flutter-access-bases.md). Other library labels stop at that library. |
| `alias` · `aliasSource` · `flags` | Retain the named alias beside the resolved type. 493 parameters report `covariant` and 179 report `deprecated`. Check the actual receiver and the importing revision. |
| `literalNull` through `targetNull` | Separate [the caller, omitted value and redirect](flutter-input-defaults.md). |
| `directChecks` · `guardRoute` · `otherChecks` | Direct parameter references in assertions, constructor dependency classification and further reachable assertion sites. A helper can check an input without naming it here. For throws and local checks that use fields, also inspect the [owner](flutter-checks.md). |
| `reach` · `fields` · `registration` · `receivers` | [Constructor evidence](flutter-field-uses.md), possible field IDs including expression dependencies, direct registration and candidate field receiver paths. Follow the [operation](flutter-decisions.md) to check whether the value is consumed. |
| `probe` | First [comparison](flutter-input-probes.md) for the declared value form. Domain constraints and valid combinations take precedence. |

The 2,162 positions with direct assertion references include 1,252 constructor inputs. A further 210 constructor inputs reach checks through direct forwarding and 56 require expression dependencies. Location lists are sets. Never interpret their printed order as execution order.
