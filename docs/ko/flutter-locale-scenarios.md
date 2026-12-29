[English](../en/flutter-locale-scenarios.md) | [简体中文](../zh-CN/flutter-locale-scenarios.md) | 한국어

# Flutter 로케일·달력 시나리오

[결정](flutter-locales.md) · [클래스](flutter-locale-index.md) · [메시지](flutter-messages.md) · [앱](flutter-app-locale.md) · [서식](flutter-formats.md) · [컨트롤](flutter-calendars.md)

아래는 제안된 비교다. 원문 예측은 판본을 고정했다. 명시한 [Dart 데이터](flutter-formats.md)와 기본 파싱 표본만 측정했다. 앱, 생성기, 위젯 테스트, 모바일 기기는 실행하지 않았다. 독립 기준이 생길 때까지 모든 화면 비교는 `unverified`다.

각 쌍의 빌드, 런타임, 글꼴, 화면 크기, 시간대, 시계, 프로젝트 자료, 프레임 시각을 고정한다. 소스 ID, 출현 위치, 경로, 범위, 공급자, 단계, 입력 순서를 남긴다. 초기 프레임, 이벤트, 로드 중, 첫 완료 프레임, 안정 프레임을 따로 모은다. 리소스, 콜백 순서, 선택값, 방향, 사각형, 줄바꿈, 접근성 의미를 비교한다. 없거나 막힌 경로에는 [호스트 한계](flutter-host.md)와 [관측 규칙](flutter-observations.md)을 적용한다.

## 결정과 순서

`P`는 선호 순서, `S`는 지원 순서다. 상태 변경을 명시한 경우 외에는 행마다 독립된 상태로 시작한다.

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Z01 | `P=[] S=[ko,en_US]` | 첫 지원 `ko`다. 디스패처 단일 대체값 `und`는 분리한다. <a id="case-z01"></a> |
| Z02 | `S=[]` | 앱 단언. 조회 실패 시 기본값을 가정하지 않는다. <a id="case-z02"></a> |
| Z03 | `iw_BU → he_MM` | 별칭 적용 후 같다. 원본 표기와 중복 로케일 이벤트 부재를 본다. <a id="case-z03"></a> |
| Z04 | `P=[zh_Hant_HK] S=[zh_Hans_HK,zh_Hant_TW]` | `zh_Hant_TW` <a id="case-z04"></a> |
| Z05 | `P=[en_NZ,ko] S=[ko,en_GB]` | `en_GB` <a id="case-z05"></a> |
| Z06 | `P=[en_NZ,en_AU] S=[en_GB,en_AU]` | `en_AU` <a id="case-z06"></a> |
| Z07 | `P=[ja,en_NZ,ko] S=[en_GB,ko]` | `ko` <a id="case-z07"></a> |
| Z08 | `P=[fr_CA] S=[ko,en_CA]` | `en_CA` <a id="case-z08"></a> |
| Z09 | `P=[ja] S=[en_US,ko] → [ko,en_US]` | `en_US → ko` <a id="case-z09"></a> |
| Z10 | `localeListResolutionCallback → null` · `localeResolutionCallback → fr` · `S=[en]` | 반환된 `fr`가 우선이다. 공급자별 지원과 디버그 검사를 분리한다. <a id="case-z10"></a> |
| Z11 | `P=[ko] S=[ko,en]` · `locale=en` | `en`을 읽고 플랫폼 목록을 갱신한 뒤 재정의를 제거한다. 최신 캐시를 확인한다. <a id="case-z11"></a> |
| Z12 | 지원 목록 유지, 콜백만 교체 | 재정의 없는 첫 조회, 플랫폼 통지, 명시 로케일 조회를 대조한다. <a id="case-z12"></a> |

## 리소스와 로딩

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Z13 | `zh_Hans_TW → zh_TW → zh_Hant_HK` | `ZhHans → ZhHantTw → ZhHantHk` <a id="case-z13"></a> |
| Z14 | `sr_Cyrl → sr_Latn` | 기본 상속값, 문자 재정의, 방향과 대체 글꼴을 대조한다. <a id="case-z14"></a> |
| Z15 | `es_ES` | `WidgetsLocalizationEsEs` · `MaterialLocalizationEs` · `CupertinoLocalizationEs` <a id="case-z15"></a> |
| Z16 | `ps` | RTL과 Cupertino 공급자 부재를 나눈다. <a id="case-z16"></a> |
| Z17 | 리소스 한 타입의 지원 대리자 둘을 뒤집는다. | 첫 항목만 로드한다. 처음이 미지원이면 다음이 가능하다. <a id="case-z17"></a> |
| Z18 | 자체 대리자가 있는 내부 `Localizations.override` | 타입별 상속 공급자와 이웃 하위 트리 분리를 본다. <a id="case-z18"></a> |
| Z19 | `en` 로드 후 `ar` 지연 | 완료 전에 접근성 요청 로케일과 로드된 방향·문구를 대조한다. <a id="case-z19"></a> |
| Z20 | 최초 로드 지연 후 거절 | 지연과 해제 균형, 숨은 첫 프레임, 오류, 시간제한을 기록한다. <a id="case-z20"></a> |
| Z21 | `ko → en` 요청, `en → ko` 완료 | 늦은 덮어쓰기를 확인하고 폐기 후 반복한다. <a id="case-z21"></a> |
| Z22 | `shouldReload=false → true` | 로케일과 대리자 타입을 유지한다. 실제 로드와 의존자 재구성을 기록한다. <a id="case-z22"></a> |
| Z23 | `ps.deleteButtonTooltip` · `ps.scrimOnTapHint` | 명시적 빈 문구와 남은 `$modalRouteName`을 구분한다. <a id="case-z23"></a> |
| Z24 | `ug` · `2024-02-29` | 양 끝 문구의 `fullDate$`와 `ltr`을 실제 글리프 구간과 대조한다. <a id="case-z24"></a> |

