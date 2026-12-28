[English](../en/flutter-decisions.md) | [简体中文](../zh-CN/flutter-decisions.md) | 한국어

# Flutter 선언별 판정

[소스별 표](flutter-records.md) · [근거 열](flutter-operation-fields.md) · [적용 사례](flutter-operation-cases.md) · [기존 보류](flutter-use-gaps.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

원래 `unclassified`였던 20,698개 중 18,634개에는 직접, 인자 전달 또는 상위 계약 후보를 통한 본문 참조가 있다. 나머지 2,064개는 다른 확인 절차가 필요하다. 아래의 단위는 선언이다. 실행 기능, 관측한 화면 또는 서로 다른 스타일 속성 수를 나타내지 않는다.

1. [소스 색인](flutter-records.md)에서 파일을 선택해 두 표를 `id`로 연결한다. 예를 들어 [선언](../evidence/flutter/3.50.4/declarations/material-13.tsv)과 [연산](../evidence/flutter/3.50.4/operations/material-13.tsv)의 `sdk26809`를 본다. [선택한 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727)는 빌드 메서드에 있다. [진단 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055)도 `allContexts`에 남는다.
2. `role`로 검토할 역할을, `contract`로 선언된 연산을, `via`로 사용처를 찾은 방법을, `limit`으로 다음 확인 절차를 본다. 입력을 고르기 전에 `conditions`와 [원본 소스](../evidence/flutter/3.50.4/sources.tsv)를 확인한다. 분기로 연산 전체가 생략될 수 있다.
3. [소스 기록](flutter-record-fields.md)의 기존 사유와 겹치는 역할을 보존한다. 이후 실제 부분, 시점, 값과 수신자를 [모델과 렌더러](flutter-traces.md)까지 추적한다. 여기에서 연산이 연결돼도 실행과 시각 결과는 모두 `unverified`다.

## 근거 경로

| `via` | 전체 | `unclassified` | 판정 |
| --- | --- | --- | --- |
| `direct` | 18153 | 12526 | 본문이 선언 자체를 사용 |
| `bound` | 10212 | 2680 | 인자 연결을 따라 도달한 인자나 필드를 본문이 사용 |
| `base` | 3426 | 3424 | 본문이 상위 계약을 사용한다. 수신자 확인 필요 |
| `boundBase` | 30 | 4 | 인자 연결 후 상위 계약 후보에 도달 |
| — | 15843 | 2064 | 이 경로에 연결 없음. `limit`과 다른 근거 참조 |
| Σ | 47664 | 20698 | — |

[리디렉션 팩토리](https://dart.dev/language/constructors#redirecting-factory-constructors)가 중요하다. 필드와 상위 생성자 인자만 따라가면 20,698개 중 2,268개는 경로가 없다. 리디렉션 팩토리 72개의 인자 206개를 대조하면 `bound` 203개와 `boundBase` 1개가 추가된다. 나머지 2개인 `sdk06089`와 `sdk06091`은 [길이 단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13)에 도달한다. 별도의 [단언과 테스트 기록](flutter-operation-cases.md)을 참조한다.

## 선언별 첫 판정

아래 순서에서 처음 맞는 행을 고르고 다른 [검토 차원](flutter-roles.md)도 유지한다. 각 식별자에서 확인할 문제를 정적으로 정한 것이다. 특히 `presentation`에는 실제 기능이 미결인 등록 입력도 포함될 수 있다. 역할과 함께 정확한 참조 또는 보류 사유를 사용한다.

| `role` | 전체 | `unclassified` | 판정 |
| --- | --- | --- | --- |
| `outOfRoots` | 201 | 136 | 선택한 가져오기 밖이다. 모바일 판정에서 제외 |
| `type` | 2329 | 0 | 타입 선언이다. 멤버와 실제 하위 타입 확인 |
| `construct` | 2123 | 0 | 생성자다. 선택 경로와 인자 확인 |
| `typeAlias` | 341 | 0 | 대상 타입을 따라가고 표기는 별도 집계 |
| `enumCase` | 910 | 0 | 유한 변형 하나다. 선택 입력 확인 |
| `constant` | 11782 | 0 | 기존 목록의 기타 값이다. 조회와 사용 확인 |
| `contract` | 2434 | 2425 | 아래의 명시된 계약이 있는 연산이다. 실제 수신자 확인 |
| `readback` | 2966 | 2966 | 게터다. 관련 연산 전후 비교 |
| `emptyBody` | 106 | 106 | 빈 메서드 또는 함수 블록이다. 재정의 확인 |
| `returnsWidget` | 170 | 170 | `Widget` 반환이다. 부모와 삽입 슬롯 확인 |
| `command` | 1486 | 1486 | `void` 또는 `Future<void>` 메서드나 함수다. 부수 효과와 완료 확인 |
| `compute` | 3092 | 3092 | 그 밖의 메서드나 함수다. 결과, 부수 효과와 예외 확인 |
| `builder` | 280 | 148 | 위젯 빌더다. 전달 인자와 선택한 자식 확인 |
| `callback` | 1668 | 988 | 그 밖의 호출 가능 입력이다. 호출과 페이로드 확인 |
| `setter` | 404 | 311 | 기타 쓰기다. 쓰기와 이후 읽기를 독립 확인 |
| `semanticsInput` | 678 | 435 | `semantics`다. 접근성 노드와 동작 비교 |
| `resolvedStyle` | 407 | 90 | `stateValue`다. 실제 상태 집합으로 해석 |
| `composition` | 2040 | 1514 | `composition`이다. 자식, 키나 렌더 객체 추적 |
| `stateInput` | 406 | 209 | `state`다. 초기값, 제어값과 복원값 구분 |
| `geometry` | 1980 | 857 | `geometry` 또는 `geometry2`다. 크기 범위와 단위 비교 |
| `presentation` | 5063 | 1515 | `appearance`, `paint` 또는 `themes`다. 최종 적용값과 부분 확인 |
| `environment` | 265 | 184 | `environment`다. 상속 입력 하나 변경 |
| `interaction` | 2053 | 1275 | `input`, `events`, `scroll` 또는 `route`다. 이벤트 순서 확인 |
| `timing` | 668 | 427 | `time` 또는 `temporal`이다. 고정 시점 비교 |
| `resource` | 140 | 82 | `resource` 또는 `asset`이다. 선택 바이트와 로드 결과 확인 |
| `infrastructure` | 599 | 435 | `infrastructure`, `host`, `dependencies` 또는 `runtime`이다. 소비자를 확인해야 화면 효과를 판정할 수 있다 |
| `boolean` | 1109 | 614 | `gate`다. 두 값과 생략을 확인한다. `Switch.value` 같은 제어형 불리언도 포함한다 |
| `openType` | 120 | 72 | `opaque`다. 누락된 타입, 제네릭이나 동적 타입을 사용 전에 확인 |
| `data` | 1844 | 1161 | `payload` 또는 `modeldata`다. 분기, 형식이나 콘텐츠 소비자 추적 |
| Σ | 47664 | 20698 | — |

## 선택한 연산 계약

[정확한 기준 선언 504개](../evidence/flutter/3.50.4/contracts.tsv)를 연다. 기준은 특정 역할을 가진 메서드나 세터다. 분석기의 재정의 관계에서 같은 종류만 포함한다. SDK 열은 판독 부분집합과 내부 정의를 함께 센다. 이 목록은 확장 가능하다. 계약이 없으면 해당 효과는 미결이다.

| `contract` | 기준 | 판독 | `unclassified` | SDK | 확인할 사항 |
| --- | --- | --- | --- | --- | --- |
| `layout` | 61 | 347 | 347 | 603 | 입력, 사전 추정, 기준선과 할당한 배치 |
| `paint` | 99 | 229 | 220 | 425 | 그리기 명령, 클립, 문단, 효과와 레이어 순서 |
| `semantics` | 121 | 159 | 159 | 187 | 접근성 트리, 설명, 핸들러 등록과 전달 |
| `pointer` | 35 | 170 | 170 | 248 | 적중 경로, 경쟁 인식기와 수락한 포인터 |
| `key` | 15 | 31 | 31 | 58 | 포커스, 물리 키, 동작과 단축키 |
| `edit` | 30 | 38 | 38 | 48 | 연결, 선택, 값 편집과 폼 검증 |
| `scroll` | 17 | 26 | 26 | 44 | 스크롤 제약, 활동과 위치 변화 |
| `route` | 43 | 60 | 60 | 65 | 복귀 결과를 포함한 경로와 오버레이 연산 |
| `state` | 14 | 129 | 129 | 785 | 수명 주기, 의존성 변화와 상태 갱신 |
| `time` | 17 | 17 | 17 | 17 | 애니메이션과 프레임 예약 |
| `host` | 16 | 41 | 41 | 45 | 채널과 리소스 요청 및 전달 |
| `build` | 13 | 694 | 694 | 1371 | 위젯 하위 트리, 엘리먼트와 렌더 객체 생성 |
| `dirty` | 12 | 18 | 18 | 22 | 무효화 또는 예약이다. 이후 처리 단계를 확인한다 |
| `diagnostic` | 11 | 490 | 490 | 539 | 검사와 디버그 그리기다. 일반 동작은 따로 확인한다 |
| Σ | 504 | 2449 | 2440 | 4457 | — |

계약 수에는 모바일 가져오기 밖 선언 15개도 있다. 첫 판정은 `outOfRoots`로 유지한다. 재정의 경로는 `contractPath`에 있다. [배치](https://api.flutter.dev/flutter/rendering/RenderObject/performLayout.html), [그리기](https://api.flutter.dev/flutter/rendering/RenderObject/paint.html)와 [접근성](https://api.flutter.dev/flutter/rendering/RenderObject/describeSemanticsConfiguration.html)은 필요한 근거가 다르다. 온라인 문서가 바뀌면 SDK 표의 고정 선언을 기준으로 한다.
