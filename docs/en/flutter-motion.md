English | [简体中文](../zh-CN/flutter-motion.md) | [한국어](../ko/flutter-motion.md)

# Flutter motion and frame evidence

[W49–W52](flutter-widget-scenarios.md), routes, physics and gesture handoff at the [SDK pin](flutter-audit.md) and [DUI baseline](https://github.com/de-novo/dui/tree/2533adf13b631aad0ce9aeac82ed48e347987050). M01–M20 are source-derived checks. This analysis ran no animations.

## Count rules before interpreting results

[Motion inputs](../../rules/input/motion-inputs.v1.json) has 80 Flutter groups with 189 entries. The 185 distinct strings comprise 71 literal paths and 114 wildcard patterns. [Verdict order](https://github.com/de-novo/dui/blob/535fc4ba0da5986bd8ff7b423559d2b352e3eeae/crates/dui-native-map/examples/bridge/surroundings/content/verdicts/motion.rs) selects the first matching group, then tries the [motion table](../../rules/input/motion.v1.json) only if none matched.

| Verdict | Groups | Literals | Patterns | First hits |
| --- | --- | --- | --- | --- |
| `converted` | 51 | 43 | 73 | 631 |
| `needs-context` | 16 | 9 | 24 | 1533 |
| `not-visual` | 11 | 17 | 18 | 1535 |
| `open` | 2 | 5 | 0 | 5 |

The first two input columns count repetitions. First hits are a separate overlap test. Take [declarations](flutter-declarations.md), remove parameter rows, deduplicate by complete SDK path and keep all 34,603 spellings. Match `*` against any substring including dots, anchoring both ends. Before table fallback 3,704 match, 89 hit multiple groups and 79 receive differing verdicts. Broad patterns include unrelated subjects. This measures rule precedence only.

Of the 71 literals, 68 appear directly in that set. The analyzer finds `widgets.AnimatedGrid.physics` and `widgets.AnimatedList.physics` on the [inherited field](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L651), and `cupertino.CupertinoSheetRoute.delegatedTransition` on the [private mixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L818). Keep all 3 as receiver paths.

| Repeated string | First group | Later group |
| --- | --- | --- |
| `widgets.ScrollPhysics.tolerance` | 3 `converted` | 37 `needs-context` |
| `physics.Simulation.tolerance` | 3 `converted` | 37 `needs-context` |
| `widgets.PageTransitionsBuilder.*` | 58 `converted` | 59 `needs-context` |
| `widgets.ModalRoute.delegatedTransition` | 58 `converted` | 59 `needs-context` |

Keep both reasons. A measured simulation can supply its tolerance, and a platform route can supply a known transition. An application callback, custom route or changing target still needs context. The 5 open paths all end in `velocity`. Resolve the drag sample, callback, units, sign and actual use before assigning a fling.

`gestures.DragEndDetails.velocity`, `gestures.LongPressEndDetails.velocity`, `gestures.ScaleEndDetails.velocity`, `gestures.TapDragEndDetails.velocity`, `widgets.DraggableDetails.velocity`

## Constant identity and value forms


Join the 43 [Curves](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1467) fields and 9 [Easing](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/motion.dart#L161) fields by qualified name. All 52 are present among the 65 easing keys. Compare numeric arguments in order. The 41 direct cubic curves match, as do both joined cubics when the final endpoint is (1, 1). `Easing.linear` is represented by the identity in place of its diagonal controls.

The other 8 fields use specialized curves. Compare `linear`, `decelerate`, [bounce](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1275) and [elastic](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1341) at intermediate points. Elastic defaults to period 0.4. The [cubic solver](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L396) accepts an x error below 0.001. Equal parameters cannot guarantee equal frame samples. Preserve overshoot until a consumer clamps it.

| Call | Rule | SDK inputs |
| --- | --- | --- |
| `CatmullRomCurve` | `through` | `controlPoints!, tension=0.0` |
| `Cubic` | `bezier` | `a!, b!, c!, d!` |
| `ElasticInCurve` | `elastic` | `period=0.4` |
| `ElasticInOutCurve` | `elastic` | `period=0.4` |
| `ElasticOutCurve` | `elastic` | `period=0.4` |
| `FlippedCurve` | `flipped` | `curve!` |
| `Interval` | `interval` | `begin!, end!, curve=Curves.linear` |
| `SawTooth` | `sawtooth` | `count!` |
| `Split` | `split` | `split!, beginCurve=Curves.linear, endCurve=Curves.easeOutCubic` |
| `ThreePointCubic` | `joined` | `a1!, b1!, midpoint!, a2!, b2!` |
| `Threshold` | `threshold` | `threshold!` |

`!` means required. The 11 calls leave the internal `$fling` and `$zoom` keys. Track [interval](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L176) begin ≤ end within [0, 1], including equal endpoints, [split](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L238) at either end, [threshold](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L280) equality, repeated [sawtooth](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L138) boundaries and [spline](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L930) shape validity separately.


## Controller, time and accessibility

| Owner | Record per run |
| --- | --- |
| [AnimationController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L230) | Required `vsync`. Default bounds [0, 1], upper ≥ lower, initial value lower unless supplied. Assigning a value stops the active run and clamps. The unbounded constructor starts at 0 between infinities. Check `dismissed`, `forward`, `reverse` and `completed` separately from active ticking. |
| [Direction and duration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L645) | Without explicit call duration, finite positive range uses absolute remaining distance divided by range times directional duration. Reverse prefers `reverseDuration` and falls back to `duration`. Infinite range uses the whole duration. Missing required duration, zero duration and zero range need separate checks. |
| [AnimationBehavior](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L59), [fling](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L773) | Group 10 calls `animationBehavior` `not-visual`. Group 11 converts `disableAnimations`. Keep both. With reduced motion and `normal`, interpolation duration scales by 0.05 and the initial fling velocity by 200. `preserve` keeps the scale at 1 and is the unbounded default. A call can override fling behavior. |
| [AnimationStyle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_style.dart#L29), [CurvedAnimation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L424) | Unspecified style values defer to the consuming widget. `noAnimation` sets both durations to zero. A direction change while moving can retain the active curve until an endpoint. Capture the parent status and effective curve, including any `reverseCurve`. |
| [repeat](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L714) | Defaults to bounds and controller duration, restart, indefinite count. Check positive period, positive finite count when supplied and min ≤ max within bounds. Starting phase uses the current value. [RepeatingAnimationBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/repeating_animation_builder.dart#L144) separately controls pause, mode and changes. |
| [TickerMode](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L25), [Ticker](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L106), [timeDilation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L37) | A muted ticker can remain active while time passes. Record frame timestamps, scheduler epoch, `timeDilation` initially 1, actual elapsed, active and muted flags, app lifecycle and view visibility. Check whether a provider participates in the mode. |
| [stop](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L886), [TickerFuture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L433) | Track start, replacement, stop, cancellation, reset, listener removal and disposal. Controller stop cancels by default. A canceled base future can remain pending while `orCancel` reports `TickerCanceled`. Disposal ends use. |

## From a change to a frame

| Source | Question at capture time |
| --- | --- |
| [ImplicitlyAnimatedWidgetState](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L390), [TweenAnimationBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tween_animation_builder.dart#L105) | Distinguish initial mount, null target, unchanged target, mutation and interruption. Existing tweens are retargeted from the evaluated value. A simultaneous curve change can affect that evaluation. Record updated identity and `onEnd` separately. |
| [Tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L267), [TweenSequence](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L45) | Keep actual type, interpolation, nullability and chaining order. Positive weights determine intervals of a nonempty sequence. A boundary belongs to the next segment, with the final endpoint evaluated on the last one. |
| [AnimatedSwitcher](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_switcher.dart#L274), [AnimatedCrossFade](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart#L123), [AnimatedSize](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_size.dart#L27) | Store runtime type and key, outgoing children, reverse progress, stacked order, layout builder, clip, focus exclusion and semantics. Rapid replacements may leave several outgoing children. |
| [AnimatedPositioned](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1129), [SlideTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L190), [FadeTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L588) | Separate parent layout changes from fractional translation of a laid out child, turns from radians, and opacity from hit testing and semantics. Evaluate alignment and `transformHitTests` in the active text direction. |
| [PageTransitionsTheme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L754), [PageRouteBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L89), [Hero](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L170) | Record navigator, platform, push or pop, primary and secondary progress, delegated transition, matched tag and boxes, flight path, overlay, placeholder and gesture cancellation. Theme, custom builder and user drag can select different paths. |
| [Simulation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/simulation.dart#L36), [Tolerance](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/tolerance.dart#L9), [SpringDescription](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L23), [BouncingScrollSimulation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L18) | Record time in seconds, position, velocity, completion, bounds and tolerance. General tolerances default to 0.001. Damping ratio defaults to 1. Duration-and-bounce defaults to 500 ms and 0. Keep the actual simulation, effective refresh rate and pixel ratio for scroll. |

## Sampling protocol


Choose one clock and fix locale, fonts, pixel ratio, viewport, animation settings, keys, target and data. In an automated test host establish the first tick, then [pump](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L651) deltas to chosen timestamps. A single large delta gives one opportunity to draw. Record elapsed time, value and velocity, status changes, completion, rebuild, layout, paint, hit and semantics in order. Bound the frame count. [pumpAndSettle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L692) can time out on indefinite activity and hides intermediate frames.

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| M01 | Bounded default, then assign −1, 0.25, 2 and reset. | Expect 0, 0.25, 1, 0. Compare listener order and initial status to the unbounded case. <a id="case-m01"></a> |
| M02 | Linear forward over 400 ms from 0.25. Sample 0, 150, 300 and 301 ms. | Remaining span 300 ms. Values 0.25, 0.625, 1 and 1. [Interpolation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L966) tests strict elapsed greater than span. Check [completion](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L934) on the last tick. <a id="case-m02"></a> |
| M03 | Reverse from 0.75 with 200 ms reverse duration, then repeat with an explicit 200 ms call duration. | Compare 150 ms remaining to a full 200 ms. Keep status direction even if target order changes. <a id="case-m03"></a> |
| M04 | Linear 400 ms from 0 to 1 with motion disabled. Sample 10 ms. | With `normal` expect 0.5. With `preserve` expect 0.025. Compare the same controller with the setting off. <a id="case-m04"></a> |
| M05 | Fling at 1 with motion disabled, then use negative velocity and override behavior. | Check initial velocity 200 under `normal`, overshoot target, clamped value and tolerance. Do not scale every simulation. <a id="case-m05"></a> |
| M06 | Start forward, reverse midway using a distinct reverse curve and reverse again from completion. | Compare retained forward curve on interruption with a new direction chosen after completion. <a id="case-m06"></a> |
| M07 | Start, replace, stop with and without cancellation, then dispose. | Capture future result, cancellation error, last value and listener count. Probe missing duration separately in debug. <a id="case-m07"></a> |
| M08 | Alternate between 0 and 1, period 100 ms, count 2, starting at 0. | At 50, 100, 150, 200 ms expect 0.5, 1, 0.5, 0. Check [repeat completion](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L998), direction and velocity independently. <a id="case-m08"></a> |
| M09 | Mute at 100 ms, advance 200 ms and resume. Repeat using explicit pause. | Compare elapsed delta, silent callbacks, first resumed sample and preserved phase. <a id="case-m09"></a> |
| M10 | [Integer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L473) and [step](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L501) from 0 to 3 at 0.5. | Rounding gives 2, floor gives 1. Repeat below zero. <a id="case-m10"></a> |
| M11 | Sequence with weights 1 and 3 and disjoint endpoints. | Compare just before and at 0.25 and the final sample. Check zero weight under assertions. <a id="case-m11"></a> |
| M12 | Linear interval [0.25, 0.75] and threshold 0.5 at the same input. | At 0.5 expect 0.5 and 1 respectively. Test equal interval bounds and discontinuities with a separate oracle. <a id="case-m12"></a> |
| M13 | Implicit width 100 to 200, linear. Change target to 50 halfway. | With unchanged curve expect restart from 150, then 100 halfway. Change curve and font scale separately. <a id="case-m13"></a> |
| M14 | Replace an equal type and key, then switch keys twice rapidly. | Compare in-place update, simultaneous exits, clipped size, focus and semantics during overlap. <a id="case-m14"></a> |
| M15 | Slide by (0.25, 0) with explicit text direction in a 120 wide child. | Compare horizontal offsets +30 and −30. Toggle `transformHitTests` while keeping the parent box fixed. <a id="case-m15"></a> |
| M16 | Fade to zero with a button below the child. Then add pointer suppression. | Compare pixels, hit target, focus and `alwaysIncludeSemantics` independently. <a id="case-m16"></a> |
| M17 | Animate position and size while theme and text scale change on distinct frames. | Capture constraints, actual boxes, text wrapping, tween replacement and color at each change. <a id="case-m17"></a> |
| M18 | Push a route with a shared tag and pop halfway through an interactive transition. | Compare both route clocks, path, overlay ownership, cancellation and restored focus. Repeat with missing and duplicated tags. <a id="case-m18"></a> |
| M19 | Run a clamped and a bouncing scroll at 60 and 120 Hz from the same offset and velocity. | Compare position, overscroll, sign and first completion tick. Never infer a callback from its velocity type alone. <a id="case-m19"></a> |
| M20 | Start a custom simulation or indefinite animation, lose the next frame and exhaust the sample budget. | Keep last observed time and uncertainty. Distinguish timeout, paused, canceled, waiting and completed. <a id="case-m20"></a> |

## What DUI can establish


Trace an actual target and clock through [Rust rules](../../crates/dui-native-map/src/motion/mod.rs), [curves](../../crates/dui-native-map/src/motion/curves.rs), [timing](../../crates/dui-native-map/src/motion/timing.rs), [model tracks](../../crates/dui-core/src/source_model/animation.rs), [sampling](../../crates/dui-core/src/motion/running.rs) and the [frame command](../../crates/dui/src/motion_frame.rs). Check playback against geometry and GPUI pixels at the same times. `AnimationReducedMotion` offers `Finish` and `Omit`. M04 and M05 need explicit effective timing or velocity or equivalent per-frame evidence. A global preference alone leaves the controller choice unresolved.

Existing [physics](../../fixtures/native-motion/flutter-physics.json) and [route](../../fixtures/native-motion/flutter-routes.json) files identify 15 and 8 host rows respectively. [Samples](../../fixtures/native-motion/samples.json) identifies 20 Flutter groups plus its source. Separate platform filters return 16 [timings](../../fixtures/native-motion/timings.json), 61 [frames](../../fixtures/native-motion/frames.json) and 2 [shared cases](../../fixtures/native-motion/shared.json). Keep provenance per row and avoid summing overlapping files. No independent app, device or GPUI comparison is claimed. See the [controller API](https://api.flutter.dev/flutter/animation/AnimationController-class.html) and [test clock](https://api.flutter.dev/flutter/flutter_test/WidgetTester/pump.html).
