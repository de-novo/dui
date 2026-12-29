[English](../en/flutter-input-paths.md) | 简体中文 | [한국어](../ko/flutter-input-paths.md)

# Flutter 输入位置查询

[SDK 全部检查及构造函数外的失败](flutter-guards.md)

[从输入位置跟踪构造条件](flutter-predicates.md)

[省略与空值](flutter-input-defaults.md) · [取值核查](flutter-input-probes.md) · [调用签名](flutter-arguments.md) · [SDK 声明](flutter-records.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

先选声明库，再按所有者、形参名和位置查询。继承成员从[公开接收者](flutter-access-paths.md)查起。区分设值器赋值和同名取值器。表含清单中 23,623 个位置及另外 571 个成员设值器输入。库级设值器的 2 个输入已包含在前者。

查 [`sdk26086.3`](../evidence/flutter/3.50.4/inputs/material-06.tsv) 即 `Switch.new.onChanged`。调用者必须提供此命名参数，可显式传空值。回调[签名分项](../evidence/flutter/3.50.4/nested/material-06.tsv)要求位置参数 `bool`，返回 `void`。推断状态变化前先查[字段及消费方](flutter-operation-cases.md)。

## 输入位置及类型分项

各库按忽略大小写的声明名、源码位置及参数序号排序。范围包含两端。每个可调用项集中在一个文件。类型链接为横线时无嵌套项。

| 表 | 类型 | 起始 | 结束 | 输入 | 构造 | 嵌套 |
| --- | --- | --- | --- | --- | --- | --- |
| [`animation`](../evidence/flutter/3.50.4/inputs/animation.tsv) | [分项](../evidence/flutter/3.50.4/nested/animation.tsv) | `animation.AlwaysStoppedAnimation.addListener` | `animation.TweenSequenceItem.new` | 183 | 92 | 62 |
| [`cupertino-01`](../evidence/flutter/3.50.4/inputs/cupertino-01.tsv) | [分项](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) | `cupertino.createCupertinoColorProperty` | `cupertino.CupertinoThemeData.debugFillProperties` | 1197 | 968 | 342 |
| [`cupertino-02`](../evidence/flutter/3.50.4/inputs/cupertino-02.tsv) | [分项](../evidence/flutter/3.50.4/nested/cupertino-02.tsv) | `cupertino.CupertinoThemeData.new` | `cupertino.showCupertinoSheet` | 116 | 46 | 19 |
| [`dart-ui`](../evidence/flutter/3.50.4/inputs/dart-ui.tsv) | [分项](../evidence/flutter/3.50.4/nested/dart-ui.tsv) | `dart:ui.AccessibilityFeatures.==` | `dart:ui.ViewFocusEvent.new` | 1074 | 393 | 121 |
| [`foundation`](../evidence/flutter/3.50.4/inputs/foundation.tsv) | [分项](../evidence/flutter/3.50.4/nested/foundation.tsv) | `foundation.AbstractNode.adoptChild` | `foundation.WriteBuffer.putUint8List` | 498 | 239 | 135 |
| [`gestures`](../evidence/flutter/3.50.4/inputs/gestures.tsv) | [分项](../evidence/flutter/3.50.4/nested/gestures.tsv) | `gestures.BaseTapAndDragGestureRecognizer.acceptGesture` | `gestures.VerticalMultiDragGestureRecognizer.new` | 772 | 485 | 107 |
| [`material-01`](../evidence/flutter/3.50.4/inputs/material-01.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-01.tsv) | `material.AboutDialog.adaptive` | `material.Chip.build` | 1191 | 811 | 214 |
| [`material-02`](../evidence/flutter/3.50.4/inputs/material-02.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-02.tsv) | `material.Chip.new` | `material.DropdownButton.new` | 1199 | 817 | 121 |
| [`material-03`](../evidence/flutter/3.50.4/inputs/material-03.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-03.tsv) | `material.DropdownButtonFormField.new` | `material.InputChip.build` | 1170 | 790 | 243 |
| [`material-04`](../evidence/flutter/3.50.4/inputs/material-04.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-04.tsv) | `material.InputChip.new` | `material.NavigationRail.new` | 1199 | 717 | 204 |
| [`material-05`](../evidence/flutter/3.50.4/inputs/material-05.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-05.tsv) | `material.NavigationRailDestination.new` | `material.SearchAnchor.bar` | 1173 | 651 | 271 |
| [`material-06`](../evidence/flutter/3.50.4/inputs/material-06.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-06.tsv) | `material.SearchAnchor.new` | `material.Tab.new` | 1197 | 694 | 285 |
| [`material-07`](../evidence/flutter/3.50.4/inputs/material-07.tsv) | [分项](../evidence/flutter/3.50.4/nested/material-07.tsv) | `material.TabBar.new` | `material.ZoomPageTransitionsBuilder.new` | 1135 | 725 | 173 |
| [`painting-01`](../evidence/flutter/3.50.4/inputs/painting-01.tsv) | [分项](../evidence/flutter/3.50.4/nested/painting-01.tsv) | `painting.Accumulator.increment` | `painting.TextPainter.computeDistanceToActualBaseline` | 1193 | 359 | 192 |
| [`painting-02`](../evidence/flutter/3.50.4/inputs/painting-02.tsv) | [分项](../evidence/flutter/3.50.4/nested/painting-02.tsv) | `painting.TextPainter.computeMaxIntrinsicWidth` | `painting.WordBoundary.getTextBoundaryAt` | 221 | 57 | 25 |
| [`physics`](../evidence/flutter/3.50.4/inputs/physics.tsv) | — | `physics.BoundedFrictionSimulation.isDone` | `physics.Tolerance.new` | 70 | 46 | 0 |
| [`rendering-01`](../evidence/flutter/3.50.4/inputs/rendering-01.tsv) | [分项](../evidence/flutter/3.50.4/nested/rendering-01.tsv) | `rendering.AlignmentGeometryTween.lerp` | `rendering.RenderIntrinsicHeight.new` | 1200 | 320 | 150 |
| [`rendering-02`](../evidence/flutter/3.50.4/inputs/rendering-02.tsv) | [分项](../evidence/flutter/3.50.4/nested/rendering-02.tsv) | `rendering.RenderIntrinsicWidth.computeDryBaseline` | `rendering.SliverGridLayout.getMinChildIndexForScrollOffset` | 1200 | 319 | 143 |
| [`rendering-03`](../evidence/flutter/3.50.4/inputs/rendering-03.tsv) | [分项](../evidence/flutter/3.50.4/nested/rendering-03.tsv) | `rendering.SliverGridRegularTileLayout.computeMaxScrollOffset` | `rendering.ViewportOffset.moveTo` | 110 | 44 | 12 |
| [`scheduler`](../evidence/flutter/3.50.4/inputs/scheduler.tsv) | [分项](../evidence/flutter/3.50.4/nested/scheduler.tsv) | `scheduler.debugAssertAllSchedulerVarsUnset` | `scheduler.timeDilation` | 43 | 3 | 27 |
| [`semantics`](../evidence/flutter/3.50.4/inputs/semantics.tsv) | [分项](../evidence/flutter/3.50.4/nested/semantics.tsv) | `semantics.AnnounceSemanticsEvent.new` | `semantics.TooltipSemanticsEvent.new` | 310 | 145 | 90 |
| [`services`](../evidence/flutter/3.50.4/inputs/services.tsv) | [分项](../evidence/flutter/3.50.4/nested/services.tsv) | `services.AndroidMotionEvent.new` | `services.UndoManagerClient.handlePlatformUndo` | 742 | 258 | 110 |
| [`web`](../evidence/flutter/3.50.4/inputs/web.tsv) | [分项](../evidence/flutter/3.50.4/nested/web.tsv) | `web.dart.Console.debug` | `web.dart.XMLHttpRequest.setRequestHeader` | 33 | 0 | 1 |
| [`widget_previews`](../evidence/flutter/3.50.4/inputs/widget_previews.tsv) | [分项](../evidence/flutter/3.50.4/nested/widget_previews.tsv) | `widget_previews.MultiPreviewThemeData.apply` | `widget_previews.PreviewThemeData.apply` | 19 | 14 | 19 |
| [`widgets-01`](../evidence/flutter/3.50.4/inputs/widgets-01.tsv) | [分项](../evidence/flutter/3.50.4/nested/widgets-01.tsv) | `widgets.AbsorbPointer.createRenderObject` | `widgets.EditableText.getEditableButtonItems` | 1153 | 713 | 254 |
| [`widgets-02`](../evidence/flutter/3.50.4/inputs/widgets-02.tsv) | [分项](../evidence/flutter/3.50.4/nested/widgets-02.tsv) | `widgets.EditableText.new` | `widgets.intentForMacOSSelector` | 1196 | 849 | 429 |
| [`widgets-03`](../evidence/flutter/3.50.4/inputs/widgets-03.tsv) | [分项](../evidence/flutter/3.50.4/nested/widgets-03.tsv) | `widgets.InteractiveViewer.builder` | `widgets.PageTransitionsBuilder.buildTransitions` | 1190 | 557 | 384 |
| [`widgets-04`](../evidence/flutter/3.50.4/inputs/widgets-04.tsv) | [分项](../evidence/flutter/3.50.4/nested/widgets-04.tsv) | `widgets.PageView.builder` | `widgets.ScrollNotification.debugFillDescription` | 1199 | 654 | 290 |
| [`widgets-05`](../evidence/flutter/3.50.4/inputs/widgets-05.tsv) | [分项](../evidence/flutter/3.50.4/nested/widgets-05.tsv) | `widgets.ScrollNotification.new` | `widgets.Text.new` | 1193 | 731 | 325 |
| [`widgets-06`](../evidence/flutter/3.50.4/inputs/widgets-06.tsv) | [分项](../evidence/flutter/3.50.4/nested/widgets-06.tsv) | `widgets.Text.rich` | `widgets.Wrap.updateRenderObject` | 1018 | 471 | 404 |
| Σ | — | — | — | 24194 | 12968 | 5152 |

## 关联字段

| 键 | 核查方法 |
| --- | --- |
| `key` · `owner` · `kind` · `ordinal` · `name` | SDK 可调用项 ID、点及声明顺序中从一开始的序号。保留参数写法。命名参数也按序号标识声明位置。 |
| `site` · `source` | [文件位置](flutter-record-fields.md)及已有原形参 ID。12,968 个构造位置中 12,398 个有独立 ID。其余 570 个初始化私有字段，含 539 个命名参数和 31 个位置参数。保留公开调用位置。 |
| `form` · `binding` · `required` | 构造形参包含 `this` 8,333 个、`super` 2,500 个及 `other` 2,135 个。其他调用用 `formal`，设值器用 `write`。`named` 与 `position` 描述绑定方式。`1` 表示必填。 |
| `type` · `outer` · `typeSource` · `bound` | 分析器显示、外层类型种类、类与枚举来源及已有泛型上界。`sdk`、`x` 与文件引用同[访问表](flutter-access-bases.md)。其他库标签止于对应库。 |
| `alias` · `aliasSource` · `flags` | 解析类型旁保留别名。493 个形参标有 `covariant`，179 个标有 `deprecated`。核查实际接收者与导入版本。 |
| `literalNull` 至 `targetNull` | 区分[调用方、省略值与重定向](flutter-input-defaults.md)。 |
| `directChecks` · `guardRoute` · `otherChecks` | 断言中形参直接引用、构造依赖分类和额外可达断言位置。辅助函数也可能在此未提及形参时检查它。抛出及涉及字段的局部检查另查[所有者](flutter-checks.md)。 |
| `reach` · `fields` · `registration` · `receivers` | [构造证据](flutter-field-uses.md)、含表达式依赖的候选字段 ID、直接登记及候选字段接收者路径。沿[操作](flutter-decisions.md)核查是否消费该值。 |
| `probe` | 声明值形式的首项[对照](flutter-input-probes.md)。优先满足取值约束和合法组合。 |

2,162 个直接断言引用位置中有 1,252 个构造输入。另有 210 个构造输入经直接转发到达检查，56 个需追踪表达式依赖。位置列表为集合，不能据显示顺序推断执行顺序。
