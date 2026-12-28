[English](../en/flutter-field-uses.md) | [简体中文](../zh-CN/flutter-field-uses.md) | 한국어

# Flutter 생성자 입력과 필드 읽기

[사용처 집계](flutter-consumers.md) · [등록 경로](flutter-values.md) · [필드 확인](flutter-field-review.md) · [외부 호출자](flutter-sample-uses.md) · [시나리오](flutter-use-scenarios.md)

명시적 공개 생성자 2,132개의 형식 인자 12,968개에서 인자 식별자, 실제 기록 대상 필드와 이를 읽는 선언을 따른다. 원래 12,398행에는 필드 초기화 인자 570개가 빠져 있다. [인자 보충 자료](flutter-arguments.md)를 별도로 유지한다. 등록 누락, 읽기 미확인과 실인자 생략은 원인이 다르다.

## 값 추적

1. 명시적 형식 인자부터 시작한다. 필드 초기화 인자는 분석기의 필드, 상위 전달 인자는 대응하는 인자, 위임 팩토리는 같은 이름이나 위치의 인자로 잇는다. 인자 자체를 전달하는 필드 초기화와 생성자 호출도 포함한다. 같은 인자는 다시 방문하지 않는다. 이것이 직접 집합이다.
2. 값 일부나 중첩 호출에서 인자를 참조하는 표현식으로 확장한다. 두 집합을 분리한다. 확장 집합은 필드 7,454개에 걸쳐 서로 다른 인자·필드 쌍 13,767개다. 분기나 콜백에 따라 어느 필드에도 값이 도달하지 않을 수 있다.
3. 읽기는 쓰기를 뺀 `B` 참조다. 보조 검토는 참조를 포함하는 SDK 선언 이름의 마지막 부분을 아래 순서로 검사한다. 재검토 대상을 다시 찾기 위한 필터다. 복사, 비교나 진단이 영향을 주지 않는다는 결론은 내릴 수 없다.

| 그룹 | 마지막 이름 또는 접두사 | 해당 읽기만 있는 필드 |
| --- | --- | --- |
| `equality` | `==`, `hashCode`, `compareTo` | 3 |
| `copy` | `copyWith`, `copyWithDefaults`, `merge`, `applyDefaults`, `lerp`, `lerpFrom`, `lerpTo`, `clone` | 5 |
| `diagnostics` | 접두사 `debug _debug toString describeForError` 또는 정확히 `toDiagnosticsNode` | 116 |
| 위의 여러 그룹 | — | 30 |

확장 집합에서 필드 7,168개에는 다른 본문 읽기가 있고 154개에는 위 그룹의 읽기만 있다. 나머지 132개 중 122개는 본문 읽기·단언 참조·본문 쓰기가 없고 9개에는 단언 참조, 1개에는 본문 쓰기가 있다. [필드 132개](flutter-field-review.md) 중 122개에는 §notread§ 입력이 있다. 여기에는 단언 9개와 쓰기 한 개가 포함된다. 나머지 10개는 입력이 읽히는 필드에도 연결된다.

## 인자별 첫 일치 경로

| ID | 검사 | 입력 |
| --- | --- | --- |
| `base` | 직접 연결된 필드에 다른 본문 읽기 있음 | 11604 |
| `derived` | 확장해야 다른 본문 읽기가 있음 | 627 |
| `helper` | 위 그룹의 읽기만 있으며 직접 필드 근거가 있음 | 181 |
| `aux` | 확장한 경우에만 위 그룹의 읽기 있음 | 14 |
| `notread` | 필드가 연결되지만 어느 필드에도 본문 읽기 없음 | 153 |
| `body` | 연결 필드는 없고 인자 자체의 본문 읽기 있음 | 335 |
| `via` | 연결 필드는 없고 전달받은 인자의 본문 읽기 있음 | 46 |
| `assert` | 인자 경로에 단언 용례만 있음 | 3 |
| `other` | 앞의 근거 없음 | 5 |

