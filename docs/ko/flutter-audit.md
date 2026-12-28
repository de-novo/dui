[English](../en/flutter-audit.md) | [简体中文](../zh-CN/flutter-audit.md) | 한국어

# Flutter 모바일 분석

[이름으로 위젯 찾기](flutter-widget-lookup.md) · [입력 추적](flutter-widget-counts.md) · [조회 사례](flutter-widget-comparisons.md)

[남은 선언과 추가 참조 검사](flutter-effect-checks.md) · [비교 사례](flutter-effect-scenarios.md)

[모바일 플랫폼 선택](flutter-mobile-scope.md) · [적응형 컨트롤](flutter-adaptive.md) · [모바일 비교](flutter-adaptive-scenarios.md)

[프로젝트 사례](flutter-search.md) · [공식 테스트 점검](flutter-search-tests.md) · [기하와 색](flutter-search-layout.md) · [버튼 매핑](flutter-search-model.md) · [프로젝트 시나리오](flutter-search-scenarios.md)

[선언 사용처](flutter-consumers.md) · [필드 읽기](flutter-field-uses.md) · [디스패치](flutter-dispatch.md) · [효과 확인](flutter-use-gaps.md) · [사용처 시나리오](flutter-use-scenarios.md)

[독립 패키지 변경](flutter-package-deltas.md) · [호환 테마](flutter-compatibility.md) · [표현형 컨트롤](flutter-expressive.md) · [컨트롤 영향](flutter-package-effects.md) · [패키지 사례](flutter-package-scenarios.md)

[로케일 결정](flutter-locales.md), [메시지 키](flutter-messages.md), [서식 데이터](flutter-formats.md), [선택기](flutter-calendars.md), [로케일 사례](flutter-locale-scenarios.md)는 언어 선택과 텍스트, 레이아웃, 접근성 의미 및 입력을 연결한다.

[상호작용 추적](flutter-interaction.md)에서 모바일 포인터, 키보드와 포커스 판정을 [시나리오](flutter-interaction-scenarios.md)에 연결한다.

[모바일 편집](flutter-editing.md)은 컨트롤러, IME 연결, 폼, 선택과 실행 취소를 [편집 시나리오](flutter-edit-scenarios.md)로 추적한다.

[인수 조회](flutter-arguments.md) · [열거형](flutter-enums.md) · [생성 경로](flutter-construction.md) · [인수 사례](flutter-argument-cases.md)

[모바일 경계](flutter-native-arguments.md) · [채널](flutter-channels.md) · [플러그인](flutter-plugins.md) · [플랫폼 뷰](flutter-platform-views.md) · [텍스처](flutter-textures.md) · [네이티브 시나리오](flutter-native-scenarios.md)

[자산](flutter-assets.md) · [이미지](flutter-images.md) · [글꼴](flutter-fonts.md) · [아이콘](flutter-icons.md) · [애니메이션 경로](flutter-animated-icons.md) · [셰이더](flutter-shaders.md) · [Compass 데이터](flutter-compass-assets.md) · [자산 시나리오](flutter-resource-scenarios.md)

[요소 식별](flutter-identity.md) · [상태 소유자](flutter-state-index.md) · [앱 생명주기](flutter-lifecycle.md) · [복원](flutter-restoration.md) · [복원 색인](flutter-restoration-index.md) · [U01–U36](flutter-lifecycle-scenarios.md)

[테마](flutter-themes.md) · [테마 색인](flutter-theme-index.md) · [색과 서체](flutter-palette.md) · [색상 이름](flutter-swatches.md) · [화면 환경](flutter-environment.md) · [글자 확대](flutter-scaling.md) · [환경 시나리오](flutter-environment-scenarios.md)

[생성자 검사](flutter-checks.md) · [경계와 예외 사례](flutter-guard-cases.md) · [콜백 분석](flutter-callables.md) · [시그니처 색인](flutter-signatures.md) · [콜백 시나리오](flutter-callback-scenarios.md)

[CLI 경로](flutter-routes.md) · [탐색](flutter-navigation.md) · [Compass](flutter-compass.md) · [경로 시나리오](flutter-route-scenarios.md)

[빌드](flutter-builds.md) · [호스트 한계](flutter-host.md) · [프레임 사실](flutter-observations.md) · [보존 근거](flutter-host-evidence.md) · [호스트 시나리오](flutter-host-scenarios.md)

