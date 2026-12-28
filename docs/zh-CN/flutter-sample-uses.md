[English](../en/flutter-sample-uses.md) | 简体中文 | [한국어](../ko/flutter-sample-uses.md)

# Flutter 官方示例和测试的输入使用

[框架引用](flutter-consumers.md) · [场景](flutter-use-scenarios.md) · [宿主证据](flutter-host-evidence.md)

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · [示例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/pubspec.yaml) · [测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/flutter_test_config.dart) · [工具链](flutter-consumers.md)

两组源码检查独立于框架引用统计，采用相同分析器与快照。可发现库外使用方，无法独立验证行为或衡量产品支持。未运行示例、测试或应用构建。

## 源码控制

1. 选择固定提交中 `packages/flutter/examples/api/lib` 和 `packages/flutter/test` 下的全部 Dart 单元，与归档按字节核对。保留相对路径、包边界及[引用的图层示例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/examples/layers/rendering/custom_coordinate_systems.dart#L1)。使用 695 个框架单元、原嵌入器映射、官方 SDK 辅助库及按工作区锁文件核对的依赖源码。生成数据保留在本地。
2. 排除有错误的单元并报告其他诊断。将测试移出所属包并缺少相对路径示例时出现 2 个错误和 2,481 个警告。恢复原路径后两类诊断消失，未配置抑制规则。下表仅限所选单元。[单独的引擎诊断](flutter-declarations.md)仍保留。
3. 沿用目标标识与操作规则。外部使用取形参的 `S` 或其他声明的 `B`。仅声明提及或断言不标记。即使跳过测试也统计闭包与辅助代码。两个标记分别保留。

| 观察 | 示例 | 测试 |
| --- | --- | --- |
| Dart | 581 | 998 |
| 错误 / 警告 | 0 / 0 | 0 / 0 |
| `deprecated_member_use` | 553 | 1022 |
| `todo` | 11 | 63 |
| 全部引用记录 | 57659 | 725371 |
| 匹配原采集器引用 | 55216 | 695275 |
| 其他索引引用 | 2407 | 29473 |
| 隐式构造器 | 16 | 499 |
| 种类冲突 | 20 | 112 |
| 索引外 | 0 | 12 |
| 匹配原采集器标识 | 4706 | 19044 |
| 外部使用标记 | 3874 | 16940 |
| 其中形参 | 1977 | 7723 |
| 其中其他声明 | 1897 | 9217 |
| 实例创建的构造器种类，含简写 | 665 | 1595 |

示例有 581 个无接收者的 `runApp` 位置，解析至[框架入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1832)。库弃用诊断含 Material 495 和 Cupertino 58 处。将这些示例归于内置 SDK。[独立包分析](flutter-package-deltas.md)有专属标识。测试源码含无接收者的 `testWidgets` 14,081 处、`test` 2,836 处和 `expect` 77,492 处。计数按语法位置。循环可注册多个测试，条件也可跳过测试。

## 库内无匹配的情况

只取[框架统计](flutter-consumers.md)中的 `N`。各行按不同标识划分。同一声明的两处外部位置仍只计一次。已传入的参数也可能未到达字段。

| 分组 | N | 仅示例 | 两者 | 仅测试 | 均无 |
| --- | --- | --- | --- | --- | --- |
| `alias` | 3383 | 67 | 499 | 1405 | 1412 |
| `container` | 520 | 33 | 230 | 186 | 71 |
| `style` | 18 | 0 | 0 | 9 | 9 |
| `unclassified` | 6867 | 32 | 184 | 1774 | 4877 |
| `value` | 10380 | 151 | 73 | 198 | 9958 |
| Σ | 21168 | 283 | 986 | 3572 | 16327 |

## 按形式的外部证据

`E` 与 `T` 统计示例和测试中的外部标记。`E+` 与 `T+` 仅取框架内无对应主体操作或传参者。这一子集仍可有断言等其他引用。末两列为与 `N` 的交集。

| 分组 | 声明 | E | T | E+ | T+ | E ∩ N | T ∩ N |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `dart-alias` | 346 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dart-class` | 2359 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dart-constructor` | 2132 | 692 | 1682 | 264 | 427 | 263 | 416 |
| `dart-enum-value` | 910 | 162 | 700 | 6 | 48 | 5 | 30 |
| `dart-field` | 18496 | 528 | 2827 | 227 | 302 | 224 | 283 |
| `dart-function` | 133 | 24 | 89 | 10 | 42 | 9 | 28 |
| `dart-getter` | 2988 | 159 | 1262 | 15 | 364 | 14 | 350 |
| `dart-library-getter` | 21 | 3 | 5 | 0 | 0 | 0 | 0 |
| `dart-library-setter` | 2 | 1 | 2 | 0 | 1 | 0 | 0 |
| `dart-method` | 7101 | 306 | 2320 | 57 | 820 | 53 | 799 |
| `dart-parameter` | 12398 | 1977 | 7723 | 936 | 3471 | 699 | 2613 |
| `dart-setter` | 571 | 13 | 226 | 1 | 30 | 1 | 30 |
| `dart-variable` | 207 | 9 | 104 | 2 | 29 | 1 | 9 |
| Σ | 47664 | 3874 | 16940 | 1518 | 5534 | 1269 | 4558 |

## 已存明细的外部读取

从参数可达字段集中均无主体读取的 [122 个字段](flutter-field-review.md)中，示例读取 5 个，测试读取 37 个。三个字段两者均有。下表链接各自首次读取。测试从控件读取值可能只检查了构造。

| 字段 | 示例 | 测试 |
| --- | --- | --- |
| [`foundation.Summary.text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L117) | — | [21](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L21) |
| [`foundation.Category.sections`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L50) | — | [12](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L12) |
| [`foundation.DocumentationIcon.url`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L80) | — | [16](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L16) |
| [`foundation.DiagnosticsBlock.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3535) | — | [369](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/assertions_test.dart#L369) |
| [`gestures.ScaleStartDetails.kind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L144) | — | [1841](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/scale_test.dart#L1841) |
| [`gestures.TapMoveDetails.delta`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L128) | — | [1121](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/tap_test.dart#L1121) |
| [`material.Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L350) | — | [1173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173) |
| [`material.ControlsDetails.onStepContinue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L87) | [35](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35) | [320](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L320) |
| [`material.ControlsDetails.onStepCancel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L92) | [39](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L39) | [324](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L324) |
| [`rendering.RenderSliverPinnedPersistentHeader.showOnScreenConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L417) | — | [137](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/sliver_persistent_header_test.dart#L137) |
| [`services.AssetMetadata.main`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L163) | — | [66](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/asset_manifest_test.dart#L66) |
| [`services.RawKeyEventDataAndroid.repeatCount`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_android.dart#L151) | — | [1386](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/raw_keyboard_test.dart#L1386) |
| [`widgets.DismissUpdateDetails.direction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L241) | — | [56](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L56) |
| [`widgets.DismissUpdateDetails.reached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L244) | — | [57](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L57) |
| [`widgets.DismissUpdateDetails.previousReached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L250) | — | [58](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L58) |
| [`widgets.DismissUpdateDetails.progress`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L259) | — | [59](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L59) |
| [`widgets.DraggableDetails.wasAccepted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L589) | — | [1723](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1723) |
| [`widgets.DraggableDetails.velocity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L593) | — | [1724](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1724) |
| [`widgets.DraggableDetails.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L597) | — | [1726](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1726) |
| [`widgets.DragTargetDetails.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L606) | [80](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/drag_target/draggable.0.dart#L80) | [117](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L117) |
| [`widgets.DragTargetDetails.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L610) | — | [83](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L83) |
| [`widgets.PageRouteBuilder.maintainState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L149) | — | [52](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/test_page_tester_test.dart#L52) |
| [`widgets.RouteBarrierDetails.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2872) | — | [2874](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2874) |
| [`widgets.RouteBarrierDetails.barrierLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2878) | — | [2876](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2876) |
| [`widgets.RouteBarrierDetails.barrierDismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2883) | — | [2875](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2875) |
| [`widgets.EditableTextTapUpOutsideIntent.focusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L434) | [92](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L92) | — |
| [`widgets.EditableTextTapUpOutsideIntent.pointerUpEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L437) | [85](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L85) | — |
| [`widgets.TwoDimensionalScrollView.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L150) | — | [114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L114) |
| [`widgets.TwoDimensionalScrollView.delegate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L83) | — | [111](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L111) |
| [`widgets.TwoDimensionalScrollView.cacheExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L90) | — | [112](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L112) |
| [`widgets.TwoDimensionalScrollView.cacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L97) | — | [113](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L113) |
| [`widgets.TwoDimensionalViewport.verticalOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L181) | — | [152](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L152) |
| [`widgets.TwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L192) | — | [153](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L153) |
| [`widgets.TwoDimensionalViewport.horizontalOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L203) | — | [150](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L150) |
| [`widgets.TwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L214) | — | [151](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L151) |
| [`widgets.TwoDimensionalViewport.mainAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L222) | — | [154](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L154) |
| [`widgets.TwoDimensionalViewport.cacheExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L229) | — | [1016](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_scroll_view_test.dart#L1016) |
| [`widgets.TwoDimensionalViewport.cacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L236) | — | [1017](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_scroll_view_test.dart#L1017) |
| [`widgets.TwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L242) | — | [159](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L159) |

控件示例将两个回调连接至[不同按钮](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35)。[拖动示例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/drag_target/draggable.0.dart#L80)读取传来的数据。[外部点按示例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L92)使用焦点节点。分查传递、结果状态和帧。[边距测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1169)的局部变量是 `Stepper`。[期望检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173)只比较字段，无法确定[内容几何](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L797)。
