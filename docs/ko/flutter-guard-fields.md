[English](../en/flutter-guard-fields.md) | [简体中文](../zh-CN/flutter-guard-fields.md) | 한국어

# Flutter 조건 자료와 읽는 법

[검사 위치 조회](flutter-guards.md) · [열과 규칙](flutter-guard-fields.md) · [사례 대조](flutter-guard-runs.md) · [다시 던지기](flutter-rethrows.md) · [생성자 검사](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

[소스 단위 키](flutter-record-fields.md)를 쓴다. `u442:890C11`은 단위, 줄과 UTF-16 열이다. 끝 위치는 제외한다. 단축된 끝점은 같은 단위다. 대시는 이 단계에서 부재 또는 미확정이다. ID는 이 판본 안에서만 유지한다. 선별한 검사 밖의 식도 같은 소스 순서에 있으므로 번호가 건너뛸 수 있다.

## 검사 위치

| `sites.tsv` | 해석 |
| --- | --- |
| `siteID` · `constructorSite` · `priorControl` | 위치별 `gx` 하나다. 이전 `gc`, `FC`, `FT`와 `FH` 키를 정확히 맞춘다. |
| `owner` · `name` · `form` · `mobile` | 가장 가까운 기록 선언이다. 스냅샷 ID는 [선언](flutter-records.md)의 형태를 쓰며 그 외는 분석기 종류와 위치를 쓴다. `1`은 파일 포함만 뜻한다. |
| `site` · `stop` · `kind` · `node` · `type` | 소스 구간, 연산과 AST 노드다. 타입은 단언 조건 또는 던지는 식의 타입이다. 다시 던지기에는 새 피연산자가 없다. |
| `scope` · `closures` · `localFunctions` | `assert`와 `nested`는 바깥 단언이 있는지를 구분한다. 예외는 `inside`와 `other`로 구분한다. 소유 선언에 닿기까지 지난 익명 및 지역 함수 수를 센다. |
| `condition` · `message` · `inner` | 루트 조건, 선택적 메시지 위치와 가장 가까운 단언에 배정한 검사다. 메시지 안 오류에는 자체 조건이 있다. |
| `context` | 외부부터 차례로 기록한다. 종류와 위치, 있으면 조건, 패턴, 전달 대상 또는 포착 타입을 준다. `guard`는 외부 단언, `closure`는 실행 시점이 달라질 수 있는 경계다. |
| `previous` | 상위 블록의 앞 문장 중 단언과 단일 이탈 분기를 남겼다. `?` 뒤에서 참과 거짓 쪽을 `/`로 나눈다. `pass`는 단일 이탈 기록이 없음을 뜻한다. 반복문 이탈과 지역 반환은 각 범위에서 본다. |
| `localInputs` · `contextInputs` · `throwingTargets` | 피연산자 또는 주변 검사가 참조한 [인수 키](flutter-input-paths.md)와 예외 식 내부의 알려진 대상이다. 앞선 이탈은 따로 본다. 중첩 콜백은 인수를 잡아 나중에 실행할 수 있다. |

`2261`곳에 앞선 검사나 단순 이탈 기록이 있다. `535`곳은 익명 함수를, `33`곳은 지역 함수를 지난다. 이 집합은 겹친다. 구문상 경로에는 반복, 지연 작업, 예외 처리와 앞선 실패가 있을 수 있다. 필요조건이나 충분조건으로 판단하기 전 참조한 코드를 확인한다.

## 중첩 결정과 피연산자

| 표 | 해석 |
| --- | --- |
| `nested.tsv` · `branchID` · `owner` · `kind` · `site` · `stop` | 단언 `1980`개 안의 중첩 연산 `4098`개다. 지역 호출, 불리언 인수, 반환과 단락 평가를 포함한다. `yieldBool`은 식 본문의 불리언 결과다. |
| `expression` · `first` · `second` · `pattern` · `detail` · `target` | 검사 식이나 대상 값, 분기 또는 멤버 위치, 패턴이나 반복 정보, 타입이나 스위치 위치와 해석한 대상이다. 지역 호출은 함수 이름, 인수는 매개변수 이름 위치로 갈 수 있다. |
| `assertions` · `closures` · `locals` · `function` | 가까운 것부터 기록하고 해석된 지역 함수 연결을 둔다. `localCall`의 `target`과 대조한다. 인수나 분기의 존재만으로 호출을 확정할 수 없다. |
| `expressions.tsv` · `role` · `contexts` | 소스 구간 `11190`개다. 루트 단언 `5811`개를 먼저 세고 주변 또는 앞선 검사 `1723`개와 나머지 중첩 식 `3656`개를 더한다. 같은 `cp`를 여러 연결에서 재사용한다. |
| `shape` · `atoms` | `v1`은 순서상 첫 `ca`다. `not`, 단락 평가 `all`과 `any`, `coalesce` 및 조건 선택 `select`를 지킨다. 지연 호출은 단위로 보존한다. 한 위치가 여러 상위 식에 다시 등장할 수 있다. |
| `inputs` · `parameters` · `targets` · `local` | 식별자로 해석한 공식 인수 키, 그 외 매개변수 위치, SDK 대상과 지역 연결이다. 중첩 본문과 타입 이름도 참조에 들어갈 수 있다. |
| `record` · `call` · `external` · `unresolved` · `writes` | 구조 필드, 일반 ID 없는 함수 호출, 기타 대상, 미분류 식별자와 대입 또는 갱신 참조 위치다. 생략된 클로저의 쓰기는 실행되지 않을 수 있다. |
| `atoms.tsv` · `family` · `operator` | 비교 또는 피연산자 구간 `11501`개다. `lt`, `le`, `eq`, `ne`, `ge`와 `gt`는 순서를 유지한다. `value`는 도우미 또는 불리언이 아닌 수신값일 수 있다. `is`와 `isNot`은 타입 검사다. |
| `first` · `second` · `testedType` · `dispatch` | 양쪽 형태, 정적 타입, 상수 또는 참조와 구간을 본다. `member`는 이름만 보존한다. 복잡한 값은 소스 평가가 필요하다. `dispatch`는 확인한 SDK 연산자 대상이다. |

결합 방식은 [Dart 평가 순서](https://dart.dev/language/operators)를 따른다. [수치 및 그 외 사례](flutter-guard-runs.md)에서 대조값을 고르는 법을 본다. 암묵적 형변환, 부수 효과, 디스패치와 비동기 완료는 구분한다.
