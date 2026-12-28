[English](../en/flutter-consumers.md) | [简体中文](../zh-CN/flutter-consumers.md) | 한국어

# Flutter 선언의 사용처

[선언 역할](flutter-roles.md) · [인자 흐름](flutter-field-uses.md) · [디스패치](flutter-dispatch.md) · [공식 예제와 테스트](flutter-sample-uses.md) · [남은 질문](flutter-use-gaps.md) · [사례](flutter-use-scenarios.md)

[dui eb08fe8ef](https://github.com/de-novo/dui/tree/eb08fe8ef0aa5f0e572075dff79a73ed46b2039c) · [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · `Dart 3.14.4` · [`analyzer 14.8.0`](https://pub.dev/packages/analyzer/versions/14.8.0) · [#2033](https://github.com/de-novo/dui/issues/2033)

호출자가 값을 주고 생성자가 저장한 뒤 다른 멤버가 읽을 수 있다. 각 단계를 분리해 확인한다. 원래 식별자 47,664개 중 18,153개는 아래 규칙으로 프레임워크 본문에서 값 또는 연산 참조가 직접 확인된다. 본문·선언·단언에서 참조를 찾지 못한 21,168개 중 4,841개는 [외부 대조](flutter-sample-uses.md)에서 예제나 테스트 사용 단서가 있다. 실행 여부와 화면 효과는 이 수치로 확정할 수 없다.

## 원문 모집단 대조

[같은 분석 단위](flutter-declarations.md)와 제공된 `dart:ui` 매핑, 오류 237개를 보존한다. 원본 요소는 파일과 첫 프래그먼트 오프셋으로 색인한다. 변수에서 합성한 속성 접근자는 해당 변수 키를 쓴다. 선언 종류와 매개변수 소유자는 독립 검사한다. 선언 키 57,264개와 형식 인자 키 38,200개는 모두 서로 다르다. [범위 확인용 80개](flutter-areas.md)를 포함해 파일, 행과 열로 기존 위치와 연결한다. 이름 하나가 인자, 필드와 게터에 함께 대응할 수 있다.

| 참조 대상 | 수 | 처리 |
| --- | --- | --- |
| 기존 수집기 | 437,382 | 종류와 소유자 확인 후 47,664개 식별자 중 하나에 배정한다. |
| 기타 색인 선언·형식 인자 | 153,792 | 비공개 필드와 메서드 입력 등 중간 대상으로 별도 보관한다. |
| 이 색인에 키 없음 | 5,624 | 매개변수 참조 4,205개, 가져오기 접두사 1,402개와 생성자 참조 17개다. 비공개 [`_AxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L20) 기본 생성 선언 등 미연결 위치를 보존한다. |
| 암묵 생성자 | 646 | 생성 479개, 암묵 상위 호출 162개와 명시 상위 호출 5개가 클래스 키를 가리킨다. [암묵 생성](flutter-construction.md)을 구분한다. |
| 종류 불일치 | 136 | 열거형 키에 필드 읽기 66개가 있다. 확장 타입 키에는 필드 읽기 47개와 생성 23개가 있다. [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985)을 참고한다. 해당 접근의 역할을 타입 집계와 분리한다. |
| Σ | 597,580 | 한 표현식이 생성자, 타입과 여러 인자 참조를 낼 수 있다. |

## 우선순위에 따른 배정

프레임워크 695개와 엔진 Dart 19개 단위를 순회한다. 가장 가까운 선언 타입, 최상위 선언 또는 멤버, 원문 위치, 결정된 원본 대상, 연산과 문맥을 보존한다. 중첩 함수는 해당 바깥 선언에 귀속한다. 주석, 어노테이션, 지역 기호와 두 루트 밖의 대상은 제외한다. 중첩 연산은 단락 평가로 생략되거나 나중에 실행되거나 전혀 실행되지 않을 수 있다.

먼저 참조별 문맥을 정한다. 바깥 단언은 본문·선언보다 우선한다. 본문에는 함수, 필드값, 열거형 상수, 생성자 초기화와 결정된 팩토리·상위 생성자 연결을 포함한다. 그 밖은 선언 문맥이다. 본문 안에서 타입 대상을 먼저, 인자 전달·필드 초기화를 다음으로, 나머지 연산을 마지막으로 분리한다. 식별자별 최종 배정은 아래 순서의 첫 일치다.

| ID | 참조 | 선언 | 근거 |
| --- | --- | --- | --- |
| B | 166,811 | 18,153 | 본문 값, 호출, 연산, 쓰기 또는 생성. |
| S | 118,744 | 4,980 | 본문에서 이름·위치로 연결한 인자 또는 명시적 생성자 필드 초기화. |
| T | 88,259 | 2,018 | 본문의 타입, 별칭 또는 타입 소유자 참조. |
| G | 11,537 | 657 | 내부 함수를 포함한 단언. |
| D | 52,031 | 688 | 서명과 기본 인자를 포함한 기타 선언 문맥. |
| N | 0 | 21,168 | 연결된 유입 참조 없음. 필드 전달, 상속 디스패치와 외부 사용을 확인한다. |

참조 그룹이 하나인 식별자는 21,142개, 둘은 4,703개, 셋은 650개, 넷은 한 개다. 마지막은 [`Color` 인자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L132)를 게터와 구분한다. 반복 생성 데이터가 횟수를 크게 늘릴 수 있다. [`Offset`의 두 인자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L118)는 각각 위치 참조 29,524개를 받는다.

## 기존 판정

| 그룹 | 선언 | B | S | T | G | D | N | 참조 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `alias` | 8109 | 98 | 3880 | 52 | 421 | 275 | 3383 | 46094 |
| `container` | 4491 | 1611 | 0 | 1966 | 18 | 376 | 520 | 196537 |
| `style` | 1672 | 1654 | 0 | 0 | 0 | 0 | 18 | 10421 |
| `unclassified` | 20698 | 12526 | 1100 | 0 | 196 | 9 | 6867 | 164207 |
| `value` | 12694 | 2264 | 0 | 0 | 22 | 28 | 10380 | 20123 |
| Σ | 47664 | 18153 | 4980 | 2018 | 657 | 688 | 21168 | 437382 |

| 사유 | 선언 | B | S | T | G | D | N | 참조 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `constructor-field-initializer` | 7763 | 98 | 3880 | 0 | 421 | 0 | 3364 | 43442 |
| `constructor-parameters` | 2132 | 1611 | 0 | 0 | 4 | 7 | 510 | 58161 |
| `dart-member-effect-not-reviewed` | 5684 | 5505 | 4 | 0 | 10 | 0 | 165 | 29614 |
| `dart-type-alias` | 346 | 0 | 0 | 52 | 0 | 275 | 19 | 2652 |
| `declared-presentation-type` | 1464 | 1446 | 0 | 0 | 0 | 0 | 18 | 9149 |
| `declared-state-presentation-type` | 107 | 107 | 0 | 0 | 0 | 0 | 0 | 722 |
| `declaring-type` | 2359 | 0 | 0 | 1966 | 14 | 369 | 10 | 138376 |
| `enum-constant` | 910 | 798 | 0 | 0 | 15 | 10 | 87 | 8657 |
| `library-constant` | 120 | 91 | 0 | 0 | 0 | 3 | 26 | 753 |
| `numeric-style-measure` | 101 | 101 | 0 | 0 | 0 | 0 | 0 | 550 |
| `resolve-constructor-and-inherited-arguments` | 4635 | 1938 | 1096 | 0 | 18 | 0 | 1583 | 81003 |
| `screen-effect-not-reviewed` | 10379 | 5083 | 0 | 0 | 168 | 9 | 5119 | 53590 |
| `static-dart-constant` | 11664 | 1375 | 0 | 0 | 7 | 15 | 10267 | 10713 |

## 원문 형식

| 그룹 | 선언 | B | S | T | G | D | N | 참조 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `dart-alias` | 346 | 0 | 0 | 52 | 0 | 275 | 19 | 2652 |
| `dart-class` | 2359 | 0 | 0 | 1966 | 14 | 369 | 10 | 138376 |
| `dart-constructor` | 2132 | 1611 | 0 | 0 | 4 | 7 | 510 | 58161 |
| `dart-enum-value` | 910 | 798 | 0 | 0 | 15 | 10 | 87 | 8657 |
| `dart-field` | 18496 | 8060 | 4 | 0 | 22 | 15 | 10395 | 48982 |
| `dart-function` | 133 | 67 | 0 | 0 | 21 | 1 | 44 | 1424 |
| `dart-getter` | 2988 | 1782 | 0 | 0 | 41 | 0 | 1165 | 25499 |
| `dart-library-getter` | 21 | 15 | 0 | 0 | 0 | 0 | 6 | 214 |
| `dart-library-setter` | 2 | 1 | 0 | 0 | 1 | 0 | 0 | 3 |
| `dart-method` | 7101 | 3142 | 0 | 0 | 60 | 8 | 3891 | 25980 |
| `dart-parameter` | 12398 | 2036 | 4976 | 0 | 439 | 0 | 4947 | 124445 |
| `dart-setter` | 571 | 508 | 0 | 0 | 0 | 0 | 63 | 1887 |
| `dart-variable` | 207 | 133 | 0 | 0 | 40 | 3 | 31 | 1102 |

## 연산별 검사

[Dart 연산](https://dart.dev/language/operators)과 [생성자 경로](https://dart.dev/language/constructors)를 결정된 AST에서 읽는다. 쓰기 대상과 이전 값 읽기는 [복합 대입](https://pub.dev/documentation/analyzer/latest/dart_ast_ast/CompoundAssignmentExpression-class.html)에서 구한다. 패턴 필드와 패턴 대입, 인덱스와 다른 연산자 대상도 포함한다. 선택 범위 안에 대상이 연결된 연산만 센다. 시작 위치가 같은 중첩 표현식은 연산자 토큰으로 구분한다.

식별자에서는 선언부, 대입 대상과 중복 생성자 선택자를 뺀다. 이름 호출, 함수 수신자와 명시적 `call` 수신자를 구분한다. 각 실인자에서 연결된 형식 인자와 소유자를 따른다. 생성은 인스턴스, 참조, 위임 또는 암묵·명시 상위 호출을 낼 수 있다. [필드 초기화 인자](https://pub.dev/documentation/analyzer/latest/dart_element_element/FieldFormalParameterElement-class.html)와 상위 전달 인자는 [전달 분석](flutter-field-uses.md)에 기록한다. 온라인 API는 검사 방법을 설명한다. 수치는 고정 분석기 기준이다.

| 연산 | 본문 | 단언 | 선언 | 참조 |
| --- | --- | --- | --- | --- |
| `callReceiver` | 270 | 2 | 0 | 272 |
| `construct` | 54939 | 962 | 145 | 56046 |
| `factoryTarget` | 32 | 0 | 0 | 32 |
| `functionReceiver` | 356 | 39 | 0 | 395 |
| `implicitSuper` | 1673 | 0 | 0 | 1673 |
| `initialize` | 663 | 0 | 0 | 663 |
| `invoke` | 21809 | 857 | 0 | 22666 |
| `label` | 36604 | 123 | 39 | 36766 |
| `operator` | 3612 | 602 | 0 | 4214 |
| `patternRead` | 52 | 2 | 0 | 54 |
| `position` | 81477 | 1001 | 115 | 82593 |
| `read` | 99526 | 6264 | 4379 | 110169 |
| `redirect` | 24 | 0 | 0 | 24 |
| `super` | 383 | 0 | 0 | 383 |
| `tearOff` | 3 | 0 | 0 | 3 |
| `type` | 69564 | 1593 | 47353 | 118510 |
| `updateRead` | 115 | 1 | 0 | 116 |
| `write` | 2712 | 91 | 0 | 2803 |

멤버 세터는 본문 쓰기 1,831건, 단언 쓰기 56건이다. 라이브러리 세터는 각각 1건과 2건이다. 생성자의 필드 초기화와 세터를 통한 쓰기를 구분한다. [`RichText` 갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6685)과 [`RenderParagraph` 세터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L423)를 대조한다. 쓰기 중 조기 반환할 수 있다. 무효화, 재배치와 그리기는 후속 관측에서 확인한다.

## 행 재확인

[인벤토리 규칙](platform-inventory.md)에 따라 SDK 원본과 상세 행은 로컬에 둔다. 수집기 행 순서로 아래 항목을 탭으로 잇는다. 십진수, UTF-8, 행마다 LF, 헤더 없음이다. 이 짧은 서명은 배정 변화를 찾는다. 호출 그래프 동등성은 확정할 수 없다.

1. `identity`, 첫 그룹, `B S T G D` 순서의 개별 건수.
2. 선언별 [디스패치](flutter-dispatch.md) 표지, 형식 인자는 `-`. 형식 인자별 [전달](flutter-field-uses.md) 표지, 선언은 `-`.
3. [외부 원문 사용 여부](flutter-sample-uses.md)를 예제, 테스트 순서로 각각 `1` 또는 `0`.

SHA-256 · `b2bbdea67cab1f65c3c471102cb8d63d5d4576c3ab8cc7552fe6129d075f40fe`
