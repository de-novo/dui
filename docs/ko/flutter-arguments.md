[English](../en/flutter-arguments.md) | [简体中文](../zh-CN/flutter-arguments.md) | 한국어

# Flutter 선언·인수 조회

[위치별 기본값, 널 검사와 값 영역](flutter-input-paths.md)

[이름으로 위젯 찾기](flutter-widget-lookup.md) · [입력 추적](flutter-widget-counts.md) · [조회 사례](flutter-widget-comparisons.md)

[값과 전달](flutter-values.md) · [세터와 검사가 있는 읽기](flutter-argument-access.md) · [열거형](flutter-enums.md) · [누락 생성자](flutter-construction.md) · [시나리오](flutter-argument-cases.md)

먼저 선언 라이브러리를 찾는다. 예를 들어 [Material A–C](flutter-args-material-a-c.md)에서 `AlertDialog.adaptive`를 찾아 `n insetPadding EdgeInsets →∅`를 읽는다. 호출자가 이 이름 인수를 생략할 수 있다. 명시적 null은 호출 타입에 맞지 않는다. 대상은 기본식 없이 생략을 받는다. 패딩을 예상하려면 [실제 적용 경로](flutter-values.md)까지 따라간다.

## 선언 찾기

[파일 인벤토리](flutter-areas.md)의 출처 그룹을 사용한다. 선언 타입 또는 최상위 이름은 대소문자 구분 없이 알파벳순이다. `rendering 1`은 `RenderDecoratedSliver`까지, `rendering 2`는 `RenderEditable`부터다. 인수 열은 생성자 인수를 포함한다. 기본식은 전달을 추적한 뒤 센다. 검사는 인수 없는 행까지 포함한다.

| 그룹 | 선언 | 인수 | 생성자 인수 | 기본식 | `assert` | `throw` |
| --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-args-cupertino.md) | 303 | 1312 | 1014 | 321 | 127 | 2 |
| [`dart:ui`](flutter-args-dart-ui.md) | 526 | 1026 | 393 | 165 | 89 | 36 |
| [`foundation`](flutter-args-foundation.md) | 284 | 497 | 239 | 128 | 70 | 18 |
| [`gestures`](flutter-args-gestures.md) | 332 | 771 | 485 | 332 | 101 | 3 |
| [`material A–C`](flutter-args-material-a-c.md) | 271 | 1819 | 1295 | 176 | 81 | 0 |
| [`material D–I`](flutter-args-material-d-i.md) | 383 | 2126 | 1346 | 198 | 141 | 8 |
| [`material J–R`](flutter-args-material-j-r.md) | 407 | 1812 | 1035 | 224 | 133 | 3 |
| [`material S`](flutter-args-material-s.md) | 223 | 1352 | 798 | 154 | 100 | 5 |
| [`material T–Z`](flutter-args-material-t-z.md) | 198 | 1141 | 731 | 101 | 63 | 4 |
| [`animation · physics · scheduler · semantics · web · widget_previews`](flutter-args-others.md) | 397 | 550 | 300 | 65 | 171 | 17 |
| [`painting`](flutter-args-painting.md) | 725 | 1400 | 416 | 264 | 201 | 10 |
| [`rendering 1`](flutter-args-rendering-1.md) | 538 | 743 | 212 | 74 | 229 | 31 |
| [`rendering 2`](flutter-args-rendering-2.md) | 951 | 1480 | 471 | 219 | 491 | 17 |
| [`services`](flutter-args-services.md) | 529 | 738 | 258 | 99 | 133 | 31 |
| [`widgets A–D`](flutter-args-widgets-a-d.md) | 570 | 1131 | 706 | 178 | 153 | 29 |
| [`widgets E–K`](flutter-args-widgets-e-k.md) | 505 | 1307 | 921 | 285 | 192 | 13 |
| [`widgets L–P`](flutter-args-widgets-l-p.md) | 657 | 1391 | 691 | 251 | 224 | 16 |
| [`widgets Q–S`](flutter-args-widgets-q-s.md) | 1018 | 1974 | 1141 | 308 | 348 | 39 |
| [`widgets T–Z`](flutter-args-widgets-t-z.md) | 551 | 1053 | 516 | 134 | 144 | 43 |
| Σ | 9368 | 23623 | 12968 | 3676 | 3191 | 325 |

## 행 읽는 법