[공통 모델](flutter-model.md) · [변환](flutter-conversion.md) · [Rust 판단 기준](flutter-migration.md) · [근거 추적](flutter-traces.md)

[선언 역할](flutter-roles.md) · [소스 영역](flutter-areas.md) · [스타일 후보와 빠진 경로](flutter-style-gaps.md)

[그리기와 리소스](flutter-paint.md), [애니메이션](flutter-motion.md)은 P01–P20과 M01–M20을 다룬다.

[배치](flutter-layout.md) · [스크롤](flutter-scroll.md) · [텍스트 지표](flutter-text.md)

[접근성 계약](flutter-semantics.md) · [입력 검사](flutter-input.md)

[위젯 카탈로그](flutter-widget-catalog.md) · [컨트롤 외 위젯 371개](flutter-widget-scenarios.md)

[바인딩 검토](flutter-bindings.md) · [상태와 테마](flutter-state.md) · [전환 검증](flutter-transitions.md)

[값 범위](flutter-values.md)와 [경계 사례](flutter-boundaries.md)에서 생략, 인자 전달, 조건과 실패를 다룬다.

[패키지와 로케일 차이](flutter-packages.md)에서 독립 UI 패키지와 언어 델리게이트를 다룬다.

[선언 검토](flutter-declarations.md)에서 매트릭스 경로 전체를 확인하고 아래 원문 표기 기준 수치를 보정했다. 호출 이름 기준으로 수신 경로가 없는 생성자 인자는 8,416개다.

[모바일 시나리오](flutter-scenarios.md)는 비교 계획이다. 이번 분석에서는 앱을 실행하지 않았다. [자격 판정](roadmap.md#release-gate)은 남아 있다.

## 기준 자료 재현

[6dd2b414b](https://github.com/de-novo/dui/tree/6dd2b414bf0272cd2ef32cde6dbe7e5d4cd81f2a)의 [목록 안내](platform-inventory.md)와 [고정 판본](../../scripts/platforms/reference/pins.json)을 따른다. SDK 파일은 로컬에 둔다.

- [Flutter 3.50.4](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib) · 695 Dart
- [dart:ui](https://storage.googleapis.com/flutter_infra_release/flutter/9cd60c2018612c4602571f959abc20236181c996/sky_engine.zip) · 19 Dart
- Dart 3.14.4 · analyzer 14.8.0 · [flutter.dart](../../scripts/platforms/reference/flutter.dart)
- `flutter-sdk.jsonl` SHA-256 `7409e3fd3364680afad1df3777be4add59d7bb9a31996489d27ced0a05e4f926`

해시가 일치했다. 먼저 원본 ID, 다음으로 경로별로 집계한다. 필드와 생성자 인자는 경로가 같을 수 있다. 재현을 위해 수집기 결과에 웹 80건을 유지했다. 나머지 47,584건에는 공통·데스크톱 API가 포함된다. 모바일 공개 API의 전체 범위는 미확인이다.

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

호출 인자 23,623개 중 필수 10,130개, 명시 기본식 3,130개, 자체 기본식 없이 상위로 전달하는 인자 2,059개, 나머지 선택 인자 8,304개다. 수집기가 리터럴로 기록한 기본값은 1,734개다. 나머지 1,396개 표현식은 원문에서 확인한다. 열거형 224개와 값 910개를 상수와 분리한다.

## 경로 추적

[매트릭스](../../rules/support-matrix.v1.json)의 `modelProperties[].sourceInputs`와 `inputConverters.native`에서 Flutter 키의 합집합을 구하고 `Flutter/`를 빼고 대조한다. 3,740개 중 3,660개는 인자 이외의 선언과 일치하고 51개는 인자만 일치하며 29개는 다른 소유자나 확장 확인이 필요하다. 상속은 별도 확인한다.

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

생성자 인자 12,968개 중 소유자·이름으로 목적지가 연결되는 인자는 3,016개, 사유 등록 886개, 기타 등록 366개, 직접 경로 없음 8,700개다. `Semantics.new`의 인자 84개는 모두 상위로 전달된다. 스타일 표에 없는 동작과 접근성은 별도 검토한다. `completeStyleCount`는 null로 둔다.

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
