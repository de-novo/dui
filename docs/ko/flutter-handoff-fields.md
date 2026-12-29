[English](../en/flutter-handoff-fields.md) | [简体中文](../zh-CN/flutter-handoff-fields.md) | 한국어

# Flutter 입력 경로 선택과 열 설명

[값 경로](flutter-handoffs.md) · [연결 규칙](flutter-handoff-fields.md) · [누락 경로](flutter-handoff-limits.md) · [추가 피연산자](flutter-handoff-operands.md) · [변화 추적](flutter-handoff-cases.md) · [앞선 집계](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[공용 표](flutter-handoffs.md)를 [소스 키](flutter-record-fields.md)와 함께 본다. `sdk`는 공개 선언, 점 뒤의 번호는 `1`부터 시작하는 선언 순서의 매개변수다. `u`는 소스 위치, `nu`는 이름 토큰에서 추가로 찾은 바인딩이다. 대시는 항목이 없다는 뜻이다. 줄과 UTF-16 열을 비교하기 전에 단위를 확인한다. 끝 위치는 제외한다.

## 입력마다 확인할 네 가지

| `inputs` | 질문 | 규칙 |
| --- | --- | --- |
| `grade` · `goal` · `path` | 어떤 조건이나 피연산자에 후보가 있는가? | 가능한 가장 좁은 분류에서 시작한다. `cb`는 [이전 분기](flutter-branches.md), `hs`는 [추가 피연산자](flutter-handoff-operands.md)다. |
| `earlier` · `earlierGoal` · `earlierPath` | 같은 검색으로 기존 `cb`에 도달하는가? | `strictPrior`는 `scope`까지, `prior`는 `symbol`까지 허용한다. 내부 검사 전에 불리언 인수가 나타날 수 있다. |
| `invocation` · `invokePath` | 함수 값이 호출될 수 있는가? | `localCall`은 `scope`까지, `call`은 `symbol`까지 허용한다. 처리기가 실행되지 않을 수도 있다. 반환값은 따로 추적한다. |
| `use` · `action` · `usePath` | 조건이 없어도 값이 쓰이는 곳은 어디인가? | 모바일 본문의 `use`, 보조 이름의 `aux`, 단언의 `guard`, 제외 단위의 `other` 순으로 찾는다. 다른 인수가 끝점일 수도 있다. |
| `widget` · `oldMobile` · `reads` · `links` | 직접 증거는 얼마나 있는가? | 포함 여부, 이전 모바일 건수, 대상 식별자 위치 수와 매개변수 자체에서 나가는 전달 수다. 직접 읽지 않아도 필드에 저장될 수 있다. |

## 단계별 포함 기준

경로는 `hv` 단계가 없거나 여러 개이고 마지막은 `hr` 사용이다. `steps`의 `source`를 앞 단계의 `target`에 연결한다. 마지막 `uses`의 `source`도 같아야 한다. `goal`을 `tests`의 한 항목과 맞춘다. 중첩된 표현식의 참조 하나가 여러 검사와 연결될 수 있다. `owner`는 바깥 선언, `site`는 참조나 바인딩, `exit`는 값이 도착한 인수, 문장 또는 반환이다. 파일 표시가 없는 끝 위치는 같은 파일이다.

| 필터 | 포함 | 한계 |
| --- | --- | --- |
| `plain` | 매개변수, 불변 지역 변수와 불변 필드를 쓴다. 생성자 바인딩, 필드 초기화, 불변 지역 변수 초기화와 생성자 인수를 허용한다. 선택한 전달에는 지연 함수 경계나 연산이 없다. | 매개변수에 새 값을 대입할 수 있다. |
| `scope` | 가변 필드, 중첩 함수, 선택, 널 대체, 명시적 변환 및 널 단언도 허용한다. | 순서와 조건 통과 여부가 남는다. |
| `symbol` | 다른 수신자, 저장, 대입, 일반 호출과 반환에도 해석된 참조 식별자를 쓴다. | 서로 다른 호출이 매개변수를 공유할 수 있다. |
| `computed` | 산술이나 컬렉션 생성 같은 표현식 의존성도 허용한다. | 변환된 값을 다시 측정한다. |
| `helper` · `outside` | 먼저 보조 소유자를 추가한다. 그런 다음 `714`개 단위 전부를 허용한다. | 일반 모바일 경로와 구분한다. |

가장 좁은 두 분류에서는 어휘 범위의 매개변수와 지역 변수를 받는다. 필드는 선언 타입과 일치하는 암시적 또는 명시적 `this`나 소유자 타입으로 해석된 현재 [`State.widget`](flutter-widget-state.md)을 거쳐 읽어야 한다. `previous`는 `didUpdateWidget`의 첫 인수다. `base`는 선언 타입, `context`는 바깥 클래스다. `receiverType`을 실제 인스턴스와 비교한다. `simpleRead`는 해당 단계의 출발 참조만 검사한다.

`mobile`은 `699`개 단위를 선택한다. `deferred`는 중첩 함수 범위를 넘은 경우로, 즉시 실행 가능한 클로저도 포함한다. `phase`는 단언 내부 여부와 이름 필터를 쓴다. `compare`는 `hashCode`, `==`, `compareTo`다. `copy`는 `copyWith`, `copyWithDefaults`, `merge`, `applyDefaults`, `lerp`, `lerpFrom`, `clone`이다. `debug`는 `debug`, `_debug`, `toString`, `describeForError`로 시작하거나 정확히 `toDiagnosticsNode`인 이름이다. 이름으로 빌드 모드나 도달 여부를 확정할 수 없다.

## 전달 단계에서 보존하는 정보

| `form` | 연결 | `action`과 `operations` 해석 |
| --- | --- | --- |
| `bound` | 14,712 | 필드 연결 `11,373`개, 상위 매개변수 `3,127`개, 위임 `212`개. 이 매개변수 색인 밖의 확장 타입 표현 연결 `26`개는 제외한다. |
| `plain` | 57,442 | 표시된 중간 연산 없이 전달한다. 대입 순서는 따로 확인한다. |
| `selected` | 13,750 | 조건식, 스위치 결과, 널 인식 접근이나 대체값에서 선택한다. 다른 경로도 확인한다. |
| `returned` | 8,961 | 이름 있는 메서드나 함수의 결과를 쓴다. 함수 자체를 가리키는 참조와 구별한다. |
| `checked` | 2,818 | 타입 변환이나 널 단언이 전달 전에 실패할 수 있다. |
| `computed` | 25,190 | 그 밖의 표시된 연산은 의존 관계다. 비교, 산술, 컨테이너가 결과 타입을 바꿀 수 있다. |

공개 및 내부 매개변수 `38,200`개를 포함한 선언 집합의 전체 후보 연결은 `122,873`개다. `steps`에는 공개 경로에 쓰인 `20,152`개를 남겼다. `uses`는 선택한 끝점 `20,650`개, 직접 함수 값 호출 후보 `1,496`개 전부와 이전 수신자 참조 `429`개 전부의 합집합이다. `receiverSite`와 `receiverID`로 표현식과 확인 가능한 바인딩을 찾는다. `role`은 접근 종류, `outcome`은 전달 판정이다. `kept`와 `changed`는 전달 가능, `site`는 전달 동작 없음이다. 나머지는 메서드를 값으로 넘기는 `tear` 같은 제외 사유다.

## 인수 식별

[동일한 SDK 단위와 오버레이](flutter-decisions.md)를 세 번 해석했다. 수신자와 전달 조사에서 참조 위치와 역할 `243,747`개가 일치했다. 각각 오류 `0`개, 경고 `247`개, 정보 `877`개였다. 색인 소유자 밖의 참조 `106`개와 생성된 열거형 필드 `66`개 및 확장 타입 참조 `47`개를 포함한 종류 불일치 `113`개를 제외했다. 남은 `243,528`개를 선언에 맞춘 후 검색한다.

인수 `179,715`개 중 메타데이터 `1,017`개를 제외했다. 나머지 `178,698`개 중 `163,891`개는 매개변수 색인에 직접, `728`개는 지역 위치에 일치한다. `10,386`개는 범위 밖이고 `3,693`개는 아래처럼 구분한다. [`arguments.tsv`](../evidence/flutter/3.50.4/handoffs/arguments.tsv)에서 `callable`과 `base`, `ordinal`과 매개변수 위치를 맞춘다. `supplied`는 전체 `total`개 중 실제 위치라서 이름 있는 `label`의 순서와 다를 수 있다.

| `binding` | 건수 | 처리 |
| --- | --- | --- |
| `ownerBase` | 1,567 | 기본 요소를 통해 소유자를 복원하고 해석된 호출 대상의 위치를 확인한다. |
| `unmatched` | 102 | 일치 위치 없는 함수 표현식 `99`개와 메서드 호출 `3`개. |
| `noSite` | 2,005 | 매개변수 이름 위치를 고정할 수 없다. |
| `noFormal` | 2 | [엔진 진입점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L426)이 해석된 위치 없이 함수를 호출한다. [다른 호출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L432)도 따로 본다. |
| `enum` | 16 | 열거형 상수의 인수는 일반 호출 규칙과 분리한다. |
| `selected` | 1 | 인수 귀속 전에 [역할 선택](flutter-handoff-cases.md)을 해석한다. |

## 대표 경로 선택과 교차 확인

분류별로 가능한 참조에서 시작한다. 끝점 심벌마다 이전 분기 일치, 함수 경계가 적은 참조, 소스 순을 우선한다. 역방향으로 계산 연결, 전체 연결, 추가 검사, 지연 경계, 선택과 검사, 대입과 저장 순으로 수를 최소화한다. 남은 동률은 소스와 고정 식별자로 정한다. 경로 `56,920`개를 다시 읽어 연결을 확인했다. 별도의 도달 가능성 계산에서 조건 여섯 분류와 호출 두 분류의 포함 여부가 모두 일치했다. 같은 소스 판본을 서로 다른 방법으로 검사했다. 분기는 실행하지 않았다.