## 앱, 서식과 입력

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Z25 | Compass · `P=[ko]` | 비교 기본값 `en_US`에서 도달한 공급자를 확인한다. 프레임워크와 앱 문구를 나눈다. <a id="case-z25"></a> |
| Z26 | Compass · `nameTrips`, `selected(0)`, `selected(2)` | 문자가 섞인 가상 이름으로 치환, 숫자 표기와 양방향 순서를 비교한다. <a id="case-z26"></a> |
| Z27 | Compass · `2024-02-29 → 2025-02-28` | 연도가 다른 같은 달 분기다. 첫 서식 적용 후 로케일을 바꿔 이후 표시와 공유 원문을 비교한다. <a id="case-z27"></a> |
| Z28 | `l10n.yaml` + `synthetic-package=true` | 도구 오류 예상. 기존 산출물 시점을 별도 검사한다. <a id="case-z28"></a> |
| Z29 | `app_en.arb` + `@@locale=ko` | 조회 전 충돌이다. 변형만 있고 기본 언어가 없는 경우도 본다. <a id="case-z29"></a> |
| Z30 | `[en,fr] → [fr,en]` · `en`만 있음 | 선호 순서에 따라 누락 검사가 달라질 수 있다. 표시된 지원 목록을 실제 생성 분기와 대조한다. <a id="case-z30"></a> |
| Z31 | `Intl.selectLogic` · `morning`, `Morning`, `prefix.morning` | `morning=a`, `other=b`로 측정한 결과는 `a b a`다. <a id="case-z31"></a> |
| Z32 | `ko` · `0 1 2` | 모든 선택지를 주고 명시적 처리의 `012`와 끈 상태의 `OOO`를 대조한다. 분기 누락도 따로 본다. <a id="case-z32"></a> |
| Z33 | `zh_Hant_HK` · `DateFormat.yMd` | 직접 조회 `zh_HK`와 사전 검사 `zh`의 필드 순서를 비교한다. <a id="case-z33"></a> |
| Z34 | `ar` · `2024-02-29` · `-12.5` | 자료별 날짜 숫자를 비교한다. 간략 날짜의 `U+200F`와 부호 있는 소수의 `U+200E`를 보존한다. <a id="case-z34"></a> |
| Z35 | `bo` · `ug` · `es_ES` | 앞의 두 기본 날짜·숫자 대체와 마지막의 숫자 독립 선택을 확인한다. <a id="case-z35"></a> |
| Z36 | `en` · `2/29/2023`, `2/29/2024`, `2/29/2024!` | 엄격 파싱 측정은 실패, 통과, 실패다. 다음은 유효한 날짜를 조건식으로 거부해 두 오류를 나눈다. <a id="case-z36"></a> |

