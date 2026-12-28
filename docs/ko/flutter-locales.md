[English](../en/flutter-locales.md) | [简体中文](../zh-CN/flutter-locales.md) | 한국어

# Flutter 로케일 결정과 변경

[인벤토리](flutter-audit.md) · [패키지](flutter-packages.md) · [환경](flutter-environment.md) · [호스트 한계](flutter-host.md)

[dui 666d8ca5f](https://github.com/de-novo/dui/tree/666d8ca5f78fd3f6394fa20776b462552d1977df)와 [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) 기준으로 앱 로케일이 같아도 하위 트리별로 문구, 숫자, 방향과 배치가 다를 수 있다. 순서 있는 요청, 선택한 앱 및 범위 로케일, 타입별로 로드된 공급자, 유효 서식 데이터와 프레임을 따로 기록한다. 원문으로 분기를 예측할 수 있다. 특정 앱이 표시한 결과는 독립 관측으로 확인한다.

| 확인할 사항 | 근거 |
| --- | --- |
| 값을 제공하는 클래스는 무엇인가? | [로케일 120행, 부모, 방향과 ARB 파일](flutter-locale-index.md) |
| 어떤 키와 인자를 쓰는가? | [라이브러리 키 232개와 치환 검사](flutter-messages.md) |
| 앱 입력은 무엇인가? | [생성 옵션과 Compass](flutter-app-locale.md) |
| 어떤 값을 보거나 선택할 수 있는가? | [서식 입력 122개](flutter-formats.md) · [달력과 시각 제약](flutter-calendars.md) |
| 변경을 어떻게 검증하는가? | [로케일 사례](flutter-locale-scenarios.md) · [독립 캡처](flutter-observations.md) |

## 플랫폼에서 선호 목록까지

| 근거 | 입력과 경계 |
| --- | --- |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/localization/LocalizationPlugin.java#L142) · [채널](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/LocalizationChannel.java#L91) | 설정 순서대로 각 언어, 국가, 문자, 변형을 전달한다. [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEngine.mm#L1623)는 선호 언어에서 시작해 `NSLocale`로 대응 필드를 읽는다. 처음 목록과 변경을 분리한다. |
| [`PlatformDispatcher`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1083) · [`WidgetsBinding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1025) | 항목당 문자열 4개를 읽고 빈 지역과 문자를 null로 바꾸며 변형은 제외한다. 순서를 포함한 목록이 달라져야 이 알림이 온다. 항목이 없으면 [`locale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1001)은 `und`이고 `locales`는 비어 있다. |
| [`Locale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2911) · [`fromSubtags`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2935) | 짧은 생성자는 언어가 비지 않음을 단언하며 문자 코드를 설정하지 않는다. 이름 있는 생성자는 기본이 `und`이며 빈 문자열은 단언으로 거부한다. 하위 태그의 대소문자를 유지한다. 임의의 입력에서 문자를 추론하거나 분해하지 않는다. |
| [78](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2970) + [6](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3089) | 언어 및 지역 별칭은 getter에서 적용된다. 예로 `iw → he`, `BU → MM`이 있다. [동등성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3106)은 언어와 문자를 비교하고 빈 국가를 null처럼 본다. [문자열 표현](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3132)은 `_`와 `-`를 쓴다. 원본 표기도 보존한다. |
| [`computePlatformResolvedLocale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1037) | 세 필드씩 전달하는 별도 플랫폼 호출로 결과는 null일 수 있다. [Android 결정기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/localization/LocalizationPlugin.java#L73)는 API 26부터 언어 범위를 쓰며 이전에는 자체 비교 경로가 있다. 앱 결과에 연결하기 전에 실제 호출을 기록한다. |

## 선택 순서와 갱신 경로

[WidgetsApp](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L358)의 기본은 `en_US`이며 지원 목록이 비지 않음을 [단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L419)한다. [LocalizationsResolver](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L780)는 플랫폼 목록에서 결과를 초기화한다. 명시적 [앱 로케일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L814)은 읽을 때 항목 하나짜리 선호 목록으로 결정한다. 플랫폼 변경은 캐시된 플랫폼 결과도 갱신한다. 지원 목록이 같은 상태에서 콜백만 [바꾸면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L795) 새 콜백은 저장하되 그 자체로 플랫폼 결과를 다시 계산하지 않는다. 플랫폼 이벤트나 목록 변경 후 다시 본다.

| 단계 | 고정 SDK 규칙 |
| --- | --- |
| [1](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L885) | `localeListResolutionCallback`부터 호출하고 `localeResolutionCallback`에는 첫 항목 또는 null을 준다. null이 아닌 응답은 즉시 채택한다. 대리자가 그 값을 지원하는지도 기록한다. null이면 다음 단계로 간다. |
| [2](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L155) | 기본 탐색은 선호가 없으면 첫 지원 항목을 쓴다. 지원 조합마다 첫 등록이 우선한다. 언어·문자·지역이 모두 맞으면 요청 로케일을 반환한다. |
| [3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L191) | 지정된 경우 언어와 문자 조합이 언어와 국가 조합보다 먼저다. 둘 다 보류된 언어 단독 일치보다 앞선다. |
| [4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L209) | 첫 선호의 언어만 맞으면 다음 선호도 같은 언어일 때만 한 번 보류하고 나머지는 즉시 반환한다. 뒤쪽 선호에서 처음 언어만 맞으면 다음 언어가 달라도 한 번 보류한다. 다음 반복에서 앞의 강한 일치만 보류값을 앞선다. |
| [5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L229) | 국가만 맞는 첫 후보를 기억한다. 끝에서는 보류 언어, 국가, 첫 지원 항목 순이다. 두 목록 모두 순서를 유지한다. |

## 공급자, 로드와 재구성

| 경로 | 관측할 차이 |
| --- | --- |
| [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L938) · [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L531) · [Widgets](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L823) | 앱 대리자가 먼저다. Material은 기본 Material과 Cupertino, Cupertino는 자체 기본 대리자를 뒤에 붙인다. Widgets도 기본 대리자를 붙인다. 기본 [M](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_localizations.dart#L726)과 [C](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L362)는 영어를, 기본 [W](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L252)는 모든 로케일을 허용한다. 독립 패키지는 [가져오기 경로](flutter-app-locale.md)를 확인한다. |
| [`override`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L520) · [`_loadAll`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L50) | 재정의 대리자를 상속 목록 앞에 넣고 필요하면 로케일을 교체한다. 리소스 타입별로 처음 지원하는 대리자를 로드한다. 앞 항목이 미지원이면 다음이 가능하다. 다른 곳에 해당 언어가 있어도 호환 공급자가 없으면 공백이다. |
| [`load`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L681) · [첫 구성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L729) | 동기 완료 시 즉시 리소스를 설정한다. 대기 중이면 첫 프레임을 미루고 묶음의 완료를 기다린다. 최초 결정 전에는 축소 상자를 구성한다. 이후 로드 중에는 이전 범위가 남을 수 있다. 완료 시 `mounted`를 확인하지만 여기에는 요청 순서 비교가 없다. 역순 완료, 오류, 폐기를 따로 검증한다. |
| [재로드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L656) · [알림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L362) | 로케일, 목록 길이, 각 위치의 대리자 런타임 타입이 바뀌거나 `shouldReload`가 참이면 로드한다. 리소스 맵이 달라지면 범위 의존자에게 알린다. 전역 대리자는 로케일로 캐시한다. 새 인스턴스, 실제 로드, 의존자 재구성을 분리한다. |
| [접근성 의미](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L732) · [앱](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1840) | 앱 수준에서 이 의미 하위 트리의 로케일은 null이다. 내부 컨테이너는 위젯의 로케일을 쓰고 상속 범위는 로드된 로케일을 읽으며 방향은 Widgets 리소스에서 온다. 재로드 중에는 서로 다를 수 있다. [디스패처 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L646)은 별도 추적한다. |

## dui에 미치는 영향

[셀](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-core/src/model/capture/cell.rs#L78)과 [캐시](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-core/src/model/cache.rs#L46)는 로케일 문자열을 담을 수 있다. [타이포그래피 검증 도구](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-native-map/src/flutter/typography.rs#L7)는 태그의 언어만으로 문자 표를 조회하며 기본은 `englishLike`다. [글꼴 설정](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-native-map/src/flutter/font_settings.rs#L67)은 글꼴 기능을 제어한다. 이 근거로는 공급자 우선순위와 실행 중 선택을 확정할 수 없다.

비교 키 후보는 범위, 리소스 타입과 판본, 로딩 단계, 방향, 날짜·숫자 자료 판본, 시간대, 시각 설정, 글자 배율 방식, 글꼴 집합이다. 결정된 레이블·도움말·값과 순서 있는 문자 구간을 분리한다. 갱신 전후 같은 노드의 논리 여백, 아이콘, 탐색, 입력 영역, 줄바꿈, 넘침, 의미를 대조한다. 출처나 공급자 미확인은 미상으로 남긴다. 비교 관측이 없으면 `unverified`, 구체적으로 그릴 수 없으면 사유와 함께 `unrenderable`이다. 모델은 변경하지 않았다.

[공개 알고리즘](https://api.flutter.dev/flutter/widgets/basicLocaleListResolution.html), [범위 API](https://api.flutter.dev/flutter/widgets/Localizations-class.html)와 고정한 [일치 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/app_test.dart#L708), [결정기 갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/localizations_test.dart#L109), [접근성 의미](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/localizations_test.dart#L189) 테스트 원문을 대조한다. 테스트 원문은 의도의 근거다. 위젯 테스트는 실행하지 않았다.
