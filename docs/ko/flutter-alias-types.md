[English](../en/flutter-alias-types.md) | [简体中文](../zh-CN/flutter-alias-types.md) | 한국어

# Flutter 별칭 타입과 값 결정

[개요](flutter-sample-values.md) · [표본 520행](flutter-sample-index.md) · [재현](flutter-sample-controls.md) · [별칭 조회](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

**변환기 별칭은 규칙을 재사용한다.** 정의 표본을 특정 수신자에 귀속하기 전에 실제 수신자의 SDK 값을 확인한다. 별칭 2,251개 중 533개는 바깥쪽 널 허용 여부만 달라지고 236개는 차이가 더 있다. [조회표](flutter-alias-index.md)에는 [표본 테스트](flutter-fixture-style.md)에서 건너뛰는 별칭까지 모두 넣었다.

## 선언한 값의 타입 해석

1. [SDK 기준 판본](flutter-declarations.md)에서 연결된 표기 2,568개와 직접 쓰기 없는 49개를 취한다. 수신자 선언 482개에서 소유자 토큰, 선택한 선언 토큰과 읽기·쓰기 방향으로 SDK 멤버를 연결한다. 정적 멤버는 선언 소유자에 둔다. 경로 2,617개가 선언 위치 2,603개로 이어진다. 정의는 366개이며 그중 202개가 별칭 2,251개의 `as` 대상이다.
2. 공식 Dart 3.14.4의 analyzer 14.8.0 세션에서 수신자의 타입 인자를 대입한 인터페이스 멤버 타입을 사용한다. 인스턴스 필드 2,207개, 명시한 게터 404개와 정적 멤버 다섯 개의 결과 타입을 읽는다. `rendering.RenderTransform.transform`은 세터의 `Matrix4` 인자 하나를 쓴다. 선택한 위치에 읽기 결과가 없다. 값 위치에서 `widgets.Transform.transform`과 대조한다.
3. `A`는 별칭의 값 타입, `D`는 정의의 값 타입이다. 먼저 분석기에서 타입 동등성을 확인한다. 양방향으로 `TypeSystem.isSubtypeOf`를 질의한 뒤 양쪽에 `promoteToNonNull`을 적용해 다시 확인한다. 내부 제네릭 인자, 라이브러리 식별자와 원래 바깥 널 허용 여부를 유지한다. 표현식, 생성자나 앱은 실행하지 않는다.

| 기호 | 이 판본의 타입 관계 | 추가 확인 |
| --- | --- | --- |
| E | `A = D` | 단위, 기본값, 상태, 읽기와 쓰기, 목적지를 확인한다. |
| N+ | `A`는 널 불가, `D`는 널 허용이며 널을 제외한 타입은 같다. | 정의 쪽의 널 사례를 별칭 쪽에서 재현하려면 다른 입력이 필요하다. |
| N– | `A`는 널 허용, `D`는 널 불가이며 널을 제외한 타입은 같다. | 널일 때 테마 대체, 상속이나 쓰기 생략 중 무엇이 일어나는지 확인한다. |
| S | 앞 경우를 빼면 `A`가 `D`의 엄격한 하위 타입이다. | 더 넓은 도형이나 정렬 타입의 표본이 별칭의 허용 범위를 벗어날 수 있다. |
| S? | 널을 제외해야 `A`가 `D`의 엄격한 하위 타입이다. | `EdgeInsets?` 여섯 경로, `EdgeInsetsDirectional?` 두 경로와 `ColorFilter?` 두 경로다. 방향이나 필터 동작을 보존한다. |
| X | 널 제외 후에도 양방향 모두 불성립 | 최종값의 출처를 따로 확인한다. |

## 표본 테스트 대상 대조

기호마다 별칭을 한 번씩 센다. 오른쪽 열에서 조건에 맞는 별칭과 표본 행의 쌍마다 후보 하나를 센다. [대상과 보조 입력 조건](flutter-fixture-style.md)에 따라 일부 조합은 빠진다. 검사할 입력을 집계하며 테스트 결과를 추론하지 않는다.

| 기호 | 별칭 | 후보 있음 | 후보 없음 | 후보 쌍 | 제외 쌍 |
| --- | --- | --- | --- | --- | --- |
| E | 1,482 | 1,462 | 20 | 5,069 | 33 |
| N+ | 218 | 210 | 8 | 600 | 20 |
| N– | 315 | 313 | 2 | 883 | 8 |
| S | 54 | 54 | 0 | 388 | 0 |
| S? | 10 | 10 | 0 | 50 | 0 |
| X | 172 | 171 | 1 | 501 | 4 |
| 전체 | 2,251 | 2,220 | 31 | 7,491 | 65 |

## 나머지 172개 별칭의 값 확인

172개 중 `material.ScrollbarThemeData.thickness`에만 표본 대조 후보가 없다. 대조에 쓸 수 있어도 이미 다른 단계에서 결정한 값으로 시작할 수 있다. 의존성의 종류마다 별도 대조군을 둔다.

| 별칭 → 정의 | 별칭 | 후보 쌍 | 최소 독립 비교 |
| --- | --- | --- | --- |
| `WidgetStateProperty` → 값 | 111 | 401 | 정확한 상태 집합으로 [결정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L891)하고 널일 때 생략 또는 대체 규칙을 확인한다. 기본, 호버, 포커스, 비활성 및 조합을 비교한다. |
| 값 → `WidgetStateProperty` | 29 | 30 | 입력한 색이나 크기를 유지하고 소비하는 상태와 부분을 확인한다. 단일값은 여러 상태의 근거가 될 수 없다. |
| `Animation` → 값 | 14 | 34 | 고정한 프레임, 진행률, 역방향과 다음 프레임을 확인한다. [SlideTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L190)은 자식 크기와 방향도 유지한다. |
| `double` → `TextScaler` | 10 | 10 | 입력 크기 여러 개에서 실제 [배율 적용 크기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L45)를 비교한다. |
| `BoxShadow` → `List<BoxShadow>` | 3 | 3 | 생략, 널, 빈 목록과 원소 하나를 비교한다. 겹치는 그림자 둘로 순서를 확인한다. |
| `ImageFilterConfig` → `ImageFilter` | 2 | 2 | [결정 맥락](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image_filter_config.dart#L129)과 그 결과인 필터를 확보한 뒤 비교한다. |
| `NavigationRailLabelType` → `NavigationDestinationLabelBehavior` | 2 | 2 | 심벌 이름과 선택 상태를 따로 본다. 아래 반례를 확인한다. |
| `dart:ui.TextStyle` → `painting.TextStyle` | 1 | 19 | [엔진 텍스트 스타일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1741)과 [프레임워크 텍스트 스타일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L468)을 분리한다. 실제 적용 구간과 문단 측정값을 비교한다. |

## 혼동하기 쉬운 두 가지 사례

후보 쌍 7,491개 중 317개는 별칭 쪽이 열거형이다. 저장값을 그 열거형의 실제 멤버와 대조하면 315개가 일치한다. 나머지 두 개는 `material.NavigationRail.labelType`과 `material.NavigationRailThemeData.labelType`에 [SM895](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L23864)의 [바](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L342) 값 `alwaysHide`를 쓴다. [레일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1082)의 선택지는 `none`, `selected`와 `all`이다. [변환기](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/rules/input/native.v1.json#L12719)는 이 규칙에서 두 숨김 이름을 받아들인다. 그래서 다른 열거형의 토큰을 공급해도 대조 결과가 같을 수 있다.

레일을 접은 상태로 각 수신자에서 `none`과 `alwaysHide`로 시작한다. 다음으로 선택 변경 전후의 `selected`와 `onlyShowSelected`를 대조한다. `all`과 `alwaysShow`도 따로 본다. [레일 값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L480)의 직접 지정과 상속을 모두 포함한다. 레이아웃, 라벨 불투명도, 툴팁과 접근성 의미는 각각 대조한다. 레일을 펼치기 전에 [확장 조건](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L121)을 확인한다.

표시된 `TextStyle`과 `TextStyle?` 쌍에는 관계가 두 가지다. `widgets.AnimatedDefaultTextStyle.style`은 프레임워크 타입으로, `widgets.Text.style`과는 널 허용 여부만 다르다. [RenderErrorBox.textStyle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/error.dart#L127)은 엔진 타입을 사용한다. 같은 타입 표기 쌍이 `N+`와 `X` 양쪽에 나타나므로 표기 쌍은 174개, 관계까지 구분하면 175개다.
