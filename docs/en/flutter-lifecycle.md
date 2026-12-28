English | [简体中文](../zh-CN/flutter-lifecycle.md) | [한국어](../ko/flutter-lifecycle.md)

# Flutter app lifecycle, frame delivery and reload

[State index](flutter-state-index.md) · [State lifetime](flutter-identity.md) · [Restoration](flutter-restoration.md) · [Scenarios](flutter-lifecycle-scenarios.md)

The [pinned SDK](flutter-declarations.md) distinguishes the app state, the active route, window focus, input focus, widget lifetime and frame delivery. A process can disappear with no final callback. Keep the platform message, binding transition, listener event and actual frame as separate observations. A host that injects a lifecycle message validates only the path downstream from injection.

## Platform signals

| Source | Boundary |
| --- | --- |
| [Android delegate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L580) · [`LifecycleChannel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/LifecycleChannel.java#L69) | With lifecycle dispatch enabled, activity resume, pause, stop and detach can feed `resumed`, `inactive`, `paused` and `detached`. In the resumed activity, [window focus](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L1020) can switch the emitted state between `resumed` and `inactive`. The channel suppresses repeated outputs. |
| [iOS view](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L856) · [scene](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L1017) | The view controller can report appearance and disappearance, while scene events cover activation, resignation, backgrounding, foregrounding and disconnection. Compare visible controller, active scene, engine and [scheduled messages](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L1053). A lost active state alone cannot establish backgrounding. |
| [`FocusManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1673) · [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1461) | The manager’s own lifecycle response is disabled on native Android and iOS in this revision. A desktop host can differ. The app observer retains lifecycle state. Verify the focused node and keyboard separately. |

## Binding and observer matrix

| D | R | I | H | P |
| --- | --- | --- | --- | --- |
| [`detached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2389) | [`resumed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2409) | [`inactive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2440) | [`hidden`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2453) | [`paused`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2463) |

The [binding](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L313) receives a target. With no previous binding state (`∅`), only the target is generated. An equal state generates nothing. Other transitions traverse the enum in order or reverse order, except that a new `D` target continues through `P` and wraps. Thus `D` to `P` emits `R → I → H → P` even though the [debug edge check](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L372) accepts a direct edge. The check alone cannot predict the generated sequence.

For an already attached [listener](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L67) with the same prior state and all hooks supplied, [each emitted change](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L214) invokes the listed hook followed by `onStateChange`. A late attachment reads current state without replay. Across 30 source pairs there are 5 empty paths, 13 with length 1, 6 with length 2, 4 with length 3 and 2 with length 4, totaling 45 emitted states. This is a static cross-check against the directional paths.

| Prior | Target | Emitted | Hooks |
| --- | --- | --- | --- |
| ∅ | D | D | `onDetach` |
| ∅ | R | R | `onResume` |
| ∅ | I | I | `onInactive` |
| ∅ | H | H | `onHide` |
| ∅ | P | P | `onPause` |
| D | D | — | — |
| D | R | R | `onResume` |
| D | I | R → I | `onResume` → `onInactive` |
| D | H | R → I → H | `onResume` → `onInactive` → `onHide` |
| D | P | R → I → H → P | `onResume` → `onInactive` → `onHide` → `onPause` |
| R | D | I → H → P → D | `onInactive` → `onHide` → `onPause` → `onDetach` |
| R | R | — | — |
| R | I | I | `onInactive` |
| R | H | I → H | `onInactive` → `onHide` |
| R | P | I → H → P | `onInactive` → `onHide` → `onPause` |
| I | D | H → P → D | `onHide` → `onPause` → `onDetach` |
| I | R | R | `onResume` |
| I | I | — | — |
| I | H | H | `onHide` |
| I | P | H → P | `onHide` → `onPause` |
| H | D | P → D | `onPause` → `onDetach` |
| H | R | I → R | `onShow` → `onResume` |
| H | I | I | `onShow` |
| H | H | — | — |
| H | P | P | `onPause` |
| P | D | D | `onDetach` |
| P | R | H → I → R | `onRestart` → `onShow` → `onResume` |
| P | I | H → I | `onRestart` → `onShow` |
| P | H | H | `onRestart` |
| P | P | — | — |

[Frame scheduling](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L416) is enabled in `R` and `I` and disabled in `D`, `H` and `P` by this handler. This is one gate. It cannot prove that a frame was produced between two synchronous state changes. [Observers](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1344) receive notifications independently. [Exit requests](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L205) are separate, and [missing events](https://api.flutter.dev/flutter/dart-ui/AppLifecycleState.html) remain possible.

## Reload and restart

| Operation | Boundary |
| --- | --- |
| [`onRestart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L252) | Transition from `P` to `H`. No evidence of a new isolate, rebuilt native binary or recovered payload. |
| [Hot reload](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L955) · [`performReassemble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1715) | Successful debug reload can preserve state while existing elements rebuild. Existing `main`, `initState` and initialized globals need not run again. Changed identity can still create new state. Check reload rejection and [ordering limits](https://api.flutter.dev/flutter/widgets/State/reassemble.html). |
| [`Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1224) · [`PaginatedDataTable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/paginated_data_table.dart#L371) | Of 215 resolved state types, only 2 select a non-base `reassemble`. One resolves the image again and the other updates caches. The base implementation does not preclude subtree reassembly, build, layout or painting. |
| [Hot restart](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L604) · [full restart](https://docs.flutter.dev/tools/hot-reload) | Debug hot restart restarts Dart execution and loses the previous in-memory app state. A full stop and start can pick up native code changes. Record binary, isolate, process, restored data and persistent storage independently. Test a clean start alongside a restored start. |
