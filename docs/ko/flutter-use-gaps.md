[English](../en/flutter-use-gaps.md) | [简体中文](../zh-CN/flutter-use-gaps.md) | 한국어

# Flutter 효과 확인이 남은 입력

[전체 ID에 대한 후속 판정](flutter-decisions.md)은 이 초기 분류를 대조 기준으로 유지한다.

[남은 선언별 점검](flutter-effect-checks.md) · [추가 호출자](flutter-extra-callers.md) · [게터와 설정자 근거](flutter-accessors.md)

[역할](flutter-roles.md) · [참조 규칙](flutter-consumers.md) · [재정의](flutter-dispatch.md) · [공식 예제](flutter-sample-uses.md) · [필드 검토](flutter-field-review.md) · [제안 검사](flutter-use-scenarios.md)

[dui eb08fe8ef](https://github.com/de-novo/dui/tree/eb08fe8ef0aa5f0e572075dff79a73ed46b2039c)의 입력 분류는 그대로 둔다. 아래 근거로 다음 확인 질문을 정한다. 타입이 맞아도 도달할 수 없거나 다른 인스턴스에 적용될 수 있다. 일치를 찾지 못한 경우에도 앱 코드, 암묵 연산, 플러그인이나 네이티브 콜백이 사용할 수 있다.

## 미분류 20,698개

첫 일치 행을 쓴다. `B`는 해당 입력에 대한 읽기, 호출 또는 쓰기 등 일치하는 본문 연산이다. [보조 이름 필터](flutter-field-uses.md)는 다음 검사를 구분할 때만 사용한다. 원래 원문 ID, 사유와 나머지 근거를 행마다 유지한다.

| ID | 선언 | 검사 |
| --- | --- | --- |
| `argument` | 4635 | 생성자 형식 인자다. 사용 판단 전에 전달을 확장한다. |
| `read` | 9558 | 보조 필터 밖에 쓰기 외 본문 사용이 있다. 실제 조건, 부분과 값을 검사한다. |
| `support` | 613 | 쓰기 외 사용이 복사·비교·진단 그룹에 한정된다. 반환값과 무효화를 확인한다. |
| `write` | 417 | 본문 그룹에는 쓰기만 있다. 세터, 조기 반환과 이후 읽기를 검사한다. |
| `base` | 3424 | 상위 계약에 본문 근거가 있다. 거부 쌍까지 수신자를 검사한다. |
| `outside` | 856 | 외부 대조에서만 본문 근거가 있다. 실제 앱이나 테스트와 검증식을 찾는다. |
| `guard` | 93 | 단언 참조가 남는다. 디버그와 릴리스 동작을 구분한다. |
| `none` | 1102 | 앞 분류와 일치하지 않는다. 아래 잔여 검토를 적용한다. |

| 첫 질문 | Σ | `argument` | `read` | `support` | `write` | `base` | `outside` | `guard` | `none` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `appearance` | 1252 | 607 | 634 | 1 | 7 | 0 | 1 | 0 | 2 |
| `asset` | 20 | 14 | 3 | 0 | 2 | 0 | 0 | 0 | 1 |
| `build` | 341 | 0 | 65 | 0 | 0 | 265 | 7 | 0 | 4 |
| `builder` | 148 | 36 | 107 | 0 | 0 | 1 | 0 | 3 | 1 |
| `callback` | 913 | 236 | 623 | 4 | 21 | 2 | 8 | 1 | 18 |
| `composition` | 1522 | 1075 | 443 | 0 | 3 | 0 | 0 | 0 | 1 |
| `compute` | 4102 | 0 | 1666 | 182 | 0 | 1444 | 362 | 31 | 417 |
| `dependencies` | 29 | 4 | 23 | 0 | 2 | 0 | 0 | 0 | 0 |
| `effect` | 2769 | 0 | 1227 | 52 | 1 | 1222 | 95 | 11 | 161 |
| `environment` | 287 | 98 | 150 | 8 | 27 | 0 | 1 | 0 | 3 |
| `events` | 107 | 29 | 70 | 0 | 2 | 0 | 4 | 0 | 2 |
| `gate` | 652 | 210 | 374 | 5 | 36 | 8 | 6 | 3 | 10 |
| `geometry` | 685 | 349 | 280 | 3 | 37 | 2 | 6 | 0 | 8 |
| `geometry2` | 26 | 8 | 10 | 0 | 7 | 0 | 0 | 0 | 1 |
| `host` | 61 | 46 | 13 | 0 | 2 | 0 | 0 | 0 | 0 |
| `infrastructure` | 350 | 142 | 114 | 41 | 5 | 6 | 23 | 14 | 5 |
| `input` | 1227 | 515 | 597 | 64 | 18 | 1 | 18 | 3 | 11 |
| `modeldata` | 62 | 21 | 37 | 0 | 4 | 0 | 0 | 0 | 0 |
| `opaque` | 78 | 27 | 43 | 1 | 6 | 0 | 0 | 0 | 1 |
| `paint` | 95 | 34 | 41 | 0 | 15 | 0 | 5 | 0 | 0 |
| `payload` | 1182 | 478 | 598 | 16 | 68 | 3 | 11 | 0 | 8 |
| `read` | 2983 | 0 | 1556 | 226 | 0 | 462 | 293 | 23 | 423 |
| `resource` | 76 | 11 | 54 | 3 | 3 | 0 | 5 | 0 | 0 |
| `route` | 59 | 19 | 40 | 0 | 0 | 0 | 0 | 0 | 0 |
| `runtime` | 13 | 5 | 7 | 1 | 0 | 0 | 0 | 0 | 0 |
| `scope` | 56 | 0 | 31 | 0 | 6 | 0 | 0 | 0 | 19 |
| `scroll` | 78 | 32 | 32 | 0 | 7 | 0 | 6 | 0 | 1 |
| `semantics` | 624 | 242 | 256 | 3 | 117 | 0 | 3 | 0 | 3 |
| `state` | 188 | 47 | 138 | 0 | 3 | 0 | 0 | 0 | 0 |
| `stateValue` | 90 | 26 | 64 | 0 | 0 | 0 | 0 | 0 | 0 |
| `temporal` | 16 | 7 | 9 | 0 | 0 | 0 | 0 | 0 | 0 |
| `themes` | 18 | 13 | 5 | 0 | 0 | 0 | 0 | 0 | 0 |
| `time` | 589 | 304 | 248 | 3 | 18 | 8 | 2 | 4 | 2 |
| Σ | 20698 | 4635 | 9558 | 613 | 417 | 3424 | 856 | 93 | 1102 |

## 잔여 확인

`none`에서 최우선 그룹은 참조 없음 1,092개, 선언 문맥 7개와 구조적 본문 참조 3개다. 아래 순서로 추가 검사해 판정 보류 사유를 확인한다. 모바일 적용 여부는 별도로 확인한다.

| ID | 선언 | 검사 | 예시 |
| --- | --- | --- | --- |
| `scope` | 19 | 범위 표지다. 해시를 보존한다. | — |
| `noExport` | 111 | 검토한 이름공간에서 재노출되지 않았다. 실제 가져오기 분기를 확인한다. | [`foundation.BitField.[]`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L28) |
| `deprecated` | 35 | 폐기 예정 선언이다. 판본과 대체 대상을 별도 확인한다. | [`dart:ui.ChannelBuffers.drain`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/channel_buffers.dart#L411) |
| `object` | 349 | `toString`, `hashCode` 또는 `==`다. 암묵 호출과 기본 타입을 통한 연산을 본다. | [`dart:ui.OffsetBase.==`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L78) |
| `external` | 0 | 외부 멤버다. 네이티브 진입점과 실제 플랫폼을 확인한다. | — |
| `abstract` | 100 | 추상 멤버다. 구체 구현이나 테스트 대역을 찾는다. | [`dart:ui.Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2918) |
| `debug` | 29 | 이름이 `debug` 또는 `_debug`로 시작한다. 모드와 단언을 확인한다. | [`dart:ui.ImmutableBuffer.debugDisposed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8932) |
| `getter` | 201 | 게터다. 저장된 데이터와 다른 읽기 경로를 추적한다. | [`dart:ui.OffsetBase.isInfinite`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L20) |
| `setter` | 21 | 세터다. 앱 대입과 저장값 변경을 확인한다. | [`dart:ui.Paint.strokeMiterLimit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1567) |
| `field` | 42 | 필드다. 남은 콜백, 데이터와 다른 사용처를 검사한다. | [`dart:ui.Tangent.position`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3574) |
| `top_level_variable` | 2 | 라이브러리 값이다. 앱 코드의 선택과 접근을 확인한다. | [`cupertino.cupertinoDesktopTextSelectionControls`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/desktop_text_selection.dart#L97) |
| `call` | 193 | 남은 함수나 메서드다. 피연산자, 암묵 디스패치와 앱 호출을 검증한다. | [`dart:ui.OffsetBase.<`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L39) |

한 입력이 여러 조건을 만족할 수 있다. 여기서 외부 선언 19개는 모두 범위 판정이 앞서므로 뒤쪽 외부 행은 비어 있다. 우선순위 적용 전 추상 멤버 128개 중 100개가 추상 행에 처음 일치한다. 일반 객체 그룹은 문자열 변환 175개, 해시 114개와 비교 60개다. 선택한 행에만 해당한다.

## 남은 근거 찾기

| 라이브러리 | `guard` | `none` | 메서드 | 게터 | 세터 | 기타 |
| --- | --- | --- | --- | --- | --- | --- |
| `animation` | 1 | 24 | 23 | 1 | 0 | 0 |
| `cupertino` | 0 | 13 | 1 | 6 | 0 | 6 |
| `dart:ui` | 7 | 228 | 116 | 88 | 17 | 7 |
| `foundation` | 3 | 54 | 38 | 12 | 0 | 4 |
| `gestures` | 4 | 22 | 14 | 1 | 0 | 7 |
| `material` | 4 | 154 | 39 | 103 | 0 | 12 |
| `painting` | 10 | 77 | 48 | 28 | 0 | 1 |
| `physics` | 0 | 1 | 1 | 0 | 0 | 0 |
| `rendering` | 38 | 100 | 55 | 37 | 4 | 4 |
| `scheduler` | 4 | 4 | 4 | 0 | 0 | 0 |
| `semantics` | 0 | 54 | 6 | 47 | 1 | 0 |
| `services` | 0 | 83 | 38 | 41 | 0 | 4 |
| `web` | 0 | 19 | 6 | 11 | 2 | 0 |
| `widget_previews` | 0 | 9 | 4 | 0 | 0 | 5 |
| `widgets` | 22 | 260 | 179 | 59 | 2 | 20 |
| Σ | 93 | 1102 | 572 | 434 | 26 | 70 |

마지막 네 열은 `none`만 나눈다. 기타 70개는 필드 52개, 함수 16개, 라이브러리 변수 2개다. `guard` 93개는 메서드 36개, 게터 23개, 라이브러리 변수 20개, 필드 8개, 함수 6개다. 다른 소유자에 같은 이름이 있어도 단언 모드를 기록한다.

앞의 `base` 그룹은 수신자 검사 전이다. 3,424개 중 명시 타입 일치 2,303개, 추가 암묵 일치 315개, 미확정 765개, 일치와 미해결 위치 없이 타입 불일치 4개, `super`만 37개다. [후보 전체 3,426개](flutter-dispatch.md)에는 스타일 선언 2개도 포함된다. 이 결과만으로 검증 완료가 되지 않는다.

## 비슷한 이름과 별도 판정

| 경로 | 질문 |
| --- | --- |
| [`SemanticsConfiguration.isButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6628) | 읽기와 쓰기를 분리한다. [렌더 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4979)는 세터를 호출해 플래그 묶음을 갱신할 수 있다. [노드 갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L3847)은 플래그를 복사한다. 게터 참조가 없어도 버튼 플래그가 있을 수 있다. 결과 노드, 동작과 네이티브 안내는 별도로 검증한다. |
| [`ButtonStyleButton.enabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) | 누름 콜백이 없어도 길게 누름은 가능하다. 두 nullable 콜백을 추적한 뒤 [비활성 상태](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L358), [포커스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L562)와 [의미](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L594)를 검사한다. |
| [`Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2921) | 추상 읽기나 쓰기, 백엔드 저장과 윤곽 채움을 구분한다. [그리기 경로](flutter-paint.md)에서 자체 교차와 정확한 채움 규칙을 확인한다. |

## 별칭 8,109개

타입 별칭 346개는 최우선 그룹 기준 본문 타입 일치 52개, 선언 문맥 275개, 미연결 19개다. 호출 위치의 실제 타입을 확인한다. 필드 초기화 인자 7,763개는 [별도로 집계](flutter-field-uses.md)한다. 7,495개는 일반 읽기가 있는 필드에 직접, 5개는 확장으로만 도달한다. 129개는 보조 읽기만 하나 이상 있고 일반 읽기는 없다. 134개는 연결 필드의 읽기가 없다. 필드 초기화 인자는 상태, 배치, 외형, 제스처나 의미에 영향을 줄 수 있다.
## 스타일 후보와 변환 경로

[매트릭스 대조](flutter-style-gaps.md)와 사용처 그룹을 교차한다. `scope`는 검토한 내보내기 대상 밖이다. `missing`인 공개 후보 23개는 사용처에 관계없이 경로 누락을 유지한다. 전체 행에서 쓰기만 확인된 100개는 세터다. 본문은 게터 읽기 전에 저장값·기하·그림을 바꿀 수 있다. 실제 수신자와 무효화를 확인한다.

| 그룹 | Σ | `read` | `support` | `write` | `none` |
| --- | --- | --- | --- | --- | --- |
| `bundle` | 50 | 47 | 0 | 3 | 0 |
| `linked` | 1451 | 1363 | 2 | 76 | 10 |
| `missing` | 23 | 22 | 0 | 1 | 0 |
| `noWrites` | 38 | 28 | 0 | 7 | 3 |
| `scope` | 6 | 2 | 0 | 2 | 2 |
| `unconverted` | 104 | 89 | 1 | 11 | 3 |
| Σ | 1672 | 1551 | 3 | 100 | 18 |

변환 경로가 빠진 공개 후보 23개 중 22개는 읽기가 있고 1개는 쓰기만 있다. 이 23개는 본문 참조 없는 18개와 겹치지 않는다.

본문 참조 없는 18개는 예제 일치가 없다. 2개는 상위 사용이 있고 테스트에서 6개를 읽고 3개를 쓴다. 나머지 7개는 구체 사용처 확인이 남았다. 보조 읽기만 있는 3개도 함께 확인한다. 끝 열은 테스트 본문 참조다. 위젯, 렌더 객체와 페인터에서 같은 이름이라도 입력과 대상을 따로 검증한다.

| 입력 | 종류 | 매트릭스 | 그룹 | 원문 | 테스트 |
| --- | --- | --- | --- | --- | --- |
| [`dart:ui.Paint.imageFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1693) | `SETTER` | `linked` | `none` | — | — |
| [`cupertino.CupertinoCheckbox.inactiveColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L240) | `FIELD` | `linked` | `none` | — | — |
| [`cupertino.CupertinoModalPopupRoute.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L1184) | `FIELD` | `linked` | `base` | [2300](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | — |
| [`cupertino.CupertinoTextFormFieldRow.padding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L267) | `FIELD` | `linked` | `none` | — | — |
| [`material.NavigationRailDestination.indicatorColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1145) | `FIELD` | `linked` | `none` | — | — |
| [`material.NavigationRailDestination.indicatorShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1148) | `FIELD` | `linked` | `none` | — | — |
| [`material.Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L350) | `FIELD` | `linked` | `testRead` | — | [1173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173) |
| [`widgets.RawWebImage.fit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart#L38) | `FIELD` | `scope` | `none` | — | — |
| [`widgets.RawWebImage.alignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart#L41) | `FIELD` | `scope` | `none` | — | — |
| [`widgets.PageRouteBuilder.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L143) | `FIELD` | `linked` | `base` | [2300](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | — |
| [`widgets.RouteBarrierDetails.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2872) | `FIELD` | `unconverted` | `testRead` | — | [2874](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2874) |
| [`widgets.TwoDimensionalScrollView.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L150) | `FIELD` | `noWrites` | `testRead` | — | [114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L114) |
| [`widgets.TwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L192) | `FIELD` | `linked` | `testRead` | — | [153](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L153) |
| [`widgets.TwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L214) | `FIELD` | `unconverted` | `testRead` | — | [151](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L151) |
| [`widgets.TwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L242) | `FIELD` | `noWrites` | `testRead` | — | [159](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L159) |
| [`widgets.RenderTwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L614) | `SETTER` | `unconverted` | `testWrite` | — | [171](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L171) |
| [`widgets.RenderTwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L654) | `SETTER` | `linked` | `testWrite` | — | [173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L173) |
| [`widgets.RenderTwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L775) | `SETTER` | `noWrites` | `testWrite` | — | [178](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L178) |
| [`material.ThemeData.dialogBackgroundColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1472) | `FIELD` | `linked` | `support` | [1721](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1721) | [252](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/theme_data_test.dart#L252) |
| [`material.ThemeData.indicatorColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1479) | `FIELD` | `linked` | `support` | [1722](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1722) | [1224](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/tab_bar_theme_test.dart#L1224) |
| [`widgets.FixedScrollMetrics.axisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_metrics.dart#L213) | `FIELD` | `unconverted` | `support` | [1606](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1606) | — |
