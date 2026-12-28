English | [简体中文](../zh-CN/flutter-args-gestures.md) | [한국어](../ko/flutter-args-gestures.md)

# Flutter arguments · `gestures`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## gestures · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`BaseTapAndDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L752) | `C L752C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` · `n eagerVictoryOnDrag bool =true` | — |
| `BaseTapAndDragGestureRecognizer.isPointerAllowed` | `M L939C3` | `P event PointerEvent` | — |
| `BaseTapAndDragGestureRecognizer.addAllowedPointer` | `M L964C3` | `P event PointerDownEvent` | — |
| `BaseTapAndDragGestureRecognizer.handleNonAllowedPointer` | `M L978C3` | `P event PointerDownEvent` | — |
| `BaseTapAndDragGestureRecognizer.acceptGesture` | `M L988C3` | `P pointer int` | `a996C5 a1010C7 a1011C7 a1018C7 a1019C7` |
| `BaseTapAndDragGestureRecognizer.didStopTrackingLastPointer` | `M L1029C3` | `P pointer int` | — |
| `BaseTapAndDragGestureRecognizer.handleEvent` | `M L1074C3` | `P event PointerEvent` | — |
| `BaseTapAndDragGestureRecognizer.rejectGesture` | `M L1130C3` | `P pointer int` | — |
| `BaseTapAndDragGestureRecognizer.dispose` | `M L1143C3` | — | — |
| [`BaseTapGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L203) | `C L203C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` · `n preAcceptSlopTolerance double? ↑=_unsetTouchSlop→-1.0` · `n postAcceptSlopTolerance double? ↑=_unsetTouchSlop→-1.0` | — |
| `BaseTapGestureRecognizer.handleTapDown` | `Map L220C3` | `N down PointerDownEvent` | — |
| `BaseTapGestureRecognizer.handleTapUp` | `Map L233C3` | `N down PointerDownEvent` · `N up PointerUpEvent` | — |
| `BaseTapGestureRecognizer.handleTapMove` | `Mp L246C3` | `N move PointerMoveEvent` | — |
| `BaseTapGestureRecognizer.handleTapCancel` | `Map L255C3` | `N down PointerDownEvent` · `n cancel PointerCancelEvent? ?` · `N reason String` | — |
| `BaseTapGestureRecognizer.addAllowedPointer` | `M L275C3` | `P event PointerDownEvent` | `a281C9 a285C7` |
| `BaseTapGestureRecognizer.startTrackingPointer` | `Mp L301C3` | `P pointer int` · `p transform Matrix4?` | `a306C5` |
| `BaseTapGestureRecognizer.handlePrimaryPointer` | `M L310C3` | `P event PointerEvent` | — |
| `BaseTapGestureRecognizer.resolve` | `M L329C3` | `P disposition GestureDisposition` | `a335C7` |
| `BaseTapGestureRecognizer.didExceedDeadline` | `M L342C3` | — | — |
| `BaseTapGestureRecognizer.acceptGesture` | `M L347C3` | `P pointer int` | — |
| `BaseTapGestureRecognizer.rejectGesture` | `M L357C3` | `P pointer int` | `a362C7` |
| `BaseTapGestureRecognizer.debugFillProperties` | `M L406C3` | `P properties DiagnosticPropertiesBuilder` | — |

## gestures · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`computeHitSlop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2549) | `T L2549C1` | `P kind PointerDeviceKind` · `P settings DeviceGestureSettings?` | — |
| [`computePanSlop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2563) | `T L2563C1` | `P kind PointerDeviceKind` · `P settings DeviceGestureSettings?` | — |
| [`computeScaleSlop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2577) | `T L2577C1` | `P kind PointerDeviceKind` | — |

