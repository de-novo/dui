[English](../en/flutter-implementation-cases.md) | [简体中文](../zh-CN/flutter-implementation-cases.md) | 한국어

# Flutter 수신자와 호출 검증 사례

[본문 찾기](flutter-implementations.md) · [표 읽기](flutter-implementation-fields.md) · [매개변수 변화](flutter-implementation-types.md) · [참조 공백](flutter-implementation-unread.md) · [외부 재정의](flutter-implementation-samples.md) · [입력 효과 대조](flutter-implementation-effects.md) · [수신자 사례](flutter-implementation-cases.md) · [값 전달](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

아래는 제안한 검사다. 독립적인 [공식 호스트 관측](flutter-host-evidence.md), 매핑한 모델 사실과 렌더링 결과를 분리한다. SDK 판본, 단언 모드, 대상 플랫폼, 수신자 식별자, 진입 메서드, 매개변수 순번, 이벤트 순서와 오류를 기록한다. 부모 기하, 글자 배율, 로캘, 테마와 시계를 고정한다. 한 번에 입력 하나만 바꾼다.

## 저장 필드와 호출 가능한 게터

[`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv)를 `input`과 `relation`으로 거른다. 아래 첫 두 행은 저장 필드 `sdk41703`과 `u605:232C67`의 [추상 게터 참조](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L232)를 공유한다. 두 식별자만 비교하면 박스 콜백에 슬리버 인수가 들어갈 수 있다.

| 입력 | 수신자와 경로 | 대조와 관측 |
| --- | --- | --- |
| `sdk41709.2` | [`LayoutBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L381) · `ir079239` · `im32910` → `im32908` | 키를 유지하고 너비를 `320`에서 `480`으로 바꾼다. 호출 시 `BoxConstraints`, 선택한 하위 트리와 배치 후 자식 크기를 기록한다. 이 수신자에서는 `ir093937`을 제외한다. |
| `sdk45885.2` | [`SliverLayoutBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_layout_builder.dart#L29) · `ir093937` · `im37070` → `im37068` | 교차축 너비를 유지하고 스크롤 오프셋을 바꾼다. `SliverConstraints`, 남은 그리기 범위와 반환한 슬리버 기하를 기록한다. `ir079239`를 제외한다. |
| `sdk43220.2` | [`PreferredSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3048) · `ir086153` · `im02291` → `im34859` | 자식은 유지한다. 선호 높이, 위쪽 여백과 `Scaffold.primary`를 각각 바꾼다. 보고한 크기, 부모 최댓값과 실제 자식 사각형을 기록한다. |

## 널을 허용한 선언과 실행 시 필요한 제한 값

`ScrollPositionWithSingleContext`에서 `sdk33083.4`부터 `ir088849`까지 따라간다. `ic07087`에서 `im05971`과 `im05893`을 비교한다. 두 `clamp` 위치 모두 타입상 널을 받는다. [선택한 본문](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L962)은 값을 검사하고 조정된 대상을 [상위 메서드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport_offset.dart#L229)에 넘긴다. 유효한 위치를 연결하고 범위를 `0`과 `100`으로 정한다. `50`에서 시작해 `150`을 요청한다.

| 입력 | 소스 예상 | 독립 확인 |
| --- | --- | --- |
| 생략 또는 `true` | 선택된 구현은 기본이 참이며 `100`을 전달한다. | 하한 아래와 양쪽 경곗값도 검사한다. |
| `false` | `150`을 그대로 전달한다. | 요청 오프셋과 물리 보정 후 값을 별도 기록한다. |
| `null` | 단언이 활성화되면 단언 실패다. 꺼져 있으면 전달 전 널 단언에 도달한다. | 해당 시도에서 유효한 요청이 다음 메서드에 도달하지 않았는지 확인한다. |
| `duration` | 널과 영은 점프다. 양수는 애니메이션이고 곡선 생략 시 `Curves.ease`다. | 대상을 고정하고 시작, 중간, 완료와 안정 후 오프셋을 기록한다. |

## 포인터 이벤트와 누락 멤버 대조

[두 적중 검사 수신자](flutter-implementations.md)는 포인터 위치를 고정하고 호스트의 실제 적중 경로를 기록한다. [박스 메서드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3161), [슬리버 메서드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1887)와 [상위 선언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3977)을 대조한다. 메서드가 비었다고 경로의 다른 항목이 취소되지는 않는다. 기록 대조 시 잘못된 타입의 항목은 제외한다. 소비와 다시 그리기를 별도로 기록한다.

| 수신자 | 추상 결과 | 구분할 멤버 |
| --- | --- | --- |
| [`_WidgetInputBorderMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_state.dart#L498) | 7 | `copyWith` · `paint` · `isOutline` · `scale` · `getOuterPath` · `getInnerPath` · `dimensions` |
| [`_WidgetOutlinedBorderMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L708) | 5 | `copyWith` · `scale` · `getOuterPath` · `getInnerPath` · `paint` |
| [`_WidgetMouseCursorMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L476) | 1 | `debugDescription` |
| [`_MulticastCanvas`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L107) | 6 | `restoreToCount` · `getTransform` · `clipRSuperellipse` · `getLocalClipBounds` · `getDestinationClipBounds` · `drawRSuperellipse` |

앞의 세 수신자는 상태 속성을 먼저 해석한 후 반환 객체나 널을 확인한다. 누락 멤버를 직접 호출하면 [예외를 던지는 대체 처리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1042)에 이른다. 검사기 캔버스는 [상위 클래스에 위임](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L331)한다. 성공한 연산으로 보고하려면 호출 기록과 실제 결과가 필요하다. 해당 결과는 모두 `unverified`다.
