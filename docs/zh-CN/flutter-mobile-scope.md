[English](../en/flutter-mobile-scope.md) | 简体中文 | [한국어](../ko/flutter-mobile-scope.md)

# Flutter 移动端源码范围与平台选择

[分支索引](flutter-platform-choices.md) · [其他引用](flutter-platform-reads.md) · [自适应控件](flutter-adaptive.md) · [场景](flutter-adaptive-scenarios.md)

Linux 宿主可同时具有 Android 测试默认值与 iOS 主题。自适应复选框可选择 Cupertino 子项，而文本编辑仍使用 Android 默认值，原生输入检查则看到 Linux。在读取点记录各自的选择依据。

[dui `22541088f`](https://github.com/de-novo/dui/tree/22541088fbdb68bdfed758c0a3c99539c0f8fa20) · [Flutter `3.50.4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml) · [Dart `3.14.4`](flutter-declarations.md) · [`analyzer 14.8.0`](flutter-consumers.md) · [`material_ui 1.5.0` · `cupertino_ui 1.1.1`](flutter-packages.md)

## 哪一项会改变

| 层 | 来源与规则 |
| --- | --- |
| [`dart:io.Platform`](https://api.dart.dev/dart-io/Platform-class.html) | 它反映进程运行的操作系统。[文本输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2138)在[断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2125)调用的函数中检查 `isIOS` 或 `isAndroid`。桌面运行无法验证这两条原生路径。 |
| [`defaultTargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L17) | 先看宿主。启用断言时只要存在 [`FLUTTER_TEST`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L131) 就选 Android，与字符串内容无关。调试模式下非空覆盖值优先。[结果未知](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L39)时抛出异常。 |
| [`TargetPlatformVariant.mobile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L291) | 包含 Android、iOS 与 Fuchsia。[设置与清理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L306)保存并恢复覆盖值。记录实际成员、顺序与保留状态。[设置方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106)在非调试模式下抛出异常。 |
| [`ThemeData.platform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L399) | 创建时使用显式值或当时的默认值。两个移动分支默认都采用带内边距的触控区域和[标准密度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3253)。[水波效果](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L415)可能不同。[复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1631)时省略的值沿用原值。[插值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1958)在 `0.5` 切换平台。 |
| [`ScrollBehavior.getPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L111) | 基础行为使用全局默认值，[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L854)采用主题。[包装器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L356)可指定自己的平台。另查委托的[滚动物理行为](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L361)。 |
| [`platform ?? defaultTargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L523) | 一个实参可以只覆盖单次格式化决策的默认值。同时记录[限制生效前](flutter-formatting.md)的编辑值和组合区间。 |

[适配指南](https://docs.flutter.dev/ui/adaptive-responsive/platform-adaptations)与[平台 API](https://api.flutter.dev/flutter/foundation/defaultTargetPlatform.html)解释机制。各项决策以所列源码版本为准。将主题亮度、文字缩放、语言区域、触控设备和屏幕尺寸记为[独立输入](flutter-environment.md)。

## 分析器所选文件的计数

从下列 `13` 个入口库跟踪已解析的导入、导出与分部文件。将 `dart:ui` 映射到发行 SDK 单元，遇外部包停止。文件名不用作筛选条件。各行按源码位置统计包含私有声明的[清单条目](flutter-declarations.md)。组件采用[导出的具体类](flutter-widget-catalog.md)，构造函数统计清单中的显式声明。

| 范围 | 文件 | 条目 | 组件 | 构造函数 | 参数 |
| --- | --- | --- | --- | --- | --- |
| 清单 | 714 | 47664 | 544 | 2132 | 12968 |
| 入口并集 | 699 | 47463 | 544 | 2123 | 12939 |
| 并集之外 | 15 | 201 | 0 | 9 | 29 |
| 未选择的 URI 目标 | 13 | 120 | 0 | 8 | 29 |
| [`web.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart) | 1 | 80 | 0 | 1 | 0 |
| [`dart_plugin_registrant.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/dart_plugin_registrant.dart) | 1 | 1 | 0 | 0 | 0 |
| 显式添加注册文件 | 700 | 47464 | 544 | 2123 | 12939 |

`5,235` 条导入或导出指令及 `34` 条分部指令在范围内没有缺失的连接。[编译工具](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/compile.dart#L404)与[增量路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/compile.dart#L995)可单独添加注册源文件。仅在使用该选项时计入。源码包含情况无法证明裁剪结果、绑定成功或运行时支持。[上下文菜单占位实现](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)可能抛出异常。

| 入口 | 可达文件 | 条目 | 仅此处可达的文件 | 仅此处的条目 |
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

各行重叠。对[独立包](flutter-compatibility.md)扩展图以包含两个包。包源码增加 `2,163` 条导入或导出指令和 `41` 条分部指令。即使代码体相同，包内文件也单独计数。

| 入口 | SDK | `material_ui` | `cupertino_ui` | 总计 |
| --- | --- | --- | --- | --- |
| [`cupertino_ui.dart`](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/lib/cupertino_ui.dart#L1) | 498 | 0 | 56 | 554 |
| [`material_ui.dart`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/material_ui.dart#L1) | 697 | 227 | 56 | 980 |

## 条件指令

下列 `14` 条指令检查 `dart.library.js_interop`。本次 IO 解析均选默认 URI，其中一个实现被引用两次。此表用于核实移动端统计范围。

| 位置 | 类别 | 所选文件 | 条目 | 其他目标的条目 |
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

SDK 分析保留[已有诊断](flutter-declarations.md)（`237` 个错误、`247` 个警告、`877` 条信息）。图只检查指令 URI。本次检查 SDK 与包源码，未构建应用。实际工具参数、交付文件及设备行为均未验证。
