[English](../en/flutter-registry-fields.md) | [简体中文](../zh-CN/flutter-registry-fields.md) | 한국어

# Flutter 등록표와 연결 기준

[등록 입력](flutter-registry.md) · [읽기와 쓰기](flutter-registry-access.md) · [필드 경로](flutter-registry-storage.md) · [타입 변경](flutter-registry-values.md) · [모델 쓰기](flutter-registry-writes.md) · [대조 절차](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

UTF-8 텍스트를 탭으로 나눈다. 첫 줄은 열 이름이다. 단독 `-`는 기록값 없음, `0`은 개수 또는 거짓이다. 열을 나눈 뒤 JSON 셀을 읽는다. 키와 비트열 앞의 0을 유지한다. ID 목록은 쉼표로 나눈다. 타입 표기 안에는 중첩된 쉼표가 있으므로 이 방법을 쓰지 않는다.

## 첫 조회 키 선택

| 파일 | 행 | 조회와 검사 |
| --- | --- | --- |
| [`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) | 3,740 | `path` 또는 `fr`을 찾는다. 끝부분의 수는 같은 이름, 필드 도달, 게터가 읽는 입력에 도달하는 인자 수와 가능한 속성 수다. 집합은 겹친다. |
| [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) | 4,051 | `fr`과 `access`로 연결한다. `chosen=1`이면 `target`을, `write`이면 `writer`를 맞춘다. `interface`와 `selected`는 [멤버 표](flutter-implementation-fields.md)에 연결한다. |
| [`style`](../evidence/flutter/3.50.4/registry/style.tsv) | 1,672 | 선언 `id`로 역조회한다. 별도 세터가 선택 멤버와 경로를 공유할 수 있다. 원래 [선정 규칙](flutter-style-gaps.md)을 유지한다. |
| [`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`constructors-02`](../evidence/flutter/3.50.4/registry/constructors-02.tsv) | 12,968 | 두 파일에서 `input`을 조회한다. [매개변수 위치](flutter-input-paths.md)의 `omission`과 `defaultID`를 확인한다. `fields`와 후속 조사 결과 `additional`을 구분한다. |
| [`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) | 7,363 | `input`과 `fr` 쌍마다 `fs` 하나다. 타입 비교 전에 `spelling`, `owners`, `match`를 본다. `field`는 저장 경로에서 가장 직접적인 등급이다. |
| [`reads`](../evidence/flutter/3.50.4/registry/reads.tsv) | 2,420 | `fs`를 게터의 읽기에 연결한다. 여러 인자가 같은 `read`를 공유할 수 있다. 수신자, 분기, 시점과 실행을 따로 확인한다. |
| [`storage-01`](../evidence/flutter/3.50.4/registry/storage-01.tsv) · [`storage-02`](../evidence/flutter/3.50.4/registry/storage-02.tsv) | 14,295 | `input`과 `field`로 연결한다. `steps`는 순서대로 고른 경로, `prior`는 앞선 경로다. `direct`와 `through`는 후보 수신자 ID다. |
| [`steps-01`](../evidence/flutter/3.50.4/registry/steps-01.tsv) · [`steps-02`](../evidence/flutter/3.50.4/registry/steps-02.tsv) · [`steps-03`](../evidence/flutter/3.50.4/registry/steps-03.tsv) | 18,428 | `rx` 순서를 따른다. `target`은 다음 `source` 또는 마지막 필드여야 한다. `previous`는 앞선 선택 범위 밖의 ID를 포함한 [전달 관계](flutter-handoff-fields.md)다. |
| [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv) | 3,869 | `rx`와 `ordinal`로 연결한다. 식별자 위치, 바깥 `closures`, 안쪽부터의 연산을 본다. 피연산자와 최종 식의 타입은 다를 수 있다. |
| [`outside`](../evidence/flutter/3.50.4/registry/outside.tsv) · [`more-sources`](../evidence/flutter/3.50.4/registry/more-sources.tsv) | 65 + 5 | 표시된 외부 또는 표현 타입 매개변수에서 멈춘다. 의존성 버전과 파일 해시를 위치와 함께 보존한다. |

## 수신자에서 속성으로

| 파일 | 행 | 조회와 검사 |
| --- | --- | --- |
| [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) | 366 | `fromID`로 `fr`, `source`, 규칙 옵션과 `noEffect` 값을 찾는다. |
| [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) | 640 | `write` 안에서 `case`를 읽는다. 선택한 경우만 `base`에 `override`를 적용한다. `single`은 정의 옵션을 쓴다. `skip` 필드와 가지 자체 생략을 구분한다. |
| [`lookups`](../evidence/flutter/3.50.4/registry/lookups.tsv) | 485 | `case`와 JSON 문자열 `lookup`으로 찾는다. 결과를 읽기 전 `value:`를 떼고 타입을 유지한다. |
| [`readers`](../evidence/flutter/3.50.4/registry/readers.tsv) | 57 | [`dui-native-map/src`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src)에서 `dispatch`를 찾는다. `platforms`는 정의 표에서 같은 종류를 쓰는 플랫폼 목록이다. |
| [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) | 8,474 | `fr`과 `property`를 함께 읽는다. `primary`, `mirror`, `also` 목록을 쓰기 사례에 연결한다. 같은 쌍을 역조회해 가능한 공급자를 모두 찾는다. |
| [`gaps`](../evidence/flutter/3.50.4/registry/gaps.tsv) | 905 | `fr`로 `reason`, `needs`와 `companion` 또는 `separate` 판단을 연결한다. |

[`entries`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json), [`platforms/0`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json) 아래 배열과 순번이 있는 쓰기 위치는 0부터 센다. 그 밖의 로컬 ID는 `1`부터 센다. `order` 열은 우선순위를 `rank:`와 부호 있는 값으로 남긴다. 요약 열에 없는 키도 원래 옵션에서 보존한다. JSON 셀과 원본의 공백이 다를 수 있다.