## gestures · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugAssertAllGesturesVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/debug.dart#L70) | `T L70C1` | `P reason String` | `a+78C3 t!+83C7` |
| [`DelayedMultiDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L575) | `C L575C3` | `n delay Duration =kLongPressTimeout` · `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034 ↑∅` | — |
| `DelayedMultiDragGestureRecognizer.createNewPointerState` | `M L594C3` | `P event PointerDownEvent` | — |
| [`DeviceGestureSettings.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/gesture_settings.dart#L24) | `C L24C3` | `n touchSlop double?` | — |
| `DeviceGestureSettings.fromView` | `F L28C3` | `P view FlutterView` | — |
| `DeviceGestureSettings.==` | `M L46C3` | `P other Object` | — |
| `DeviceGestureSettings.toString` | `M L54C3` | — | — |
| [`DoubleTapGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L123) | `C L123C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 =fn DoubleTapGestureRecognizer._defaultButtonAcceptBehavior` | — |
| `DoubleTapGestureRecognizer.isPointerAllowed` | `M L206C3` | `P event PointerDownEvent` | — |
| `DoubleTapGestureRecognizer.addAllowedPointer` | `M L222C3` | `P event PointerDownEvent` | — |
| `DoubleTapGestureRecognizer.acceptGesture` | `M L274C3` | `P pointer int` | — |
| `DoubleTapGestureRecognizer.rejectGesture` | `M L277C3` | `P pointer int` | — |
| `DoubleTapGestureRecognizer.dispose` | `M L306C3` | — | — |
| [`Drag.update`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag.dart#L22) | `M L22C3` | `P details DragUpdateDetails` | — |
| `Drag.end` | `M L25C3` | `P details DragEndDetails` | — |
| `Drag.cancel` | `M L31C3` | — | — |
| [`DragDownDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L26) | `C L26C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` | — |
| `DragDownDetails.debugFillProperties` | `M L38C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DragEndDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L206) | `C L206C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n velocity Velocity =Velocity.zero` · `n primaryVelocity double?` | `a216C8` |
| `DragEndDetails.debugFillProperties` | `M L248C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L82) | `C L82C3` | `n debugOwner Object? ↑∅` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n multitouchDragStrategy MultitouchDragStrategy =MultitouchDragStrategy.latestPointer` · `n velocityTrackerBuilder GestureVelocityTrackerBuilder VelocityTracker Function(PointerEvent) F239 =fn DragGestureRecognizer._defaultBuilder` · `n onlyAcceptDragOnThreshold bool =false` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 =fn DragGestureRecognizer._defaultButtonAcceptBehavior` | — |
| `DragGestureRecognizer.isFlingGesture` | `Ma L333C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `DragGestureRecognizer.considerFling` | `Ma L340C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `DragGestureRecognizer.hasSufficientGlobalDistanceToAccept` | `Ma L371C3` | `P pointerDeviceKind PointerDeviceKind` · `P deviceTouchSlop double?` | — |
| `DragGestureRecognizer.isPointerAllowed` | `M L393C3` | `P event PointerEvent` | — |
| `DragGestureRecognizer.addAllowedPointer` | `M L431C3` | `P event PointerDownEvent` | — |
| `DragGestureRecognizer.addAllowedPointerPanZoom` | `M L440C3` | `P event PointerPanZoomStartEvent` | — |
| `DragGestureRecognizer.handleEvent` | `M L653C3` | `P event PointerEvent` | `a655C5` |
| `DragGestureRecognizer.acceptGesture` | `M L737C3` | `P pointer int` | `a739C5` |
| `DragGestureRecognizer.rejectGesture` | `M L747C3` | `P pointer int` | — |
| `DragGestureRecognizer.didStopTrackingLastPointer` | `M L752C3` | `P pointer int` | `a754C5` |
| `DragGestureRecognizer.dispose` | `M L908C3` | — | — |
| `DragGestureRecognizer.debugFillProperties` | `M L914C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DragStartDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L63) | `C L63C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n sourceTimeStamp Duration?` · `n kind PointerDeviceKind?` | — |
| `DragStartDetails.debugFillProperties` | `M L88C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L117) | `C L117C3` | `N globalPosition Offset` · `n localPosition Offset?` · `n sourceTimeStamp Duration?` · `n delta Offset =Offset.zero` · `n primaryDelta double?` · `n kind PointerDeviceKind?` | `a128C8` |
| `DragUpdateDetails.debugFillProperties` | `M L175C3` | `P properties DiagnosticPropertiesBuilder` | — |

## gestures · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`EagerGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/eager.dart#L20) | `C L20C3` | `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` | — |
| `EagerGestureRecognizer.addAllowedPointer` | `M L25C3` | `P event PointerDownEvent` | — |
| `EagerGestureRecognizer.didStopTrackingLastPointer` | `M L35C3` | `P pointer int` | — |
| `EagerGestureRecognizer.handleEvent` | `M L38C3` | `P event PointerEvent` | — |

