English | [简体中文](../zh-CN/flutter-args-others.md) | [한국어](../ko/flutter-args-others.md)

# Flutter arguments · `animation · physics · scheduler · semantics · web · widget_previews`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

`web` and `widget_previews` only reconcile the reader boundary. Keep them out of mobile counts.

## animation · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AlwaysStoppedAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L92) | `C L92C3` | `P value T` | — |
| `AlwaysStoppedAnimation.addListener` | `M L104C3` | `P listener VoidCallback void Function() F003` | — |
| `AlwaysStoppedAnimation.removeListener` | `M L107C3` | `P listener VoidCallback void Function() F003` | — |
| `AlwaysStoppedAnimation.addStatusListener` | `M L110C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `AlwaysStoppedAnimation.removeStatusListener` | `M L113C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `AlwaysStoppedAnimation.toStringDetails` | `M L119C3` | — | — |
| [`Animatable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L35) | `C L35C3` | — | — |
| `Animatable.fromCallback` | `F L39C3` | `P callback AnimatableCallback T Function(double) F232` | — |
| `Animatable.transform` | `Ma L47C3` | `P t double` | — |
| `Animatable.evaluate` | `M L59C3` | `P animation Animation<double>` | — |
| `Animatable.animate` | `M L73C3` | `P parent Animation<double>` | — |
| `Animatable.chain` | `M L87C3` | `P parent Animatable<double>` | — |
| [`Animation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart#L146) | `C L146C3` | — | — |
| `Animation.fromValueListenable` | `F L150C3` | `P listenable ValueListenable<T>` · `n transformer ValueListenableTransformer T Function(T)? F132 →∅` | — |
| `Animation.addListener` | `Ma L205C3` | `P listener VoidCallback void Function() F003` | — |
| `Animation.removeListener` | `Ma L211C3` | `P listener VoidCallback void Function() F003` | — |
| `Animation.addStatusListener` | `Ma L220C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `Animation.removeStatusListener` | `Ma L225C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `Animation.drive` | `M L256C3` | `P child Animatable<U>` | `a346C5` |
| `Animation.toString` | `M L350C3` | — | — |
| `Animation.toStringDetails` | `M L355C3` | — | — |
| [`AnimationController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L235) | `C L235C3` | `n value double?` · `n duration Duration?` · `n reverseDuration Duration?` · `n debugLabel String?` · `n lowerBound double =0.0` · `n upperBound double =1.0` · `n animationBehavior AnimationBehavior =AnimationBehavior.normal` · `N vsync TickerProvider` | `a263C8 a264C5` |
| `AnimationController.unbounded` | `C L269C3` | `n value double =0.0` · `n duration Duration?` · `n reverseDuration Duration?` · `n debugLabel String?` · `N vsync TickerProvider` · `n animationBehavior AnimationBehavior =AnimationBehavior.preserve` | `a295C5` |
| `AnimationController.resync` | `M L337C3` | `P vsync TickerProvider` | — |
| `AnimationController.reset` | `M L388C3` | — | — |
| `AnimationController.forward` | `M L457C3` | `n from double?` | `a471C5 t!+473C9 a481C5` |
| `AnimationController.reverse` | `M L493C3` | `n from double?` | `a507C5 t!+509C9 a517C5` |
| `AnimationController.toggle` | `M L529C3` | `n from double?` | `a541C5 t!+547C9 a555C5` |
| `AnimationController.animateTo` | `M L570C3` | `P target double` · `n duration Duration?` · `n curve Curve =Curves.linear` | `a586C5 t!+588C9 a597C5` |
| `AnimationController.animateBack` | `M L606C3` | `P target double` · `n duration Duration?` · `n curve Curve =Curves.linear` | `a622C5 t!+624C9 a633C5` |
| `AnimationController.repeat` | `M L690C3` | `n min double?` · `n max double?` · `n reverse bool =false` · `n period Duration?` · `n count int?` | `a724C5 t!+726C9 a735C5 a736C5 a737C5` |
| `AnimationController.fling` | `M L752C3` | `n velocity double =1.0` · `n springDescription SpringDescription?` · `n animationBehavior AnimationBehavior?` | `a788C5` |
| `AnimationController.animateWith` | `M L799C3` | `P simulation Simulation` | `a822C5` |
| `AnimationController.animateBackWith` | `M L832C3` | `P simulation Simulation` | `a846C5` |
| `AnimationController.stop` | `M L869C3` | `n canceled bool =true` | `a887C5` |
| `AnimationController.dispose` | `M L897C3` | — | `a903C5 t!+905C9 a917C5` |
| `AnimationController.toStringDetails` | `M L950C3` | — | `a955C5` |
| [`AnimationEagerListenerMixin.didRegisterListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/listener_helpers.dart#L72) | `Mp L72C3` | — | — |
| `AnimationEagerListenerMixin.didUnregisterListener` | `Mp L76C3` | — | — |
| `AnimationEagerListenerMixin.dispose` | `M L80C3` | — | — |
| [`AnimationLazyListenerMixin.didRegisterListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/listener_helpers.dart#L21) | `Mp L21C3` | — | `a31C5` |
| `AnimationLazyListenerMixin.didUnregisterListener` | `Mp L38C3` | — | `a46C5` |
| `AnimationLazyListenerMixin.didStartListening` | `Map L53C3` | — | — |
| `AnimationLazyListenerMixin.didStopListening` | `Map L57C3` | — | — |
| [`AnimationLocalListenersMixin.didRegisterListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/listener_helpers.dart#L95) | `Map L95C3` | — | — |
| `AnimationLocalListenersMixin.didUnregisterListener` | `Map L102C3` | — | — |
| `AnimationLocalListenersMixin.addListener` | `M L109C3` | `P listener VoidCallback void Function() F003` | — |
| `AnimationLocalListenersMixin.removeListener` | `M L117C3` | `P listener VoidCallback void Function() F003` | — |
| `AnimationLocalListenersMixin.clearListeners` | `Mp L127C3` | — | — |
| `AnimationLocalListenersMixin.notifyListeners` | `Mp L138C3` | — | `a148C7` |
| [`AnimationLocalStatusListenersMixin.didRegisterListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/listener_helpers.dart#L188) | `Map L188C3` | — | — |
| `AnimationLocalStatusListenersMixin.didUnregisterListener` | `Map L195C3` | — | — |
| `AnimationLocalStatusListenersMixin.addStatusListener` | `M L202C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `AnimationLocalStatusListenersMixin.removeStatusListener` | `M L210C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `AnimationLocalStatusListenersMixin.clearStatusListeners` | `Mp L220C3` | — | — |
| `AnimationLocalStatusListenersMixin.notifyStatusListeners` | `Mp L231C3` | `P status AnimationStatus` | `a246C9` |
| [`AnimationMax.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L717) | `C L717C3` | `P first Animation<T>` · `P next Animation<T>` | — |
| [`AnimationMean.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L704) | `C L704C3` | `N left Animation<double>` · `N right Animation<double>` | — |
| [`AnimationMin.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L732) | `C L732C3` | `P first Animation<T>` · `P next Animation<T>` | — |
| [`AnimationStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_style.dart#L30) | `C L30C3` | `n curve Curve?` · `n duration Duration?` · `n reverseCurve Curve?` · `n reverseDuration Duration?` | — |
| `AnimationStyle.copyWith` | `M L51C3` | `n curve Curve?` · `n duration Duration?` · `n reverseCurve Curve?` · `n reverseDuration Duration?` | — |
| `AnimationStyle.merge` | `M L67C3` | `P other AnimationStyle?` | — |
| `AnimationStyle.lerp` | `Ms L86C3` | `P a AnimationStyle?` · `P b AnimationStyle?` · `P t double` | — |
| `AnimationStyle.==` | `M L116C3` | `P other Object` | — |
| `AnimationStyle.debugFillProperties` | `M L134C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimationWithParentMixin.addListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L143) | `M L143C3` | `P listener VoidCallback void Function() F003` | — |
| `AnimationWithParentMixin.removeListener` | `M L148C3` | `P listener VoidCallback void Function() F003` | — |
| `AnimationWithParentMixin.addStatusListener` | `M L153C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |
| `AnimationWithParentMixin.removeStatusListener` | `M L158C3` | `P listener AnimationStatusListener void Function(AnimationStatus) F036` | — |

## animation · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`CatmullRomCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L931) | `C L931C3` | `P controlPoints List<Offset>` · `n tension double =0.0` | `a953C7` |
| `CatmullRomCurve.precompute` | `C L967C3` | `P controlPoints List<Offset>` · `n tension double =0.0` | `a972C7` |
| `CatmullRomCurve.validateControlPoints` | `Ms L1042C3` | `P controlPoints List<Offset>?` · `n tension double =0.0` · `n reasons List<String>?` | `a1061C7 a1069C7 a1085C9 a1095C9 a1124C7 a1147C9 a1165C9` |
| `CatmullRomCurve.transformInternal` | `M L1185C3` | `P t double` | — |
| [`CatmullRomSpline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L716) | `C L716C3` | `P controlPoints List<Offset>` · `n tension double =0.0` · `n startHandle Offset?` · `n endHandle Offset?` | `a747C8 a748C8 a749C8` |
| `CatmullRomSpline.precompute` | `C L757C3` | `P controlPoints List<Offset>` · `n tension double =0.0` · `n startHandle Offset?` · `n endHandle Offset?` | `a766C8 a767C8 a768C8` |
| `CatmullRomSpline.transformInternal` | `M L884C3` | `P t double` | — |
| [`ColorTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L402) | `C L402C3` | `n begin Color? ↑∅` · `n end Color? ↑∅` | — |
| `ColorTween.lerp` | `M L413C3` | `P t double` | — |
| [`CompoundAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L639) | `C L639C3` | `N first Animation<T>` · `N next Animation<T>` | — |
| `CompoundAnimation.didStartListening` | `M L651C3` | — | — |
| `CompoundAnimation.didStopListening` | `M L659C3` | — | — |
| `CompoundAnimation.toString` | `M L674C3` | — | — |
| [`ConstantTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L517) | `C L517C3` | `P value T` | — |
| `ConstantTween.lerp` | `M L520C3` | `P t double` | — |
| `ConstantTween.toString` | `M L524C3` | — | — |
| [`Cubic.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L366) | `C L366C3` | `P a double` · `P b double` · `P c double` · `P d double` | — |
| `Cubic.transformInternal` | `M L402C3` | `P t double` | `t405C7` |
| `Cubic.toString` | `M L429C3` | — | — |
| [`Curve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L76) | `C L76C3` | — | — |
| `Curve.transform` | `M L80C3` | `P t double` | — |
| [`Curve2D.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L549) | `C L549C3` | — | — |
| `Curve2D.generateSamples` | `M L553C3` | `n start double =0.0` · `n end double =1.0` · `n tolerance double =1e-10` | `a587C5` |
| `Curve2D.findInverse` | `M L638C3` | `P x double` | — |
| [`Curve2DSample.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L677) | `C L677C3` | `P t double` · `P value Offset` | — |
| `Curve2DSample.toString` | `M L686C3` | — | — |
| [`CurvedAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L388) | `C L388C3` | `N parent Animation<double>` · `N curve Curve` · `n reverseCurve Curve?` | `a390C5` |
| `CurvedAnimation.dispose` | `M L437C3` | — | `a439C5` |
| `CurvedAnimation.toString` | `M L471C3` | — | — |
| [`CurveTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L558) | `C L558C3` | `N curve Curve` | — |
| `CurveTween.transform` | `M L564C3` | `P t double` | `a567C7` |
| `CurveTween.toString` | `M L573C3` | — | — |

## animation · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ElasticInCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1338) | `C L1338C3` | `p period double =0.4` | — |
| `ElasticInCurve.transformInternal` | `M L1346C3` | `P t double` | — |
| `ElasticInCurve.toString` | `M L1353C3` | — | — |
| [`ElasticInOutCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1394) | `C L1394C3` | `p period double =0.4` | — |
| `ElasticInOutCurve.transformInternal` | `M L1402C3` | `P t double` | — |
| `ElasticInOutCurve.toString` | `M L1413C3` | — | — |
| [`ElasticOutCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1366) | `C L1366C3` | `p period double =0.4` | — |
| `ElasticOutCurve.transformInternal` | `M L1374C3` | `P t double` | — |
| `ElasticOutCurve.toString` | `M L1380C3` | — | — |

## animation · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FlippedCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1238) | `C L1238C3` | `P curve Curve` | — |
| `FlippedCurve.transformInternal` | `M L1244C3` | `P t double` | — |
| `FlippedCurve.toString` | `M L1247C3` | — | — |
| [`FlippedTweenSequence.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L107) | `C L107C3` | `P items List<TweenSequenceItem<double>>` | — |
| `FlippedTweenSequence.transform` | `M L116C3` | `P t double` | — |

## animation · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Interval.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L159) | `C L159C3` | `P begin double` · `P end double` · `n curve Curve =Curves.linear` | — |
| `Interval.transformInternal` | `M L175C3` | `P t double` | `a177C5 a178C5 a179C5 a180C5 a181C5` |
| `Interval.toString` | `M L189C3` | — | — |
| [`IntTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L474) | `C L474C3` | `n begin int? ↑∅` · `n end int? ↑∅` | — |
| `IntTween.lerp` | `M L483C3` | `P t double` | — |

## animation · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ParametricCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L27) | `C L27C3` | — | — |
| `ParametricCurve.transform` | `M L31C3` | `P t double` | `a41C5` |
| `ParametricCurve.transformInternal` | `Mp L45C3` | `P t double` | `t50C5` |
| `ParametricCurve.toString` | `M L53C3` | — | — |
| [`ProxyAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L179) | `C L179C3` | `p animation Animation<double>?` | — |
| `ProxyAnimation.didStartListening` | `M L227C3` | — | — |
| `ProxyAnimation.didStopListening` | `M L235C3` | — | — |
| `ProxyAnimation.toString` | `M L249C3` | — | — |

## animation · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`RectTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L448) | `C L448C3` | `n begin Rect? ↑∅` · `n end Rect? ↑∅` | — |
| `RectTween.lerp` | `M L454C3` | `P t double` | — |
| [`ReverseAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L275) | `C L275C3` | `P parent Animation<double>` | — |
| `ReverseAnimation.addListener` | `M L281C3` | `P listener VoidCallback void Function() F003` | — |
| `ReverseAnimation.removeListener` | `M L287C3` | `P listener VoidCallback void Function() F003` | — |
| `ReverseAnimation.didStartListening` | `M L293C3` | — | — |
| `ReverseAnimation.didStopListening` | `M L298C3` | — | — |
| `ReverseAnimation.toString` | `M L322C3` | — | — |
| [`ReverseTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L378) | `C L378C3` | `P parent Tween<T>` | — |
| `ReverseTween.lerp` | `M L388C3` | `P t double` | — |

## animation · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`SawTooth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L131) | `C L131C3` | `P count int` | — |
| `SawTooth.transformInternal` | `M L137C3` | `P t double` | — |
| `SawTooth.toString` | `M L143C3` | — | — |
| [`SizeTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L427) | `C L427C3` | `n begin Size? ↑∅` · `n end Size? ↑∅` | — |
| `SizeTween.lerp` | `M L433C3` | `P t double` | — |
| [`Split.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L214) | `C L214C3` | `P split double` · `n beginCurve Curve =Curves.linear` · `n endCurve Curve =Curves.easeOutCubic` | — |
| `Split.transform` | `M L237C3` | `P t double` | `a239C5 a240C5` |
| `Split.toString` | `M L261C3` | — | — |
| [`StepTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L502) | `C L502C3` | `n begin int? ↑∅` · `n end int? ↑∅` | — |
| `StepTween.lerp` | `M L511C3` | `P t double` | — |

## animation · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ThreePointCubic.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L454) | `C L454C3` | `P a1 Offset` · `P b1 Offset` · `P midpoint Offset` · `P a2 Offset` · `P b2 Offset` | — |
| `ThreePointCubic.transformInternal` | `M L495C3` | `P t double` | — |
| `ThreePointCubic.toString` | `M L521C3` | — | — |
| [`Threshold.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L271) | `C L271C3` | `P threshold double` | — |
| `Threshold.transformInternal` | `M L279C3` | `P t double` | `a281C5 a282C5` |
| [`TrainHoppingAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L508) | `C L508C3` | `P _currentTrain Animation<double>` · `P _nextTrain Animation<double>?` · `n onSwitchedTrain VoidCallback void Function()? F001` | `a518C5 a526C9 a533C5` |
| `TrainHoppingAnimation.dispose` | `M L599C3` | — | `a603C5 a604C5` |
| `TrainHoppingAnimation.toString` | `M L615C3` | — | — |
| [`Tween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L268) | `C L268C3` | `n begin T?` · `n end T?` | — |
| `Tween.lerp` | `Mp L287C3` | `P t double` | `a297C5 a298C5 a299C5 t!+309C9 t!+327C9` |
| `Tween.transform` | `M L349C3` | `P t double` | — |
| `Tween.toString` | `M L372C3` | — | — |
| [`TweenSequence.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L46) | `C L46C3` | `P items List<TweenSequenceItem<T>>` | `a53C53 a60C5` |
| `TweenSequence.transform` | `M L79C3` | `P t double` | `a81C5 t91C5` |
| `TweenSequence.toString` | `M L94C3` | — | — |
| [`TweenSequenceItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L122) | `C L122C3` | `N tween Animatable<T>` · `N weight double` | `a125C74` |

## physics · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`BoundedFrictionSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/friction_simulation.dart#L173) | `C L173C3` | `P drag double` · `P position double` · `P velocity double` · `P _minX double` · `P _maxX double` | `a181C7` |
| `BoundedFrictionSimulation.x` | `M L186C3` | `P time double` | — |
| `BoundedFrictionSimulation.isDone` | `M L191C3` | `P time double` | — |
| `BoundedFrictionSimulation.toString` | `M L198C3` | — | — |

## physics · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ClampedSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/clamped_simulation.dart#L29) | `C L29C3` | `P simulation Simulation` · `n xMin double =double.negativeInfinity→-Infinity` · `n xMax double =double.infinity→Infinity` · `n dxMin double =double.negativeInfinity→-Infinity` · `n dxMax double =double.infinity→Infinity` | `a39C8 a40C8` |
| `ClampedSimulation.x` | `M L58C3` | `P time double` | — |
| `ClampedSimulation.dx` | `M L61C3` | `P time double` | — |
| `ClampedSimulation.isDone` | `M L64C3` | `P time double` | — |
| `ClampedSimulation.toString` | `M L67C3` | — | — |

## physics · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FrictionSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/friction_simulation.dart#L36) | `C L36C3` | `P drag double` · `P position double` · `P velocity double` · `n tolerance Tolerance ↑=Tolerance.defaultTolerance` · `n constantDeceleration double =0.0` | — |
| `FrictionSimulation.through` | `F L60C3` | `P startPosition double` · `P endPosition double` · `P startVelocity double` · `P endVelocity double` | `a77C5 a78C5 a79C5` |
| `FrictionSimulation.x` | `M L117C3` | `P time double` | — |
| `FrictionSimulation.dx` | `M L128C3` | `P time double` | — |
| `FrictionSimulation.timeAtX` | `M L144C3` | `P x double` | — |
| `FrictionSimulation.isDone` | `M L157C3` | `P time double` | — |
| `FrictionSimulation.toString` | `M L162C3` | — | — |

## physics · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`GravitySimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/gravity_simulation.dart#L57) | `C L57C3` | `P acceleration double` · `P distance double` · `P endDistance double` · `P velocity double` | `a72C7` |
| `GravitySimulation.x` | `M L83C3` | `P time double` | — |
| `GravitySimulation.dx` | `M L86C3` | `P time double` | — |
| `GravitySimulation.isDone` | `M L89C3` | `P time double` | — |
| `GravitySimulation.toString` | `M L92C3` | — | — |

## physics · N

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`nearEqual`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/utils.dart#L5) | `T L5C1` | `P a double?` · `P b double?` · `P epsilon double` | `a+11C3` |
| [`nearZero`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/utils.dart#L18) | `T L18C1` | `P a double` · `P epsilon double` | — |

## physics · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ScrollSpringSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L271) | `C L271C3` | `P spring SpringDescription` · `P start double` · `P end double` · `P velocity double` · `n tolerance Tolerance ↑=Tolerance.defaultTolerance` | — |
| `ScrollSpringSimulation.x` | `M L278C3` | `P time double` | — |
| [`Simulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/simulation.dart#L37) | `C L37C3` | `n tolerance Tolerance =Tolerance.defaultTolerance` | — |
| `Simulation.x` | `Ma L40C3` | `P time double` | — |
| `Simulation.dx` | `Ma L43C3` | `P time double` | — |
| `Simulation.isDone` | `Ma L46C3` | `P time double` | — |
| `Simulation.toString` | `M L58C3` | — | — |
| [`SpringDescription.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L24) | `C L24C3` | `N mass double` · `N stiffness double` · `N damping double` | — |
| `SpringDescription.withDampingRatio` | `C L29C3` | `N mass double` · `N stiffness double` · `n ratio double =1.0` | — |
| `SpringDescription.withDurationAndBounce` | `F L46C3` | `n duration Duration =Duration(milliseconds 500)` · `n bounce double =0.0` | `a74C5` |
| `SpringDescription.toString` | `M L156C3` | — | — |
| [`SpringSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L205) | `C L205C3` | `P spring SpringDescription` · `P start double` · `P end double` · `P velocity double` · `n snapToEnd bool =false` · `n tolerance Tolerance ↑=Tolerance.defaultTolerance` | — |
| `SpringSimulation.x` | `M L239C3` | `P time double` | — |
| `SpringSimulation.dx` | `M L248C3` | `P time double` | — |
| `SpringSimulation.isDone` | `M L257C3` | `P time double` | — |
| `SpringSimulation.toString` | `M L263C3` | — | — |

## physics · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Tolerance.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/tolerance.dart#L10) | `C L10C3` | `n distance double =_epsilonDefault→0.001` · `n time double =_epsilonDefault→0.001` · `n velocity double =_epsilonDefault→0.001` | — |
| `Tolerance.toString` | `M L46C3` | — | — |

## scheduler · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugAssertAllSchedulerVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/debug.dart#L72) | `T L72C1` | `P reason String` | `a+80C3 t!+82C7` |
| [`defaultSchedulingStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L1463) | `T L1463C1` | `N priority int` · `N scheduler SchedulerBinding` | — |

## scheduler · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`PerformanceModeRequestHandle.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L222) | `M L222C3` | — | `a227C5 a228C5` |
| [`Priority.+`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/priority.dart#L35) | `M L35C3` | `P offset int` | — |
| `Priority.-` | `M L48C3` | `P offset int` | — |

## scheduler · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`SchedulerBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L253) | `M L253C3` | — | — |
| `SchedulerBinding.addTimingsCallback` | `M L275C3` | `P callback TimingsCallback void Function(List<FrameTiming>) F163` | `a326C7 a329C5` |
| `SchedulerBinding.removeTimingsCallback` | `M L332C3` | `P callback TimingsCallback void Function(List<FrameTiming>) F163` | `a334C5` |
| `SchedulerBinding.initServiceExtensions` | `M L373C3` | — | — |
| `SchedulerBinding.resetInternalState` | `Mt L400C3` | — | — |
| `SchedulerBinding.handleAppLifecycleStateChanged` | `Mp L408C3` | `P state AppLifecycleState` | — |
| `SchedulerBinding.scheduleTask` | `M L445C3` | `P task TaskCallback FutureOr<T> Function() F202` · `P priority Priority` · `n debugLabel String?` · `n flow Flow?` | — |
| `SchedulerBinding.unlocked` | `M L483C3` | — | — |
| `SchedulerBinding.handleEventLoopCallback` | `Mt L514C3` | — | `a534C9` |
| `SchedulerBinding.scheduleFrameCallback` | `M L578C3` | `P callback FrameCallback void Function(Duration) F037` · `n rescheduling bool =false` · `n scheduleNewFrame bool =true` | — |
| `SchedulerBinding.cancelFrameCallbackWithId` | `M L626C3` | `P id int` | `a634C5` |
| `SchedulerBinding.debugAssertNoTransientCallbacks` | `M L639C3` | `P reason String` | `a660C5` |
| `SchedulerBinding.debugAssertNoPendingPerformanceModeRequests` | `M L698C3` | `P reason String` | `a703C5 t!+705C9` |
| `SchedulerBinding.debugAssertNoTimeDilation` | `M L712C3` | `P reason String` | `a717C5 t!+719C9` |
| `SchedulerBinding.debugPrintTransientCallbackRegistrationStack` | `Ms L726C3` | — | `a746C5` |
| `SchedulerBinding.addPersistentFrameCallback` | `M L766C3` | `P callback FrameCallback void Function(Duration) F037` | — |
| `SchedulerBinding.addPostFrameCallback` | `M L790C3` | `P callback FrameCallback void Function(Duration) F037` · `n debugLabel String ="callback"` | `a822C5` |
| `SchedulerBinding.ensureFrameCallbacksRegistered` | `Mp L888C3` | — | — |
| `SchedulerBinding.ensureVisualUpdate` | `M L896C3` | — | — |
| `SchedulerBinding.scheduleFrame` | `M L922C3` | — | `a953C5` |
| `SchedulerBinding.scheduleForcedFrame` | `M L964C3` | — | `a988C5` |
| `SchedulerBinding.scheduleWarmUpFrame` | `M L1001C3` | — | `a+1053C9 a+1057C9` |
| `SchedulerBinding.resetEpoch` | `M L1089C3` | — | — |
| `SchedulerBinding.handleBeginFrame` | `M L1206C3` | `P rawTimeStamp Duration?` | `a1237C5 a1256C5` |
| `SchedulerBinding.requestPerformanceMode` | `M L1282C3` | `P mode DartPerformanceMode` | `a1297C7 a1300C7` |
| `SchedulerBinding.debugGetRequestedPerformanceMode` | `M L1320C3` | — | — |
| `SchedulerBinding.handleDrawFrame` | `M L1332C3` | — | `a1342C5 a1370C7` |

## scheduler · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Ticker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L79) | `C L79C3` | `P _onTick TickerCallback void Function(Duration) F037` · `n debugLabel String?` | `a85C5 a89C5` |
| `Ticker.start` | `M L169C3` | — | `a186C5 t!+188C9 a198C5` |
| `Ticker.describeForError` | `M L210C3` | `P name String` | — |
| `Ticker.stop` | `M L217C3` | `n canceled bool =false` | `a242C5` |
| `Ticker.scheduleTick` | `Mp L287C3` | `n rescheduling bool =false` | `a292C5 a293C5` |
| `Ticker.unscheduleTick` | `Mp L306C3` | — | `a318C5` |
| `Ticker.absorbTicker` | `M L321C3` | `P originalTicker Ticker` | `a331C5 a332C5 a333C5 a334C5 a335C5` |
| `Ticker.dispose` | `M L352C3` | — | `a364C5 a368C7 a372C5` |
| `Ticker.toString` | `M L387C3` | `n debugIncludeStack bool =false` | `a391C5 a396C5` |
| [`TickerCanceled.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L537) | `C L537C3` | `p ticker Ticker?` | — |
| `TickerCanceled.toString` | `M L546C3` | — | — |
| [`TickerFuture.complete`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L436) | `C L436C3` | — | — |
| `TickerFuture.whenCompleteOrCancel` | `M L464C3` | `P callback VoidCallback void Function() F003` | — |
| `TickerFuture.asStream` | `M L500C3` | — | — |
| `TickerFuture.catchError` | `M L505C3` | `P onError Function` · `n test bool Function(Object)? F152` | — |
| `TickerFuture.then` | `M L510C3` | `P onValue FutureOr<R> Function(void) F201` · `n onError Function?` | — |
| `TickerFuture.timeout` | `M L515C3` | `P timeLimit Duration` · `n onTimeout FutureOr<void> Function()? F083` | — |
| `TickerFuture.whenComplete` | `M L520C3` | `P action dynamic Function() F295` | — |
| `TickerFuture.toString` | `M L525C3` | — | — |
| [`TickerProvider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L44) | `C L44C3` | — | — |
| `TickerProvider.createTicker` | `Ma L48C3` | `P onTick TickerCallback void Function(Duration) F037` | — |
| [`timeDilation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L40) | `S L40C1` | `P value double` | `a+46C3` |

## semantics · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AnnounceSemanticsEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L96) | `C L96C3` | `P message String` · `P textDirection TextDirection` · `P viewId int` · `n assertiveness Assertiveness =Assertiveness.polite` | — |
| `AnnounceSemanticsEvent.getDataMap` | `M L122C3` | — | — |
| [`AttributedString.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L873) | `C L873C3` | `P string String` · `n attributes List<StringAttribute> =list[]` | `a881C7 a882C7 a!+884C11` |
| `AttributedString.+` | `M L900C3` | `P other AttributedString` | — |
| `AttributedString.==` | `M L929C3` | `P other Object` | — |
| `AttributedString.toString` | `M L941C3` | — | — |
| [`AttributedStringProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L950) | `C L950C3` | `P name String` · `P value AttributedString?` · `n showName bool ↑=true` · `n showWhenEmpty bool =false` · `n defaultValue Object? ↑=kNoDefaultValue` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` · `n description String? ↑∅` | — |
| `AttributedStringProperty.valueToString` | `M L973C3` | `n parentConfiguration TextTreeConfiguration?` | — |

## semantics · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ChildSemanticsConfigurationsResultBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L724) | `C L724C3` | — | — |
| `ChildSemanticsConfigurationsResultBuilder.markAsMergeUp` | `M L730C3` | `P config SemanticsConfiguration` | — |
| `ChildSemanticsConfigurationsResultBuilder.markAsSiblingMergeGroup` | `M L737C3` | `P configs List<SemanticsConfiguration>` | — |
| `ChildSemanticsConfigurationsResultBuilder.build` | `M L745C3` | — | `a747C5 a!+753C9` |
| [`CustomSemanticsAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L790) | `C L790C3` | `N label String` | `a794C7` |
| `CustomSemanticsAction.overridingAction` | `C L798C3` | `N hint String` · `N action SemanticsAction` | `a805C8` |
| `CustomSemanticsAction.==` | `M L820C3` | `P other Object` | — |
| `CustomSemanticsAction.toString` | `M L831C3` | — | — |
| `CustomSemanticsAction.getIdentifier` | `Ms L842C3` | `P action CustomSemanticsAction` | — |
| `CustomSemanticsAction.getAction` | `Ms L853C3` | `P id int` | — |
| `CustomSemanticsAction.resetForTests` | `Mst L858C3` | — | `a861C5` |

## semantics · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugResetSemanticsIdCounter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L2846) | `T L2846C1` | — | — |

## semantics · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FocusSemanticEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L233) | `C L233C3` | — | — |
| `FocusSemanticEvent.getDataMap` | `M L236C3` | — | — |

## semantics · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`LongPressSemanticsEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L154) | `C L154C3` | — | — |
| `LongPressSemanticsEvent.getDataMap` | `M L157C3` | — | — |

## semantics · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`OrdinalSortKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L7306) | `C L7306C3` | `P order double` · `n name String? ↑∅` | `a7310C7 a7311C7` |
| `OrdinalSortKey.doCompare` | `M L7321C3` | `P other OrdinalSortKey` | — |
| `OrdinalSortKey.debugFillProperties` | `M L7329C3` | `P properties DiagnosticPropertiesBuilder` | — |

## semantics · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`SemanticsBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/binding.dart#L24) | `M L24C3` | — | — |
| `SemanticsBinding.addSemanticsEnabledListener` | `M L75C3` | `P listener VoidCallback void Function() F003` | — |
| `SemanticsBinding.removeSemanticsEnabledListener` | `M L86C3` | `P listener VoidCallback void Function() F003` | — |
| `SemanticsBinding.addSemanticsActionListener` | `M L99C3` | `P listener ValueSetter void Function(SemanticsActionEvent) F177` | — |
| `SemanticsBinding.removeSemanticsActionListener` | `M L108C3` | `P listener ValueSetter void Function(SemanticsActionEvent) F177` | — |
| `SemanticsBinding.getRectOfSemanticsNodeInViewCoordinates` | `M L113C3` | `P viewId int` · `P nodeId int` | — |
| `SemanticsBinding.ensureSemantics` | `M L134C3` | — | `a145C5 a147C5` |
| `SemanticsBinding.performSemanticsAction` | `Map L192C3` | `P action SemanticsActionEvent` | — |
| `SemanticsBinding.handleAccessibilityFeaturesChanged` | `Mp L218C3` | — | — |
| `SemanticsBinding.createSemanticsUpdateBuilder` | `M L227C3` | — | — |
| [`SemanticsConfiguration.getActionHandler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6006) | `M L6006C3` | `P action SemanticsAction` | — |
| `SemanticsConfiguration.tagsChildrenWith` | `M L6899C3` | `P tag SemanticsTag` | — |
| `SemanticsConfiguration.addTagForChildren` | `M L6905C3` | `P tag SemanticsTag` | — |
| `SemanticsConfiguration.isCompatibleWith` | `M L6948C3` | `P other SemanticsConfiguration?` | — |
| `SemanticsConfiguration.absorb` | `M L7004C3` | `P child SemanticsConfiguration` | `a7016C5` |
| `SemanticsConfiguration.copy` | `M L7121C3` | — | — |
| [`SemanticsData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1102) | `C L1102C3` | `N flagsCollection SemanticsFlags` · `N actions int` · `N identifier String` · `N traversalParentIdentifier Object?` · `N traversalChildIdentifier Object?` · `N attributedLabel AttributedString` · `N attributedValue AttributedString` · `N attributedIncreasedValue AttributedString` · `N attributedDecreasedValue AttributedString` · `N attributedHint AttributedString` · `N tooltip String` · `N textDirection TextDirection?` · `N rect Rect` · `N textSelection TextSelection?` · `N scrollIndex int?` · `N scrollChildCount int?` · `N scrollPosition double?` · `N scrollExtentMax double?` · `N scrollExtentMin double?` · `N platformViewId int?` · `N maxValueLength int?` · `N currentValueLength int?` · `N headingLevel int` · `N linkUrl Uri?` · `N role SemanticsRole` · `N controlsNodes Set<String>?` · `N validationResult SemanticsValidationResult` · `N hitTestBehavior SemanticsHitTestBehavior` · `N inputType SemanticsInputType` · `N locale Locale?` · `N minValue String?` · `N maxValue String?` · `n tags Set<SemanticsTag>?` · `n transform Matrix4?` · `n customSemanticsActionIds List<int>?` | `a1141C8 a1145C8 a1149C8 a1153C8 a1157C8 a1161C8 a1165C8 a1166C8` |
| `SemanticsData.hasFlag` | `Md L1422C3` | `P flag SemanticsFlag` | — |
| `SemanticsData.hasAction` | `M L1429C3` | `P action SemanticsAction` | — |
| `SemanticsData.toJson` | `M L1432C3` | — | — |
| `SemanticsData.toStringShort` | `M L1464C3` | — | — |
| `SemanticsData.debugFillProperties` | `M L1467C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `SemanticsData.==` | `M L1542C3` | `P other Object` | — |
| [`SemanticsEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L35) | `C L35C3` | `P type String` | — |
| `SemanticsEvent.toMap` | `M L47C3` | `n nodeId int?` | — |
| `SemanticsEvent.getDataMap` | `Ma L61C3` | — | — |
| `SemanticsEvent.toString` | `M L64C3` | — | — |
| [`SemanticsHandle.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/binding.dart#L270) | `M L270C3` | — | `a276C5` |
| [`SemanticsHintOverrides.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1662) | `C L1662C3` | `n onTapHint String?` · `n onLongPressHint String?` | `a1664C7 a1665C7` |
| `SemanticsHintOverrides.==` | `M L1695C3` | `P other Object` | — |
| `SemanticsHintOverrides.debugFillProperties` | `M L1705C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SemanticsLabelBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1015) | `C L1015C3` | `n separator String =" "` · `n textDirection TextDirection?` | — |
| `SemanticsLabelBuilder.addPart` | `M L1029C3` | `P label String` · `n textDirection TextDirection?` | — |
| `SemanticsLabelBuilder.build` | `M L1045C3` | — | — |
| `SemanticsLabelBuilder.clear` | `M L1086C3` | — | — |
| [`SemanticsNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L2859) | `C L2859C3` | `n key Key?` · `n showOnScreen VoidCallback void Function()? F001` | — |
| `SemanticsNode.root` | `C L2865C3` | `n key Key?` · `n showOnScreen VoidCallback void Function()? F001` · `N owner SemanticsOwner` | — |
| `SemanticsNode.visitChildren` | `M L3181C3` | `P visitor SemanticsNodeVisitor bool Function(SemanticsNode) F284` | — |
| `SemanticsNode.attach` | `Mt L3328C3` | `P owner SemanticsOwner` | `a3331C5` |
| `SemanticsNode.detach` | `Mt L3351C3` | — | `a3354C5 a3355C5 a3356C5 a3385C5` |
| `SemanticsNode.isTagged` | `M L3483C3` | `P tag SemanticsTag` | — |
| `SemanticsNode.hasFlag` | `Md L3493C3` | `P flag SemanticsFlag` | — |
| `SemanticsNode.updateWith` | `M L3803C3` | `N config SemanticsConfiguration?` · `n childrenInInversePaintOrder List<SemanticsNode>?` | `a3821C5 a3885C5 a3889C5` |
| `SemanticsNode.getSemanticsData` | `M L3895C3` | — | `a+3958C9` |
| `SemanticsNode.sendEvent` | `M L4459C3` | `P event SemanticsEvent` | — |
| `SemanticsNode.toStringShort` | `M L4497C3` | — | — |
| `SemanticsNode.debugFillProperties` | `M L4500C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `SemanticsNode.toStringDeep` | `M L4637C3` | `n prefixLineOne String =""` · `n prefixOtherLines String?` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` · `n childOrder DebugSemanticsDumpOrder =DebugSemanticsDumpOrder.traversalOrder` · `n wrapWidth int =65` | — |
| `SemanticsNode.toDiagnosticsNode` | `M L4657C3` | `n name String?` · `n style DiagnosticsTreeStyle? =DiagnosticsTreeStyle.sparse` · `n childOrder DebugSemanticsDumpOrder =DebugSemanticsDumpOrder.traversalOrder` | — |
| `SemanticsNode.debugDescribeChildren` | `M L4671C3` | `n childOrder DebugSemanticsDumpOrder =DebugSemanticsDumpOrder.traversalOrder` | — |
| `SemanticsNode.debugListChildrenInOrder` | `M L4682C3` | `P childOrder DebugSemanticsDumpOrder` | — |
| `SemanticsNode.toJson` | `M L4694C3` | — | — |
| [`SemanticsOwner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5020) | `C L5020C3` | `N onSemanticsUpdate SemanticsUpdateCallback void Function(SemanticsUpdate) F317` | `a5022C5` |
| `SemanticsOwner.getSemanticsNode` | `M L5044C3` | `P id int` | — |
| `SemanticsOwner.dispose` | `M L5047C3` | — | `a5049C5` |
| `SemanticsOwner.sendSemanticsUpdate` | `M L5058C3` | — | `a5061C5 t!+5101C7 a5136C9 a5137C9 a5139C11 a5184C11 a5252C7` |
| `SemanticsOwner.performAction` | `M L5320C3` | `P id int` · `P action SemanticsAction` · `p args Object?` | — |
| `SemanticsOwner.performActionAt` | `M L5386C3` | `P position Offset` · `P action SemanticsAction` · `p args Object?` | — |
| `SemanticsOwner.toString` | `M L5409C3` | — | — |
| [`SemanticsProperties.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1720) | `C L1720C3` | `n enabled bool?` · `n checked bool?` · `n mixed bool?` · `n expanded bool?` · `n selected bool?` · `n toggled bool?` · `n button bool?` · `n link bool?` · `n linkUrl Uri?` · `n header bool?` · `n headingLevel int?` · `n textField bool?` · `n slider bool?` · `n keyboardKey bool?` · `n readOnly bool?` · `nd focusable bool?` · `n focused bool?` · `n accessibilityFocusBlockType AccessibilityFocusBlockType?` · `n inMutuallyExclusiveGroup bool?` · `n hidden bool?` · `n obscured bool?` · `n multiline bool?` · `n scopesRoute bool?` · `n namesRoute bool?` · `n image bool?` · `n liveRegion bool?` · `n isRequired bool?` · `n maxValueLength int?` · `n currentValueLength int?` · `n identifier String?` · `n traversalParentIdentifier Object?` · `n traversalChildIdentifier Object?` · `n label String?` · `n attributedLabel AttributedString?` · `n value String?` · `n attributedValue AttributedString?` · `n increasedValue String?` · `n attributedIncreasedValue AttributedString?` · `n decreasedValue String?` · `n attributedDecreasedValue AttributedString?` · `n hint String?` · `n tooltip String?` · `n attributedHint AttributedString?` · `n hintOverrides SemanticsHintOverrides?` · `n textDirection TextDirection?` · `n sortKey SemanticsSortKey?` · `n tagForChildren SemanticsTag?` · `n role SemanticsRole?` · `n controlsNodes Set<String>?` · `n inputType SemanticsInputType?` · `n validationResult SemanticsValidationResult =SemanticsValidationResult.none` · `n hitTestBehavior SemanticsHitTestBehavior?` · `n onTap VoidCallback void Function()? F001` · `n onLongPress VoidCallback void Function()? F001` · `n onScrollLeft VoidCallback void Function()? F001` · `n onScrollRight VoidCallback void Function()? F001` · `n onScrollUp VoidCallback void Function()? F001` · `n onScrollDown VoidCallback void Function()? F001` · `n onIncrease VoidCallback void Function()? F001` · `n onDecrease VoidCallback void Function()? F001` · `n onCopy VoidCallback void Function()? F001` · `n onCut VoidCallback void Function()? F001` · `n onPaste VoidCallback void Function()? F001` · `n onMoveCursorForwardByCharacter MoveCursorHandler void Function(bool)? F002` · `n onMoveCursorBackwardByCharacter MoveCursorHandler void Function(bool)? F002` · `n onMoveCursorForwardByWord MoveCursorHandler void Function(bool)? F002` · `n onMoveCursorBackwardByWord MoveCursorHandler void Function(bool)? F002` · `n onSetSelection SetSelectionHandler void Function(TextSelection)? F078` · `n onSetText SetTextHandler void Function(String)? F006` · `n onDidGainAccessibilityFocus VoidCallback void Function()? F001` · `n onDidLoseAccessibilityFocus VoidCallback void Function()? F001` · `n onFocus VoidCallback void Function()? F001` · `n onDismiss VoidCallback void Function()? F001` · `n onExpand VoidCallback void Function()? F001` · `n onCollapse VoidCallback void Function()? F001` · `n customSemanticsActions Map<CustomSemanticsAction, void Function()>?` · `n minValue String?` · `n maxValue String?` | `a1805C8 a1809C8 a1813C8 a1817C8 a1821C8 a1825C8 a1829C8` |
| `SemanticsProperties.debugFillProperties` | `M L2773C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `SemanticsProperties.toStringShort` | `M L2842C3` | — | — |
| [`SemanticsService.announce`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_service.dart#L24) | `Msd L24C3` | `P message String` · `P textDirection TextDirection` · `n assertiveness Assertiveness =Assertiveness.polite` | `a62C5` |
| `SemanticsService.sendAnnouncement` | `Ms L76C3` | `P view FlutterView` · `P message String` · `P textDirection TextDirection` · `n assertiveness Assertiveness =Assertiveness.polite` | — |
| `SemanticsService.tooltip` | `Ms L96C3` | `P message String` | — |
| [`SemanticsSortKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L7230) | `C L7230C3` | `n name String?` | — |
| `SemanticsSortKey.compareTo` | `M L7243C3` | `P other SemanticsSortKey` | `a7246C5` |
| `SemanticsSortKey.doCompare` | `Map L7268C3` | `P other SemanticsSortKey` | — |
| `SemanticsSortKey.debugFillProperties` | `M L7280C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SemanticsTag.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L662) | `C L662C3` | `P name String` | — |
| `SemanticsTag.toString` | `M L675C3` | — | — |

## semantics · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`TapSemanticEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L166) | `C L166C3` | — | — |
| `TapSemanticEvent.getDataMap` | `M L169C3` | — | — |
| [`TooltipSemanticsEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics_event.dart#L137) | `C L137C3` | `P message String` | — |
| `TooltipSemanticsEvent.getDataMap` | `M L143C3` | — | — |

## web · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`dart.Console.debug`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L133) | `Mxu L133C3` | `P data JSAny?` | — |
| `dart.Console.error` | `Mxu L134C3` | `P data JSAny?` | — |
| `dart.Console.info` | `Mxu L135C3` | `P data JSAny?` | — |
| `dart.Console.log` | `Mxu L136C3` | `P data JSAny?` | — |
| [`dart.CSSStyleSheet.insertRule`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L53) | `Mxu L53C3` | `P rule String` · `p index int ?` | — |
| [`dart.Document.createElement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L57) | `Mxu L57C3` | `P localName String` · `p options JSAny ?` | — |
| `dart.Document.createRange` | `Mxu L58C3` | — | — |
| [`dart.DOMTokenList.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L63) | `Mxu L63C3` | `P tokens String` | — |
| [`dart.Element.append`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L68) | `Mxu L68C3` | `P nodes JSAny` | — |
| `dart.Element.remove` | `Mxu L69C3` | — | — |
| [`dart.EventTarget.addEventListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L75) | `Mxu L75C3` | `P type String` · `P callback JSFunction<Function>? (EventListener)` · `p options JSAny ?` | — |
| [`dart.HTMLElement.cloneNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L82) | `Mxu L82C3` | `P deep bool` | — |
| [`dart.HTMLImageElement.decode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L96) | `Mxu L96C3` | — | — |
| [`dart.MouseEvent.preventDefault`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L107) | `Mxu L107C3` | — | — |
| [`dart.Range.selectNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L117) | `Mxu L117C3` | `P node Node` | — |
| [`dart.Selection.addRange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L121) | `Mxu L121C3` | `P range Range` | — |
| `dart.Selection.removeAllRanges` | `Mxu L122C3` | — | — |
| [`dart.Window.matchMedia`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L127) | `Mxu L127C3` | `P query String` | — |
| `dart.Window.getSelection` | `Mxu L128C3` | — | — |
| [`dart.XMLHttpRequest.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart#L140) | `Fxu L140C3` | — | — |
| `dart.XMLHttpRequest.open` | `Mxu L141C3` | `P method String` · `P url String` · `p async bool ?` · `p username String? ?` · `p password String? ?` | — |
| `dart.XMLHttpRequest.setRequestHeader` | `Mxu L142C3` | `P name String` · `P value String` | — |
| `dart.XMLHttpRequest.send` | `Mxu L143C3` | `p body JSAny? ?` | — |

## widget_previews · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MultiPreview.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart#L245) | `C L245C3` | — | — |
| `MultiPreview.transform` | `M L251C3` | — | — |
| [`MultiPreviewThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart#L408) | `C L408C3` | `P themes List<PreviewThemeData>` | — |
| `MultiPreviewThemeData.apply` | `M L415C3` | `P context BuildContext` · `P child Widget` | — |

## widget_previews · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Preview.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart#L67) | `C L67C3` | `n group String ="Default"` · `n name String?` · `n size Size?` · `n textScaleFactor double?` · `n wrapper WidgetWrapper Widget Function(Widget)? F271` · `n theme PreviewTheme PreviewThemeData Function()? F222` · `n brightness Brightness?` · `n localizations PreviewLocalizations PreviewLocalizationsData Function()? F221` | — |
| `Preview.transform` | `M L174C3` | — | — |
| `Preview.toBuilder` | `M L185C3` | — | — |
| [`PreviewBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart#L265) | `C L265C3` | — | — |
| `PreviewBuilder.addWrapper` | `M L294C3` | `P newWrapper WidgetWrapper Widget Function(Widget) F270` | — |
| `PreviewBuilder.build` | `M L313C3` | — | — |
| [`PreviewLocalizationsData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart#L330) | `C L330C3` | `n locale Locale?` · `n supportedLocales List<Locale> =list[Locale("en", "US")]` · `n localizationsDelegates Iterable<LocalizationsDelegate<Object?>>?` · `n localeListResolutionCallback LocaleListResolutionCallback Locale? Function(List<Locale>?, Iterable<Locale>)? F029` · `n localeResolutionCallback LocaleResolutionCallback Locale? Function(Locale?, Iterable<Locale>)? F030` | — |
| [`PreviewThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart#L398) | `C L398C3` | — | — |
| `PreviewThemeData.apply` | `Ma L401C3` | `P context BuildContext` · `P child Widget` | — |