## 컨트롤과 프레임 변경

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Z37 | `firstDate = lastDate = 2024-02-29` | 같은 날 시각만 바꾼다. 초기 미선택, 같은 날짜, 전날과 다음 날을 시험한다. <a id="case-z37"></a> |
| Z38 | `2024-02-28 … 2024-03-01` · `2024-02-29` 차단 | 양 끝, 실제 수행한 내부 검사, 강조 경로, 확인 또는 취소를 기록한다. <a id="case-z38"></a> |
| Z39 | `locale=ar` · `textDirection=ltr` | 가장 가까운 방향과 언어 문구를 비교한다. 단일·기간 도우미에서 같은 테마로 명시 로케일 없이 반복한다. <a id="case-z39"></a> |
| Z40 | `en_GB` · `23:59` · `alwaysUse24HourFormat=false → true` | 표시, 입력, 검증, 확인을 나눈다. `24:00`과 `23:60`도 본다. <a id="case-z40"></a> |
| Z41 | `12 AM → 12 PM` · `1 PM → 11 PM` | 12시간제 입력에서 `00 → 12`와 `13 → 23`을 확인한다. 호출부 처리기가 바꾸지 않으면 취소 시 상태가 유지되는지 본다. <a id="case-z41"></a> |
| Z42 | `05`, `٥`, `۰۵`, `０５` | 같은 분 필드에 붙여넣기와 키보드 입력을 적용한다. 파싱, 선택과 검증 플래그를 본다. <a id="case-z42"></a> |
| Z43 | `minuteInterval=15` · `07:00 → 07:14 → 07:15` | 정렬, 불일치, 정렬이다. `0`, `7`, `60` 간격을 따로 시험한다. <a id="case-z43"></a> |
| Z44 | `dateAndTime → date` · 같은 차단일 | 새 상태로 시작해 조건식 호출, 스크롤 보정, 검사와 콜백을 추적한다. 정오 하한으로 반복한다. <a id="case-z44"></a> |
| Z45 | `monthYear` · `minimumDate=2024-03-15` · `2024-04-01` vs `2024-04-20` | 각각 삼월로 스크롤한다. 콜백 전 유효성과 반환된 첫날을 비교한다. <a id="case-z45"></a> |
| Z46 | `CupertinoTimerPicker` · `23:59:59 → 24:00:00` | 단위 간격에서 앞의 기간은 허용 범위고 뒤는 단언 실패다. 분·초의 나눗셈 조건도 분리한다. <a id="case-z46"></a> |
| Z47 | `ko → ar` · `320 × 568` · `1.0 → 2.0` | 언어만, 배율만, 둘 다 바꾼다. 요일 순서, 논리 여백, 월 탐색, 초점, 넘침, 입력 영역과 접근성 레이블 순서를 모은다. <a id="case-z47"></a> |
| Z48 | `light → dark` · `en → ar` 대기 | 선택 날짜를 고정한다. 색, 선택과 비활성 표시, 도움말, 복원한 스크롤, 의미와 다음 동작을 비교한다. 앱 상태 변경은 분리한다. <a id="case-z48"></a> |

## 독립 원문 검사

링크된 28개 파일에는 고정된 지역화 패키지 테스트와 선별한 프레임워크 앱, RTL, 날짜, 시각, 로케일 파일이 있다. Dart 구문에서 수신자 없는 직접 `test` 18곳과 `testWidgets` 736곳을 확인했다. 파일별 수에는 이웃 테스트도 들어간다. 반복, 그룹, 건너뛰기, 도우미 호출이 있어 실행 사례 수로 볼 수 없다.

| 파일 | `test` | `testWidgets` |
| --- | --- | --- |
| [`flutter_localizations/test/basics_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/basics_test.dart) | 0 | 4 |
| [`flutter_localizations/test/cupertino/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/cupertino/date_picker_test.dart) | 0 | 2 |
| [`flutter_localizations/test/cupertino/translations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/cupertino/translations_test.dart) | 0 | 11 |
| [`flutter_localizations/test/material/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/date_picker_test.dart) | 0 | 11 |
| [`flutter_localizations/test/material/date_time_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/date_time_test.dart) | 4 | 17 |
| [`flutter_localizations/test/material/tabs_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/tabs_test.dart) | 0 | 1 |
| [`flutter_localizations/test/material/time_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/time_picker_test.dart) | 0 | 14 |
| [`flutter_localizations/test/material/translations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/translations_test.dart) | 0 | 16 |
| [`flutter_localizations/test/override_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/override_test.dart) | 0 | 7 |
| [`flutter_localizations/test/text_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/text_test.dart) | 0 | 4 |
| [`flutter_localizations/test/widgets/translations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/widgets/translations_test.dart) | 0 | 1 |
| [`flutter_localizations/test/widgets_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/widgets_test.dart) | 0 | 27 |
| [`flutter/test/cupertino/app_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/app_test.dart) | 0 | 25 |
| [`flutter/test/cupertino/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/date_picker_test.dart) | 3 | 82 |
| [`flutter/test/cupertino/localizations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/localizations_test.dart) | 0 | 2 |
| [`flutter/test/material/app_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/app_test.dart) | 3 | 63 |
| [`flutter/test/material/calendar_date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/calendar_date_picker_test.dart) | 0 | 64 |
| [`flutter/test/material/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/date_picker_test.dart) | 0 | 108 |
| [`flutter/test/material/date_picker_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/date_picker_theme_test.dart) | 3 | 17 |
| [`flutter/test/material/date_range_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/date_range_picker_test.dart) | 0 | 81 |
| [`flutter/test/material/input_date_picker_form_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/input_date_picker_form_field_test.dart) | 0 | 19 |
| [`flutter/test/material/localizations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/localizations_test.dart) | 0 | 3 |
| [`flutter/test/material/time_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/time_picker_test.dart) | 0 | 96 |
| [`flutter/test/material/time_picker_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/time_picker_theme_test.dart) | 4 | 16 |
| [`flutter/test/widgets/app_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/app_test.dart) | 1 | 27 |
| [`flutter/test/widgets/directionality_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/directionality_test.dart) | 0 | 4 |
| [`flutter/test/widgets/localizations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/localizations_test.dart) | 0 | 10 |
| [`flutter/test/widgets/rtl_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/rtl_test.dart) | 0 | 4 |