## gestures · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FlutterErrorDetailsForPointerEventDispatcher.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L622) | `C L622C3` | `N exception Object` · `n stack StackTrace? ↑∅` · `n library String? ↑="Flutter framework"` · `n context DiagnosticsNode? ↑∅` · `n event PointerEvent?` · `n hitTestEntry HitTestEntry<HitTestTarget>?` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023 ↑∅` · `n silent bool ↑=false` | — |
| [`ForcePressDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/force_press.dart#L48) | `C L48C3` | `N globalPosition Offset` · `n localPosition Offset?` · `N pressure double` | — |
| `ForcePressDetails.debugFillProperties` | `M L64C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ForcePressGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/force_press.dart#L121) | `C L121C3` | `n startPressure double =0.4` · `n peakPressure double =0.85` · `n interpolation GestureForceInterpolation double Function(double, double, double) F291 =fn ForcePressGestureRecognizer._inverseLerp` · `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` | `a140C8` |
| `ForcePressGestureRecognizer.addAllowedPointer` | `M L219C3` | `P event PointerDownEvent` | — |
| `ForcePressGestureRecognizer.handleEvent` | `M L235C3` | `P event PointerEvent` | `a237C5 a241C7` |
| `ForcePressGestureRecognizer.acceptGesture` | `M L311C3` | `P pointer int` | — |
| `ForcePressGestureRecognizer.didStopTrackingLastPointer` | `M L331C3` | `P pointer int` | — |
| `ForcePressGestureRecognizer.rejectGesture` | `M L355C3` | `P pointer int` | — |

## gestures · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`GestureArenaEntry.resolve`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L50) | `M L50C3` | `P disposition GestureDisposition` | — |
| [`GestureArenaManager.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L120) | `M L120C3` | `P pointer int` · `P member GestureArenaMember` | `a+123C7 a127C5` |
| `GestureArenaManager.close` | `M L131C3` | `P pointer int` | `a140C5` |
| `GestureArenaManager.sweep` | `M L144C3` | `P pointer int` | `a162C5 a165C7 a168C5 a172C7` |
| `GestureArenaManager.hold` | `M L181C3` | `P pointer int` | `a199C5` |
| `GestureArenaManager.release` | `M L202C3` | `P pointer int` | `a217C5` |
| [`GestureArenaMember.acceptGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L32) | `Ma L32C3` | `P pointer int` | — |
| `GestureArenaMember.rejectGesture` | `Ma L35C3` | `P pointer int` | — |
| [`GestureArenaTeam.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/team.dart#L149) | `M L149C3` | `P pointer int` · `P member GestureArenaMember` | — |
| [`GestureBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L277) | `M L277C3` | — | — |
| `GestureBinding.unlocked` | `M L294C3` | — | — |
| `GestureBinding.cancelPointer` | `M L336C3` | `P pointer int` | — |
| `GestureBinding.handlePointerEvent` | `M L382C3` | `P event PointerEvent` | `a393C5` |
| `GestureBinding.hitTestInView` | `M L451C3` | `P result HitTestResult` · `P position Offset` · `P viewId int` | — |
| `GestureBinding.hitTest` | `Md L458C3` | `P result HitTestResult` · `P position Offset` | — |
| `GestureBinding.dispatchEvent` | `M L467C3` | `P event PointerEvent` · `P hitTestResult HitTestResult?` | `a478C5 a483C7` |
| `GestureBinding.handleEvent` | `M L536C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | — |
| `GestureBinding.resetGestureBinding` | `Mp L548C3` | — | — |
| [`GestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L130) | `C L130C3` | `n debugOwner Object?` · `n supportedDevices Set<PointerDeviceKind>?` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 =fn GestureRecognizer._defaultButtonAcceptBehavior` | `a145C5` |
| `GestureRecognizer.addPointerPanZoom` | `M L192C3` | `P event PointerPanZoomStartEvent` | — |
| `GestureRecognizer.addAllowedPointerPanZoom` | `Mp L222C3` | `P event PointerPanZoomStartEvent` | — |
| `GestureRecognizer.addPointer` | `M L232C3` | `P event PointerDownEvent` | — |
| `GestureRecognizer.addAllowedPointer` | `Mp L259C3` | `P event PointerDownEvent` | — |
| `GestureRecognizer.handleNonAllowedPointer` | `Mp L269C3` | `P event PointerDownEvent` | — |
| `GestureRecognizer.isPointerAllowed` | `Mp L278C3` | `P event PointerDownEvent` | — |
| `GestureRecognizer.handleNonAllowedPointerPanZoom` | `Mp L285C3` | `P event PointerPanZoomStartEvent` | — |
| `GestureRecognizer.isPointerPanZoomAllowed` | `Mp L291C3` | `P event PointerPanZoomStartEvent` | — |
| `GestureRecognizer.getKindForPointer` | `Mp L297C3` | `P pointer int` | `a303C5` |
| `GestureRecognizer.getButtonsForPointer` | `Mp L307C3` | `P pointer int` | `a313C5` |
| `GestureRecognizer.dispose` | `M L317C3` | — | `a325C5` |
| `GestureRecognizer.invokeCallback` | `Mp L332C3` | `P name String` · `P callback RecognizerCallback T Function() F065` · `n debugReport String Function()? F228` | `a350C7 a365C7` |
| `GestureRecognizer.debugFillProperties` | `M L389C3` | `P properties DiagnosticPropertiesBuilder` | — |

## gestures · H

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`HitTestable.hitTest`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L21) | `Mad L21C3` | `P result HitTestResult` · `P position Offset` | — |
| `HitTestable.hitTestInView` | `Ma L28C3` | `P result HitTestResult` · `P position Offset` · `P viewId int` | — |
| [`HitTestDispatcher.dispatchEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L35) | `Ma L35C3` | `P event PointerEvent` · `P result HitTestResult` | — |
| [`HitTestEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L64) | `C L64C3` | `P target T` | — |
| `HitTestEntry.toString` | `M L70C3` | — | — |
| [`HitTestResult.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L125) | `C L125C3` | — | — |
| `HitTestResult.wrap` | `C L131C3` | `P result HitTestResult` | — |
| `HitTestResult.add` | `M L185C3` | `P entry HitTestEntry<HitTestTarget>` | `a191C5` |
| `HitTestResult.pushTransform` | `Mp L196C3` | `P transform Matrix4` | `a226C5` |
| `HitTestResult.pushOffset` | `Mp L238C3` | `P offset Offset` | — |
| `HitTestResult.popTransform` | `Mp L268C3` | — | `a288C5` |
| `HitTestResult.toString` | `M L305C3` | — | — |
| [`HitTestTarget.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L45) | `Ma L45C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | — |
| [`HorizontalDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L996) | `C L996C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn DragGestureRecognizer._defaultButtonAcceptBehavior` | — |
| `HorizontalDragGestureRecognizer.isFlingGesture` | `M L1005C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `HorizontalDragGestureRecognizer.considerFling` | `M L1013C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `HorizontalDragGestureRecognizer.hasSufficientGlobalDistanceToAccept` | `M L1028C3` | `P pointerDeviceKind PointerDeviceKind` · `P deviceTouchSlop double?` | — |
| [`HorizontalMultiDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L423) | `C L423C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034 ↑∅` | — |
| `HorizontalMultiDragGestureRecognizer.createNewPointerState` | `M L433C3` | `P event PointerDownEvent` | — |

## gestures · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ImmediateMultiDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L372) | `C L372C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034 ↑∅` | — |
| `ImmediateMultiDragGestureRecognizer.createNewPointerState` | `M L381C3` | `P event PointerDownEvent` | — |
| [`IOSScrollViewFlingVelocityTracker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/velocity_tracker.dart#L296) | `C L296C3` | `P kind PointerDeviceKind` | — |
| `IOSScrollViewFlingVelocityTracker.addPosition` | `M L307C3` | `P time Duration` · `P position Offset` | `a311C5 t!+316C7` |
| `IOSScrollViewFlingVelocityTracker.getVelocityEstimate` | `M L347C3` | — | `a382C7` |
| [`isSingleButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L205) | `T L205C1` | `P buttons int` | — |

## gestures · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`LeastSquaresSolver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/lsq_solver.dart#L89) | `C L89C3` | `P x List<double>` · `P y List<double>` · `P w List<double>` | `a91C7 a92C7` |
| `LeastSquaresSolver.solve` | `M L103C3` | `P degree int` | — |
| [`LongPressDownDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L114) | `C L114C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n kind PointerDeviceKind?` | — |
| `LongPressDownDetails.debugFillProperties` | `M L132C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LongPressEndDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L222) | `C L222C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n velocity Velocity =Velocity.zero` | — |
| `LongPressEndDetails.debugFillProperties` | `M L242C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LongPressGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L263) | `C L263C3` | `n duration Duration?` · `n postAcceptSlopTolerance double? =null` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n debugOwner Object? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034` | — |
| `LongPressGestureRecognizer.isPointerAllowed` | `M L601C3` | `P event PointerDownEvent` | — |
| `LongPressGestureRecognizer.didExceedDeadline` | `M L640C3` | — | — |
| `LongPressGestureRecognizer.handlePrimaryPointer` | `M L649C3` | `P event PointerEvent` | `a657C9` |
| `LongPressGestureRecognizer.resolve` | `M L860C3` | `P disposition GestureDisposition` | — |
| `LongPressGestureRecognizer.acceptGesture` | `M L874C3` | `P pointer int` | — |
| [`LongPressMoveUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L177) | `C L177C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n offsetFromOrigin Offset =Offset.zero` · `n localOffsetFromOrigin Offset?` | — |
| `LongPressMoveUpdateDetails.debugFillProperties` | `M L204C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LongPressStartDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L149) | `C L149C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` | — |
| `LongPressStartDetails.debugFillProperties` | `M L161C3` | `P properties DiagnosticPropertiesBuilder` | — |

## gestures · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MacOSScrollViewFlingVelocityTracker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/velocity_tracker.dart#L417) | `C L417C3` | `P kind PointerDeviceKind` | — |
| `MacOSScrollViewFlingVelocityTracker.getVelocityEstimate` | `M L420C3` | — | `a453C7` |
| [`MultiDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L221) | `C L221C3` | `N debugOwner Object?` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034` | — |
| `MultiDragGestureRecognizer.addAllowedPointer` | `M L241C3` | `P event PointerDownEvent` | `a243C5 a244C5` |
| `MultiDragGestureRecognizer.createNewPointerState` | `Map L251C3` | `P event PointerDownEvent` | — |
| `MultiDragGestureRecognizer.acceptGesture` | `M L282C3` | `P pointer int` | `a284C5` |
| `MultiDragGestureRecognizer.rejectGesture` | `M L308C3` | `P pointer int` | `a310C5` |
| `MultiDragGestureRecognizer.dispose` | `M L329C3` | — | `a332C5` |
| [`MultiDragPointerState.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L39) | `C L39C3` | `P initialPosition Offset` · `P kind PointerDeviceKind` · `P gestureSettings DeviceGestureSettings?` | `a42C5` |
| `MultiDragPointerState.resolve` | `Mp L82C3` | `P disposition GestureDisposition` | — |
| `MultiDragPointerState.checkForResolutionAfterMove` | `Mp L112C3` | — | — |
| `MultiDragPointerState.accepted` | `Map L118C3` | `P starter GestureMultiDragStartCallback Drag? Function(Offset) F081` | — |
| `MultiDragPointerState.rejected` | `Mp L125C3` | — | `a131C5 a132C5 a133C5` |
| `MultiDragPointerState.dispose` | `Mp L186C3` | — | `a190C5 a193C5` |
| [`MultiTapGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L477) | `C L477C3` | `n longTapDelay Duration =Duration.zero` · `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` | — |
| `MultiTapGestureRecognizer.addAllowedPointer` | `M L514C3` | `P event PointerDownEvent` | `a516C5` |
| `MultiTapGestureRecognizer.acceptGesture` | `M L537C3` | `P pointer int` | `a539C5` |
| `MultiTapGestureRecognizer.rejectGesture` | `M L543C3` | `P pointer int` | `a545C5 a547C5` |
| `MultiTapGestureRecognizer.dispose` | `M L594C3` | — | `a601C5` |

## gestures · N

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`nthMouseButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L165) | `T L165C1` | `P number int` | — |
| [`nthStylusButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L175) | `T L175C1` | `P number int` | — |

## gestures · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`OffsetPair.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L826) | `C L826C3` | `N local Offset` · `N global Offset` | — |
| `OffsetPair.fromEventPosition` | `C L829C3` | `P event PointerEvent` | — |
| `OffsetPair.fromEventDelta` | `C L835C3` | `P event PointerEvent` | — |
| `OffsetPair.+` | `M L849C3` | `P other OffsetPair` | — |
| `OffsetPair.-` | `M L854C3` | `P other OffsetPair` | — |
| `OffsetPair.toString` | `M L859C3` | — | — |
| [`OneSequenceGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L405) | `C L405C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` | — |
| `OneSequenceGestureRecognizer.addAllowedPointer` | `Mp L417C3` | `P event PointerDownEvent` | — |
| `OneSequenceGestureRecognizer.handleNonAllowedPointer` | `Mp L423C3` | `P event PointerDownEvent` | — |
| `OneSequenceGestureRecognizer.handleEvent` | `Map L429C3` | `P event PointerEvent` | — |
| `OneSequenceGestureRecognizer.acceptGesture` | `M L447C3` | `P pointer int` | — |
| `OneSequenceGestureRecognizer.rejectGesture` | `M L450C3` | `P pointer int` | — |
| `OneSequenceGestureRecognizer.didStopTrackingLastPointer` | `Map L453C3` | `P pointer int` | — |
| `OneSequenceGestureRecognizer.resolve` | `Mp L460C3` | `P disposition GestureDisposition` | — |
| `OneSequenceGestureRecognizer.resolvePointer` | `Mp L472C3` | `P pointer int` · `P disposition GestureDisposition` | — |
| `OneSequenceGestureRecognizer.dispose` | `M L484C3` | — | `a491C5` |
| `OneSequenceGestureRecognizer.startTrackingPointer` | `Mp L521C3` | `P pointer int` · `p transform Matrix4?` | — |
| `OneSequenceGestureRecognizer.stopTrackingPointer` | `Mp L544C3` | `P pointer int` | — |
| `OneSequenceGestureRecognizer.stopTrackingIfPointerNoLongerDown` | `Mp L561C3` | `P event PointerEvent` | — |

## gestures · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`PanGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L1059) | `C L1059C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn DragGestureRecognizer._defaultButtonAcceptBehavior` | — |
| `PanGestureRecognizer.isFlingGesture` | `M L1062C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `PanGestureRecognizer.considerFling` | `M L1070C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `PanGestureRecognizer.hasSufficientGlobalDistanceToAccept` | `M L1085C3` | `P pointerDeviceKind PointerDeviceKind` · `P deviceTouchSlop double?` | — |
| [`PointerAddedEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L896) | `C L896C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n obscured bool ↑=false` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distance double ↑=0.0` · `n distanceMax double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n embedderId int ↑=0` | — |
| `PointerAddedEvent.transformed` | `M L916C3` | `P transform Matrix4?` | — |
| [`PointerCancelEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2515) | `C L2515C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n buttons int ↑=0` · `n obscured bool ↑=false` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distance double ↑=0.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n embedderId int ↑=0` | `a2537C8` |
| `PointerCancelEvent.transformed` | `M L2540C3` | `P transform Matrix4?` | — |
| [`PointerDownEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1499) | `C L1499C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n buttons int =kPrimaryButton→1` · `n obscured bool ↑=false` · `n pressure double ↑=1.0` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n embedderId int ↑=0` | `a1521C8` |
| `PointerDownEvent.transformed` | `M L1524C3` | `P transform Matrix4?` | — |
| [`PointerEnterEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1214) | `C L1214C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n delta Offset ↑=Offset.zero` · `n buttons int ↑=0` · `n obscured bool ↑=false` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distance double ↑=0.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n down bool ↑=false` · `n synthesized bool ↑=false` · `n embedderId int ↑=0` | `a1239C8` |
| `PointerEnterEvent.fromMouseEvent` | `F L1242C3` | `P event PointerEvent` | — |
| `PointerEnterEvent.transformed` | `M L1270C3` | `P transform Matrix4?` | — |
| [`PointerEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L252) | `C L252C3` | `n viewId int =0` · `n embedderId int =0` · `n timeStamp Duration =Duration.zero` · `n pointer int =0` · `n kind PointerDeviceKind =PointerDeviceKind.touch` · `n device int =0` · `n position Offset =Offset.zero` · `n delta Offset =Offset.zero` · `n buttons int =0` · `n down bool =false` · `n obscured bool =false` · `n pressure double =1.0` · `n pressureMin double =1.0` · `n pressureMax double =1.0` · `n distance double =0.0` · `n distanceMax double =0.0` · `n size double =0.0` · `n radiusMajor double =0.0` · `n radiusMinor double =0.0` · `n radiusMin double =0.0` · `n radiusMax double =0.0` · `n orientation double =0.0` · `n tilt double =0.0` · `n platformData int =0` · `n synthesized bool =false` · `n transform Matrix4?` · `n original PointerEvent?` | — |
| `PointerEvent.transformed` | `Ma L524C3` | `P transform Matrix4?` | — |
| `PointerEvent.copyWith` | `Ma L545C3` | `n viewId int? ?` · `n timeStamp Duration? ?` · `n pointer int? ?` · `n kind PointerDeviceKind? ?` · `n device int? ?` · `n position Offset? ?` · `n delta Offset? ?` · `n buttons int? ?` · `n obscured bool? ?` · `n pressure double? ?` · `n pressureMin double? ?` · `n pressureMax double? ?` · `n distance double? ?` · `n distanceMax double? ?` · `n size double? ?` · `n radiusMajor double? ?` · `n radiusMinor double? ?` · `n radiusMin double? ?` · `n radiusMax double? ?` · `n orientation double? ?` · `n tilt double? ?` · `n synthesized bool? ?` · `n embedderId int? ?` | — |
| `PointerEvent.transformPosition` | `Ms L575C3` | `P transform Matrix4?` · `P position Offset` | — |
| `PointerEvent.transformDeltaViaPositions` | `Ms L589C3` | `N untransformedEndPosition Offset` · `n transformedEndPosition Offset?` · `N untransformedDelta Offset` · `N transform Matrix4?` | — |
| `PointerEvent.removePerspectiveTransform` | `Ms L618C3` | `P transform Matrix4` | — |
| [`PointerEventConverter.expand`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/converter.dart#L55) | `Ms L55C3` | `P data Iterable<PointerData>` · `P devicePixelRatioForView DevicePixelRatioGetter double? Function(int) F294` | `t+315C15` |
| [`PointerEventResampler.addEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/resampler.dart#L300) | `M L300C3` | `P event PointerEvent` | — |
| `PointerEventResampler.sample` | `M L305C3` | `P sampleTime Duration` · `P nextSampleTime Duration` · `P callback HandleEventCallback void Function(PointerEvent) F052` | — |
| `PointerEventResampler.stop` | `M L328C3` | `P callback HandleEventCallback void Function(PointerEvent) F052` | — |
| [`PointerExitEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1360) | `C L1360C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n pointer int ↑=0` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n delta Offset ↑=Offset.zero` · `n buttons int ↑=0` · `n obscured bool ↑=false` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distance double ↑=0.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n down bool ↑=false` · `n synthesized bool ↑=false` · `n embedderId int ↑=0` | `a1385C8` |
| `PointerExitEvent.fromMouseEvent` | `F L1388C3` | `P event PointerEvent` | — |
| `PointerExitEvent.transformed` | `M L1416C3` | `P transform Matrix4?` | — |
| [`PointerHoverEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1098) | `C L1098C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n pointer int ↑=0` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n delta Offset ↑=Offset.zero` · `n buttons int ↑=0` · `n obscured bool ↑=false` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distance double ↑=0.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n synthesized bool ↑=false` · `n embedderId int ↑=0` | — |
| `PointerHoverEvent.transformed` | `M L1124C3` | `P transform Matrix4?` | — |
| [`PointerMoveEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1612) | `C L1612C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n delta Offset ↑=Offset.zero` · `n buttons int =kPrimaryButton→1` · `n obscured bool ↑=false` · `n pressure double ↑=1.0` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n platformData int ↑=0` · `n synthesized bool ↑=false` · `n embedderId int ↑=0` | `a1637C8` |
| `PointerMoveEvent.transformed` | `M L1640C3` | `P transform Matrix4?` | — |
| [`PointerPanZoomEndEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2417) | `C L2417C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n device int ↑=0` · `n pointer int ↑=0` · `n position Offset ↑=Offset.zero` · `n embedderId int ↑=0` · `n synthesized bool ↑=false` | — |
| `PointerPanZoomEndEvent.transformed` | `M L2428C3` | `P transform Matrix4?` | — |
| [`PointerPanZoomStartEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2181) | `C L2181C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n device int ↑=0` · `n pointer int ↑=0` · `n position Offset ↑=Offset.zero` · `n embedderId int ↑=0` · `n synthesized bool ↑=false` | — |
| `PointerPanZoomStartEvent.transformed` | `M L2192C3` | `P transform Matrix4?` | — |
| [`PointerPanZoomUpdateEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2293) | `C L2293C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n device int ↑=0` · `n pointer int ↑=0` · `n position Offset ↑=Offset.zero` · `n embedderId int ↑=0` · `n pan Offset =Offset.zero` · `n panDelta Offset =Offset.zero` · `n scale double =1.0` · `n rotation double =0.0` · `n synthesized bool ↑=false` | — |
| `PointerPanZoomUpdateEvent.transformed` | `M L2321C3` | `P transform Matrix4?` | — |
| [`PointerRemovedEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L990) | `C L990C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n obscured bool ↑=false` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distanceMax double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n original PointerRemovedEvent? ↑∅` · `n embedderId int ↑=0` | — |
| `PointerRemovedEvent.transformed` | `M L1008C3` | `P transform Matrix4?` | — |
| [`PointerRouter.addRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/pointer_router.dart#L21) | `M L21C3` | `P pointer int` · `P route PointerRoute void Function(PointerEvent) F052` · `p transform Matrix4?` | `a33C5` |
| `PointerRouter.removeRoute` | `M L37C3` | `P pointer int` · `P route PointerRoute void Function(PointerEvent) F052` | `a45C5 a47C5` |
| `PointerRouter.addGlobalRoute` | `M L54C3` | `P route PointerRoute void Function(PointerEvent) F052` · `p transform Matrix4?` | `a61C5` |
| `PointerRouter.removeGlobalRoute` | `M L65C3` | `P route PointerRoute void Function(PointerEvent) F052` | `a73C5` |
| `PointerRouter.route` | `M L120C3` | `P event PointerEvent` | — |
| [`PointerScaleEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2094) | `C L2094C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n kind PointerDeviceKind ↑=PointerDeviceKind.mouse` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n embedderId int ↑=0` · `n scale double =1.0` | — |
| `PointerScaleEvent.transformed` | `M L2108C3` | `P transform Matrix4?` | — |
| [`PointerScrollEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1880) | `C L1880C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n kind PointerDeviceKind ↑=PointerDeviceKind.mouse` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n scrollDelta Offset =Offset.zero` · `n embedderId int ↑=0` · `n onRespond RespondPointerEventCallback void Function({required bool allowPlatformDefault})? F334` | — |
| `PointerScrollEvent.transformed` | `M L1895C3` | `P transform Matrix4?` | — |
| `PointerScrollEvent.debugFillProperties` | `M L1903C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `PointerScrollEvent.respond` | `M L1911C3` | `N allowPlatformDefault bool` | — |
| [`PointerScrollInertiaCancelEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2000) | `C L2000C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n kind PointerDeviceKind ↑=PointerDeviceKind.mouse` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n embedderId int ↑=0` | — |
| `PointerScrollInertiaCancelEvent.transformed` | `M L2010C3` | `P transform Matrix4?` | — |
| [`PointerSignalEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1791) | `C L1791C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind =PointerDeviceKind.mouse` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n embedderId int ↑=0` | — |
| [`PointerSignalResolver.register`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/pointer_signal_resolver.dart#L67) | `M L67C3` | `P event PointerSignalEvent` · `P callback PointerSignalResolvedCallback void Function(PointerSignalEvent) F313` | `a87C5` |
| `PointerSignalResolver.resolve` | `M L95C3` | `P event PointerSignalEvent` | `a103C7 a109C5 a114C7` |
| [`PointerUpEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1726) | `C L1726C3` | `n viewId int ↑=0` · `n timeStamp Duration ↑=Duration.zero` · `n pointer int ↑=0` · `n kind PointerDeviceKind ↑=PointerDeviceKind.touch` · `n device int ↑=0` · `n position Offset ↑=Offset.zero` · `n buttons int ↑=0` · `n obscured bool ↑=false` · `n pressure double =0.0` · `n pressureMin double ↑=1.0` · `n pressureMax double ↑=1.0` · `n distance double ↑=0.0` · `n distanceMax double ↑=0.0` · `n size double ↑=0.0` · `n radiusMajor double ↑=0.0` · `n radiusMinor double ↑=0.0` · `n radiusMin double ↑=0.0` · `n radiusMax double ↑=0.0` · `n orientation double ↑=0.0` · `n tilt double ↑=0.0` · `n embedderId int ↑=0` | `a1751C8` |
| `PointerUpEvent.transformed` | `M L1754C3` | `P transform Matrix4?` | — |
| [`PolynomialFit.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/lsq_solver.dart#L57) | `C L57C3` | `P degree int` | — |
| `PolynomialFit.toString` | `M L77C3` | — | — |
| [`PositionedGestureDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/gesture_details.dart#L20) | `C L20C3` | `N globalPosition Offset` · `N localPosition Offset` | — |
| [`PrimaryPointerGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L612) | `C L612C3` | `n deadline Duration?` · `n preAcceptSlopTolerance double? =_unsetTouchSlop→-1.0` · `n postAcceptSlopTolerance double? =_unsetTouchSlop→-1.0` · `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` | `a622C8 a628C8` |
| `PrimaryPointerGestureRecognizer.addAllowedPointer` | `M L700C3` | `P event PointerDownEvent` | — |
| `PrimaryPointerGestureRecognizer.handleNonAllowedPointer` | `M L713C3` | `P event PointerDownEvent` | — |
| `PrimaryPointerGestureRecognizer.handleEvent` | `M L720C3` | `P event PointerEvent` | `a722C5` |
| `PrimaryPointerGestureRecognizer.handlePrimaryPointer` | `Map L744C3` | `P event PointerEvent` | — |
| `PrimaryPointerGestureRecognizer.didExceedDeadline` | `Mp L748C3` | — | `a755C5` |
| `PrimaryPointerGestureRecognizer.didExceedDeadlineWithEvent` | `Mp L758C3` | `P event PointerDownEvent` | — |
| `PrimaryPointerGestureRecognizer.acceptGesture` | `M L769C3` | `P pointer int` | — |
| `PrimaryPointerGestureRecognizer.rejectGesture` | `M L777C3` | `P pointer int` | — |
| `PrimaryPointerGestureRecognizer.didStopTrackingLastPointer` | `M L785C3` | `P pointer int` | `a787C5` |
| `PrimaryPointerGestureRecognizer.dispose` | `M L794C3` | — | — |
| `PrimaryPointerGestureRecognizer.debugFillProperties` | `M L812C3` | `P properties DiagnosticPropertiesBuilder` | — |

## gestures · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`SamplingClock.now`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L42) | `M L42C3` | — | — |
| `SamplingClock.stopwatch` | `M L45C3` | — | — |
| [`ScaleEndDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L273) | `C L273C3` | `n velocity Velocity =Velocity.zero` · `n scaleVelocity double =0.0` · `n pointerCount int =0` | — |
| `ScaleEndDetails.debugFillProperties` | `M L288C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ScaleGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L346) | `C L346C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.down` · `n trackpadScrollCausesScale bool =false` · `n trackpadScrollToScaleFactor Offset =kDefaultTrackpadScrollToScaleFactor` | — |
| `ScaleGestureRecognizer.addAllowedPointer` | `M L512C3` | `P event PointerDownEvent` | — |
| `ScaleGestureRecognizer.isPointerPanZoomAllowed` | `M L528C3` | `P event PointerPanZoomStartEvent` | — |
| `ScaleGestureRecognizer.addAllowedPointerPanZoom` | `M L531C3` | `P event PointerPanZoomStartEvent` | — |
| `ScaleGestureRecognizer.handleEvent` | `M L544C3` | `P event PointerEvent` | `a546C5 a569C7 a575C7 a583C7` |
| `ScaleGestureRecognizer.acceptGesture` | `M L805C3` | `P pointer int` | — |
| `ScaleGestureRecognizer.rejectGesture` | `M L829C3` | `P pointer int` | — |
| `ScaleGestureRecognizer.didStopTrackingLastPointer` | `M L837C3` | `P pointer int` | `a843C9 a847C9` |
| `ScaleGestureRecognizer.dispose` | `M L852C3` | — | — |
| [`ScaleStartDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L98) | `C L98C3` | `n focalPoint Offset =Offset.zero` · `n localFocalPoint Offset?` · `n pointerCount int =0` · `n sourceTimeStamp Duration?` · `n kind PointerDeviceKind?` | — |
| `ScaleStartDetails.debugFillProperties` | `M L146C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ScaleUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L158) | `C L158C3` | `n focalPoint Offset =Offset.zero` · `n localFocalPoint Offset?` · `n scale double =1.0` · `n horizontalScale double =1.0` · `n verticalScale double =1.0` · `n rotation double =0.0` · `n pointerCount int =0` · `n focalPointDelta Offset =Offset.zero` · `n sourceTimeStamp Duration?` | `a172C8 a173C8 a174C8` |
| `ScaleUpdateDetails.debugFillProperties` | `M L256C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SerialTapCancelDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L688) | `C L688C3` | `n count int =1` | `a691C46` |
| `SerialTapCancelDetails.debugFillProperties` | `M L701C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SerialTapDownDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L622) | `C L622C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `N kind PointerDeviceKind` · `n buttons int =0` · `n count int =1` | `a631C8` |
| `SerialTapDownDetails.debugFillProperties` | `M L664C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SerialTapGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L837) | `C L837C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` | — |
| `SerialTapGestureRecognizer.isPointerAllowed` | `M L889C3` | `P event PointerDownEvent` | — |
| `SerialTapGestureRecognizer.addAllowedPointer` | `M L897C3` | `P event PointerDownEvent` | — |
| `SerialTapGestureRecognizer.acceptGesture` | `M L952C3` | `P pointer int` | `a954C5 a955C5` |
| `SerialTapGestureRecognizer.rejectGesture` | `M L959C3` | `P pointer int` | — |
| `SerialTapGestureRecognizer.dispose` | `M L979C3` | — | — |
| [`SerialTapUpDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L720) | `C L720C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n kind PointerDeviceKind?` · `n count int =1` | `a728C8` |
| `SerialTapUpDetails.debugFillProperties` | `M L754C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`smallestButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L184) | `T L184C1` | `P buttons int` | — |

## gestures · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`TapAndDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1465) | `Cd L1465C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` | — |
| [`TapAndHorizontalDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1403) | `C L1403C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` | — |
| [`TapAndPanGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1440) | `C L1440C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` | — |
| [`TapDownDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L33) | `C L33C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n kind PointerDeviceKind?` | — |
| `TapDownDetails.debugFillProperties` | `M L48C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapDragDownDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L84) | `C L84C3` | `N globalPosition Offset` · `N localPosition Offset` · `n kind PointerDeviceKind?` · `N consecutiveTapCount int` | — |
| `TapDragDownDetails.debugFillProperties` | `M L107C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapDragEndDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L366) | `C L366C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `n velocity Velocity =Velocity.zero` · `n primaryVelocity double?` · `N consecutiveTapCount int` | `a373C8` |
| `TapDragEndDetails.debugFillProperties` | `M L409C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapDragStartDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L190) | `C L190C3` | `N globalPosition Offset` · `N localPosition Offset` · `n sourceTimeStamp Duration?` · `n kind PointerDeviceKind?` · `N consecutiveTapCount int` | — |
| `TapDragStartDetails.debugFillProperties` | `M L220C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapDragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L251) | `C L251C3` | `N globalPosition Offset` · `N localPosition Offset` · `n sourceTimeStamp Duration?` · `n delta Offset =Offset.zero` · `n primaryDelta double?` · `n kind PointerDeviceKind?` · `N offsetFromOrigin Offset` · `N localOffsetFromOrigin Offset` · `N consecutiveTapCount int` | `a265C8` |
| `TapDragUpdateDetails.debugFillProperties` | `M L331C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapDragUpDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L137) | `C L137C3` | `N globalPosition Offset` · `N localPosition Offset` · `N kind PointerDeviceKind` · `N consecutiveTapCount int` | — |
| `TapDragUpDetails.debugFillProperties` | `M L160C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L462) | `C L462C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn GestureRecognizer._defaultButtonAcceptBehavior` · `n preAcceptSlopTolerance double? ↑=_unsetTouchSlop→-1.0` · `n postAcceptSlopTolerance double? ↑=_unsetTouchSlop→-1.0` | — |
| `TapGestureRecognizer.isPointerAllowed` | `M L691C3` | `P event PointerDownEvent` | — |
| `TapGestureRecognizer.handleTapDown` | `Mp L719C3` | `N down PointerDownEvent` | — |
| `TapGestureRecognizer.handleTapUp` | `Mp L744C3` | `N down PointerDownEvent` · `N up PointerUpEvent` | — |
| `TapGestureRecognizer.handleTapMove` | `Mp L775C3` | `N move PointerMoveEvent` | — |
| `TapGestureRecognizer.handleTapCancel` | `Mp L789C3` | `N down PointerDownEvent` · `n cancel PointerCancelEvent?` · `N reason String` | — |
| [`TapMoveDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L109) | `C L109C3` | `N kind PointerDeviceKind` · `n globalPosition Offset =Offset.zero` · `n delta Offset =Offset.zero` · `n localPosition Offset?` | — |
| [`TapUpDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L78) | `C L78C3` | `n globalPosition Offset =Offset.zero` · `n localPosition Offset?` · `N kind PointerDeviceKind` | — |
| `TapUpDetails.debugFillProperties` | `M L93C3` | `P properties DiagnosticPropertiesBuilder` | — |

## gestures · V

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Velocity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/velocity_tracker.dart#L16) | `C L16C3` | `N pixelsPerSecond Offset` | — |
| `Velocity.-` | `M L25C3` | — | — |
| `Velocity.-` | `M L28C3` | `P other Velocity` | — |
| `Velocity.+` | `M L33C3` | `P other Velocity` | — |
| `Velocity.clampMagnitude` | `M L38C3` | `P minValue double` · `P maxValue double` | `a49C5 a50C5` |
| `Velocity.==` | `M L61C3` | `P other Object` | — |
| `Velocity.toString` | `M L69C3` | — | — |
| [`VelocityEstimate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/velocity_tracker.dart#L88) | `C L88C3` | `N pixelsPerSecond Offset` · `N confidence double` · `N duration Duration` · `N offset Offset` | — |
| `VelocityEstimate.toString` | `M L113C3` | — | — |
| [`VelocityTracker.withKind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/velocity_tracker.dart#L139) | `C L139C3` | `P kind PointerDeviceKind` | — |
| `VelocityTracker.addPosition` | `M L162C3` | `P time Duration` · `P position Offset` | — |
| `VelocityTracker.getVelocityEstimate` | `M L173C3` | — | — |
| `VelocityTracker.getVelocity` | `M L258C3` | — | — |
| [`VerticalDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L932) | `C L932C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int) F010 ↑=fn DragGestureRecognizer._defaultButtonAcceptBehavior` | — |
| `VerticalDragGestureRecognizer.isFlingGesture` | `M L941C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `VerticalDragGestureRecognizer.considerFling` | `M L949C3` | `P estimate VelocityEstimate` · `P kind PointerDeviceKind` | — |
| `VerticalDragGestureRecognizer.hasSufficientGlobalDistanceToAccept` | `M L964C3` | `P pointerDeviceKind PointerDeviceKind` · `P deviceTouchSlop double?` | — |
| [`VerticalMultiDragGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L475) | `C L475C3` | `n debugOwner Object? ↑∅` · `n supportedDevices Set<PointerDeviceKind>? ↑∅` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034 ↑∅` | — |
| `VerticalMultiDragGestureRecognizer.createNewPointerState` | `M L485C3` | `P event PointerDownEvent` | — |
