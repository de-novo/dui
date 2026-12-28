[English](../en/flutter-compass-plugins.md) | 简体中文 | [한국어](../ko/flutter-compass-plugins.md)

# Compass 插件路径及画面效果

[路由分析](flutter-compass.md) · [插件规则](flutter-plugins.md) · [传输](flutter-channels.md) · [场景](flutter-native-scenarios.md)

`a5bccd247163b1017d2eb9320cf3b94a95ccfb5e` 的[应用清单](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L26)在工作区中要求 `share_plus ^10.1.3` 和 `shared_preferences ^2.3.5`。样例树未发现应用或工作区锁文件。本次**条件对照**使用这两个包及四个相关接口或实现依赖声明的版本下界。每个归档摘要均与发布元数据相符。实际解析版本、注册代码、原生依赖与运行效果未确认。未安装任何包。

| 包 | 版本 | SHA-256 |
| --- | --- | --- |
| [`share_plus`](https://pub.dev/packages/share_plus/versions/10.1.3) | 10.1.3 | `6327c3f233729374d0abaafd61f6846115b2a481b4feddd8534211dc10659400` |
| [`share_plus_platform_interface`](https://pub.dev/packages/share_plus_platform_interface/versions/5.0.2) | 5.0.2 | `cc012a23fc2d479854e6c80150696c4a5f5bb62cb89af4de1c505cf78d0a5d0b` |
| [`shared_preferences`](https://pub.dev/packages/shared_preferences/versions/2.3.5) | 2.3.5 | `a752ce92ea7540fc35a0d19722816e04d0e72828a4200e83a98cf1a1eb524c9a` |
| [`shared_preferences_platform_interface`](https://pub.dev/packages/shared_preferences_platform_interface/versions/2.4.0) | 2.4.0 | `034650b71e73629ca08a0bd789fd1d83cc63c2d1e405946f7cef7bc37432f93a` |
| [`shared_preferences_android`](https://pub.dev/packages/shared_preferences_android/versions/2.3.4) | 2.3.4 | `7f172d1b06de5da47b6264c2692ee2ead20bbbc246690427cdb4fc301cd0c549` |
| [`shared_preferences_foundation`](https://pub.dev/packages/shared_preferences_foundation/versions/2.5.0) | 2.5.0 | `671e7a931f55a08aa45be2a13fe7247f2a41237897df434b30d2012388191833` |

[Android 入口](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/android/app/src/main/kotlin/com/example/compass_app/MainActivity.kt#L5)继承 `FlutterActivity`。[iOS 委托](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/ios/Runner/AppDelegate.swift#L13)在隐式引擎的注册表注册。从这些位置出发，独立核实所选构建和引擎。以下包文件名与行号相对于各自归档。

## 启动时可能绕开插件

| 选择 | 预期路由证据 |
| --- | --- |
| [`main_development.dart`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_development.dart#L18) | [本地提供者](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99)连接返回真的[开发认证](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_dev.dart#L11)。[重定向](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/routing/router.dart#L125)可在未读取该偏好时从登录转到首页。 |
| [`main_staging.dart`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_staging.dart#L18) | [远程提供者](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L53)连接存储服务。[缓存状态](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_remote.dart#L50)可立即返回。冷读取按[是否为空](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_remote.dart#L35)决定标志。捕获异常时冷启动状态保持未设置，回退到假。等待结束后观察路由。 |
| [`SharedPreferencesAsync`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L16) | 缺少 Dart 平台实例时，`shared_preferences_async.dart#L22` 抛出 `StateError`，绕过[`on Exception` 子句](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L21)。已有 Dart 实例但缺少原生响应则可能产生 `PlatformException`。两者均须与成功空值区分。确认实际路由策略前，未捕获错误的重定向结果未知。 |
| [`saveToken`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L27) | 仅使用模拟的存在、缺失和失败，不使用实际值。`shared_preferences_async.dart#L125` 的删除委托给只允许单个键的 `clear`。对照过滤条件并保留无关项。异步调用不使用旧版 `remove` 通道。 |

## 偏好存储的生成代码边界


1. Android 选择包指定 `SharedPreferencesAndroid` 和 `SharedPreferencesPlugin`。从 `shared_preferences_android.dart#L25`、`shared_preferences_async_android.dart#L27` 和 `SharedPreferencesPlugin.kt#L47` 追踪至异步 Dart 实例与 DataStore 处理器。附加时也初始化旧版类。在 `SharedPreferencesPlugin.kt#L61` 和 `LegacySharedPreferencesPlugin.java#L66` 分别检查解除。
2. iOS 追踪 `shared_preferences_foundation.dart#L39` 的 `SharedPreferencesFoundation` 和 `SharedPreferencesPlugin.swift#L75`。异步字符串查询在 `shared_preferences_async_foundation.dart#L120` 使用 `getValue` 并转换类型。保留存储套件和键身份。已知参数错误可在 `shared_preferences_async_foundation.dart#L192` 重新抛为 `ArgumentError`。
3. 各包对比 `lib` 与 `android/src/main` 或 `darwin` 的生成字符串。键由 `dev.flutter.pigeon.` 后接以点分隔的包、API 和方法组成。Android 21 个与 iOS 11 个名称均在两端各出现一次。此处仅涉及异步子集。Dart 和原生选项编解码器在标准标签上增加 128。检查参数顺序、编解码器与响应列表后再判定同名键的兼容性。

| OS | API | 方法 | Dart | 原生 |
| --- | --- | --- | --- | --- |
| Android | `SharedPreferencesApi` | `remove` | `messages.g.dart#L35` | `Messages.java#L98` |
| Android | `SharedPreferencesApi` | `setBool` | `messages.g.dart#L65` | `Messages.java#L125` |
| Android | `SharedPreferencesApi` | `setString` | `messages.g.dart#L95` | `Messages.java#L153` |
| Android | `SharedPreferencesApi` | `setInt` | `messages.g.dart#L125` | `Messages.java#L181` |
| Android | `SharedPreferencesApi` | `setDouble` | `messages.g.dart#L155` | `Messages.java#L210` |
| Android | `SharedPreferencesApi` | `setStringList` | `messages.g.dart#L185` | `Messages.java#L238` |
| Android | `SharedPreferencesApi` | `clear` | `messages.g.dart#L215` | `Messages.java#L266` |
| Android | `SharedPreferencesApi` | `getAll` | `messages.g.dart#L246` | `Messages.java#L294` |
| Android | `SharedPreferencesAsyncApi` | `setBool` | `messages_async.g.dart#L80` | `MessagesAsync.g.kt#L130` |
| Android | `SharedPreferencesAsyncApi` | `setString` | `messages_async.g.dart#L106` | `MessagesAsync.g.kt#L157` |
| Android | `SharedPreferencesAsyncApi` | `setInt` | `messages_async.g.dart#L132` | `MessagesAsync.g.kt#L184` |
| Android | `SharedPreferencesAsyncApi` | `setDouble` | `messages_async.g.dart#L158` | `MessagesAsync.g.kt#L211` |
| Android | `SharedPreferencesAsyncApi` | `setStringList` | `messages_async.g.dart#L184` | `MessagesAsync.g.kt#L238` |
| Android | `SharedPreferencesAsyncApi` | `getString` | `messages_async.g.dart#L210` | `MessagesAsync.g.kt#L264` |
| Android | `SharedPreferencesAsyncApi` | `getBool` | `messages_async.g.dart#L236` | `MessagesAsync.g.kt#L287` |
| Android | `SharedPreferencesAsyncApi` | `getDouble` | `messages_async.g.dart#L262` | `MessagesAsync.g.kt#L310` |
| Android | `SharedPreferencesAsyncApi` | `getInt` | `messages_async.g.dart#L288` | `MessagesAsync.g.kt#L333` |
| Android | `SharedPreferencesAsyncApi` | `getStringList` | `messages_async.g.dart#L314` | `MessagesAsync.g.kt#L356` |
| Android | `SharedPreferencesAsyncApi` | `clear` | `messages_async.g.dart#L340` | `MessagesAsync.g.kt#L380` |
| Android | `SharedPreferencesAsyncApi` | `getAll` | `messages_async.g.dart#L366` | `MessagesAsync.g.kt#L406` |
| Android | `SharedPreferencesAsyncApi` | `getKeys` | `messages_async.g.dart#L398` | `MessagesAsync.g.kt#L431` |
| iOS | `LegacyUserDefaultsApi` | `remove` | `messages.g.dart#L89` | `messages.g.swift#L116` |
| iOS | `LegacyUserDefaultsApi` | `setBool` | `messages.g.dart#L113` | `messages.g.swift#L133` |
| iOS | `LegacyUserDefaultsApi` | `setDouble` | `messages.g.dart#L137` | `messages.g.swift#L151` |
| iOS | `LegacyUserDefaultsApi` | `setValue` | `messages.g.dart#L161` | `messages.g.swift#L169` |
| iOS | `LegacyUserDefaultsApi` | `getAll` | `messages.g.dart#L186` | `messages.g.swift#L187` |
| iOS | `LegacyUserDefaultsApi` | `clear` | `messages.g.dart#L216` | `messages.g.swift#L205` |
| iOS | `UserDefaultsApi` | `set` | `messages.g.dart#L282` | `messages.g.swift#L282` |
| iOS | `UserDefaultsApi` | `clear` | `messages.g.dart#L308` | `messages.g.swift#L302` |
| iOS | `UserDefaultsApi` | `getAll` | `messages.g.dart#L334` | `messages.g.swift#L321` |
| iOS | `UserDefaultsApi` | `getValue` | `messages.g.dart#L366` | `messages.g.swift#L340` |
| iOS | `UserDefaultsApi` | `getKeys` | `messages.g.dart#L392` | `messages.g.swift#L359` |

## 分享预订

| 阶段 | 预期证据 |
| --- | --- |
| [操作](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L51) | 预订缺失时禁用回调。存在时追踪[命令](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/view_models/booking_viewmodel.dart#L28)、[运行检查](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L53)、[提供者](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L47)和[分享函数](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L21)。执行中再次点击未必产生新请求。 |
| [`Share.share`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L39) | 检查 `share_plus.dart#L82` 与 `method_channel_share.dart#L24`。文本通过 `dev.fluttercommunity.plus/share`，方法是 `method_channel_share.dart#L66` 的 `share`。这是与[框架方法](flutter-channel-methods.md) `Share.invoke` 分离的路径。使用模拟输入，证据中省略消息内容。 |
| Android | 通过 `SharePlusPlugin.kt#L15` 与 `SharePlusPlugin.kt#L27` 分别检查引擎与活动设置。`ShareSuccessManager.kt#L30` 可将先前回调以不可用完成。区分别处并发请求与命令的重复保护。 |
| iOS | 调用未提供锚点区域。检查 `FPPSharePlusPlugin.m#L258` 和 `FPPSharePlusPlugin.m#L381`。存在弹出展示控制器时，空区域或超出框架的区域可能在呈现前返回 Flutter 错误。屏幕尺寸不足以证明运行了该分支。 |
| [结果](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L38) | `method_channel_share.dart#L185` 区分 `dismissed`、`unavailable` 和 `success`。用例丢弃正常返回值，包括取消。捕获异常可触发[重试提示条](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L99)。命令完成、系统分享面板、接收方选择与送达各需证据。 |
