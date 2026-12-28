[English](../en/flutter-audit.md) | [简体中文](../zh-CN/flutter-audit.md) | 한국어

# Flutter 모바일 분석

**Flutter 기본 경로는 정적 탐색을 유지한다.** 모바일 기기 없이 공식 위젯 테스트 호스트에 선택한 Dart 코드를 올릴 수 있다. 표준 실행 과정의 격리와 자원 한도는 미확인이다. 현재 CLI는 선언된 경로를 찾는다. 실제 앱을 Flutter에서 GPUI까지 대조한 결과는 미검증이다.

[다음 버전 결정 사항](flutter-next.md) · [위젯 찾기](flutter-widget-lookup.md) · [시나리오 목록](flutter-scenario-index.md) · [주제별 전체 자료](flutter-topics.md)

[첫 화면과 다음 동작](flutter-next.md#first-screen) · [인수 조회](flutter-widget-roles.md#lookup) · [기타 속성 출처](flutter-paint-evidence.md#other-starts) · [저장과 복구](flutter-replay-saves.md)

## 시작점 선택

| 질문 | 바로가기 |
| --- | --- |
| 위젯이 실제로 쓰는 값은 무엇인가? | [이름과 생성자](flutter-widget-lookup.md) → [인자](flutter-arguments.md) → [조건](flutter-checks.md) → [소비자](flutter-consumers.md) → [재조회](flutter-accessors.md) |
| Android와 iOS에서 무엇이 달라지는가? | [플랫폼 선택](flutter-mobile-scope.md) · [적응형 컨트롤](flutter-adaptive.md) · [입력](flutter-interaction.md) · [시맨틱](flutter-semantics.md) · [네이티브 호출](flutter-channels.md) |
| 원본에서 관측할 수 있는가? | [빌드 산출물](flutter-builds.md) · [공식 호스트](flutter-host.md) · [프레임 단서](flutter-observations.md) · [기존 근거](flutter-host-evidence.md) |
| dui가 보존하고 그릴 수 있는 것은 무엇인가? | [모델 목적지](flutter-model.md) · [변환](flutter-conversion.md) · [Rust와 CLI](flutter-migration.md) · [네 가지 추적](flutter-traces.md) |
| 어느 화면을 먼저 검증할 것인가? | [Compass 검색](flutter-search.md) · [예상 배치와 색](flutter-search-layout.md) · [재현](flutter-search-scenarios.md) · [대조 기록](flutter-evidence.md) |

## 조사로 확인한 범위

[dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) [UI 색인](flutter-widget-roles.md#lookup)은 검토한 위젯과 보조 타입의 항목 697개와 위치 7,526개 전체를 대조한다. [보충 비교](flutter-scenario-index.md#supplements)는 별도로 본다. 실제 프로젝트 적용 여부, 미등록 입력, 실행값, 독립 프레임과 [플랫폼 전체 판단](https://github.com/de-novo/dui/issues/2048)은 남아 있다. 이 검토에서 Flutter 앱, 모바일 빌드나 위젯 테스트는 실행하지 않았다.

| 단위 | 결과 | 한계 |
| --- | --- | --- |
| [SDK 식별자](flutter-roles.md) | 기록 47,664개. [모바일 진입점](flutter-mobile-scope.md)에서 파일 699개의 47,463개에 도달한다. | 가져온 파일만으로 분기 실행을 알 수 없다. 인벤토리에 `unclassified` 기록 20,698개가 남는다. [추가 확인](flutter-effect-checks.md)에서 미결 사항을 추적한다. |
| [위젯 소유자](flutter-widget-counts.md) | 내보낸 구체 타입 544개, 공개 생성자 689개, 입력 7,468자리다. | 컨트롤 소유자 7개는 별도다. 공개 생성 가능 여부와 모바일 지원은 각각 확인한다. |
| [스타일 후보](flutter-style-gaps.md) · [경로별 검토](flutter-missing-paths.md) | 선별 선언 1,672개. 공개 후보 1,666개 중 23개는 정확한 경로가 없다. | 이 선별 규칙 밖의 입력은 미결이다. `completeStyleCount`는 null로 둔다. |
| [스타일 수신 경로](flutter-declarations.md) | 표기 3,740개는 소스 대상 3,678개로 해석된다. 905개에 미변환 근거가 있다. | 공유 식별자, 게터와 설정자 차이, 문맥과 단위를 보존한다. |
| [사례 근거](flutter-fixtures.md) · [예외](flutter-fixture-joins.md) | 905개 중 393개는 같은 사례에 라벨과 입력 표기가 있다. 81개는 일부만 일치하고 431개는 다른 출발점이 필요하다. | 수신자와 최종값을 따라간다. 조건 하나를 바꾸고 대조군과 비교한다. |
| [표본 값](flutter-sample-values.md) · [별칭 타입](flutter-alias-types.md) | 스타일 520행 중 아홉 행은 수치나 열거형 대조가 필요하다. 별칭 2,251개 중 172개는 널을 제외해도 양쪽 타입에 상하위 관계가 없다. | 실제 멤버 값을 해석하고 [원본 행](flutter-sample-index.md)을 확인한 뒤 재현한다. |
| [모델 속성](flutter-model.md) | 목적지 200개. 기록된 Flutter 대조와 겹치는 속성은 30개이고 그중 27개에 긍정 근거가 있다. | 다른 픽스처와 렌더러 결과로 현재 CLI를 검증할 수 없다. |
| [대조 계획](flutter-scenario-index.md) | 31개 분류에 서로 다른 ID 849개다. | [지원 검증](https://github.com/de-novo/dui/issues/2048)을 위해 적용 여부, 조합과 결과를 따로 확인해야 한다. |

## 기준 자료 재현

[6dd2b414b](https://github.com/de-novo/dui/tree/6dd2b414bf0272cd2ef32cde6dbe7e5d4cd81f2a)의 [목록 안내](platform-inventory.md)와 [고정 판본](../../scripts/platforms/reference/pins.json)을 따른다. SDK 파일은 로컬에 둔다.

- [Flutter 3.50.4](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib) · 695 Dart
- [dart:ui](https://storage.googleapis.com/flutter_infra_release/flutter/9cd60c2018612c4602571f959abc20236181c996/sky_engine.zip) · 19 Dart
- Dart 3.14.4 · analyzer 14.8.0 · [flutter.dart](../../scripts/platforms/reference/flutter.dart)
- `flutter-sdk.jsonl` SHA-256 `7409e3fd3364680afad1df3777be4add59d7bb9a31996489d27ced0a05e4f926`

해시가 일치했다. 이 표를 재현하려면 기존 식별자를 보존한다. `web` 라이브러리 기록 80개가 포함된다. 이 80개만 빼면 공용, 데스크톱과 선택되지 않은 대안을 포함한 47,584개다. 모바일 소스 대조에는 [진입점 합집합](flutter-mobile-scope.md)을 쓴다. 어느 수치도 공개 모바일 전체 수를 확정하지 않는다.

| 라이브러리 | 선언 | 생성자 | 인자 | 명시기본식 | 매트릭스경로 |
|---|---|---|---|---|---|
| animation | 445 | 46 | 181 | 24 | 5 |
| cupertino | 3538 | 101 | 1312 | 317 | 253 |
| dart:ui | 1910 | 136 | 1026 | 165 | 140 |
| dart_plugin_registrant | 1 | 0 | 0 | 0 | 0 |
| foundation | 853 | 68 | 497 | 90 | 7 |
| gestures | 1307 | 85 | 771 | 90 | 13 |
| material | 19778 | 423 | 8250 | 831 | 2073 |
| painting | 1752 | 132 | 1400 | 212 | 183 |
| physics | 114 | 12 | 70 | 13 | 1 |
| rendering | 3435 | 208 | 2223 | 261 | 312 |
| scheduler | 105 | 4 | 42 | 6 | 0 |
| semantics | 697 | 21 | 213 | 14 | 0 |
| services | 2434 | 102 | 738 | 92 | 29 |
| widget_previews | 59 | 6 | 19 | 2 | 0 |
| widgets | 11156 | 787 | 6856 | 1013 | 724 |

전체 원본 ID 47,664개는 경로 37,785개에 해당한다. 생성자 2,132개의 인자 12,968개 중 570개는 밑줄로 시작한다. 나머지 12,398개는 이미 인자 선언에 포함되므로 한 번만 센다.

호출 가능 선언 입력 23,623자리 중 필수 10,130개, 기본식 선언 3,130개, 로컬 기본식 없는 상위 전달 2,059개, 나머지 선택 입력 8,304개다. 초기 수집기는 리터럴 기본값 1,734개를 기록했다. 나머지 표현식 1,396개를 포함한 전체 입력은 [해석한 표](flutter-arguments.md)를 쓴다. [열거 조회](flutter-enums.md)에서는 소유자 224개와 공개 표기 값 910개를 비공개 센티널과 분리한다.

## 경로 추적

[매트릭스](../../rules/support-matrix.v1.json)의 `modelProperties[].sourceInputs`와 `inputConverters.native`에서 Flutter 키의 합집합을 구한다. `Flutter/`를 떼고 정확히 대조한다. 첫 표기 대조에서 매개변수 외 일치 3,660개, 매개변수만 일치 51개, 다른 소유자나 확장이 필요한 29개를 찾았다. [해석 대조](flutter-declarations.md)는 수신 표기 3,740개 모두에서 소스 대상을 확인했다.

같은 경로를 연결 2,568개, 묶음 218개, 쓰기 없음 49개, 미변환 905개로 구분한다. 별칭 2,251개는 이 분류와 겹친다. 고유 목적지 200개는 따로 추적한다.

| 사유 | 경로 | 확인대상 |
|---|---|---|
| surroundings | 291 | 상속 환경 |
| not-visual | 275 | 이벤트·포커스·접근성 |
| element | 131 | 트리와 수명 |
| component | 120 | 부품과 조합 |
| context | 87 | 단위와 전제 |
| resource | 1 | `RenderImage.image` |

`TextField.cursorWidth` 생략과 6·10 논리 픽셀을 비교한다. [호스트 기록](../../.github/pr-evidence/flutter-caret-proof/README.md)은 생략 시 2다. 같은 부품·상태의 `caretWidth`를 추적한다. `CircularProgressIndicator`와 `LinearProgressIndicator`의 `color`와 `valueColor`는 수신자별 네 경로를 남기되 두 필드의 선언은 `ProgressIndicator`에서 찾는다. 현재 애니메이션 값이 정적 색보다 우선할 수 있다.

[생성자 입력 12,968자리](flutter-declarations.md)를 기존 소스 표기로 비교하면 목적지 3,016개, 미변환 근거 886개, 다른 등록 366개, 경로 없음 8,700개다. 다음 대조에서는 호출부 이름을 쓴다. 이름 있는 매개변수 539개를 바로잡은 결과는 각각 3,122개, 1,052개, 378개와 **8,416개**다. 이름이 맞아도 [필드와 소비자](flutter-field-uses.md)를 확인해야 한다. `Semantics.new`의 인자 84개는 모두 상위로 전달된다. [동작과 접근성](flutter-semantics.md)은 별도로 본다.

## 모바일 기본값과 경계

링크는 고정 프레임워크 원본이다. 단언은 디버그 검사로 구분한다. 출시 빌드 동작·테마 적용값·네이티브 접근성은 별도 관측이 필요하다.

| 원본 | 규칙과 경계 |
|---|---|
| [Opacity](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart) | 필수 0…1. 0에서도 탭이 전달될 수 있다. 의미 노출은 따로 본다. |
| [Visibility](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart) | 크기 유지에는 애니메이션과 상태 유지가 필요하다. 포커스 유지에는 상태 유지가 필요하다. 숨김 중 포커스를 따로 확인한다. |
| [Positioned](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart) | 좌·우·폭 중 최대 2개다. 세로축도 같다. |
| [Container](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart) | 색과 장식을 동시에 지정할 수 없다. 클립에는 장식이 필요하다. |
| [InteractiveViewer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart) | 기본 0.8…2.5. 최솟값은 유한한 양수이고 최댓값은 그 이상이다. |
| [ToggleableStateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart) | 부모가 변경을 수락하면 삼상 제안값은 false → true → null → false 순이다. |
| [SegmentedButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart) | 최소 1개 구간이 필요하다. 기본은 복수 선택과 빈 선택을 허용하지 않는다. |
| [RangeSlider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart) | 기본 0…1. 양 끝값은 범위 안에서 오름차순이며 같아도 된다. 분할 수는 생략하거나 양수다. |
| [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart) | 활성 여부는 위젯, 장식, true 순이다. 가림은 1줄만 허용한다. 읽기 전용 기본값은 false다. |
| [DropdownButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart) | 목록이 비어 있지 않고 선택값이 null이 아니면 정확히 1개가 일치해야 한다. |
| [CupertinoDatePicker](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart) | 분 간격은 60의 양의 약수이며 초기 분도 간격에 맞아야 한다. 15와 7을 비교한다. |
| [NavigationBar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart) | 목적지는 최소 2개다. 인덱스는 0부터 길이 미만이다. |
| [showDialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart) | 기본은 배경 탭으로 닫힌다. 아래 Cupertino 기본값과 비교한다. |
| [showCupertinoDialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart) | 기본은 배경 탭으로 닫히지 않는다. 명시 설정과 뒤로 이동을 따로 본다. |
| [AndroidView / UiKitView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart) | 생성 매개변수에는 코덱이 필요하다. 뷰 타입·제스처 소유자·경계를 기록하고 관측하지 못한 네이티브 자식은 미확인으로 둔다. |

호스트 비교에서 위젯·요소·배치·그림·터치·의미 기록을 구분한다. 위젯 테스트는 선택 장면을 다룰 수 있다. 실제 앱 진입점, 시스템 키보드, 내장 네이티브 뷰와 샌드박스 제한은 미확인이다. [호스트 평가](https://github.com/de-novo/dui/issues/1495)와 [통합](https://github.com/de-novo/dui/issues/2038)을 참고한다.
