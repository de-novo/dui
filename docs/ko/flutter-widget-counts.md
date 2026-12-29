[English](../en/flutter-widget-counts.md) | [简体中文](../zh-CN/flutter-widget-counts.md) | 한국어

# Flutter 위젯 집계와 조회 예시

[입력별 비교와 수신 필드 추적](flutter-widget-roles.md)

[위젯 찾기](flutter-widget-lookup.md) · [집계와 예시](flutter-widget-counts.md) · [전달 입력](flutter-widget-paths.md) · [이름 예외](flutter-widget-exceptions.md) · [비교](flutter-widget-comparisons.md)

[dui `c30958aa1`](https://github.com/de-novo/dui/tree/c30958aa1a0b253dc868b5c3e009c7767ab17cb0)의 [공개 위젯 목록](flutter-widget-catalog.md)과 [기존 컨트롤 키](flutter-bindings.md)를 쓴다. [SDK 기준](flutter-declarations.md)에서 선언을 식별한다. 내보낸 구체 위젯 클래스 `544`개가 조회표에 한 번씩 있다. [독립 패키지](flutter-packages.md), [모바일 적용 여부](flutter-mobile-scope.md)와 프로젝트의 하위 클래스는 따로 확인한다.

## 이름에서 검사까지

- [`TextField`](flutter-widget-lookup.md#textfield) · [C13](flutter-scenarios.md#case-c13)에서 시작한다. [생성자](flutter-args-material-t-z.md#args-textfield)의 입력 `72`개 중 필수는 없다. 기본식 `22`개, 직접 콜백 `9`개, 로컬 검사 `8`개와 스타일 수신 이름 일치 `20`개다. 편집을 검증할 때 [상태](flutter-state-index.md#state-textfield), [형식 처리](flutter-formatting.md)와 [접근성 결과](flutter-effect-scenarios.md)를 따라간다.
- [`SearchAnchor`](flutter-widget-lookup.md#searchanchor) · [생성자 두 개](flutter-args-material-s.md#args-searchanchor)에 걸쳐 입력 `76`자리다. 둘 다 `suggestionsBuilder`가 필수다. 이름 없는 생성자는 `builder`도 필수다. 필드는 [C15](flutter-scenarios.md#case-c15), 열린 화면은 [C16](flutter-scenarios.md#case-c16)으로 나눈다. 표시 형태 키 두 개는 같은 소유자의 화면을 고른다.
- [`CupertinoDatePicker`](flutter-widget-lookup.md#cupertinodatepicker) · [필수 콜백](flutter-args-cupertino.md#args-cupertinodatepicker)만으로 모드를 알 수 없다. 네 생성 위치의 [상태 타입 세 개](flutter-state-index.md#state-cupertinodatepicker)를 확인한다. [C37](flutter-scenarios.md#case-c37)에서 로케일과 허용 범위, 선택한 구성 요소와 수락된 값을 다시 본다.
- [`SelectableRegionSelectionStatusScope`](flutter-widget-lookup.md#selectableregionselectionstatusscope) · 이 집합에서 공개 생성자가 없는 유일한 클래스다. 제공자 아래에서 [조회 메서드](flutter-args-widgets-q-s.md#args-selectableregionselectionstatusscope)를 확인한다. 입력 수가 영이어도 선택 동작을 판정할 수 없다.

## 집합 대조

내보내기를 해석한 뒤 클래스 식별자로 묶는다. 공개 명시 생성자는 선언 소유자별로 센다. 팩터리 리디렉션은 따로 기록한다. `C`와 `W`는 같은 위젯 합계를 시나리오 계열로 나눈 것이다. `+`는 합계 밖이다. 컨트롤 키는 `new` 표기를 정리한 뒤 해당 생성자가 클래스 표 또는 생성자 표와 정확히 일치한 경우다.

| 집합 | 소유자 | 공식 색인 | 상태 있음 | 생성자 | 팩터리 | 컨트롤 키 | 입력 | 검사 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 297 | 109 | 117 | 368 | 7 | 12 | 2907 | 210 |
| material | 189 | 47 | 74 | 240 | 3 | 156 | 3657 | 262 |
| cupertino | 58 | 47 | 38 | 81 | 0 | 60 | 904 | 103 |
| Σ | 544 | 203 | 229 | 689 | 10 | 228 | 7468 | 575 |
| C | 173 | 87 | 97 | 239 | 4 | 228 | 3971 | 356 |
| W | 371 | 116 | 132 | 450 | 6 | 0 | 3497 | 219 |
| + | 7 | 0 | 0 | 7 | 0 | 7 | 58 | 4 |

클래스 표의 컨트롤 키 `186`개는 소유자 `180`개로 해석된다. 클래스명 `179`개, 생성자 표기 `5`개, 표시 형태 `2`개다. 구체 위젯 소유자 `173`개는 컨트롤 사례 `82`개 중 `80`개에 연결된다. [C55](flutter-scenarios.md#case-c55)와 [C64](flutter-scenarios.md#case-c64)는 설명 객체를 다룬다. 나머지 위젯 소유자 `371`개에는 사례 `55`개가 있다. 컨트롤 소유자 안의 [미일치 생성자 `11`개](flutter-bindings.md)를 확인한다. 연결되지 않은 클래스에도 스타일 경로나 별도 근거가 있을 수 있다.

## 생략과 검사

| 집합 | 필수 | 로컬 | 상위 | 대상 | 식 없음 | 콜백 | 열거 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 463 | 722 | 112 | 4 | 1606 | 412 | 363 |
| material | 316 | 592 | 9 | 6 | 2734 | 380 | 265 |
| cupertino | 112 | 283 | 0 | 0 | 509 | 104 | 72 |
| Σ | 891 | 1597 | 121 | 10 | 4849 | 896 | 700 |
| C | 286 | 828 | 4 | 6 | 2847 | 397 | 330 |
| W | 605 | 769 | 117 | 4 | 2002 | 499 | 370 |
| + | 10 | 18 | 0 | 0 | 30 | 3 | 7 |

- 필수 입력 `891`개 중 `114`개는 null 허용 타입이다. 존재와 null 허용 여부를 별개로 본다. 선택 입력 중 `1,728`개는 기본식이 있다. 나머지 `4,849`개는 로컬 생략 `3,551`개, 기본식 없는 상위 매개변수로 전달 `1,217`개와 대상 기본식 없는 리디렉션 `81`개다. 특히 대상은 null을 허용하나 [호출부는 허용하지 않는 세 이름](flutter-values.md)에서 호출부의 허용 타입을 보존한다.
- 직접 함수 타입은 소유자 `233`개에서 위치 `896`개와 [해석된 시그니처 `191`개](flutter-signatures.md)다. 컬렉션 안의 콜백과 반환된 콜백은 분리한다. 입력 위치 `700`개는 직접 [열거 타입](flutter-enums.md)이다. 역할은 상태, 배치와 동작에 걸칠 수 있다.
- 단언 `569`개와 명시적 예외 발생 `6`개를 센다. 이 범위의 예외 발생은 모두 [`GestureDetector`](flutter-args-widgets-e-k.md#args-gesturedetector), [`SliverList`](flutter-args-widgets-q-s.md#args-sliverlist) 또는 [`Table`](flutter-args-widgets-t-z.md#args-table) 단언 안에 있다. [로컬 검사 규칙](flutter-checks.md)을 적용한다. 영이어도 상속 조건, 보조 함수 호출과 플랫폼 오류는 미결이다.

## 생성자 위치와 스타일 경로

| 집합 | 이름 | 상위 | 직접 | 표현식 | 다른 필드 | 다른 사용 | 참조 없음 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 718 | 91 | 25 | 62 | 1999 | 11 | 1 |
| material | 1664 | 45 | 67 | 19 | 1854 | 7 | 1 |
| cupertino | 301 | 4 | 16 | 8 | 575 | 0 | 0 |
| Σ | 2683 | 140 | 108 | 89 | 4428 | 18 | 2 |
| C | 1801 | 40 | 68 | 17 | 2037 | 7 | 1 |
| W | 882 | 100 | 40 | 72 | 2391 | 11 | 1 |
| + | 27 | 0 | 0 | 0 | 31 | 0 | 0 |

[순서가 있는 필드 검사](flutter-values.md)를 적용한다. 정확한 이름은 선언 라이브러리, 수신 클래스와 호출 이름을 이어 붙이고 생성자 이름을 뺀다. 클래스 선언 식별자로 동명이인을 제외한다. 입력 `7,468`자리는 서로 다른 표기 `5,702`개다. 기본값과 의존 관계 차이를 복원할 수 있도록 관측마다 생성자 이름을 보존한다.

| 집합 | 연결 | 묶음 | `noWrites` | 미변환 | 합계 |
| --- | --- | --- | --- | --- | --- |
| 이름 일치 위치 | 2141 | 141 | 46 | 355 | 2683 |
| 해당 클래스의 전체 수신 경로 | 1542 | 116 | 30 | 273 | 1961 |

- 첫 행의 입력 `2,683`자리가 표기 `1,948`개와 일치한다. 그중 `2,551`자리는 같은 이름의 필드에 도달하고 `132`자리는 게터와 일치한다. 둘째 행은 위젯 클래스 `363`개의 수신 경로 `1,961`개다. 같은 이름의 인자가 없는 `13`개도 포함한다. [양방향 대조](flutter-widget-exceptions.md)를 본다.
- 이름이 안 맞는 나머지 `4,785`자리 중 [등록 필드에 닿는 `337`자리](flutter-widget-paths.md)를 따라간다. 다른 필드에 이르는 `4,428`자리는 소비자에서 상태, 콘텐츠, 이벤트, 식별자 등으로 나눈다. 직접 함수 타입 `872`자리도 포함한다. 필드 기록이 없는 [마지막 `20`자리](flutter-widget-exceptions.md)를 확인한다. 스타일 경로와 일치하지 않는 입력 수만으로 스타일 누락 수를 알 수 없다.

앱을 실행하지 않았다. 동작, 렌더링이나 지원을 판정할 때는 [독립 대조 계획](flutter-host-scenarios.md)과 [모델 검사](flutter-traces.md)를 따른다.
