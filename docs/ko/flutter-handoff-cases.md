[English](../en/flutter-handoff-cases.md) | [简体中文](../zh-CN/flutter-handoff-cases.md) | 한국어

# Flutter API 경계를 넘는 값의 검증 사례

[값 경로](flutter-handoffs.md) · [연결 규칙](flutter-handoff-fields.md) · [누락 경로](flutter-handoff-limits.md) · [추가 피연산자](flutter-handoff-operands.md) · [변화 추적](flutter-handoff-cases.md) · [앞선 집계](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

소스를 근거로 한 예상이다. 호스트, 모델과 프레임 결과는 `unverified`다. 식별자 변경 시험을 제외하고 부모와 키를 유지한다. 초기 입력, 받는 객체, 선택 인수, 이벤트 시각, 콜백 인수와 반환값, 다음 부모 입력, 프레임 이후 의미 정보와 기하를 기록한다. [공식 호스트 기록](flutter-host-evidence.md)과 [위젯 사례](flutter-widget-runs.md)를 독립적으로 유지한다.

## 스위치 드래그와 부모 응답

널이 아닌 처리기를 두고 Material 경로에서 시작한다. `sdk26086.2`에서 `hs18703`은 내부 생성자로 넘기는 불리언이다. [드래그 종료 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L886)는 `hs18722`에서 `hs18721`과 현재 입력을 비교한다. 그 시점의 컨트롤러 위치를 쓴다. 포인터 좌표만으로 그 위치를 확정할 수 없다.

| `position.value` | `hs18721` | 초기 `false`일 때 요청 | 초기 `true`일 때 요청 |
| --- | --- | --- | --- |
| `0.49999999999999994` | `false` | 없음 | `false` |
| `0.5` | `true` | `true` | 없음 |
| `0.5000000000000001` | `true` | `true` | 없음 |

세 행은 [`hs18721`](../evidence/flutter/3.50.4/handoffs/numbers.tsv)에서 온다. 제스처가 표본을 건너뛰면 측정 위치를 기록한다. 수치 검사를 관측한 제스처로 보고하지 않는다. 각 요청에 대해 부모가 수락, 거절 또는 한 프레임 뒤 값을 전달하도록 나눈다. 갱신 시 [`cb22971`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L753)의 `hr104752`와 `hr104754`를 비교한다. 앞쪽은 이전 위젯을 읽는다. 새 식별자나 부모 재구성 누락으로 이 비교를 건너뛸 수 있다. 처리기가 널인 경우도 반복하고 전달 전에 [`cb22984`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786)를 확인한다.

## 활성 조건과 콜백 반환값

| 경로 | 입력 하나씩 변경 | 확인할 예상 차이 |
| --- | --- | --- |
| `sdk11950.2` · [`cb10396`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) | `ElevatedButton`의 두 콜백 없음, 누르기만, 길게 누르기만, 둘 다를 나눈다. 초기 상태마다 탭과 길게 누르기를 따로 시도한다. | 둘 중 하나로 활성화될 수 있다. [두 바인딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L556), [활성 의미 정보](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L594), [`cb15565`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L892)를 따로 검사한다. 길게 누르기만 있으면 짧은 누름 콜백은 없다. |
| `sdk45980.12` · [`cb53624`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L719) | 화면에 구성된 자식이 있는 `TreeSliver`에서 `addSemanticIndexes`를 껐다 켠다. 한 구성과 한 인덱스에서 [콜백 호출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L720)을 센다. | 끄면 호출을 건너뛴다. 켜면 해당 경로에서 `hr232926`에 도달한다. 미호출과 널 반환을 구별한다. |
| [`cb53625`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L721) | 인덱스를 켜고 `null`, `0`, `2`를 반환한다. `semanticIndexOffset`은 `3`으로 고정한다. | 추가 래퍼 없음, 이어서 `3`과 `5`인 [`IndexedSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L722)를 찾는다. 최종 병합된 의미 트리는 별도로 확인한다. |

## 변환과 범위 분리

**`CupertinoActivityIndicator`.** 부모 제약을 느슨하게 둔다. `sdk02357.4`에 `0`, `4`, `8`을 준다. [양의 반지름 단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L41)이 활성화되면 영은 거부된다. 허용된 표본에서 `hv005191`이 [정사각형 변 길이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L122)를 `8`과 `16`으로 계산한다. 너비, 높이와 페인터 반지름을 분리 관측한다. [`cb30002`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L124)는 파생된 너비를 쓴다. 부모를 정사각형보다 작게 바꾸고 최종 제약을 확인한다.

**`DropdownButtonFormField`.** [버튼 커서와 항목 커서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1935)를 서로 다르게 둔다. `sdk11727.36`을 `hv036998`부터 `hv040395`까지 `15`단계로 추적한다. 메뉴를 열어 활성 항목 위에 포인터를 올린 뒤 비활성화한다. 항목의 `hr072663`과 [`cb15734`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_well.dart#L1381)를 확인한다. 항목 커서만 널로 바꾸고 상태별 대체값을 기록한다. 닫고 다시 열어 새 경로의 식별자를 확인한다. 터치만으로 마우스 커서를 추정하지 않는다.

## 인수 하나와 처리기 후보 34개

[`cb37586`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L164)는 [노드를 전달](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L201)하기 전에 함수 값을 고른다. 분석기는 인수를 `_noCheckRequired`의 매개변수와 연결한다. 그 선언을 무조건 적용하면 역할 선택을 놓친다. [`semantics.tsv`](../evidence/flutter/3.50.4/handoffs/semantics.tsv)의 `arm`을 [선택 사례](flutter-switches.md)에 맞춘다. `value`와 `role`, `site`와 선택된 `handler` 및 `name`을 대조한다. `34`개 분기가 서로 다른 처리기 `23`개를 가리킨다.

| 역할 경로 | 수 | 검사 |
| --- | --- | --- |
| [`_noCheckRequired`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L213) | 7 | 일반 조건을 통과하는 노드와 [일반 조건](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L616)을 위반하는 노드를 둔다. 둘 다 역할별 단계를 통과한다. |
| [`_unimplemented`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L210) | 5 | `dragHandle`, `spinButton`, `comboBox`, `tooltip`, `hotKey`는 이 경로에서 검사 누락 오류를 반환한다. |
| [`_noLiveRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L483) | 2 | `alert`와 `status`에서 라이브 영역 플래그를 바꾼다. 켜면 역할 오류가 생긴다. |
| [개별 처리기](flutter-semantics.md) | 20 | 정상 노드와 역할별 위반을 비교한다. 일반 오류로 판단하기 전에 선택된 처리기를 확인한다. |

역할 검사가 성공하면 [일반 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L207)로 이어진다. [갱신 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4216)가 단언 안에서 검사를 호출한다. 단언이 꺼진 경우 이 호출로 운영체제 안내나 보조 동작을 입증할 수 없다. 별도의 미관측 결과로 보존한다.
