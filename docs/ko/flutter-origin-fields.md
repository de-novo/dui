[English](../en/flutter-origin-fields.md) | [简体中文](../zh-CN/flutter-origin-fields.md) | 한국어

# Flutter 값 출처 표 읽기

[분석 결과](flutter-origins.md) · [시스템과 엔진](flutter-origin-system.md) · [객체 값](flutter-origin-objects.md) · [기하와 배치](flutter-origin-geometry.md) · [시간에 따른 변화](flutter-origin-session.md) · [같은 이름](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[등록표](flutter-registry-fields.md)와 같은 [소스 단위](../evidence/flutter/3.50.4/sources.tsv), [멤버 ID](flutter-implementation-fields.md), [참조 ID](flutter-handoff-fields.md)를 쓴다. 기존 전달 표에는 선택된 근거만 실렸다. 이번 추가 행은 같은 전체 순번을 쓴다. 대시는 연결 부재를 표시하며 Dart 값과 구분한다.

## 표 여덟 개

| 파일 | 행 | 연결과 한계 |
| --- | --- | --- |
| [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) | 255 | `fr`은 원래 정의, 경로, 조건, 소스 위치, 대안과 판정을 유지한다. `scenario`로 키마다 하나의 대조를 찾는다. `readFields`는 선언·선택 대상 본문에서 필드, 최상위 변수, 게터를 직접 읽은 횟수다. `nearby`에는 암시적 수신자, `this`, `super`를 남긴다. |
| [`dispatch`](../evidence/flutter/3.50.4/origins/dispatch.tsv) | 1,482 | `fr + concrete`를 소유자와 세터 접미사를 포함한 이름으로 [인터페이스 조회](flutter-implementation-types.md)에 연결한다. `self` 또는 `ir` 경로와 구현 위치, 해석된 시그니처를 본다. |
| [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) | 231 | 선택 필드에서 `rx` 단계로 [생성자 저장](flutter-registry-storage.md)을 찾는다. `same`은 수신자에 생성자 소유자가 있고 `child`는 그 하위 타입이 있다. `nested`는 이 관계가 없다. 인자가 저장 위치에 이르는 방식은 별도 `grade`로 본다. |
| [`members`](../evidence/flutter/3.50.4/origins/members.tsv) | 585 | `id`는 원래 멤버, 선택 본문, 쓰기 또는 인접 선언의 위치다. `paths`와 `nearby`를 역조회한다. 모바일 본문의 읽기·쓰기·단언·초기화 수와 테스트·예제 합계, 방향별 첫 위치를 둔다. |
| [`writes`](../evidence/flutter/3.50.4/origins/writes.tsv) | 828 | `subject`와 `site`로 이 선언들에서 잡은 명시적 쓰기와 초기화 참조를 보존한다. `W`는 대입, `S`는 초기화다. `body`, `excluded`, `tests`, `example`을 구분한다. 생성자의 필드 형식 인자는 [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) 에 있을 수 있다. |
| [`spelling`](../evidence/flutter/3.50.4/origins/spelling.tsv) | 49 | `fs`는 기존 이름 일치 쌍이다. 모바일 선택, 생략과 [기본값 ID](flutter-input-defaults.md)를 확인한다. `use`는 인자 출현 목록이다. `forward`와 `back`은 간선 집합이다. `give`와 `take`만 `meet`까지의 순서 있는 경로다. |
| [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) | 83 | `hv`의 `source`에서 `target`으로 간다. 인자 결합, 표현 형태, 계산 유무와 소유자를 유지한다. 호출한 세터가 대입 전에 끝날 수 있다. |
| [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) | 785 | `hr`이 `body`와 `source`를 잇는다. 수신 표현식, 단계, 지연 실행, 검사와 주변 연산을 보존한다. `member` 참조 `710`건, `input` `51`건, `back` `81`건 중 `57`건은 `member`와 겹친다. |

## 연결 재검산

[수신자](../evidence/flutter/3.50.4/registry/receivers.tsv)에서 `named = storage = getter = 0`인 행과 [비교표](../evidence/flutter/3.50.4/registry/comparisons.tsv)에서 `match = name`인 행을 따로 고른다. 두 키 집합은 겹치지 않는다. 합집합의 원래 대상은 `237`개다. 모바일 범위 구체 클래스와 열거형마다 자기 자신과 해석된 기반 타입을 구한다. 대상 수신자 타입이 그 안에 있어야 한다. 상속 게터의 모든 사용처로 넓히지 않는다.

키 `243`개가 타입 `399`개에서 인터페이스 슬롯 `905`개, 선택 대상 `366`개로 이어진다. 정적 키 `8`개, 확장 타입 표현 `1`개와 여기서 구체 수신자가 없는 기반 멤버 `3`개는 따로 둔다. 세 멤버는 `SearchDelegate.leadingWidth`, `ThemeExtension.type`, `ShaderWarmUp.size`다. 기반 구현은 있을 수 있다.

필드 연결에서 고유 입력은 `225`개다. 첫 묶음의 경로 `204`개는 같은 소유자의 입력 `202`개에 도달한다. 두 번째 `27`개는 같은 소유자 `9`개, 하위 타입 `11`개, 그 밖의 중첩 관계 `7`개다. 이름 대조와 분리한다. 이름 대조에서는 모바일 본문 결합, 대입, 초기화와 인자 전달을 첫 필드나 지역 값까지 따라간다. 후보 멤버에서는 게터, 갱신과 직접 결과·멤버 호출을 따라간다. 조건부 사용과 계산을 포함해 도달한 선언별 최단 경로 하나를 남긴다. 일반적인 별칭 해석, 반환값 치환, 호출 순서나 분기 실현 여부는 가정하지 않는다. `33`쌍의 서로 다른 필드는 `29`개다. 교집합이 비면 [`FO58–74`](flutter-origin-spelling.md)의 수동 소스 대조를 확인한다.

## 독립 재집계

원래 대상과 구체 대상을 합쳐 `433`개다. 추가 쓰기 대상 `42`개와 인접 의존 선언 `110`개를 더한다. 선언 `585`개에서 참조 `33,000`건의 위치는 `32,999`곳이다. [`u011:1373C12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1373)는 한 연산에서 읽고 쓴다. 별도 분석기 자료에서 선언·출처·종류별 SDK 참조 `15,244`건의 수와 쓰기·초기화 위치 `647`곳이 모두 일치했다. 그중 `3`곳은 제외된 파일이다. 테스트와 예제 참조는 사용 근거로만 본다.

`4,298`행을 다시 읽었다. 선택 수신자 경로, 필드 연결과 수록한 경로를 모두 [고정 표](flutter-registry.md) 및 소스 위치와 대조했다. 실행 중 호출이나 제품 지원을 확정한 것은 아니다.
