[English](../en/flutter-dispatch.md) | 简体中文 | [한국어](../ko/flutter-dispatch.md)

# Flutter 重写与接收者检查

[对照具体查询与重写形参](flutter-implementations.md)。

[框架统计](flutter-consumers.md) · [待定使用](flutter-use-gaps.md) · [独立检查](flutter-use-scenarios.md)

[`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722)在框架匹配中没有直接入向引用。[元素](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907)调用 [`StatelessWidget.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L535)。分析器确认 `Text` 符合该接收者类型。要证实实际调用，还要证明所选帧以该控件构建了对应元素。

## 恢复继承约定

1. 逐一检查接口 `interfaceMembers` 中本地声明的项。用分析器名称查询 [`getOverridden`](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/getOverridden.html)。分开方法、取值器和设置器。合成访问器映射回原字段，在连接上保留方向。保留所有者和抽象状态。
2. 10,142 项结果中 962 项止于检查根以外。其余 9,180 项按源、目标与方向得到 9,115 个不同配对。沿相同方向传递跟踪并排除循环。父声明仅在断言中提及时没有主体依据。
3. 取值器和字段要求祖先取值器或字段有非写主体使用。设置器要求对应方向的写入。方法包括运算符和方法引用在内的全部 `B` 操作。下表每个声明只计一次。

| 方向 | 原始 | 配对 | 原采集器内本地声明出发的配对 |
| --- | --- | --- | --- |
| `METHOD` | 7431 | 6708 | 3594 |
| `GETTER` | 2695 | 2393 | 960 |
| `SETTER` | 16 | 14 | 9 |

原声明距依据一步标作 `direct`，仅更远处有依据标作 `indirect`，范围内有祖先但无此种依据标作 `no-hit`，所选方向无已索引祖先标作 `none`。标记独立于声明自身的主体引用。下表优先 `B`，其他列仅划分无 `B` 的声明。字段行含枚举值。取值器与设置器行含库声明。

| 分组 | 声明 | B | `direct` | `indirect` | `no-hit` | `none` |
| --- | --- | --- | --- | --- | --- | --- |
| `METHOD` | 7101 | 3142 | 2777 | 154 | 160 | 868 |
| `GETTER` | 3009 | 1797 | 451 | 11 | 38 | 712 |
| `SETTER` | 573 | 509 | 6 | 0 | 0 | 58 |
| `FIELD` | 19406 | 8858 | 25 | 2 | 0 | 10521 |
| Σ | 30089 | 14306 | 3259 | 167 | 198 | 12159 |

无 `B` 的声明中 3,426 个有祖先依据。最短路径一步 3,259 个，两步 154 个，三步 13 个。其中 17 个为抽象方法。计数可包含仅调用基类的方法。此处名称匹配无法判断运行情况。

## 逐位置检查接收者

