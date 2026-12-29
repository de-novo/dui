[English](../en/flutter-branch-fields.md) | [简体中文](../zh-CN/flutter-branch-fields.md) | 한국어

# Flutter 분기표와 연결 규칙

[분기 탐색](flutter-branches.md) · [표 읽기](flutter-branch-fields.md) · [값별 경로](flutter-switches.md) · [유한 도메인 사례](flutter-branch-finite.md) · [그 밖의 패턴](flutter-branch-open.md) · [재현 절차](flutter-branch-runs.md) · [검사](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[표 링크](flutter-branches.md)를 파일 번호 순으로 읽는다. 번호가 있는 각 파일의 데이터는 최대 `10,000`행이다. 키로 파일 사이를 연결한다. 추가 `cp`와 `ca`는 [검사표](flutter-guard-fields.md)에 이미 있는 키를 건너뛴다. 대시는 항목이 없다는 뜻이다. 소스 열은 [고정한 단위](flutter-record-fields.md)별로 1부터 세는 UTF-16 위치이며 끝 위치를 제외한다.

## 분기 단위

| `kind` | 전체 소스의 건수 | 해석 |
| --- | --- | --- |
| `if` · `ifElement` · `select` | 12,573 · 542 · 3,326 | 문장, 컬렉션 요소, 조건식이다. 대상을 불리언으로 해석하기 전에 [패턴](flutter-switches.md)을 확인한다. |
| `switch` · `switchValue` | 602 · 651 | 문장과 표현식. |
| `case` · `default` · `valueCase` · `when` | 2,477 · 38 · 1,919 · 5 | 문장 라벨, 표현식 분기, 패턴 `if`의 별도 조건이다. 스위치 추가 조건은 분기 자체에 포함된다. |
| `and` · `or` · `orNull` · `setNull` | 4,882 · 2,984 · 5,856 · 460 | 왼쪽 피연산자를 기록한다. 각각 참, 거짓, 널, 널일 때 오른쪽을 평가한다. 마지막 경우 왼쪽에 대입할 수 있다. |
| `propertyIf` · `methodIf` · `indexIf` · `elementIf` | 2,391 · 1,820 · 9 · 70 | 명시적인 널 인식 수신자와 널 인식 컬렉션 요소다. [컬렉션 의미](https://dart.dev/language/collections)를 따른다. |
| `unwrap` · `cast` · `is` · `isNot` | 6,836 · 1,275 · 979 · 141 | 후위 널 단언, 명시적 형 변환과 긍정 또는 부정 타입 검사다. 앞의 둘은 실패할 수 있다. |
| `for` · `forElement` · `while` · `do` · `catch` | 878 · 87 · 378 · 3 · 130 | 반복문과 컬렉션 반복, 예외 처리 위치다. 반복 대상이 조건을 대신할 수 있다. |
| `returnBool` · `yieldBool` · `argBool` · `localCall` | 3,135 · 1,292 · 49 · 452 | 불리언 반환, 불리언 표현식 본문, 단언 안의 불리언 인수와 지역 함수의 직접 호출이다. `yieldBool`은 화살표 본문이다. |

앞 `15`열은 [중첩 분기](flutter-guard-fields.md)와 같은 방식으로 읽는다. 앞서 기록한 `4,098`행은 같은 키와 값으로 포함된다. `mobile`은 포함된 소스, `legacy`는 이전 세 구문을 표시한다. `depth`는 안쪽부터 나열한 `enclosing`의 `cb`와 역할 쌍 개수다. `61,442`쌍의 소스 포함 관계를 모두 검증했다. `fields`는 피연산자에서 일치한 수신자 ID다.

지정한 부모 구문만 기록한다. `test`, `left`, `right`, `selector`, `arm`, `match`는 구문 위치다. `then`, `else`, `yes`, `no`, `value`, `body`, `loop`, `handler`를 거치더라도 나중에 실행되는 클로저가 개입할 수 있다. `receiver`와 `invoke`는 수신자 계산과 호출 진입을 구분한다. 캐스케이드, 컬렉션 펼침, 맵 항목, 암시적 연산, 단락 평가의 뒤쪽, 그 밖의 불리언 인수, 부수 효과와 예외 종료는 소스를 확인한다. 이 목록은 모든 표현식을 열거하거나 제어 흐름 그래프를 복원하지 않는다.

## 입력표에서 위치 찾기

| 열 | 의미 |
| --- | --- |
| `input` · `widget` | [매개변수 키](flutter-input-paths.md) 전체와 위젯 및 관련 객체 입력 `7,526`개의 포함 여부다. |
| `mentions` · `branches` · `first` | 서로 다른 식별자 위치, 해당 매개변수를 포함한 서로 다른 피연산자와 ID 순 첫 분기다. 두 표현식 표의 `inputs` 열 전체를 검색하고 `expression`으로 분기와 연결한다. |
| `fields` · `matched` · `receiverSites` | 연결된 필드 수, 일치한 ID와 피연산자의 서로 다른 위치 수다. `matched`의 각 ID를 분기 행의 `fields`와 연결한다. 수신자 인스턴스와 사이에 발생한 쓰기는 따로 확인한다. |
| `via` · `firstVia` · `overlap` | 필드 중 하나라도 일치한 분기 수, 첫 후보와 직접 참조 분기와의 교집합이다. 표시한 집합 밖의 필드는 조사하지 않았다. |
| `mobile` · `assertSites` | 직접 참조와 필드 후보의 합집합을 모바일 단위와 단언 내부에서 각각 센다. 두 부분집합은 겹칠 수 있다. |

## 경로별 입력 집계

| 직접 | 필드 경유 | 위젯과 관련 객체 입력 | 기타 매개변수 |
| --- | --- | --- | --- |
| 1 | 1 | 382 | — |
| 1 | 0 | 285 | — |
| 0 | 1 | 3,638 | — |
| 0 | 0 | 3,221 | — |
| 1 | — | — | 4,879 |
| 0 | — | — | 11,789 |

매개변수 `24,194`개 중 `5,546`개에 식별자 위치 `11,475`곳이 있다. 중첩 분기까지 연결하면 `13,652`쌍이다. 필드 ID `4,365`개 중 `2,148`개가 `5,056`곳에 나타난다. 분기 연결 `6,477`개를 입력별로 펼치면 `43,800`쌍이다. 직접 연결과 겹치는 쌍은 `sdk38777.1`과 [`cb42339`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7594), `sdk38945.1`과 [`cb42341`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8136)뿐이다. 자식의 키를 다른 객체에서 읽을 수 있다. 필드가 같다는 사실만으로 값 전달이 입증되지는 않는다.

후보가 있는 위치는 `9,184`개, 모바일 필터 적용 후 `9,171`개다. 위젯 부분집합에서는 `sdk43153.3`이 제외되어 `4,305`개에서 `4,304`개가 된다. 일치하지 않은 위젯 입력 `3,221`개도 보존한다. 조건 없이 적용되거나 기록 범위 밖에서 쓰일 수 있다.

## 표현식 점검

피연산자 `50,610`개와 기존 구간 `11,190`개 중 `5,379`개가 겹친다. 합치면 표현식 `56,421`개와 서로 다른 원자 항목 `56,454`개다. `controls.expression`을 양방향으로 확인한다. 기존 `contexts` 열에는 중첩 검사 밖에서 오는 연결 `1,411`개가 없다. 전체 식별자 위치 `95,477`곳에는 일반 대상이 없는 구조 필드 `135`개와 함수 참조 `25`개가 포함된다. [`cb05900`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L30) 및 [`cb05902`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L37)의 동적 `index` 조회는 미해결이다.

추가 경계 `1,712`건은 `atom`과 `domain`을 함께 쓴다. `ca53208`은 `int`와 `double`을 모두 검사한다. [표본 순서](flutter-guard-runs.md)를 따라 정수 `708`행, 실수 `1,005`행을 읽는다. Dart로 비교 결과 `9,135`건과 인접 값 `3,402`쌍을 독립 재현했다. 바깥 방향 인접 값 `24`건은 존재하지 않는다. 관계 패턴 `27`건은 `arm`으로 같은 검사를 적용해 결과 `189`건과 인접 값 `54`쌍을 확인했다. 선행 분기와 추가 조건, 허용 범위를 복원해야 실제 도달할 비교를 추정할 수 있다.
