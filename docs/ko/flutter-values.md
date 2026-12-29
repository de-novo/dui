[English](../en/flutter-values.md) | [简体中文](../zh-CN/flutter-values.md) | 한국어

# Flutter 값·전달·유효성 검사

[이름으로 위젯 찾기](flutter-widget-lookup.md) · [입력 추적](flutter-widget-counts.md) · [조회 사례](flutter-widget-comparisons.md)

[선언별 매개변수 찾기](flutter-arguments.md) · [열거형 값 범위](flutter-enums.md) · [생성자 누락](flutter-construction.md)

[5258b2fc4](https://github.com/de-novo/dui/tree/5258b2fc41663a053874630ab7315eadf954910b)에서 Flutter 3.50.4에 [선언 검토](flutter-declarations.md)를 반복했다. 인자마다 호출 시 생략할 수 있는지, null을 전달할 수 있는지, 대상이 무엇을 저장하는지, 어떤 조건에서 위젯이 그 값을 쓰는지를 따로 기록한다.

## 생성자 조사 범위

명시적 레코드 2,132개에는 일반 생성자 1,990개와 팩터리 142개가 있다. 일반 생성자 51개는 같은 클래스의 다른 생성자를 호출하고 팩터리 72개는 다른 생성자로 연결된다. 유일한 외부 팩터리는 분석 대상 밖인 웹 레코드다. 집계는 고정 스냅샷 기준이다.

분석기의 생성자 목록과 소스 수집기를 비교하면 공개 소유자의 암시적 공개 항목 434개가 더 있다. 구체 클래스 98개, 추상 클래스 118개, 열거형 218개다. 일반 무인자 생성 후보는 구체 클래스 집합에서 찾고 실제 생성 가능성을 확인한다. 확장 타입 [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart)의 공개 기본 생성자도 명시적 레코드 밖에 있다. 위치 인자 `double?`가 필수다. null은 기준선이 없다는 뜻으로 0과 다르다.

## 생략값은 대상까지 추적

[Dart 리디렉션 팩터리](https://dart.dev/tools/diagnostics/default_value_in_redirecting_factory_constructor)는 기본값을 지정할 수 없다. `redirectedConstructor`의 대상에 이름 인자는 이름으로, 위치 인자는 순번으로 대응시킨 뒤 상위 인자를 따라간다. 팩터리의 입력 타입이 더 좁을 수 있다. 양쪽 서명과 타입 대입, 선택된 조건부 import를 보존한다.

| 생략 경로 | 전체 호출 | 생성자 | 수신 경로 없음 |
| --- | --- | --- | --- |
| 필수 | 10,130 | 2,479 | 1,981 |
| 자체 기본식 | 3,130 | 2,647 | 1,609 |
| 상위 기본식 | 499 | 499 | 490 |
| 상위 기본식 없음 | 1,560 | 1,560 | 1,530 |
| 팩터리 대상 기본식 | 47 | 47 | 43 |
| 팩터리 대상 기본식 없음 | 95 | 95 | 59 |
| 기본식 없는 추상·외부 메서드 | 127 | 0 | 0 |
| 그 밖의 기본식 없는 선택 인자 | 8,035 | 5,641 | 2,704 |
| Σ | 23,623 | 12,968 | 8,416 |

리디렉션 팩터리 인자 206개 중 필수는 64개, 선택은 142개다. 선택 인자 47개에는 대상 기본식이 있고 95개는 기본식 없이 null을 허용하는 대상에 닿는다. 구현 확인이 필요한 메서드 인자 127개는 추상 120개, 외부 7개다. 호출 시 구체 구현을 확인한다. 자체 기본식이 있어도 메서드 재정의로 달라질 수 있다.

- [`EdgeInsetsGeometry.only`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart) · 이름 있는 변을 `EdgeInsets.only`로 전달한다. 각 변을 하나씩 생략해 명시적 0.0과 비교한다. 명시적 null은 허용되지 않는다.
- [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart) · 호출자의 선택 인자 `insetPadding`에는 null을 쓸 수 없지만 생략하면 대상은 null을 받는다. 배치 비교 전에 플랫폼 분기, 테마와 화면 안쪽 여백을 확인한다.
- [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart) · `searchController`와 `textCapitalization`도 대상에서 타입이 넓어진다. 컨트롤러 소유권과 검색창 테마를 따로 추적한다. [`Key`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart)는 제네릭 대상에 `String`을 전달한다. 타입 인자를 보존한다.

## 값의 범위

별칭을 해석한 뒤 분석기의 바깥 타입을 쓴다. 함수와 열거형을 먼저 구분한다. 단순 타입은 표시 이름 그대로, `List / Set / Map / Iterable`과 `WidgetStateProperty`는 바깥 이름을 쓴다. 물음표 열은 바깥 타입의 null 허용 접미사만 센다. 마지막 열은 자체 검사식에서 직접 참조된 인자 수다.

| 바깥 타입 | 인자 | 필수 | `?` | 검사식 |
| --- | --- | --- | --- | --- |
| `bool` | 1,493 | 81 | 324 | 91 |
| `double` | 1,430 | 327 | 612 | 417 |
| `int` | 430 | 130 | 137 | 118 |
| 열거형 | 1,192 | 116 | 498 | 62 |
| `Color` | 1,159 | 77 | 1,019 | 59 |
| 함수 | 1,149 | 218 | 956 | 68 |
| `Key` | 733 | 1 | 732 | 3 |
| `Widget` | 670 | 293 | 389 | 38 |
| `String` | 605 | 162 | 421 | 52 |
| 컬렉션 | 372 | 144 | 167 | 59 |
| `WidgetStateProperty` | 205 | 1 | 204 | 3 |
| `Duration` | 123 | 28 | 40 | 8 |
| 기타 | 3,407 | 901 | 2,131 | 274 |
| Σ | 12,968 | 2,479 | 7,630 | 1,252 |

- 필수 인자 218개가 null을 허용한다. 물음표 없는 선택 `dynamic` 인자 7개도 추적한다. 제네릭은 앱에서 대입한 타입을 확인한 뒤 null을 판단한다.
- 생성자 범위에 쓰인 열거형 157개의 선언값은 621개다. 소유자와 리비전별로 열거하고 선택 인자의 null과 생략을 따로 검사한다. 모든 열거값이 모든 위젯에서 도달 가능하다고 보지 않는다.
- 함수 1,149개 중 755개는 `void`, 148개는 `Widget`, 24개는 `Widget?`를 반환한다. 인자, 반환 하위 트리, null, 부수 효과와 재진입을 분리한다. 함수 존재만으로 결과를 알 수 없다.
- 수치는 차원과 조건을 보존하고 경계 및 양옆을 검사한다. 부동소수 타입에 비유한 값을 넣을 수 있어도 조건과 이후 배치·그리기를 별도로 확인한다. 문자열과 컬렉션은 빈 값, 단일, 반복, 누락, 순서 변경을 시험한다.

## 인자에서 필드까지

해석된 인자·필드 식별자를 방향 그래프로 연결한다. 필드 초기화 인자, 상위 전달, 리디렉션 대상, 생성자 초기화 대입을 추가한다. 중첩 생성자 호출은 실제 인자와 `correspondingParameter`를 연결한다. 바뀌지 않은 단일 식별자는 값을 전달할 수 있다. 표현식은 의존성만 입증한다. 경로 탐색마다 각 인자를 한 번 방문한다. 일반 메서드 호출, 콜백, 객체 변경, 네이티브 경계에서 멈춘다. 실행 여부나 결과값은 단정하지 않는다.

처음 일치하는 행에만 넣는다. 한 등록 필드에 수신 타입이 여럿일 수 있다. 필드는 조사 단서이며 런타임의 특정 수신 타입을 입증하지 않는다.

| 근거 | 인자 | 후속 확인 |
|---|---|---|
| 수신 이름 | 4,552 | 저장 필드, 쓰기·읽기 접근자 비교 |
| `super`로 등록 선언 필드 도달 | 283 | 재정의 확인 |
| 등록 필드로 기타 직접 전달 | 199 | `Radius.circular`는 두 축에 전달 |
| 등록 필드에 닿는 표현식의 의존성 | 168 | `Rect.fromCircle`은 중심과 반지름 필요 |
| 다른 필드에 도달 | 7,404 | 내용, 상태, 배치, 동작, 리소스 사용처 확인 |
| 필드 미도달, 자체 검사식 있음 | 34 | 나머지 본문과 네이티브 호출 확인 |
| 기타 참조·전달 | 323 | 일반 호출, 대입과 캡처 확인 |
| 일치하는 사용처 없음 | 5 | 아래 예외별 확인 |

예외 5개는 제외 대상인 [`BitField` 변형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart)의 인자 3개, 폐기 예정 [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart), [IO 문맥 메뉴](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) 생성자의 `child`다. 연도 선택기는 옛 값에 효과가 없다고 명시한다. 나머지는 정확한 소스 식별자 범위에 한정한다.

## 검사식과 예외의 근거

클로저까지 포함해 분석기의 검사식과 예외 발생 노드를 소속 선언별로 수집했다. 전체 검사식 5,811개 중 998개가 스냅샷 생성자 468개에 있다. 서로 다른 조건식 표기는 614개다. 초기화 검사식 882개 중 881개, 본문 검사식 116개 중 44개가 자체 인자를 직접 참조한다. 필드·문맥·플랫폼에 의존하는 검사도 있다. 디버그 검사로 릴리스 동작을 단정하지 않는다.

| 라이브러리 | 생성자 | `assert` | `throw` | 자체 | 전달 | 계산식 | 연결 없음 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| animation | 46 | 18 | 0 | 12 | 1 | 0 | 79 |
| cupertino | 101 | 108 | 0 | 126 | 9 | 1 | 878 |
| dart:ui | 136 | 48 | 14 | 47 | 10 | 31 | 305 |
| foundation | 68 | 17 | 1 | 13 | 22 | 0 | 204 |
| gestures | 85 | 23 | 0 | 27 | 5 | 2 | 451 |
| material | 423 | 309 | 2 | 491 | 14 | 1 | 4,699 |
| painting | 132 | 57 | 0 | 54 | 13 | 4 | 345 |
| physics | 12 | 8 | 0 | 13 | 0 | 0 | 33 |
| rendering | 208 | 77 | 0 | 80 | 7 | 0 | 596 |
| scheduler | 4 | 2 | 0 | 0 | 0 | 0 | 3 |
| semantics | 21 | 25 | 0 | 30 | 1 | 0 | 114 |
| services | 102 | 21 | 3 | 13 | 1 | 6 | 238 |
| web | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| widget_previews | 6 | 0 | 0 | 0 | 0 | 0 | 14 |
| widgets | 787 | 285 | 39 | 346 | 127 | 11 | 3,491 |
| Σ | 2,132 | 998 | 59 | 1,252 | 210 | 56 | 11,450 |

끝 4개 열은 조건 근거를 처음 찾은 단계로 인자를 나눈다. 직접 참조, 그대로 전달, 표현식 의존성 순이다. 나머지 11,450개는 이 경로에 연결된 조건이 없다. 쓰기 접근자, 렌더러, 중첩 객체, 런타임 데이터, 메서드 호출이나 플랫폼 계약이 범위를 제한할 수 있다.

예외 발생 표현식 618개 중 스냅샷 생성자 39개에 59개가 있다. 이 중 10개는 검사식 안에 있다. 나머지 49개는 `UnsupportedError` 27개, `ArgumentError` 11개, `Exception` 6개, `FlutterError` 3개, `StateError` 2개다. 데스크톱 및 플랫폼별 코드도 포함한다. 바깥 분기와 호출 경로를 보존한다. 개수만으로 실제 예외 발생을 예측하지 않는다.

## 경계값 검증 절차

[경계 사례](flutter-boundaries.md)마다 정확한 생성자, 각 인자의 생략 여부, 실제 대상, 나머지 인자 값, 차이가 생긴 단계를 보존한다. 유효한 이웃값과 잘못된 입력은 분리한다. 컴파일 오류, 디버그 검사 실패, 예외, 플랫폼 한계, 예상과 다른 이미지를 별도로 보고한다. 결과가 없으면 미확인으로 둔다.
