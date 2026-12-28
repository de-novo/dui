[English](../en/flutter-predicates.md) | [简体中文](../zh-CN/flutter-predicates.md) | 한국어

# Flutter 생성자 조건별 조회

[SDK 전체 검사와 생성자 밖의 실패](flutter-guards.md)

[범위와 분류](flutter-checks.md) · [인자 조회](flutter-input-paths.md) · [분석 예시](flutter-guard-cases.md) · [예외](flutter-throws.md) · [추가 대상](flutter-predicate-targets.md)

[dui `5a20e454c`](https://github.com/de-novo/dui/tree/5a20e454c22275e0b3a0af574a71961f485670fc) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

입력을 정하면 호출 타입이 맞는지, 해당 검사를 통과하는지, 관련 분기에 도달하는지를 확인한다. 이후 효과, 변환과 그리기를 독립적으로 검사한다. 대조값의 근거는 SDK 소스다. 이번 조사에서 앱, 엔진, 시뮬레이터나 에뮬레이터를 실행하지 않았다.

## 특정 판단 찾기

1. [입력 위치](flutter-input-paths.md)의 키를 [경로 표](../evidence/flutter/3.50.4/constructor-links.tsv)에서 찾는다. 생성자 이름이나 소스 위치를 알면 [위치 표](../evidence/flutter/3.50.4/constructor-sites.tsv)에서 시작한다. ID 전체를 쓴다. 입력 하나가 여러 검사에 도달할 수 있다.
2. [조건 표](../evidence/flutter/3.50.4/constructor-predicates.tsv)에서 `FC`를 찾아 아래 해당 장을 연다. 같은 소유자의 다른 위치도 본다. 명시적 예외는 [`FT`](flutter-throws.md), 목록 밖으로 이어진 생성자는 [`FH`](flutter-predicate-targets.md)에서 본다. 이 참조는 [시나리오 색인](flutter-scenario-index.md)의 원래 집계와 별도다.
3. 사례를 만들 때 선언, 타입, 생략과 널 허용을 보존한다. 일반 비상수 호출에서 단언을 켜고 비교한다. [Dart 단언](https://dart.dev/language/error-handling#assert)을 끄면 표현식 평가도 생략될 수 있다. 상수 평가, [빌드 모드](https://docs.flutter.dev/testing/build-modes), 도우미나 플랫폼 코드 호출을 따로 반영한다. 일반 예외는 단언을 꺼도 발생할 수 있다.

| 장 | 분류 | 형태 | 위치 |
| --- | --- | --- | --- |
| [영과 부호](flutter-predicate-zero.md) | `positive`, `nonnegative` | 144 | 319 |
| [한계와 유한성](flutter-predicate-bounds.md) | `bound`, `finite` | 75 | 108 |
| [관계와 인덱스](flutter-predicate-pairs.md) | `relation`, `index` | 57 | 77 |
| [개수와 구조](flutter-predicate-collection.md) | `count`, `geometry` | 43 | 67 |
| [시간과 텍스트](flutter-predicate-time.md) | `date`, `text` | 51 | 62 |
| [배타적 입력](flutter-predicate-exclusive.md) | `choice` | 71 | 106 |
| [입력 간 의존성](flutter-predicate-required.md) | `needs` | 59 | 89 |
| [모드와 타입](flutter-predicate-modes.md) | `mode` | 55 | 98 |
| [상태와 진단](flutter-predicate-lifecycle.md) | `lifetime`, `debug`, `helper` | 59 | 72 |
| Σ | — | 614 | 998 |

## 입력 하나의 두 경로 확인

`docs/evidence/flutter/3.50.4`에서 다음 조회를 하면 공개한 텍스트 파일만 읽는다.

```sh
awk -F '\t' '$1 == "sdk11727.18" {print $5, $7, $8}' constructor-links.tsv
```

```text
local FC210 u237:1856C8
forward FH12 u237:1083C8
```

`DropdownButtonFormField.itemHeight`는 생성 시 값을 검사한 뒤 이후 빌더로 전달한다. 널, 논리 픽셀 47과 48을 비교한다. 단언이 켜져 있으면 47은 첫 검사에 실패한다. 유효한 높이도 빌더가 실행돼야 두 번째 검사에 도달한다. 항목 수, 유지한 선택과 실제 기하를 따로 기록한다.

## 사례 읽기

| 표기 | 의미 |
| --- | --- |
| `x,y,z,w` · `A,B,C` | 표시한 순서대로 입력이다. 대문자는 해당 타입의 서로 다른 예시 값이다. 컬렉션 예시는 키, 값, 개수나 입력 열에 적은 일부 속성이다. |
| `P` · `Ø` · `T` · `F` · `p` | 널 아닌 값, 널, 참, 거짓과 널 아닌 입력 수다. 기호열은 입력 순서다. 조건 콜백의 불리언은 반환값이다. 생략은 항상 별도 판단이다. |
| `∨` · `∧` · `¬` · `⇒` · `⇔` | 또는, 그리고, 부정, 함의와 동치다. 논리 요약은 평가 완료 시 로컬 성공 조건이다. 단락 평가와 예외에는 소스 순서를 쓴다. |
| `/` · `↑` · `∅` | 서로 다른 예시, 평가 중 예외와 해당 쪽의 일반 결과 부재다. 불가능한 상태, 지원하지 않는 값이나 도우미 실패가 안쪽 경계에서만 대조 입력이 될 수 있다. |
| `local` · `source` · `derived` · `set` | 로컬 조건, 판본 고정 출처 값, 파생 입력 또는 함께 배제되는 선택지 집합이다. 수치 예시를 쓰기 전에 해석된 타입을 확인한다. |
| `branch` · `nested` · `helper` · `throw` | 주변 분기, 상위 단언, 호출된 검증기나 명시적 예외를 확인한다. 널 아닌 콜백만으로 호출을 입증하지 않는다. |
| `state` · `effect` | 생명주기 상태 또는 정상 반환이 항상 참인 단언이다. 단언을 끈 경우와 부수 효과를 비교한다. |

해석 표기는 조건별 주안점 하나다. 동시 제약, 앞선 분기와 [값 출처](flutter-input-defaults.md)를 다시 확인한다. 한 행의 통과로 나머지 생성자 동작을 보장하지 않는다. 거부값은 로컬 비교이며 더 앞에서 막힐 수도 있다. 예를 들어 `FC574`는 [스프링 전환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L59)에서 시간을 계산했을 때만 유한해야 한다. 다른 분기는 무한대를 쓸 수 있다.

## 표 사이 대조

SDK와 분석기 판본은 위와 같다. 단언을 동일한 조건 표기로 묶고 참조한 인자 이름, 순서와 해석 타입을 그룹 안에서 대조한다. 5개 그룹은 선언 순서만 다르고 5개 그룹은 널 허용이나 제네릭 인자 등 타입 차이가 있다. 같은 표기가 다른 심벌을 가리킬 수도 있다. 항상 위치로 연결한다.

- `control`로 첫 표에서 `chapter`, `family`, `reading`, 첫 소유자 `first`, 위치 수 `sites`, `siteIDs`와 대조값을 찾는다. `members`는 테마의 배타적 옵션 목록이다. `flutter-<chapter>.md` 파일을 쓴다.
- `siteID`는 위치 하나다. `owner`와 `location`은 [출처 키](flutter-record-fields.md)다. `phase`는 초기화, 문장, 중첩 단언, 클로저와 단언 안팎의 예외를 구분한다. `depth`는 중첩 함수 수다. `enclosing`은 공개 예외를 감싸는 단언이다. 입력 목록은 단언만 다룬다.
- `input`과 `siteID` 쌍마다 근거 경로 하나를 둔다. 위치 1,518개에 걸친 1,919쌍 중 1,497개는 로컬 인자 참조, 304개는 전달이며 118개는 표현식 의존성이 필요하다. 로컬 참조, 표현식 간선 없는 최단 경로, 나머지 최단 경로 순으로 고른다. `endpoint`는 원래 선언 타입의 수신 인자다. `path`는 `steps`의 각 단계를 관계, 출처 위치와 다음 인자 순으로 적는다. 클로저 내부 참조는 조건부다.

연결된 인자가 없는 위치도 필드, 맥락이나 파생값을 검사할 수 있다. 로컬 위치가 없는 생성자도 입력을 전달할 수 있다. 관련 소스 경로, 호스트 관측, 모델, 그리기와 독립 대조를 모두 확인하기 전까지 [근거 누락](flutter-next.md)은 남는다.
