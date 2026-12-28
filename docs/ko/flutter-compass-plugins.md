[English](../en/flutter-compass-plugins.md) | [简体中文](../zh-CN/flutter-compass-plugins.md) | 한국어

# Compass 플러그인 경로와 화면 효과

[경로 분석](flutter-compass.md) · [플러그인 규칙](flutter-plugins.md) · [전송](flutter-channels.md) · [시나리오](flutter-native-scenarios.md)

`a5bccd247163b1017d2eb9320cf3b94a95ccfb5e`의 [앱 명세](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L26)는 워크스페이스에서 `share_plus ^10.1.3`과 `shared_preferences ^2.3.5`를 요구한다. 샘플 트리에서 앱이나 워크스페이스 잠금 파일을 찾지 못했다. 이 **조건부 비교**는 두 패키지와 관련 인터페이스·구현 의존성 네 개에 명시된 하한 버전을 사용한다. 각 압축 파일의 해시는 배포 메타데이터와 일치했다. 실제 선택 버전, 등록 코드, 네이티브 의존성과 실행 효과는 미확인이다. 설치하지 않았다.

| 패키지 | 버전 | SHA-256 |
| --- | --- | --- |
| [`share_plus`](https://pub.dev/packages/share_plus/versions/10.1.3) | 10.1.3 | `6327c3f233729374d0abaafd61f6846115b2a481b4feddd8534211dc10659400` |
| [`share_plus_platform_interface`](https://pub.dev/packages/share_plus_platform_interface/versions/5.0.2) | 5.0.2 | `cc012a23fc2d479854e6c80150696c4a5f5bb62cb89af4de1c505cf78d0a5d0b` |
| [`shared_preferences`](https://pub.dev/packages/shared_preferences/versions/2.3.5) | 2.3.5 | `a752ce92ea7540fc35a0d19722816e04d0e72828a4200e83a98cf1a1eb524c9a` |
| [`shared_preferences_platform_interface`](https://pub.dev/packages/shared_preferences_platform_interface/versions/2.4.0) | 2.4.0 | `034650b71e73629ca08a0bd789fd1d83cc63c2d1e405946f7cef7bc37432f93a` |
| [`shared_preferences_android`](https://pub.dev/packages/shared_preferences_android/versions/2.3.4) | 2.3.4 | `7f172d1b06de5da47b6264c2692ee2ead20bbbc246690427cdb4fc301cd0c549` |
| [`shared_preferences_foundation`](https://pub.dev/packages/shared_preferences_foundation/versions/2.5.0) | 2.5.0 | `671e7a931f55a08aa45be2a13fe7247f2a41237897df434b30d2012388191833` |

[Android 진입점](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/android/app/src/main/kotlin/com/example/compass_app/MainActivity.kt#L5)은 `FlutterActivity`를 상속한다. [iOS 델리게이트](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/ios/Runner/AppDelegate.swift#L13)는 암묵적 엔진의 레지스트리에 등록한다. 여기서 시작해 선택한 빌드와 엔진을 독립 검증한다. 아래 패키지 파일명과 행 번호는 해당 압축 파일 기준이다.

## 시작 시 플러그인을 거치지 않는 경우

| 선택 | 확인할 라우팅 근거 |
| --- | --- |
| [`main_development.dart`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_development.dart#L18) | [로컬 제공자](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99)는 참을 반환하는 [개발 인증](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_dev.dart#L11)을 연결한다. [리디렉션](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/routing/router.dart#L125)은 이 설정 읽기 없이 로그인에서 홈으로 보낼 수 있다. |
| [`main_staging.dart`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_staging.dart#L18) | [원격 제공자](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L53)는 저장 서비스를 연결한다. [캐시 상태](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_remote.dart#L50)는 즉시 반환될 수 있다. 최초 조회에서는 [널 여부](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/auth/auth_repository_remote.dart#L35)로 플래그를 정한다. 예외를 잡으면 처음 상태는 미설정으로 남고 거짓을 반환한다. 대기가 끝난 뒤 경로를 관측한다. |
| [`SharedPreferencesAsync`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L16) | Dart 플랫폼 인스턴스 누락 시 `shared_preferences_async.dart#L22`에서 `StateError`가 발생해 [`on Exception` 절](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L21)을 통과한다. Dart 인스턴스가 등록돼도 네이티브 응답이 없으면 `PlatformException` 경로에 들어갈 수 있다. 둘 다 정상 널 값과 구분한다. 처리되지 않은 오류의 리디렉션 결과는 실제 라우터 정책 확인 전까지 미확인이다. |
| [`saveToken`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/shared_preferences_service.dart#L27) | 가상의 존재, 부재, 실패만 쓴다. 실제 값은 쓰지 않는다. `shared_preferences_async.dart#L125`의 삭제는 키 하나만 허용한 `clear`에 위임한다. 필터를 대조하고 무관한 항목은 보존한다. 비동기 호출은 레거시 `remove` 경로를 쓰지 않는다. |

## 생성 코드 경계의 설정 저장소


1. Android 선택 패키지는 `SharedPreferencesAndroid`와 `SharedPreferencesPlugin`을 지정한다. `shared_preferences_android.dart#L25`, `shared_preferences_async_android.dart#L27`과 `SharedPreferencesPlugin.kt#L47`에서 비동기 Dart 인스턴스와 DataStore 핸들러까지 따라간다. 연결 시 레거시 클래스도 초기화한다. 해제는 `SharedPreferencesPlugin.kt#L61`과 `LegacySharedPreferencesPlugin.java#L66`에서 따로 확인한다.
2. iOS는 `shared_preferences_foundation.dart#L39`의 `SharedPreferencesFoundation`과 `SharedPreferencesPlugin.swift#L75`를 따라간다. 비동기 문자열 조회는 `shared_preferences_async_foundation.dart#L120`의 `getValue`와 타입 변환을 쓴다. 저장소의 스위트 이름과 키를 구분한다. 알려진 인수 오류는 `shared_preferences_async_foundation.dart#L192`에서 `ArgumentError`로 다시 던질 수 있다.
3. 패키지별로 `lib`의 생성 문자열을 `android/src/main` 또는 `darwin`과 대조했다. 키는 `dev.flutter.pigeon.` 다음 패키지, API, 메서드를 점으로 잇는다. Android 21개와 iOS 11개 이름 모두 양쪽에 한 번씩 있었다. 여기서는 비동기 하위 집합만 관련된다. Dart와 네이티브 옵션 코덱은 표준 태그에 128을 추가한다. 키가 같아도 인수 순서, 코덱과 응답 목록을 확인한 뒤 호환성을 판단한다.

| OS | API | 메서드 | Dart | 네이티브 |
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

## 예약 공유

| 단계 | 확인할 근거 |
| --- | --- |
| [동작](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L51) | 예약이 없으면 콜백이 비활성화된다. 있으면 [명령](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/view_models/booking_viewmodel.dart#L28), [실행 중 검사](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L53), [제공자](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L47)와 [공유 함수](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L21)를 추적한다. 실행 중 재탭이 추가 요청으로 이어지지 않을 수 있다. |
| [`Share.share`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L39) | `share_plus.dart#L82`와 `method_channel_share.dart#L24`를 본다. 텍스트는 `method_channel_share.dart#L66`의 메서드 `share`로 `dev.fluttercommunity.plus/share`를 거친다. [프레임워크 메서드](flutter-channel-methods.md) `Share.invoke`와 별개다. 가상 입력을 쓰고 근거에서 메시지 내용은 뺀다. |
| Android | `SharePlusPlugin.kt#L15`와 `SharePlusPlugin.kt#L27`에서 엔진과 액티비티 설정을 나눠 본다. `ShareSuccessManager.kt#L30`은 앞선 콜백을 사용 불가로 완료할 수 있다. 다른 호출자의 동시 요청은 명령의 중복 방지와 구분한다. |
| iOS | 호출에서 기준 영역을 전달하지 않는다. `FPPSharePlusPlugin.m#L258`과 `FPPSharePlusPlugin.m#L381`을 본다. 팝오버 표시 컨트롤러가 있으면 비어 있거나 프레임 밖인 기준 영역은 표시 전에 Flutter 오류를 반환할 수 있다. 화면 크기로 해당 분기 실행을 확정할 수 없다. |
| [결과](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_share_use_case.dart#L38) | `method_channel_share.dart#L185`는 `dismissed`, `unavailable`과 `success`를 구분한다. 유스케이스는 취소를 포함한 정상 반환값을 버린다. 잡힌 예외는 [재시도 스낵바](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L99)를 유발할 수 있다. 명령 완료, 시스템 공유창, 수신자 선택과 전달은 별도 근거가 필요하다. |
