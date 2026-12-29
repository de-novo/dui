[English](../en/flutter-implementation-fields.md) | [简体中文](../zh-CN/flutter-implementation-fields.md) | 한국어

# Flutter 수신자 표와 일관성 검사

[본문 찾기](flutter-implementations.md) · [표 읽기](flutter-implementation-fields.md) · [매개변수 변화](flutter-implementation-types.md) · [참조 공백](flutter-implementation-unread.md) · [외부 재정의](flutter-implementation-samples.md) · [입력 효과 대조](flutter-implementation-effects.md) · [수신자 사례](flutter-implementation-cases.md) · [값 전달](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[공용 파일](flutter-implementations.md)과 [소스 식별자](flutter-record-fields.md)를 쓴다. 이름만으로 메서드를 식별할 수 없다. 정의 위치와 접근 방향, 수신자, 제네릭 치환과 해석된 대상을 기록한다. 대시는 항목 없음이고 플래그 열의 `0`과 `1`은 불리언이다. 순번은 `1`부터 시작한다. 소스 범위는 끝을 제외한다.

## 조회 키

| 집합 | 같이 읽을 열 | 해석 |
| --- | --- | --- |
| `owners` | `owner` · `site` · `kind` · `mobile` · `public` · `exported` | 선언 식별자, 위치, 수신자 종류, 단위 선택, 공개 이름과 내보내기 근거다. `constructors`에는 분석기가 제공하는 생성자도 포함한다. `slots`, `publicSlots`, `localSlots`를 따로 본다. |
| `members` | `member` · `declaration` · `owner` · `kind` · `origin` · `shape` · `initial` | `im`은 선언의 한 접근 방향에 대한 함수 타입이다. 생성된 접근자 위치는 필드로 연결한다. `initial`은 가능한 경우 선언 소유자의 원래 기록을 가리킨다. |
| `lookups` | `owner` · `name` · `interface` · `inherited` · `selected` | 분석기의 [인터페이스 및 상속 구현 목록](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement-class.html)을 조회한다. 이어 정의 라이브러리 기준으로 수신자 타입의 구체 메서드, 게터 또는 세터를 조회한다. 실행 후보로 삼기 전에 `status`를 확인한다. |
| `overrides` | `edge` · `local` · `base` | `io`는 [직접 재정의](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/getOverridden.html) 하나다. 치환된 상위 선언에서 로컬 선언 방향으로 비교한다. 같은 소스 쌍에 상속 경로가 여러 개일 수 있다. |
| `routes` | `route` · `owner` · `base` · `contextual` · `interface` · `selected` | `ir`은 구체 수신자에 대한 상위 타입 자체 선언이다. 수신자의 상위 타입 인수를 먼저 적용한다. 치환한 멤버와 선택된 멤버를 비교한다. 해당 수신자에 직접 재정의가 없는 상속 구현도 포함한다. |
| `comparisons` · `positions` · `parameters` | `comparison` · `member` · `ordinal` | `same`은 동일한 멤버 기록이다. `ic` 비교는 [매개변수 변화](flutter-implementation-types.md)를 본다. |

스프레드시트 연산자로 시작하는 이름에는 `name:`을 붙인다. 세터 키는 `=`로 끝난다. 단항 부호 반전에는 분석기 키 `unary-`를 쓴다. 표시 이름 `-`를 쓰면 조회 결과 `13`개가 달라지고 상위 타입 치환 일치 `11`개를 놓친다. 나머지 단항 위치 `3`개는 해당 소유자에 구체 구현이 없는 추상 선언이다.

## 범위 대조

| 검사 | 수치와 한계 |
| --- | --- |
| [접근 경로](flutter-access-paths.md) | 인스턴스 경로 `57,275`개 중 SDK 내보내기 소유자의 `56,563`개는 위치, 방향, 자체 선언 여부, 함수 타입과 추상 상태가 일치한다. 나머지 `712`개는 의존성 소유자다. 전체 조사에서 미노출 공개 소유자 `91`개의 공개 위치 `1,310`개와 비공개 소유자의 공개 위치 `41,727`개가 추가된다. |
| [직접 쌍](flutter-dispatch.md) | `10,142`개 행이 앞선 선언 조사와 순서까지 일치한다. `962`개는 SDK 집합 밖이다. 나머지 `9,180`개에서 출발, 대상, 접근 방향 조합은 `9,115`개다. |
| `routes` | 구체 소유자 `2,611`개에 경로가 있다. 경로 `101,578`개 중 `3,745`개는 타입 치환으로 상위 기록이 달라진다. 선언 기준으로 `74,048`개는 동일, `27,507`개는 변경, `23`개는 조회 결과 없음이다. 추상 대상이 반환될 수도 있다. |
| `members` | `38,904`개 기록에는 의존성 `230`개와 확장 타입 표현 `26`개가 있다. `native`는 외부 선언이다. 게터 읽기나 세터 저장만으로 화면 변화를 입증할 수 없다. |

`x`와 `d`는 [외부 대상](../evidence/flutter/3.50.4/external-targets.tsv)과 [소스 식별자](../evidence/flutter/3.50.4/external-sources.tsv)를 재사용한다. 추가 `ix`와 `id` 행은 공용 표에서 연결한다. 내장 `_js_types/js_types.dart`는 고정 SDK의 `_internal/js_shared/lib/js_types.dart`와 바이트 단위로 일치한다. 전체 단위 분모 보존용이다. 모바일 관련 판단에는 모바일 단위 선택만 쓴다.

## 결과 재검사

고정 분석기와 [오버레이](flutter-decisions.md)로 반복한다. 최종 두 조사는 단위 `714`개, 오류 `0`개, 경고 `247`개, 정보 `877`개, 소유자와 조회, 직접 재정의, 수신자 경로와 쌍 검사가 일치했다. 치환한 상위 타입의 인터페이스 목록을 통한 두 번째 조회에서 모든 경로의 선언과 함수 타입이 일치했다. 공용 파일 `51`개를 다시 읽어 `367,364`개 행, 서로 다른 소스 위치 `45,559`개와 수신자, 위치 및 비교 연결을 확인했다. 두 조회는 같은 분석기를 이용한 정적 근거다.
