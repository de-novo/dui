English | [简体中文](../zh-CN/flutter-native-arguments.md) | [한국어](../ko/flutter-native-arguments.md)

# Flutter mobile boundary argument index

[Platform views](flutter-platform-views.md) · [Textures](flutter-textures.md) · [Channels](flutter-channels.md) · [Argument rules](flutter-values.md)

Use the [pinned declaration set](flutter-declarations.md) at `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`. Select explicit constructors and methods on the public surface of the 9 source files below, plus 2 layer constructors and 2 scene methods. Of 156 declarations with 288 inputs, remove 8 entries specific to `AppKit` or `HtmlElementView` and their 29 inputs. That leaves 31 constructors and 117 methods with 259 inputs. Count declarations once, without adding inherited copies, implicit constructors, operators, getters or setters. A public signature can still be abstract or protected.

Read each input in declaration order. `P` means required positional (100), `p` optional positional (14), `N` required named (74) and `n` optional named (71). After the name and resolved type, `=` gives the omission value including forwarded defaults. With no explicit default an optional argument starts at `null`. Runtime selection of a messenger, layout direction, hit test behavior or other downstream fallback must be traced separately. `—` means zero inputs.

## `widgets/platform_view.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`AndroidView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L71) | `n key Key? = null`<br>`N viewType String`<br>`n onPlatformViewCreated void Function(int)? = null`<br>`n hitTestBehavior PlatformViewHitTestBehavior = PlatformViewHitTestBehavior.opaque`<br>`n layoutDirection TextDirection? = null`<br>`n gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>? = null`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n clipBehavior Clip = Clip.hardEdge` |
| [`AndroidView.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L199) | — |
| [`UiKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L314) | `n key Key? = null`<br>`N viewType String`<br>`n gestureBlockingPolicy UiKitViewGestureBlockingPolicy = UiKitViewGestureBlockingPolicy.fallbackToPluginDefault`<br>`n onPlatformViewCreated void Function(int)? = null`<br>`n hitTestBehavior PlatformViewHitTestBehavior = PlatformViewHitTestBehavior.opaque`<br>`n layoutDirection TextDirection? = null`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>? = null` |
| [`UiKitView.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L332) | — |
| [`PlatformViewLink.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1240) | `n key Key? = null`<br>`N surfaceFactory Widget Function(BuildContext, PlatformViewController)`<br>`N onCreatePlatformView PlatformViewController Function(PlatformViewCreationParams)`<br>`N viewType String` |
| [`PlatformViewLink.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1261) | — |
| [`PlatformViewSurface.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1391) | `n key Key? = null`<br>`N controller PlatformViewController`<br>`N hitTestBehavior PlatformViewHitTestBehavior`<br>`N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`PlatformViewSurface.createRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1454) | `P context BuildContext` |
| [`PlatformViewSurface.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1463) | `P context BuildContext`<br>`P renderObject PlatformViewRenderBox` |
| [`AndroidViewSurface.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1488) | `n key Key? = null`<br>`N controller AndroidViewController`<br>`N hitTestBehavior PlatformViewHitTestBehavior`<br>`N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`AndroidViewSurface.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1509) | — |

## `rendering/platform_view.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`RenderAndroidView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L78) | `N viewController AndroidViewController`<br>`N hitTestBehavior PlatformViewHitTestBehavior`<br>`N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>`<br>`n clipBehavior Clip = Clip.hardEdge` |
| [`RenderAndroidView.computeDryLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L154) | `P constraints BoxConstraints` |
| [`RenderAndroidView.performResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L160) | — |
| [`RenderAndroidView.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L223) | `P context PaintingContext`<br>`P offset Offset` |
| [`RenderAndroidView.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L257) | — |
| [`RenderAndroidView.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L282) | `P config SemanticsConfiguration` |
| [`RenderDarwinPlatformView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L304) | `N viewController T`<br>`N hitTestBehavior PlatformViewHitTestBehavior`<br>`N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`RenderDarwinPlatformView.computeDryLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L346) | `P constraints BoxConstraints` |
| [`RenderDarwinPlatformView.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L352) | `P context PaintingContext`<br>`P offset Offset` |
| [`RenderDarwinPlatformView.hitTest`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L357) | `P result BoxHitTestResult`<br>`n position Offset? = null` |
| [`RenderDarwinPlatformView.hitTestSelf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L366) | `P position Offset` |
| [`RenderDarwinPlatformView.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L394) | `P config SemanticsConfiguration` |
| [`RenderDarwinPlatformView.attach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L404) | `P owner PipelineOwner` |
| [`RenderDarwinPlatformView.detach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L410) | — |
| [`RenderDarwinPlatformView.updateGestureRecognizers`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L416) | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`RenderUiKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L440) | `N viewController UiKitViewController`<br>`N hitTestBehavior PlatformViewHitTestBehavior`<br>`N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`RenderUiKitView.updateGestureRecognizers`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L447) | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`RenderUiKitView.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L465) | `P event PointerEvent`<br>`P entry HitTestEntry<HitTestTarget>` |
| [`RenderUiKitView.detach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L474) | — |
| [`RenderUiKitView.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L480) | — |
| [`PlatformViewRenderBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L714) | `N controller PlatformViewController`<br>`N hitTestBehavior PlatformViewHitTestBehavior`<br>`N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`PlatformViewRenderBox.updateGestureRecognizers`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L744) | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` |
| [`PlatformViewRenderBox.computeDryLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L781) | `P constraints BoxConstraints` |
| [`PlatformViewRenderBox.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L787) | `P context PaintingContext`<br>`P offset Offset` |
| [`PlatformViewRenderBox.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L792) | `P config SemanticsConfiguration` |

## `services/platform_views.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`PlatformViewsRegistry.getNextPlatformViewId`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L45) | — |
| [`PlatformViewsService.initAndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L99) | `N id int`<br>`N viewType String`<br>`N layoutDirection TextDirection`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n onFocus void Function()? = null` |
| [`PlatformViewsService.initSurfaceAndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L156) | `N id int`<br>`N viewType String`<br>`N layoutDirection TextDirection`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n onFocus void Function()? = null` |
| [`PlatformViewsService.initExpensiveAndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L185) | `N id int`<br>`N viewType String`<br>`N layoutDirection TextDirection`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n onFocus void Function()? = null` |
| [`PlatformViewsService.initHybridAndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L214) | `N id int`<br>`N viewType String`<br>`N layoutDirection TextDirection`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n onFocus void Function()? = null` |
| [`PlatformViewsService.initUiKitView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L242) | `N id int`<br>`N viewType String`<br>`n gestureBlockingPolicy UiKitViewGestureBlockingPolicy = .fallbackToPluginDefault`<br>`N layoutDirection TextDirection`<br>`n creationParams dynamic = null`<br>`n creationParamsCodec MessageCodec<dynamic>? = null`<br>`n onFocus void Function()? = null` |
| [`AndroidPointerProperties.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L337) | `N id int`<br>`N toolType int` |
| [`AndroidPointerProperties.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L364) | — |
| [`AndroidPointerCoords.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L374) | `N orientation double`<br>`N pressure double`<br>`N size double`<br>`N toolMajor double`<br>`N toolMinor double`<br>`N touchMajor double`<br>`N touchMinor double`<br>`N x double`<br>`N y double` |
| [`AndroidPointerCoords.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L438) | — |
| [`AndroidMotionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L454) | `N downTime int`<br>`N eventTime int`<br>`N action int`<br>`N pointerCount int`<br>`N pointerProperties List<AndroidPointerProperties>`<br>`N pointerCoords List<AndroidPointerCoords>`<br>`N metaState int`<br>`N buttonState int`<br>`N xPrecision double`<br>`N yPrecision double`<br>`N deviceId int`<br>`N edgeFlags int`<br>`N source int`<br>`N flags int`<br>`N motionEventId int` |
| [`AndroidMotionEvent.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L562) | — |
| [`AndroidViewController.pointerAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L834) | `P pointerId int`<br>`P action int` |
| [`AndroidViewController.create`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L857) | `n size Size? = null`<br>`n position Offset? = null` |
| [`AndroidViewController.setSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L879) | `P size Size` |
| [`AndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L905) | `P off Offset` |
| [`AndroidViewController.sendMotionEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L926) | `P event AndroidMotionEvent` |
| [`AndroidViewController.addOnPlatformViewCreatedListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L952) | `P listener void Function(int)` |
| [`AndroidViewController.removeOnPlatformViewCreatedListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L959) | `P listener void Function(int)` |
| [`AndroidViewController.setLayoutDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L970) | `P layoutDirection TextDirection` |
| [`AndroidViewController.dispatchPointerEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L995) | `P event PointerEvent` |
| [`AndroidViewController.clearFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1031) | — |
| [`AndroidViewController.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1040) | — |
| [`SurfaceAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1122) | `P off Offset` |
| [`SurfaceAndroidViewController.rejectGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1127) | `n gestureId int? = null` |
| [`ExpensiveAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1182) | `P off Offset` |
| [`ExpensiveAndroidViewController.rejectGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1187) | `n gestureId int? = null` |
| [`HybridAndroidViewController.checkIfSupported`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1207) | — |
| [`HybridAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1248) | `P off Offset` |
| [`HybridAndroidViewController.sendMotionEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1253) | `P event AndroidMotionEvent` |
| [`HybridAndroidViewController.rejectGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1258) | `n gestureId int? = null` |
| [`TextureAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1334) | `P off Offset` |
| [`TextureAndroidViewController.rejectGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1342) | `n gestureId int? = null` |
| [`DarwinPlatformViewController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1580) | `P id int`<br>`P layoutDirection TextDirection` |
| [`DarwinPlatformViewController.setLayoutDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1594) | `P layoutDirection TextDirection` |
| [`DarwinPlatformViewController.acceptGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1610) | — |
| [`DarwinPlatformViewController.rejectGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1620) | — |
| [`DarwinPlatformViewController.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1630) | — |
| [`PlatformViewController.dispatchPointerEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1740) | `P event PointerEvent` |
| [`PlatformViewController.create`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1743) | `n size Size? = null`<br>`n position Offset? = null` |
| [`PlatformViewController.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1754) | — |
| [`PlatformViewController.clearFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1759) | — |
| [`PlatformViewController.rejectGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1762) | `n gestureId int? = null` |

## `widgets/texture.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`Texture.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L37) | `n key Key? = null`<br>`N textureId int`<br>`n freeze bool = false`<br>`n filterQuality FilterQuality = FilterQuality.low` |
| [`Texture.createRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L62) | `P context BuildContext` |
| [`Texture.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L66) | `P context BuildContext`<br>`P renderObject TextureBox` |

## `rendering/texture.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`TextureBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/texture.dart#L39) | `N textureId int`<br>`n freeze bool = false`<br>`n filterQuality FilterQuality = FilterQuality.low` |
| [`TextureBox.computeDryLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/texture.dart#L86) | `P constraints BoxConstraints` |
| [`TextureBox.hitTestSelf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/texture.dart#L92) | `P position Offset` |
| [`TextureBox.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/texture.dart#L95) | `P context PaintingContext`<br>`P offset Offset` |

## `services/platform_channel.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`BasicMessageChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L203) | `P name String`<br>`P codec MessageCodec<T>`<br>`n binaryMessenger BinaryMessenger? = null` |
| [`BasicMessageChannel.send`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L235) | `P message T` |
| [`BasicMessageChannel.setMessageHandler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L243) | `P handler Future<T> Function(T?)?` |
| [`MethodChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L292) | `P name String`<br>`p codec MethodCodec = const StandardMethodCodec()`<br>`p binaryMessenger BinaryMessenger? = null` |
| [`MethodChannel.invokeMethod`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L368) | `P method String`<br>`p arguments dynamic = null` |
| [`MethodChannel.invokeListMethod`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L541) | `P method String`<br>`p arguments dynamic = null` |
| [`MethodChannel.invokeMapMethod`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L555) | `P method String`<br>`p arguments dynamic = null` |
| [`MethodChannel.setMethodCallHandler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L572) | `P handler Future<dynamic> Function(MethodCall)?` |
| [`OptionalMethodChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L627) | `P name String`<br>`p codec MethodCodec = const StandardMethodCodec()`<br>`p binaryMessenger BinaryMessenger? = null` |
| [`OptionalMethodChannel.invokeMethod`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L630) | `P method String`<br>`p arguments dynamic = null` |
| [`EventChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L651) | `P name String`<br>`p codec MethodCodec = const StandardMethodCodec()`<br>`p binaryMessenger BinaryMessenger? = null` |
| [`EventChannel.receiveBroadcastStream`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L679) | `p arguments dynamic = null` |

## `services/message_codecs.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`BinaryCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L29) | — |
| [`BinaryCodec.decodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L33) | `P message ByteData?` |
| [`BinaryCodec.encodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L36) | `P message ByteData?` |
| [`StringCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L45) | — |
| [`StringCodec.decodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L48) | `P message ByteData?` |
| [`StringCodec.encodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L56) | `P message String?` |
| [`JSONMessageCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L94) | — |
| [`JSONMessageCodec.encodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L100) | `P message Object?` |
| [`JSONMessageCodec.decodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L108) | `P message ByteData?` |
| [`JSONMethodCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L135) | — |
| [`JSONMethodCodec.encodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L139) | `P methodCall MethodCall` |
| [`JSONMethodCodec.decodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L147) | `P methodCall ByteData?` |
| [`JSONMethodCodec.decodeEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L159) | `P envelope ByteData` |
| [`JSONMethodCodec.encodeSuccessEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L191) | `P result Object?` |
| [`JSONMethodCodec.encodeErrorEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L196) | `N code String`<br>`n message String? = null`<br>`n details Object? = null` |
| [`StandardMessageCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L264) | — |
| [`StandardMessageCodec.encodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L326) | `P message Object?` |
| [`StandardMessageCodec.decodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L336) | `P message ByteData?` |
| [`StandardMessageCodec.writeValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L349) | `P buffer WriteBuffer`<br>`P value Object?` |
| [`StandardMessageCodec.readValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L471) | `P buffer ReadBuffer` |
| [`StandardMessageCodec.readValueOfType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L483) | `P type int`<br>`P buffer ReadBuffer` |
| [`StandardMessageCodec.writeSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L540) | `P buffer WriteBuffer`<br>`P value int` |
| [`StandardMessageCodec.readSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L558) | `P buffer ReadBuffer` |
| [`StandardMethodCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L593) | `p messageCodec StandardMessageCodec = const StandardMessageCodec()` |
| [`StandardMethodCodec.encodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L599) | `P methodCall MethodCall` |
| [`StandardMethodCodec.decodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L607) | `P methodCall ByteData?` |
| [`StandardMethodCodec.encodeSuccessEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L619) | `P result Object?` |
| [`StandardMethodCodec.encodeErrorEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L627) | `N code String`<br>`n message String? = null`<br>`n details Object? = null` |
| [`StandardMethodCodec.decodeEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L637) | `P envelope ByteData` |

## `services/message_codec.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`MessageCodec.encodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L21) | `P message T` |
| [`MessageCodec.decodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L26) | `P message ByteData?` |
| [`MethodCall.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L36) | `P method String`<br>`p arguments dynamic = null` |
| [`MethodCall.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L52) | — |
| [`MethodCodec.encodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L67) | `P methodCall MethodCall` |
| [`MethodCodec.decodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L70) | `P methodCall ByteData?` |
| [`MethodCodec.decodeEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L73) | `P envelope ByteData` |
| [`MethodCodec.encodeSuccessEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L85) | `P result Object?` |
| [`MethodCodec.encodeErrorEnvelope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L88) | `N code String`<br>`n message String? = null`<br>`n details Object? = null` |
| [`PlatformException.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L109) | `N code String`<br>`n message String? = null`<br>`n details dynamic = null`<br>`n stacktrace String? = null` |
| [`PlatformException.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L191) | — |
| [`MissingPluginException.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L206) | `p message String? = null` |
| [`MissingPluginException.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L213) | — |

## `services/binary_messenger.dart`

| Declaration | Inputs and omission values |
| --- | --- |
| [`BinaryMessenger.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binary_messenger.dart#L24) | — |
| [`BinaryMessenger.handlePlatformMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binary_messenger.dart#L28) | `P channel String`<br>`P data ByteData?`<br>`P callback void Function(ByteData?)?` |
| [`BinaryMessenger.send`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binary_messenger.dart#L66) | `P channel String`<br>`P message ByteData?` |
| [`BinaryMessenger.setMessageHandler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binary_messenger.dart#L72) | `P channel String`<br>`P handler Future<ByteData?>? Function(ByteData?)?` |

## Layers and scene

| Declaration | Inputs and omission values |
| --- | --- |
| [`SceneBuilder.addTexture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L539) | `P textureId int`<br>`n offset Offset = Offset.zero`<br>`n width double = 0.0`<br>`n height double = 0.0`<br>`n freeze bool = false`<br>`n filterQuality FilterQuality = FilterQuality.low` |
| [`SceneBuilder.addPlatformView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L559) | `P viewId int`<br>`n offset Offset = Offset.zero`<br>`n width double = 0.0`<br>`n height double = 0.0` |
| [`TextureLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L953) | `N rect Rect`<br>`N textureId int`<br>`n freeze bool = false`<br>`n filterQuality FilterQuality = ui.FilterQuality.low` |
| [`PlatformViewLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1006) | `N rect Rect`<br>`N viewId int` |