将 1,039 个祖先目标与 6,417 个不同使用记录同候选声明组合。对 110,963 个组合依次执行下表检查。仅 [`isSubtypeOf`](https://pub.dev/documentation/analyzer/latest/dart_element_type_system/TypeSystem/isSubtypeOf.html) 为真的组合标为 `fits`。分析器将候选所属类型的 [`thisType`](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/thisType.html) 与显式接收者的静态类型比较。真值仍不能确认实例化、分支、实际运行类型或方法引用是否被调用。

采用方法或属性的实际接收者、标识符前缀或运算符的左侧及一元操作数。赋值检查左侧目标，含索引访问。排除显式 `super` 虚调用候选。本检查的封闭类型为参数也递归封闭的分析器 `InterfaceType`。其他类型待定。否定结果排除该处所测的所属类型。加入其他接口的应用子类需重查。

| ID | 检查 | METHOD | GETTER | SETTER | FIELD | Σ |
| --- | --- | --- | --- | --- | --- | --- |
| `super` | 显式基类访问 | 97763 | 65 | 18 | 0 | 97846 |
| `implicitOrOther` | 按此规则未取得显式接收者 | 1447 | 440 | 0 | 33 | 1920 |
| `abstractOrMixin` | 非具体非封闭类且非枚举的所属项 | 1884 | 102 | 0 | 1 | 1987 |
| `genericOwner` | 所属类型仍未封闭 | 906 | 521 | 0 | 12 | 1439 |
| `unknownReceiver` | 接收者类型缺失或未封闭 | 246 | 20 | 12 | 0 | 278 |
| `fits` | 子类型检查为真 | 5360 | 1504 | 18 | 46 | 6928 |
| `different` | 子类型检查为假 | 307 | 109 | 147 | 2 | 565 |

每个声明优先归入有兼容配对组，否则若有未定配对则归入待查。最后一组仅有显式基类访问。没有声明仅有不匹配或仅有基类访问与不匹配的组合。

| 分组 | Σ | `fits` | 待查 | `super` |
| --- | --- | --- | --- | --- |
| `METHOD` | 2931 | 1927 | 970 | 34 |
| `GETTER` | 462 | 363 | 96 | 3 |
| `SETTER` | 6 | 4 | 2 | 0 |
| `FIELD` | 27 | 9 | 18 | 0 |
| Σ | 3426 | 2303 | 1086 | 37 |

## 按方法的重点核对

| 名称 | Σ | `fits` | 待查 | `super` |
| --- | --- | --- | --- | --- |
| `createState` | 217 | 183 | 34 | 0 |
| `build` | 183 | 169 | 14 | 0 |
| `performLayout` | 51 | 0 | 51 | 0 |
| `paint` | 91 | 35 | 56 | 0 |
| `describeSemanticsConfiguration` | 17 | 13 | 4 | 0 |
| `handleEvent` | 14 | 6 | 8 | 0 |
| `didUpdateWidget` | 17 | 13 | 4 | 0 |
| `dispose` | 57 | 44 | 12 | 1 |
| `debugFillProperties` | 373 | 358 | 15 | 0 |

以上是前述范围内的选定名称。下表链接代表路径及其对应祖先位置的访问类别。检查状态变化前，跟踪解析的目标、接收者与设置器方向。

| 候选 | 祖先 | 引用点 | 访问 | 结果 |
| --- | --- | --- | --- | --- |
| [`widgets.Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722) | [`widgets.StatelessWidget.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L535) | [`widgets.StatelessElement.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907) | `invoke` | `fits` |
| [`material.Checkbox.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L409) | [`widgets.StatefulWidget.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L783) | [`widgets.StatefulElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5920) | `invoke` | `fits` |
| [`widgets.Padding.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2343) | [`widgets.RenderObjectWidget.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1921) | [`widgets.RenderObjectElement._performRebuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6861) | `invoke` | `fits` |
| [`dart:ui.ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5384) | [`dart:ui.Shader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4854) | [`dart:ui.ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386) | `invoke` | `super` |
| [`cupertino.CupertinoPageRoute.title`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L328) | [`cupertino.CupertinoRouteTransitionMixin.title`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L100) | [`cupertino._NavigationBarStaticComponents._derivedTitle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L1979) | `read` | `genericOwner` |
| [`material.MaterialPointArcTween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L161) | [`animation.Tween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L285) | [`cupertino._CupertinoButtonState._setTween`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360) | `write` | `different` |
| [`widgets.PageRouteBuilder.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L143) | [`widgets.ModalRoute.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1765) | [`widgets.ModalRoute.buildModalBarrier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | `read` | `implicitOrOther` |
| [`rendering.RenderAnimatedSize.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L244) | [`rendering.RenderObject.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2996) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `invoke` | `implicitOrOther` |
| [`material.UnderlineInputBorder.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L235) | [`material.InputBorder.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L65) | [`material._InputBorderPainter.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L155) | `invoke` | `fits` |
| [`rendering.RenderCustomPaint.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L663) | [`rendering.RenderObject.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3818) | [`rendering._SemanticsConfigurationProvider.original`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5396) | `invoke` | `fits` |
| [`painting.TextSpan.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L271) | [`gestures.HitTestTarget.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L45) | [`gestures.GestureBinding.dispatchEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L508) | `invoke` | `fits` |

[透明度补间](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L324)是 `Tween<double>`。其[写入终值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360)在这一接收者上无法选择 [`Tween<Offset>` 实现](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L34)。[`ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386)显式调用基类。即使另一处有兼容接收者，后续检查仍须保留这些被排除的组合。
## 复查省略接收者的调用

首轮 51 个布局重写均未确定。[布局](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2929)与[无尺寸变更布局](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777)均省略接收者。对所属接口已知且绑定非静态方法的省略接收者、非级联调用检查 [`this`](https://dart.dev/language/classes)。需确认没有[显式目标](https://pub.dev/documentation/analyzer/latest/dart_ast_ast/MethodInvocation-class.html)。沿用原封闭类型与所有者条件。其他隐式访问继续保留待查。

接收者未解析的 1,920 个配对中，复查 679 个声明在 477 处的 1,287 对。618 对相符，249 对所属类型不符。209 对因抽象或混入所属项、66 对因所属类型未封闭、145 对因其他接收者类型待查。显式检查结果均未变化。

| 分组 | Σ | 显式匹配 | 新增隐式匹配 | 待查 | 有不匹配 | `super` |
| --- | --- | --- | --- | --- | --- | --- |
| `createState` | 217 | 183 | 0 | 34 | 0 | 0 |
| `build` | 183 | 169 | 2 | 12 | 0 | 0 |
| `performLayout` | 51 | 0 | 46 | 5 | 0 | 0 |
| `paint` | 91 | 35 | 47 | 9 | 0 | 0 |
| `describeSemanticsConfiguration` | 17 | 13 | 0 | 4 | 0 | 0 |
| `handleEvent` | 14 | 6 | 0 | 8 | 0 | 0 |
| `didUpdateWidget` | 17 | 13 | 0 | 4 | 0 | 0 |
| `dispose` | 57 | 44 | 1 | 11 | 0 | 1 |
| `debugFillProperties` | 373 | 358 | 0 | 15 | 0 | 0 |
| 所有名称 | 3426 | 2303 | 315 | 767 | 4 | 37 |

末两列没有匹配或未决位置。一列至少有一次类型不匹配，另一列仅含显式基类调用。新布局匹配包括 [`RenderAnimatedSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L245)。保留以下待查的布局所属项及接收者阴性示例供复查。

| 分组 | 候选 | 示例位置 | 接收者 |
| --- | --- | --- | --- |
| `different` | [`cupertino.CupertinoDynamicColor.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1090) | [`foundation.DiagnosticableTree.toStringShallow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3380) | `DiagnosticableTree` |
| `different` | [`foundation.FlutterErrorDetails.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L735) | [`foundation.DiagnosticableTree.toStringShallow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3380) | `DiagnosticableTree` |
| `open` | [`rendering.RenderBox.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L2880) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverScrollingPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L385) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverPinnedPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L419) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverFloatingPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L649) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `different` | [`widgets.FixedExtentMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L344) | [`widgets.ScrollPosition._isMetricsChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L632) | `ScrollPosition` |
| `different` | [`widgets.PageMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L301) | [`widgets.ScrollPosition._isMetricsChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L632) | `ScrollPosition` |
| `open` | [`widgets.RenderTwoDimensionalViewport.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1324) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
