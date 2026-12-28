[English](../en/flutter-handoffs.md) | [简体中文](../zh-CN/flutter-handoffs.md) | 한국어

# Flutter 호출과 수신자를 지나는 값

[값 경로](flutter-handoffs.md) · [연결 규칙](flutter-handoff-fields.md) · [누락 경로](flutter-handoff-limits.md) · [추가 피연산자](flutter-handoff-operands.md) · [변화 추적](flutter-handoff-cases.md) · [앞선 집계](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**분기에서 찾지 못해도 입력이 쓰일 수 있다.** [`Switch.onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L109)를 예로 든다. 공개 위젯이 다른 위젯으로 콜백을 넘긴다. 받는 쪽은 변경 허용 여부를 검사할 때 그 값을 읽는다. 별도로 이벤트가 호출을 일으킬 수 있다. 요청한 값이 다음 입력이 될지는 부모가 정한다.

1. `inputs-02`에서 `sdk26086.3`을 찾는다. 앞선 [직접 참조 및 첫 필드 검색](flutter-branch-fields.md)의 모바일 일치는 `0`건이다. `path`는 사용 위치로 끝나는 순서 있는 단계다.
2. `hv057781`에서 `sdk26146`으로 간다. [내부 호출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L638)의 `hv057868`은 필드를 `u330:683C5`에 연결한다. 이어 `hv057902`가 `u330:714C29`에 저장한다. 단계마다 소유자를 확인한다.
3. `hr104782`는 현재 위젯을 확인하는 [`cb22984`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786)를 가리킨다. `invokePath`는 [드래그 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L887)의 `hr104883`에서 끝난다. [일반 변경 처리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L902)도 별도 사용처다. 대표 경로 하나로 어떤 이벤트가 실행됐는지 입증할 수 없다.

## 공용 결과표

| 표 | 행 | 파일 | 용도 |
| --- | --- | --- | --- |
| `inputs` | 24,194 | [`01`](../evidence/flutter/3.50.4/handoffs/inputs-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/inputs-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/inputs-03.tsv) | [공개 매개변수](flutter-input-paths.md)마다 한 행. |
| `steps` | 20,152 | [`01`](../evidence/flutter/3.50.4/handoffs/steps-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/steps-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/steps-03.tsv) | 선택 경로의 서로 다른 `hv` 연결. |
| `uses` | 21,903 | [`01`](../evidence/flutter/3.50.4/handoffs/uses-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/uses-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/uses-03.tsv) | `hr`별 경로 끝, 호출과 이전 수신자 위치. |
| `operands` | 43,713 | [`01`](../evidence/flutter/3.50.4/handoffs/operands-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/operands-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/operands-03.tsv) · [`04`](../evidence/flutter/3.50.4/handoffs/operands-04.tsv) · [`05`](../evidence/flutter/3.50.4/handoffs/operands-05.tsv) | `hs`별 추가 검사와 피연산자. |
| `arguments` | 3,693 | [`arguments.tsv`](../evidence/flutter/3.50.4/handoffs/arguments.tsv) | 정확한 위치를 포함한 [인수 연결 예외](flutter-handoff-fields.md). |
| `semantics` | 34 | [`semantics.tsv`](../evidence/flutter/3.50.4/handoffs/semantics.tsv) | [`cb37586`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L164)가 고르는 역할별 검사. |
| `comparisons` | 862 | [`comparisons.tsv`](../evidence/flutter/3.50.4/handoffs/comparisons.tsv) | 이전 원자 항목 밖의 이항 비교. |
| `numbers` | 194 | [`numbers.tsv`](../evidence/flutter/3.50.4/handoffs/numbers.tsv) | [추가 경계](flutter-handoff-operands.md). |

## 범위를 넓히며 처음 찾은 경로

각 위치는 한 번만 센다. 위젯 열에는 [관련 소유자](flutter-widget-roles.md) 일곱 개를 포함한다. 마지막 열은 위젯 열에서 앞선 모바일 일치가 없던 부분이다. 수치를 사용할 때는 [연결 규칙](flutter-handoff-fields.md)을 먼저 본다.

| `grade` | 전체 | 위젯 | 이전 모바일 일치 없음 | 분류 사유 |
| --- | --- | --- | --- | --- |
| `plain` | 8,458 | 4,242 | 1,371 | 좁은 수신자 기준과 변환이 없는 전달. |
| `scope` | 1,602 | 932 | 651 | 같은 수신자 검사에서 조건부 전달, 지연 참조나 가변 필드를 허용한다. |
| `symbol` | 5,304 | 1,821 | 733 | 다른 수신자, 호출, 반환과 대입까지 허용한다. |
| `computed` | 352 | 25 | 18 | 파생된 값이 필요하다. |
| `helper` | 2,628 | 85 | 58 | 비교, 복사나 진단 보조 코드를 포함한다. |
| `outside` | 48 | 4 | 4 | 모바일 집합 밖의 단위가 필요하다. |
| `none` | 5,802 | 417 | 387 | [조건이나 피연산자 경로를 찾지 못함](flutter-handoff-limits.md). |
| 합계 | 24,194 | 7,526 | 3,222 | 기존 미일치 위젯 입력 `3,221`개와 모바일 밖에서만 일치한 하나. |

추가로 확인한 위젯 입력 중 계산값이나 보조 코드 없이 경로가 있는 위치는 `2,755`개다. 그중 `1,371`개를 먼저 점검한다. 같은 필드를 다른 인스턴스에서 읽거나 콜백이 실행되지 않거나 앞선 검사가 경로를 막을 수 있다. 어떤 행도 제품 기능, 호스트 관측이나 프레임 변화를 입증하지 않는다.
