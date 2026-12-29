[English](../en/flutter-mobile-scope.md) | [简体中文](../zh-CN/flutter-mobile-scope.md) | 한국어

# Flutter 모바일 소스 범위와 플랫폼 선택

[분기 색인](flutter-platform-choices.md) · [그 밖의 참조](flutter-platform-reads.md) · [적응형 컨트롤](flutter-adaptive.md) · [시나리오](flutter-adaptive-scenarios.md)

Linux 호스트의 테스트 기본값이 Android여도 테마는 iOS일 수 있다. 적응형 체크박스가 Cupertino 자식을 택하는 동안 텍스트 편집은 Android 기본값을 따르고 네이티브 입력 검사는 Linux를 볼 수 있다. 각 값을 읽는 위치에 선택 근거를 남긴다.

[dui `22541088f`](https://github.com/de-novo/dui/tree/22541088fbdb68bdfed758c0a3c99539c0f8fa20) · [Flutter `3.50.4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml) · [Dart `3.14.4`](flutter-declarations.md) · [`analyzer 14.8.0`](flutter-consumers.md) · [`material_ui 1.5.0` · `cupertino_ui 1.1.1`](flutter-packages.md)

## 무엇이 바뀌는가

| 단계 | 출처와 규칙 |
| --- | --- |
| [`dart:io.Platform`](https://api.dart.dev/dart-io/Platform-class.html) | 프로세스가 실행되는 OS다. [텍스트 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2138)은 [단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2125)에서 호출한 함수에서 `isIOS` 또는 `isAndroid`를 검사한다. 데스크톱 실행으로는 어느 쪽의 네이티브 경로도 확인할 수 없다. |
| [`defaultTargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L17) | 호스트에서 시작한다. 단언을 켠 상태에서 [`FLUTTER_TEST`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L131)가 존재하면 문자열 내용과 무관하게 Android를 고른다. 디버그 모드에서는 null이 아닌 재정의 값이 우선한다. [결과를 알 수 없으면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L39) 예외가 난다. |
| [`TargetPlatformVariant.mobile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L291) | Android, iOS, Fuchsia를 포함한다. [설정 및 정리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L306)에서 재정의 값을 저장하고 복원한다. 실제 대상과 순서, 남은 상태를 기록한다. [설정자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106)는 디버그 외 모드에서 예외를 낸다. |
| [`ThemeData.platform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L399) | 생성 시 명시값이나 당시의 기본값을 쓴다. 두 모바일 분기 모두 기본 터치 영역은 여백을 포함하고 [밀도는 표준](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3253)이다. [물결 효과](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L415)는 달라질 수 있다. [복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1631)할 때 생략하면 기존 값을 유지한다. [보간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1958)은 `0.5`에서 플랫폼이 바뀐다. |
| [`ScrollBehavior.getPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L111) | 기본 동작은 전역 기본값을 읽고 [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L854)은 테마를 따른다. [래퍼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L356)는 자체 플랫폼을 지정할 수 있다. 위임된 [스크롤 물리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L361)는 따로 확인한다. |
| [`platform ?? defaultTargetPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L523) | 인자 하나가 특정 서식 결정의 기본값만 바꿀 수 있다. [제한 적용 전](flutter-formatting.md) 편집 값과 조합 범위를 함께 기록한다. |

[적응 가이드](https://docs.flutter.dev/ui/adaptive-responsive/platform-adaptations)와 [플랫폼 API](https://api.flutter.dev/flutter/foundation/defaultTargetPlatform.html)는 동작 원리를 설명한다. 개별 결정은 위 소스 판본을 기준으로 삼는다. 테마 밝기, 글자 배율, 로캘, 터치 장치와 화면 크기는 [독립 입력](flutter-environment.md)으로 기록한다.

## 분석기가 선택한 파일 집계

아래 진입 라이브러리 `13`개에서 분석기가 선택한 가져오기, 내보내기와 분할 파일을 따라간다. `dart:ui`는 배포 SDK 단위에 연결한다. 외부 패키지에서 멈춘다. 파일명으로 제외하지 않는다. 행마다 비공개 선언을 포함한 [인벤토리 항목](flutter-declarations.md)을 소스 위치로 센다. 위젯은 [공개 구체 클래스](flutter-widget-catalog.md), 생성자는 인벤토리에 명시된 선언을 센다.

| 범위 | 파일 | 항목 | 위젯 | 생성자 | 인자 |
| --- | --- | --- | --- | --- | --- |
| 인벤토리 | 714 | 47664 | 544 | 2132 | 12968 |
| 진입점 합집합 | 699 | 47463 | 544 | 2123 | 12939 |
| 합집합 밖 | 15 | 201 | 0 | 9 | 29 |
| 선택되지 않은 URI 대상 | 13 | 120 | 0 | 8 | 29 |
| [`web.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart) | 1 | 80 | 0 | 1 | 0 |
| [`dart_plugin_registrant.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/dart_plugin_registrant.dart) | 1 | 1 | 0 | 0 | 0 |
| 등록 파일을 명시한 경우 | 700 | 47464 | 544 | 2123 | 12939 |

가져오기·내보내기 지시문 `5,235`개와 분할 지시문 `34`개에서 범위 안의 연결 누락은 없다. [컴파일 도구](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/compile.dart#L404)와 [증분 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/compile.dart#L995)가 등록 파일을 별도 소스로 넣을 수 있다. 옵션이 실제로 있으면 포함한다. 소스 포함 여부로 트리 셰이킹 결과, 바인딩 성공이나 런타임 지원을 알 수 없다. [컨텍스트 메뉴 대체 구현](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)은 예외를 낼 수 있다.

| 진입점 | 도달 파일 | 항목 | 이 경로만 도달 | 이 경로만 포함 |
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

행이 겹친다. [독립 패키지](flutter-compatibility.md)는 두 패키지까지 그래프를 확장한다. 패키지에서 가져오기·내보내기 `2,163`개와 분할 지시문 `41`개가 추가된다. 본문이 같아도 패키지 파일은 별도로 센다.

| 진입점 | SDK | `material_ui` | `cupertino_ui` | 합계 |
| --- | --- | --- | --- | --- |
| [`cupertino_ui.dart`](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/lib/cupertino_ui.dart#L1) | 498 | 0 | 56 | 554 |
| [`material_ui.dart`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/material_ui.dart#L1) | 697 | 227 | 56 | 980 |

## 조건부 지시문

아래 지시문 `14`개는 `dart.library.js_interop`를 검사한다. 이번 IO 분석에서는 모두 기본 URI를 선택했고 구현 하나를 두 번 참조한다. 모바일 집계의 경계를 확인하기 위한 표다.

| 위치 | 종류 | 선택 파일 | 항목 | 대체 파일 항목 |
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

SDK 분석에는 [기존 진단](flutter-declarations.md)이 남아 있다(오류 `237`개, 경고 `247`개, 정보 `877`개). 그래프는 지시문 URI만 확인한다. SDK와 패키지 소스를 앱 빌드 없이 조사했다. 실제 도구 인자, 배포 파일과 기기 동작은 미검증이다.