| 그룹 | Σ | `base` | `derived` | `helper` | `aux` | `notread` | `body` | `via` | `assert` | `other` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `alias` | 7763 | 7495 | 5 | 127 | 2 | 134 | 0 | 0 | 0 | 0 |
| `unclassified` | 4635 | 3548 | 622 | 47 | 12 | 17 | 335 | 46 | 3 | 5 |
| 기존 수집기 | 12398 | 11043 | 627 | 174 | 14 | 151 | 335 | 46 | 3 | 5 |
| 보충 | 570 | 561 | 0 | 7 | 0 | 2 | 0 | 0 | 0 | 0 |
| 전체 | 12968 | 11604 | 627 | 181 | 14 | 153 | 335 | 46 | 3 | 5 |

## 등록과 대조

[등록 결과 여덟 종류](flutter-values.md)를 행, 독립 사용처 검사를 열로 둔다. `name`은 수신자 표기 일치다. 계산된 필드, 위임 대상 읽기나 연결 필드 없음과 함께 나타날 수 있다. `checked`는 필드 연결 없이 검사가 있는 경우다. 다른 인자 읽기도 가능하다.

| 그룹 | Σ | `base` | `derived` | `helper` | `aux` | `notread` | `body` | `via` | `assert` | `other` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `name` | 4552 | 4370 | 116 | 16 | 0 | 23 | 23 | 4 | 0 | 0 |
| `declared` | 283 | 280 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 |
| `simple` | 199 | 199 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `derived` | 168 | 32 | 136 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `other-field` | 7404 | 6723 | 375 | 162 | 14 | 130 | 0 | 0 | 0 | 0 |
| `checked` | 34 | 0 | 0 | 0 | 0 | 0 | 31 | 0 | 3 | 0 |
| `other-use` | 323 | 0 | 0 | 0 | 0 | 0 | 281 | 42 | 0 | 0 |
| `no-ref` | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 5 |

§assert§와 §other§ 입력 그룹은 개별 확인할 수 있다. 생성자가 입력을 거부하거나 무시하거나 폐기 예정이거나 현재 환경에서 사용 불가일 수 있다. 관련성 판정 전에 해당 분기를 확인한다.

| ID | 생성자 | 인자 | `G` |
| --- | --- | --- | --- |
| `other` | [`foundation.BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L18) | [`length`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L21) | — |
| `other` | [`foundation.BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L23) | [`length`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L26) | — |
| `other` | [`foundation.BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L23) | [`value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L26) | — |
| `assert` | [`material.AppBarThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L389) | [`color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L393) | [414](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) |
| `other` | [`material.YearPicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1380) | [`initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | — |
| `assert` | [`services.RestorationBucket.empty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L505) | [`debugOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L513) | [516](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L516) |
| `assert` | [`services.RestorationBucket.child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L556) | [`debugOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L567) | [574](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L574) |
| `other` | [`widgets.PlatformSelectableRegionContextMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L29) | [`child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L33) | — |

## 예외 해석

| 소유자 | 검사 |
| --- | --- |
| [`BitField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/bitfield.dart#L24) | 유효한 가져오기 분기를 보존한다. [IO 구현](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13)은 길이를 연결하고 채움 생성자에서 비트값을 계산한다. 다른 분기의 서명은 별도 식별자다. 그쪽의 읽기 미확인을 IO 분기에 옮기지 않는다. |
| [`YearPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | 폐기 예정 인자는 이제 선택 월을 제공하지 않는다. `selectedDate`를 확인한 뒤 연도 선택과 콜백 값을 `CalendarDatePicker` 초기화와 구분한다. |
| [`PlatformSelectableRegionContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62) | 이 IO 구현은 `build`에서 예외를 던진다. 자식 인자가 있어도 조건부 가용성을 보존한다. |
| [`AppBarThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) | 여기서 `color`는 단언에 참여하고 필드는 `backgroundColor`로 초기화된다. [래퍼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90)와 [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L496)는 `color`를 명시적 대체값으로 쓴다. 세 연산을 분리한다. |
| [`RestorationBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L515) | 두 생성자 모두 단언 안에서 디버그 소유자를 대입한다. 복원 데이터는 디버그 전용 대입과 별도 확인한다. |