| 표시 | 의미 |
| --- | --- |
| `L340C3` | 주석형 메타데이터를 포함하는 선언 시작점 340행 3열이다. 파일과 타입별 첫 선언이 정확한 SDK 판본으로 연결된다. 새 링크가 나올 때까지 같은 파일에서 다음 행을 찾는다. |
| `C` · `F` · `M` · `T` · `S` | 일반 생성자, 팩터리, 메서드, 최상위 함수, 라이브러리 세터다. 각각 1990, 142, 7101, 133, 2개다. [멤버 세터](flutter-callables.md)는 다른 표현을 쓴다. |
| `a` · `x` · `s` · `p` · `t` · `d` · `u` | 종류 열의 접미사는 추상, 외부, 정적 메서드, 보호, 테스트용 노출, 사용 중단, 선택한 내보내기 범위 밖 타입이다. 상속 제한과 대상 가용성은 따로 확인한다. |
| `N` · `P` · `n` · `p` | 필수 이름 2632개, 필수 위치 7498개, 선택 이름 13358개, 선택 위치 135개다. 이름 다음에 해석한 타입 표시가 온다. 이름 인수의 이름만 호출 레이블이다. 접미사 `d`는 직접 사용 중단된 입력 179개에 붙는다. |
| `F001` … `F334` | 타입 표시를 확장한 뒤 [콜백 시그니처 ID](flutter-signatures.md)를 붙인다. 앞의 별칭은 원래 타입 이름이다. 클래스 타입의 별칭은 표시 뒤 괄호에 둔다. 합치기 전에 출처와 제네릭 인수를 대조한다. |
| `=` · `↑=` · `→=` | 이 선언, 상위 매개변수, 팩터리 대상의 기본식이다. 상수 요약을 읽는다. `fn`은 함수, `type`은 타입 리터럴이다. 스칼라 값 안의 `→`는 기호 이름에서 결과로 이어진다. `U+000A`는 줄 바꿈이다. |
| `↑∅` · `→∅` · `?` | 상위 매개변수 또는 팩터리 대상까지 가도 기본식이 없다. 따로 떨어진 마지막 `?`는 구체 구현 확인이 필요하다. 타입에 붙은 `?`는 타입의 일부다. 표시가 없는 일반 선택 입력은 여기서 암시적 null이다. |
| `a` · `t` · `!` · `+` | 검사 열에서는 단언, 예외 발생, 단언 내부 중첩, 가장 가까운 호출 선언까지의 조상 경로에 있는 함수 식을 뜻한다. 최상위 함수 본문도 그런 식일 수 있다. 실제 제어 흐름을 확인한다. 접미사는 행과 열이다. |
| — | 해당 열에 기록된 인수 또는 로컬 검사가 없다. 이후 세터, 빌더, 플랫폼 경계가 값을 제한할 수 있다. |

## 집계 재현

원래 목록의 타입 표시 12276개는 해석 결과와 일치한다. 10752개에는 `type` 키가 없으며 필드 매개변수 8299개와 상위 매개변수 2453개다. 표시가 다른 595개 중 476개에는 해석된 별칭이 있고 나머지 중 함수 타입이 20개, 가져오기 접두사나 제네릭 확장 등을 포함한 다른 타입이 99개다. 원본 표시와 해석 결과를 따로 보존한다. 이름 인수 여부와 필수 여부는 모두 일치한다. 필드 매개변수 539개는 저장한 이름의 맨 앞 밑줄이 호출 레이블에서 빠진다. [`startHandle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L745)처럼 분석기의 레이블을 쓴다.

1. [`e0b3531b5`](https://github.com/de-novo/dui/tree/e0b3531b512c51ec42b6032ac60c48cf3f1a85b0)에서 [수집기와 고정판](flutter-declarations.md)을 사용한다. 빈 목록까지 `attributes.parameters`가 있는 스냅샷 기록을 모두 고른다. 파일 645개의 9368개 기록 중 7508개는 입력이 있고 1860개는 없다. `web` 23개와 `widget_previews` 13개는 모바일 결론에서 제외한다. 내보내기, 구현 선택, 호스트 지원, [분석기 한계](flutter-index.md)를 추가 조건으로 둔다.
2. 파일, 선언 시작점, 슬롯 순서를 사용한다. 경로 9323개가 파일·경로 쌍 9358개로 나뉜다. 마지막 10개 분리는 단항·이항 뺄셈이다. Dart 3.14.4의 analyzer 14.8.0으로 단위 714개에서 매개변수 요소를 다시 구한다. 소속 선언, 토큰, 이름, 종류, 필수 여부, 표시 타입을 맞춘다. [Dart 매개변수](https://dart.dev/language/functions)와 [리디렉션](https://dart.dev/tools/diagnostics/default_value_in_redirecting_factory_constructor) 규칙을 적용한 뒤 기본값을 해석한다.
3. 도달한 매개변수의 기본식에만 `computeConstantValue`를 조회한다. 이 스냅샷의 기본식 3676곳에서 모두 `hasKnownValue`가 참이었다. 기본형 2176개, 열거형을 포함한 생성 객체 1354개, 리스트 65개, 맵 7개, 집합 3개, 함수 참조 64개, 타입 리터럴 6개, 명시적 null 1개다. 이름 있는 객체는 참조를 남긴다. 요약은 구현 필드를 생략하며 실행, 활성 환경, 결정된 테마는 예측할 수 없다.
4. 같은 선언에 [로컬 검사 순회](flutter-checks.md)를 적용한다. 1817개에 검사가 있다. 단언 3191곳 중 43곳은 다른 단언 안에 있고 예외 발생 325곳 중 166곳도 단언 안이다. 선언과 발생 위치별로 묶는다. 단언 활성 경로와 일반 예외 경로는 독립 검증한다. 인수 없는 행의 단언 509곳과 예외 발생 52곳도 포함한다.

이 표는 고정판 수집기를 색인한다. 상속 접근, 외부 라이브러리, [분리된 UI 패키지](flutter-packages.md), 유효 상태와 실행 시점 사실에는 별도 증거가 필요하다. 선택한 값을 [모델 대조](flutter-traces.md)까지 추적하며 관측하지 않은 출력은 미검증으로 남긴다.
