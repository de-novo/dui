[English](../en/flutter-checks.md) | [简体中文](../zh-CN/flutter-checks.md) | 한국어

# Flutter 생성자 조건과 검사

[SDK 전체 검사와 생성자 밖의 실패](flutter-guards.md)

[위치별 대조값, 소스 경로와 예외 조건](flutter-predicates.md)

[위젯 색인](flutter-widget-checks.md) 또는 [엔진과 프레임워크 색인](flutter-sdk-checks.md)에서 생성자를 찾고 아래 범주와 [경계 및 예외 사례](flutter-guard-cases.md)를 적용한다. [인수 전달](flutter-values.md)과 [콜백 시그니처](flutter-callables.md)는 따로 추적한다. [#2033](https://github.com/de-novo/dui/issues/2033)의 검증 설계 결과이며 동작 실행은 모두 미검증이다.

## 범위와 독립 재집계

[선언 판본](flutter-declarations.md)의 해석 단위 714개를 Dart 3.14.4와 analyzer 14.8.0으로 재검토했다. 형식 매개변수 기록 23,623개 모두 소스 위치, 기반 요소와 표시 타입으로 대조했다. 클로저를 포함해 소속 선언 아래의 단언과 예외 발생식을 순회한다. 파일, 줄과 열로 위치를 식별한다. 대상 생성자 검사가 있는 `dart:ui` 파일 셋은 엔진 소스와 바이트 단위로 같았다. 고정 판본 검토에 명시된 분석기 한계는 유지한다.

| 기록된 소속 선언 | `assert` | `throw` |
| --- | --- | --- |
| `dart-constructor` | 998 | 59 |
| `dart-method` | 2115 | 237 |
| `dart-getter` | 112 | 50 |
| `dart-setter` | 115 | 6 |
| `dart-function` | 77 | 28 |
| `dart-library-getter` | 1 | 3 |
| `dart-library-setter` | 1 | 1 |
| 스냅샷 키 밖 | 2392 | 234 |
| Σ | 5,811 | 618 |

스냅샷 명시적 생성자 2,132개 중 단언이 있는 것은 468개, 예외 발생식이 있는 것은 39개이며 합집합은 492개다. 나머지 1,640개에는 해당 지역 검사가 없다. 상위 생성자 호출, 필드 초기화, 세터, 빌더, 이후 렌더링, 플랫폼 바인딩이나 데이터에서 제약이 생길 수 있다. 지역 수치만으로 무제한 도메인을 입증할 수 없다.

단언 998곳 중 초기화 목록 882곳, 문장 116곳이다. 지역 인수 하나를 직접 참조하는 곳은 554곳, 여러 개인 곳은 371곳, 직접 참조가 없는 곳은 73곳이다. 문장 중 5곳은 다른 단언 안에 있고 1곳은 [지연 구분자 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L317) 안에 있다. 중첩과 실행 계기를 보존한다. [Dart 단언](https://dart.dev/language/error-handling#assert)은 비활성화될 수 있다. 상수 평가, 단언 활성화, 일반 실행 검사와 릴리스 동작은 별도 관측이다.

## 모든 조건의 검사 범주

해당 판본의 분석기 AST 조건 표시가 같으면 묶고 검토할 위험에 따라 주 검사 범주 하나를 부여한다. 모든 출현과 전체 표현식을 보존한다. 서로 다른 614개 중 438개는 한 번, 176개는 여러 번 나온다. 가장 흔한 조건은 28번 나타나며 널 허용 높이 효과의 음수 여부를 검사한다. 같은 구문이어도 기본값이나 효과가 같다는 의미는 아니다.

행마다 서로 다른 조건, 위치, 해당 범주 안의 생성자와 지역 인수 하나 이상을 직접 참조한 위치를 센다. 생성자는 여러 범주에 속할 수 있다. 예시는 실제 검사 위치로 연결한다.

| 범주 | 조건 | 위치 | 생성자 | 직접 | 예시 | 검증 설계 |
| --- | --- | --- | --- | --- | --- | --- |
| `positive` | 49 | 121 | 72 | 120 | [`CupertinoSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L90) | 음수, 0, 양수. 허용되면 생략과 널로 반복한다. |
| `nonnegative` | 95 | 198 | 113 | 198 | [`ActionChip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L125) | 실수는 양과 음의 영을 모두 포함한다. 유효한 영이 그리기를 숨기는지 가는 선을 남기는지 확인한다. |
| `bound` | 64 | 93 | 64 | 93 | [`Stepper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L233) | 고정 한계, 영 제외, 마스크와 예외 표지값을 각각 확인한다. |
| `finite` | 11 | 15 | 8 | 13 | [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L514) | 양쪽 무한대와 NaN을 각각 대조한다. 한쪽 검사로 두 무한대를 모두 제외할 수는 없다. |
| `relation` | 39 | 57 | 41 | 56 | [`RangeSlider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L178) | 입력을 같게 하고 순서를 바꾼 뒤 끝점 하나만 움직인다. 부호와 파생 제약도 포함한다. |
| `count` | 28 | 39 | 33 | 37 | [`DataTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L503) | 비어 있음, 최소, 길이 불일치, 중복, 키 누락과 구성원 하나의 위반. |
| `index` | 18 | 20 | 19 | 20 | [`DropdownButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1022) | 처음, 마지막, 끝 초과, 부재, 단일 대응과 동등한 다중 대응. |
| `geometry` | 15 | 28 | 20 | 28 | [`DragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L128) | 성분 유효성, 직교 축, 균일한 가장자리, 치수와 연동 델타. |
| `date` | 26 | 32 | 10 | 26 | [`CupertinoDatePicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L361) | 시계 출처, 날짜 끝점 포함, 간격 나눗셈, 활성 모드, 선택 조건과 시간 단위. |
| `text` | 25 | 30 | 20 | 23 | [`RenderEditable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L348) | 빈 내용, 코드 단위, 문자소, 특수 자리표시자, 언어 태그와 편집 후 범위를 시험한다. |
| `choice` | 71 | 106 | 79 | 106 | [`ReorderableListView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/reorderable_list.dart#L128) | 대안 조합을 시험하고 둘 다 없거나 모두 있는 경우가 잘못됐다면 음성 대조군으로 둔다. |
| `needs` | 59 | 89 | 66 | 88 | [`RawAutocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L192) | 선행값이나 짝을 하나씩 제거하고 역방향 의존성도 따로 확인한다. |
| `mode` | 55 | 98 | 73 | 93 | [`Visibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L257) | 관련 플래그와 열거값을 따로 또는 함께 전환한다. 도달 불가나 명시적 거부 분기도 포함한다. |
| `helper` | 13 | 17 | 15 | 15 | [`SliverList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L317) | 검사기나 빌더 내부의 분기, 입력과 평가 시점을 따른다. |
| `lifetime` | 10 | 12 | 9 | 5 | [`DisposableBuildContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/disposable_build_context.dart#L33) | 마운트, 폐기, 소유, 등록과 플랫폼 의존 상태를 확인한다. |
| `debug` | 36 | 43 | 33 | 4 | [`InkSparkle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L165) | 진단, 할당 추적, 내부 기록과 테스트 전용 초기화를 공개 허용값과 구분한다. |
| Σ | 614 | 998 | — | 925 | — | — |

논리 묶음을 유지한다. 바깥의 논리곱과 논리합만 재귀 분할하면 항 1,726개가 된다. 단락 평가나 반복이 가능하다. 관련 항마다 앞 조건을 해당 항에 도달할 상태로 유지하고 가능하면 그 항만 바꾼 뒤 전체 표현식을 검증한다. 도달 불가 조합은 실행한 것으로 처리하지 않고 그대로 기록한다.
