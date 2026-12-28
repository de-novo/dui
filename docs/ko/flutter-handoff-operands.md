[English](../en/flutter-handoff-operands.md) | [简体中文](../zh-CN/flutter-handoff-operands.md) | 한국어

# Flutter 비교 범위와 나머지 피연산자

[값 경로](flutter-handoffs.md) · [연결 규칙](flutter-handoff-fields.md) · [누락 경로](flutter-handoff-limits.md) · [추가 피연산자](flutter-handoff-operands.md) · [변화 추적](flutter-handoff-cases.md) · [앞선 집계](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

불리언은 제어문에 도달하기 전에 인수, 대입이나 지역 초기화 식을 거칠 수 있다. [`hs01516`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2214)에서 텍스트 높이가 지역 불리언 값에 관여한다. 널 검사와 특수값 비교를 따로 보존한다. 널이면 두 번째 비교를 건너뛴다. 여기서는 널과 특수값 모두 높이를 재정의하지 않는다.

## 같은 위치의 여러 역할 읽기

[`01`](../evidence/flutter/3.50.4/handoffs/operands-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/operands-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/operands-03.tsv) · [`04`](../evidence/flutter/3.50.4/handoffs/operands-04.tsv) · [`05`](../evidence/flutter/3.50.4/handoffs/operands-05.tsv) 파일은 서로 다른 대상 구간 `38,475`개에서 역할 `43,713`개를 센다. `site`부터 `stop`까지가 연산 위치, `first`부터 `end`까지가 연산 안의 대상 또는 실제 수신자 위치다. `type`은 확인된 대상 타입이다. `13,919`개 행에 이전 [`expression`](flutter-branch-fields.md)도 있다. `atom`은 기존 비교를 가리킨다. `assertion`은 단언 내부 `7,996`개 행을 표시한다.

| `family` | `kind` | 행 | 단언 밖의 추가 목표 여부 |
| --- | --- | --- | --- |
| `compare` | `eq` · `ne` · `lt` · `gt` · `le` · `ge` | 19,846 | 그렇다. 대상은 비교 전체다. |
| `logical` | `andRight` · `orRight` · `not` | 4,882 · 2,984 · 2,811 | 그렇다. 단락 평가로 오른쪽을 건너뛰었는지 기록한다. |
| `argument` | `boolArg` | 4,988 | 그렇다. 받는 매개변수는 별도로 확인한다. |
| `nullAware` | `spread` · `mapValue` · `cascade` · `cascadeRead` · `cascadeCall` | 12 · 12 · 9 · 10 · 8 | 그렇다. 이 조사에서 해당 `mapKey`나 `cascadeIndex`는 없었다. |
| `otherValue` | `nullRight` · `assignRight` | 5,856 · 460 | 아니다. 대체 표현식은 널 검사 후 값을 공급한다. |
| `call` | `call` | 1,835 | 아니다. 함수 표현식의 호출 대상이다. [호출 경로](flutter-handoff-fields.md)는 식별자와 수신자 근거를 별도로 쓴다. |

`formal`은 불리언 인수 또는 함수 표현식 호출에서 해석된 대상이 있으면 기록한다. `refs`는 같은 소유자 아래 중첩 표현식을 포함하되 패턴 전용 참조를 제외한 대상 참조 수다. `inputs`는 직접 확인한 공개 매개변수 위치를 한 번씩 나열한다. 중첩된 피연산자에 참조가 반복될 수 있다. 직접 위치가 없어도 저장을 거친 경로가 있을 수 있다.

## 이항 비교 대조

여섯 연산자 중 [단언과 실패 피연산자](flutter-guards.md) 또는 [분기 피연산자](flutter-branches.md)에서 일치한 위치는 `18,984`개다. [`comparisons.tsv`](../evidence/flutter/3.50.4/handoffs/comparisons.tsv)의 `862`개를 더하면 고정 단위에서 메타데이터와 주석을 뺀 해당 이항 표현식 `19,846`개와 일치한다. 연산자 구현, 암시적 비교와 [관계 패턴](flutter-branch-open.md)은 이 집계에서 제외한다.

| 연산자 | 전체 | 추가 |
| --- | --- | --- |
| `eq` | 8,850 | 330 |
| `ne` | 7,186 | 320 |
| `lt` | 1,196 | 59 |
| `gt` | 1,111 | 106 |
| `le` | 568 | 12 |
| `ge` | 935 | 35 |

`first`와 `second` 열에서 타입, 표현식 종류, 값이나 바인딩, 시작과 끝을 함께 본다. `dispatch`는 확인된 연산자 대상을 가리킨다. 추가 위치 중 `256`개는 그 밖의 동등성, `224`개는 널, `187`개는 상수가 아닌 두 수의 비교, `1`개는 불리언 상수, `194`개는 단일 수치 경계다. 영과 특수값을 비교할 때 피연산자 타입을 보존한다.

## 독립 수치 검사

[`numbers.tsv`](../evidence/flutter/3.50.4/handoffs/numbers.tsv)를 `tag`로 연결한다. `relation`은 변수 쪽 `side`에서 `limit`을 향하는 관계다. `samples`와 `results`를 순서대로 맞춘다. `T`와 `F`는 수치 판정이다. `x`는 무한대 바깥 이웃이 없다는 뜻이다. 정수는 직전, 같은 값, 다음 값을 쓴다. 부동소수점은 표현 가능한 가장 가까운 이웃 값과 양쪽 무한대, 음의 영과 `NaN`을 쓴다.

| 집합 | `int` | `double` | 판정 | 이웃 | 없음 |
| --- | --- | --- | --- | --- | --- |
| [검사](flutter-guard-fields.md) | 529 | 754 | 6,848 | 2,547 | 17 |
| [분기](flutter-branch-fields.md) | 708 | 1,005 | 9,135 | 3,402 | 24 |
| 추가 | 108 | 86 | 919 | 381 | 7 |
| 합계 | 1,345 | 1,845 | 16,902 | 6,330 | 48 |

`ca53208`은 두 도메인이 있어 위치 `3,189`개에 행 `3,190`개다. 독립적인 Dart 계산에서 새 판정 `919`개, 이웃 값 `381`개가 일치했다. 예를 들어 [`hs00038`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/channel_buffers.dart#L570)은 `0,1,2`에 대해 `FTF`다. 앞선 입력 조건도 적용한다. `hs01516`에서 음의 영은 영과 같고 `NaN`은 다르다. 호출 API가 각 표본을 허용하는지는 별도로 확인한다.
