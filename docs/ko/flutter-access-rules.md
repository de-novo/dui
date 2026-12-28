[English](../en/flutter-access-rules.md) | [简体中文](../zh-CN/flutter-access-rules.md) | 한국어

# Flutter 접근 경로 판정 규칙

[조회](flutter-access-paths.md) · [연결 규칙](flutter-access-rules.md) · [상속한 정의](flutter-access-bases.md) · [사례](flutter-access-cases.md) · [API 색인](flutter-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[고정한 선언 소스](flutter-record-fields.md)와 [별도 색인 판본](flutter-index.md)을 사용한다. [Dart 래퍼 대조](flutter-operation-fields.md) 조건으로 내보내기와 멤버를 다시 조사했을 때 원래 필드가 순서까지 일치했다. 추가 표시는 분석기가 본 선언 특성이다. 멤버를 사용하기 전에 가져온 라이브러리에서 적용되는 제약을 확인한다.

## 내보내기 한 건 연결

| 열 | 규칙 |
| --- | --- |
| `exposure` · `kind` · `id` | 접두사, 표시와 숨김을 포함한 [Dart 가져오기 규칙](https://dart.dev/language/libraries)으로 라이브러리와 표기를 정확히 해석한다. 내보내기를 요소 토큰 하나에 연결한다. 측정 판본과 함께 키를 유지한다. |
| `type` · `source` | 해석된 타입, 함수 시그니처, 별칭 대상 또는 확장 수신자와 정의 출처다. 정의 라이브러리와 가져온 라이브러리가 다를 수 있다. |
| `flags` · `classFlags` | 분석기가 보고한 선언 표시와 클래스 제한자 또는 가능 동작이다. 추상 소유자가 팩토리를 노출할 수 있다. 호출 판정 전에 해당 생성자를 확인한다. |
| `indexName` · `indexLink` | `target`은 내보내기 6,385개를 색인 선언에 연결한다. `fieldWrite`는 공유 변수로 세터 112개를 연결한다. `none`은 의존성 노출 73개다. `separateWrite`는 자체 최상위 일치가 없는 명시 세터 2개를 보존한다. |

`foundation.debugDefaultTargetPlatformOverride=`와 `scheduler.timeDilation=`를 따로 대조한다. 이름으로만 대조하면 SDK 소유자 네 쌍도 합쳐진다. 짧은 시그니처에 같은 타입명이 보여도 아래 ID를 사용한다.

| 이름 | `dart:ui` | 프레임워크 |
| --- | --- | --- |
| `Gradient` | `sdk00655` · [`dart:ui.Gradient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5031) | `sdk28746` · [`painting.Gradient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L147) |
| `Image` | `sdk00496` · [`dart:ui.Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1950) | `sdk41024` · [`widgets.Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L249) |
| `StrutStyle` | `sdk01665` · [`dart:ui.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2272) | `sdk29341` · [`painting.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L13) |
| `TextStyle` | `sdk01621` · [`dart:ui.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1735) | `sdk29521` · [`painting.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L36) |

## 접근 경로 확인

| 열 | 규칙 |
| --- | --- |
| `owner` · `receiver` · `scope` · `access` | 함께 사용하면 고유하다. `ctor`와 `static`은 명시한 클래스 소속이다. `local`과 `inherited`는 인스턴스 멤버를 구분한다. `extension`에는 확장 해석이 필요하다. `new`는 생성자를 선택한다. `call`, `read`와 `write`를 구분한다. 쓰기 끝의 등호는 세터를 나타낸다. |
| `target` · `origin` · `declaration` | 대상 ID, 선언 타입 ID와 분석기 이름이다. 필드가 양쪽 접근을 제공할 수 있다. 비공개 상위 타입이 공개 멤버를 선언할 수도 있다. 생성 형태에서는 `target`이 소유자이므로 `source`와 함께 읽는다. |
| `resolvedType` | 수신자 타입을 대입한 멤버 시그니처다. 호출에서 널 허용과 선택 인자를 확인한다. 제네릭 반환과 구체적 수신자 읽기를 구분한다. |
| `indexName` | 선택한 문서 키다. 속성 페이지 하나가 양쪽을 포함할 수 있다. `unary-`, `-`와 `[]=` 같은 연산자를 유지한다. 생성자 키에서 소유자 표기 반복은 의도적이다. |

## 누락 집계 전에 대상 확인

| `source` | SDK | 색인 | 색인 밖 | 기타 소유자 |
| --- | --- | --- | --- | --- |
| `reader` | 62772 | 32840 | 29932 | 0 |
| `internal` | 446 | 390 | 56 | 0 |
| `implicit` | 434 | 168 | 266 | 2 |
| `values` | 221 | 221 | 0 | 0 |
| `formal` | 1 | 1 | 0 | 0 |
| `primary` | 1 | 1 | 0 | 0 |
| `dart` | 8439 | 261 | 8178 | 533 |
| `listen` | 317 | 6 | 311 | 30 |
| `characters` | 0 | 0 | 0 | 85 |
| `vector_math` | 0 | 0 | 0 | 137 |
| `meta` | 0 | 0 | 0 | 1 |
| Σ | 72631 | 33888 | 38743 | 788 |

`reader`는 [원본 기록](flutter-records.md), `internal`은 [내부 대상](../evidence/flutter/3.50.4/internal-targets.tsv)이다. `implicit`은 기본 생성자, `values`는 생성한 열거형 목록이다. `primary`와 `formal`은 [확장 타입 생성자와 표현 필드](flutter-index.md)를 가리킨다. 나머지 출처는 [외부 대상 목록](../evidence/flutter/3.50.4/external-targets.tsv)을 본다.

선택한 색인 35,967개는 라이브러리 키 14개, 최상위 고유 대상 2,943개와 고유 멤버 키 33,010개다. 마지막 집합에서 키 878개가 양쪽에 연결되어 접근 방향은 33,888개다. 선택한 항목 중 미연결은 없다. 이 대조는 기록한 판본의 해당 라이브러리로 한정한다.

## 적용 조건 확인

멤버 표시는 겹치며 상속 경로에서 반복된다. `protected` 또는 `testing`의 합집합은 경로 5,376개다. 이름만으로 외부 클라이언트의 호출 가능 여부를 확정할 수 없다. 줄표가 다른 제약을 해제하지 않는다.

| `flags` | 경로 | 확인 |
| --- | --- | --- |
| `external` | 8200 | 기저 구현과 대상 플랫폼 |
| `protected` | 5246 | 하위 클래스와 호출 맥락 |
| `abstract` | 1522 | 실행 때 선택한 구체적 구현 |
| `deprecated` | 406 | 판본 및 대체 경로 |
| `testing` | 404 | [테스트 가시성](https://pub.dev/documentation/meta/1.19.0/meta/visibleForTesting-constant.html)과 소스 위치 |
| `factory` | 178 | 리디렉션과 실제 생성 클래스 |
| `overriding` | 125 | 재정의 목적과 호출 맥락 |
| `internal` | 4 | 패키지 범위와 기능 조건 |

선택한 SDK 색인 밖의 로컬 인스턴스 경로 2개는 `WidgetsBinding.windowingOwner` [읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1785)와 [쓰기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1811)다. 둘 다 내부용이며 창 기능 플래그를 확인한다. 플래그가 꺼져 있으면 오류에 도달한다. 일반 모바일 입력 수에서 제외한다.
