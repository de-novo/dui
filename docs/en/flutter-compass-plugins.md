English | [简体中文](../zh-CN/flutter-compass-plugins.md) | [한국어](../ko/flutter-compass-plugins.md)

# Compass plugin paths and their visible effects

[Route analysis](flutter-compass.md) · [Plugin rules](flutter-plugins.md) · [Transport](flutter-channels.md) · [Scenarios](flutter-native-scenarios.md)

At `a5bccd247163b1017d2eb9320cf3b94a95ccfb5e` the [app manifest](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L26) requests `share_plus ^10.1.3` and `shared_preferences ^2.3.5` in a workspace. No app or workspace lock was found in the sample tree. To reproduce this **conditional comparison**, use the stated lower versions for these packages and their four relevant interface or implementation dependencies. Each archive digest matched its published metadata. Actual resolved versions, registrants, native dependencies and runtime effects remain unconfirmed. No package was installed.

| Package | Version | SHA-256 |
| --- | --- | --- |
| [`share_plus`](https://pub.dev/packages/share_plus/versions/10.1.3) | 10.1.3 | `6327c3f233729374d0abaafd61f6846115b2a481b4feddd8534211dc10659400` |
| [`share_plus_platform_interface`](https://pub.dev/packages/share_plus_platform_interface/versions/5.0.2) | 5.0.2 | `cc012a23fc2d479854e6c80150696c4a5f5bb62cb89af4de1c505cf78d0a5d0b` |
| [`shared_preferences`](https://pub.dev/packages/shared_preferences/versions/2.3.5) | 2.3.5 | `a752ce92ea7540fc35a0d19722816e04d0e72828a4200e83a98cf1a1eb524c9a` |
| [`shared_preferences_platform_interface`](https://pub.dev/packages/shared_preferences_platform_interface/versions/2.4.0) | 2.4.0 | `034650b71e73629ca08a0bd789fd1d83cc63c2d1e405946f7cef7bc37432f93a` |
| [`shared_preferences_android`](https://pub.dev/packages/shared_preferences_android/versions/2.3.4) | 2.3.4 | `7f172d1b06de5da47b6264c2692ee2ead20bbbc246690427cdb4fc301cd0c549` |
| [`shared_preferences_foundation`](https://pub.dev/packages/shared_preferences_foundation/versions/2.5.0) | 2.5.0 | `671e7a931f55a08aa45be2a13fe7247f2a41237897df434b30d2012388191833` |

The [Android entrypoint](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/android/app/src/main/kotlin/com/example/compass_app/MainActivity.kt#L5) inherits `FlutterActivity`. The [iOS delegate](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/ios/Runner/AppDelegate.swift#L13) registers with the implicit engine’s registry. Use these as starting points. Validate the selected build and engine independently. All package filenames and line numbers below are relative to the corresponding archives.

## Startup can bypass the plugin

| Selection | Expected route evidence |
| --- | --- |
| [`main_development.dart`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_development.dart#L18) | [Local providers](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99) bind [development authentication](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_dev.dart#L11) that resolves true. The [redirect](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/routing/router.dart#L125) can send login to home without this preferences read. |
| [`main_staging.dart`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_staging.dart#L18) | [Remote providers](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L53) bind the storage service. [Cached status](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_remote.dart#L50) can return immediately. On a cold read, [non-null versus null](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_remote.dart#L35) controls the flag. A caught exception leaves a cold status unset with a false fallback. Observe the route after the await. |
| [`SharedPreferencesAsync`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L16) | A missing Dart platform instance throws `StateError` at `shared_preferences_async.dart#L22`. It bypasses the [`on Exception` clause](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L21). A registered Dart instance with a missing native reply can instead reach `PlatformException`. Distinguish both from a successful null value. Keep the redirect outcome unknown for an uncaught error until the actual router policy is known. |
| [`saveToken`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L27) | Use synthetic presence, absence and failure only. No real values. At `shared_preferences_async.dart#L125` removal delegates to `clear` with a one-key allowlist. Compare the filter and preserve unrelated entries. The async call does not target the legacy `remove` wire. |

## Preferences across the generated boundary


1. On Android the selected package names `SharedPreferencesAndroid` and `SharedPreferencesPlugin`. Follow `shared_preferences_android.dart#L25`, `shared_preferences_async_android.dart#L27` and `SharedPreferencesPlugin.kt#L47` to the async Dart instance and the DataStore handler. Attachment also initializes the legacy class. Check teardown separately at `SharedPreferencesPlugin.kt#L61` and `LegacySharedPreferencesPlugin.java#L66`.
2. On iOS follow `SharedPreferencesFoundation` at `shared_preferences_foundation.dart#L39` and `SharedPreferencesPlugin.swift#L75`. The async string lookup uses `getValue` at `shared_preferences_async_foundation.dart#L120` with type conversion. Keep suite and key identity. Known argument errors can be rethrown as `ArgumentError` at `shared_preferences_async_foundation.dart#L192`.
3. For each package compare exact generated strings in `lib` with `android/src/main` or `darwin`. The key is `dev.flutter.pigeon.` followed by package, API and method separated by dots. All 21 Android and 11 iOS names matched once on each side. Only the async subsets are relevant here. The Dart and native option codecs extend the standard tags with 128. Check argument order, codec and reply list before treating a matching key as compatible.

| OS | API | Method | Dart | Native |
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

## Sharing a booking

| Stage | Expected evidence |
| --- | --- |
| [Action](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L51) | A missing booking disables the callback. When present, trace the [command](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/view_models/booking_viewmodel.dart#L28), [running guard](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L53), [provider](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L47) and [share function](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L21). A second tap during execution need not send another request. |
| [`Share.share`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L39) | Check `share_plus.dart#L82` and `method_channel_share.dart#L24`. Text goes through `dev.fluttercommunity.plus/share` with method `share` at `method_channel_share.dart#L66`. This path is separate from the [framework method](flutter-channel-methods.md) `Share.invoke`. Use synthetic inputs and omit message contents from evidence. |
| Android | Check `SharePlusPlugin.kt#L15` and `SharePlusPlugin.kt#L27` for separate engine and activity setup. `ShareSuccessManager.kt#L30` can complete an earlier callback as unavailable. Keep concurrent requests in other callers separate from the command guard. |
| iOS | No origin is supplied by this call. Check `FPPSharePlusPlugin.m#L258` and `FPPSharePlusPlugin.m#L381`. When popover presentation is present, an empty or out-of-frame origin can return a Flutter error before presentation. Screen dimensions alone cannot establish whether this branch ran. |
| [Result](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L38) | `method_channel_share.dart#L185` distinguishes `dismissed`, `unavailable` and `success`. The use case discards normal return values, including dismissal. A caught exception can trigger a [retry snackbar](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L99). Command completion, system sheet, recipient selection and delivery need separate evidence. |
