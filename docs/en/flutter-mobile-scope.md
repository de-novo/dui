English | [简体中文](../zh-CN/flutter-mobile-scope.md) | [한국어](../ko/flutter-mobile-scope.md)

# Flutter mobile source scope and platform selection

[Switch index](flutter-platform-choices.md) · [Other references](flutter-platform-reads.md) · [Adaptive controls](flutter-adaptive.md) · [Scenarios](flutter-adaptive-scenarios.md)

A Linux host can run under an Android test default with an iOS theme. An adaptive checkbox can choose its Cupertino child while text editing still follows Android defaults and a native input check sees Linux. Record each selector where it is read.

[dui `22541088f`](https://github.com/de-novo/dui/tree/22541088fbdb68bdfed758c0a3c99539c0f8fa20) · [Flutter `3.50.4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml) · [Dart `3.14.4`](flutter-declarations.md) · [`analyzer 14.8.0`](flutter-consumers.md) · [`material_ui 1.5.0` · `cupertino_ui 1.1.1`](flutter-packages.md)

## Which value can change

| Layer | Source and rule |
| --- | --- |
| [`dart:io.Platform`](https://api.dart.dev/dart-io/Platform-class.html) | The host process reports its OS. [Text input](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2138) checks `isIOS` or `isAndroid` in a helper reached by [assertion](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2125). A desktop run cannot establish either native path. |
| [`defaultTargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L17) | Start with the host. With assertions enabled, the presence of [`FLUTTER_TEST`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L131) selects Android regardless of its text. A non-null debug override then wins in debug mode. An [unknown result](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L39) throws. |
| [`TargetPlatformVariant.mobile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L291) | Includes Android, iOS and Fuchsia. [Setup and teardown](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L306) save and restore the override. Record the actual member, order and surviving state. The [setter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106) throws outside debug. |
| [`ThemeData.platform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L399) | Creation uses the supplied value or the current default. Both mobile arms default to padded tap targets and [standard density](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3253). [Splash choice](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L415) can differ. [Copy](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1631) retains prior values when omitted. [Interpolation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1958) switches the platform at `0.5`. |
| [`ScrollBehavior.getPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L111) | Base behavior reads the default. [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L854) uses the theme. The [wrapper](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L356) can supply its own platform. Inspect delegated [physics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L361) separately. |
| [`platform ?? defaultTargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L523) | An argument can override the default for a single formatting decision. Also record the editing value and composing range [before enforcement](flutter-formatting.md). |

The [adaptation guide](https://docs.flutter.dev/ui/adaptive-responsive/platform-adaptations) and [platform API](https://api.flutter.dev/flutter/foundation/defaultTargetPlatform.html) describe the mechanism. Use the source revision above for individual decisions. Record theme brightness, text scaling, locale, touch device and screen size as [independent inputs](flutter-environment.md).

## Count the files the analyzer selects

Follow resolved imports, exports and parts from the `13` entry libraries below. Map `dart:ui` to the shipped SDK units. Stop at external packages. Exclude no file by its name. Each row counts [inventory identities](flutter-declarations.md) by source location, including private declarations. Widget counts use the [exported concrete set](flutter-widget-catalog.md). Constructors count explicit inventory records.

| Set | Files | Records | Widgets | Constructors | Inputs |
| --- | --- | --- | --- | --- | --- |
| Inventory | 714 | 47664 | 544 | 2132 | 12968 |
| Entry union | 699 | 47463 | 544 | 2123 | 12939 |
| Outside union | 15 | 201 | 0 | 9 | 29 |
| Unselected URI targets | 13 | 120 | 0 | 8 | 29 |
| [`web.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart) | 1 | 80 | 0 | 1 | 0 |
| [`dart_plugin_registrant.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/dart_plugin_registrant.dart) | 1 | 1 | 0 | 0 | 0 |
| With explicit registrant | 700 | 47464 | 544 | 2123 | 12939 |

`5,235` import or export directives and `34` part directives resolve without missing in-scope edges. The [compiler tool](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/compile.dart#L404) and [incremental path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/compile.dart#L995) can add a registrant as a separate source. Count it only when that option is present. Inclusion says nothing about tree shaking, successful binding or runtime support. The [context menu stub](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62) can throw.

| Root | Reachable files | Records | Files reached only here | Records only here |
| --- | --- | --- | --- | --- |
| [`animation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/animation.dart) | 210 | 9551 | 0 | 0 |
| [`cupertino`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/cupertino.dart) | 498 | 27626 | 0 | 0 |
| [`foundation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/foundation.dart) | 54 | 2742 | 0 | 0 |
| [`gestures`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/gestures.dart) | 88 | 4154 | 0 | 0 |
| [`material`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/material.dart) | 697 | 47404 | 199 | 19778 |
| [`painting`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/painting.dart) | 187 | 8295 | 0 | 0 |
| [`physics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/physics.dart) | 62 | 2856 | 0 | 0 |
| [`rendering`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/rendering.dart) | 260 | 12986 | 0 | 0 |
| [`scheduler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/scheduler.dart) | 60 | 2847 | 0 | 0 |
| [`semantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/semantics.dart) | 193 | 8992 | 0 | 0 |
| [`services`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/services.dart) | 141 | 6585 | 0 | 0 |
| [`widget_previews`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/widget_previews.dart) | 447 | 24147 | 2 | 59 |
| [`widgets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/widgets.dart) | 445 | 24088 | 0 | 0 |

Rows overlap. For the [standalone packages](flutter-compatibility.md) extend the graph to both package roots. The package sources add `2,163` import or export directives and `41` part directives. Count package files separately even if a body is identical.

| Root | SDK | `material_ui` | `cupertino_ui` | Total |
| --- | --- | --- | --- | --- |
| [`cupertino_ui.dart`](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/lib/cupertino_ui.dart#L1) | 498 | 0 | 56 | 554 |
| [`material_ui.dart`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/material_ui.dart#L1) | 697 | 227 | 56 | 980 |

## Conditional directives

The `14` directives below test `dart.library.js_interop`. In this IO resolution all select the default URI. One implementation is referenced twice. This is a boundary check on the mobile denominator.

| Location | Kind | Selected | Records | Other target records |
| --- | --- | --- | --- | --- |
| [`bitfield:5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/bitfield.dart#L5) | `import` | [`_bitfield_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart) | 8 | 10 |
| [`capabilities:5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/capabilities.dart#L5) | `import` | [`_capabilities_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_capabilities_io.dart) | 2 | 2 |
| [`error_dumper:5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/error_dumper.dart#L5) | `export` | [`_error_dumper_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_error_dumper_io.dart) | 4 | 4 |
| [`isolates:13`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/isolates.dart#L13) | `import` | [`_isolates_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_isolates_io.dart) | 1 | 1 |
| [`platform:9`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L9) | `import` | [`_platform_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart) | 1 | 1 |
| [`timeline:10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L10) | `import` | [`_timeline_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_timeline_io.dart) | 1 | 1 |
| [`image_provider:20`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L20) | `import` | [`_network_image_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart) | 16 | 22 |
| [`platform_channel:10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L10) | `import` | [`_background_isolate_binary_messenger_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_io.dart) | 6 | 3 |
| [`platform_channel:19`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L19) | `export` | [`_background_isolate_binary_messenger_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_io.dart) | 6 | 3 |
| [`_window:22`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L22) | `import` | [`_window_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_io.dart) | 1 | 1 |
| [`image:20`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L20) | `import` | [`_web_image_info_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_web_image_info_io.dart) | 8 | 12 |
| [`image:22`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L22) | `import` | [`_web_image_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart) | 18 | 51 |
| [`platform_selectable_region_context_menu:5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_selectable_region_context_menu.dart#L5) | `export` | [`_platform_selectable_region_context_menu_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) | 11 | 12 |
| [`platform_view:14`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L14) | `import` | [`_html_element_view_io.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart) | 0 | 0 |

The SDK analysis retains the [existing diagnostics](flutter-declarations.md) (`237` errors, `247` warnings, `877` informational messages). The graph checks directive URIs only. The SDK and package snapshots were inspected without building an app. Actual tool arguments, delivered files and device behavior remain unverified.
