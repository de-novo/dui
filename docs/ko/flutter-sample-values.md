[English](../en/flutter-sample-values.md) | [简体中文](../zh-CN/flutter-sample-values.md) | 한국어

# Flutter 표본 입력과 SDK 값

[표본 520행](flutter-sample-index.md) · [재현](flutter-sample-controls.md) · [별칭 타입](flutter-alias-types.md) · [별칭 조회](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

**재현은 SDK 선언에서 시작한다.** 저장된 입력은 변환기가 받는 사실이다. 인코딩한 객체, 관측값이나 잘못된 입력 대조군이 들어갈 수 있다. [스타일 520행](flutter-fixture-style.md)에서 네 행은 값이 두 개인 열거형 자리에 숫자를 썼고, 두 행은 정수 자리에 소수를 넣었으며, 또 다른 세 행은 명시한 수치 상한을 넘었다. 아홉 사례를 모두 보존한다. 저장된 결과만으로 유효한 SDK 호출을 입증할 수 없다.

[행 조회](flutter-sample-index.md)에서 선언과 원본 값을 찾는다. 알파, 그리기 순서, 플렉스, 원근, 표시 여부와 상태는 [대조 절차](flutter-sample-controls.md)를 따른다. 다른 수신자에 표본을 재사용하기 전에 [해석된 타입](flutter-alias-types.md)을 확인한다. 모두 정적 분석 결과이며 등록 범위는 바꾸지 않는다.

## 저장값 분류

[표본 판본](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json)의 전체 `SM` 번호를 읽는다. 별칭을 대입하기 전 수신자에 맞춰 [선택한 SDK 멤버](flutter-declarations.md)를 쓴다. 먼저 JSON 값을, 다음으로 해석된 값 타입을 본다. JSON 정수 토큰은 `double` 필드의 정수값을 나타낼 수 있다. JSON에서 Dart 변수 타입을 추정하지 않는다.

| 기호 | 행 | 최상위 형태 | 추가 확인 |
| --- | --- | --- | --- |
| D | 134 | `double` 또는 `double?`에 정수 토큰 93개와 소수 토큰 41개 | 범위, 유한성, 단위, 기본값, 다른 인자와 단언 모드. |
| I | 9 | `int` 또는 `int?`의 정수 토큰 | 줄 수, 항목 수 등의 경계와 의존성. |
| I! | 1 | [SM1001](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26283) · `OpacityLayer.alpha` | 정수 자리에 소수가 있다. 배율 적용 전 단위를 확인한다. |
| E! | 4 | `SliverPaintOrder` | 숫자 `3`으로 SDK 열거값을 결정할 수 없다. 그리기와 터치 순서를 따로 본다. |
| N | 6 | [SM864](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22702) · [SM912](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24235) · [SM988](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25861) · [SM1134](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29568) · [SM1244](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32097) · [SM1282](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33303) | 객체, 선택 상태, 현재 애니메이션이나 배율 정책을 먼저 확인한다. |
| B | 54 | `bool` 또는 `bool?`의 불리언 | 생략, 널, 거짓과 참을 분리한다. |
| V | 1 | [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) · `ValueNotifier<bool>` | 통지 객체와 값을 읽은 시점을 기록한다. |
| E | 70 | 열거형 멤버 이름 일치 | 열거형 48개에 걸친 타입·값 쌍 54개다. 심벌 식별만으로 효과는 알 수 없다. |
| T | 3 | [SM924](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24460) · [SM975](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25627) · [SM983](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25767) | 문자소 길이, 말줄임 처리나 글꼴 가용성을 확인한다. |
| ∞ | 6 | 널 허용 실수의 문자열 `infinity` | 특수 표기를 해석한 뒤 부모 제약을 본다. 최종 상자 크기로 무한대를 저장하지 않는다. |
| K | 6 | [SM861](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22647) · [SM902](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L23991) · [SM903](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24014) · [SM996](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26070) · [SM1105](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29012) · [SM1247](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32145) | 정렬, 위치, 로케일이나 선택 컨트롤의 실제 객체를 이름으로 확인한다. |
| L | 24 | 배열 | 색과 색공간, 행렬 순서, 인덱스별 너비, 장식, 대체 글꼴과 그림자 순서를 확인한다. |
| O | 202 | 객체 | 중첩 경로와 제공 필드를 보존한다. [SM1121](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29292)의 `flex`와 [SM1292](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33521), [SM1293](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33542)의 표시 조건 조합을 확인한다. |

## 멤버와 생성자 연결

라이브러리, 수신자 클래스와 멤버 표기를 그 클래스의 [생성자 인자 이름](flutter-arguments.md)에 대조한다. 이름 있는 생성자도 포함한다. 각 인자에서 기록된 필드 초기화 또는 상위 인자 전달을 마지막 필드까지 따라가 선택한 SDK 멤버와 선언 토큰을 대조한다. 색인의 분자는 같은 필드로 이어지는 위치, 분모는 이름이 같은 전체 인자 위치 수다. 이 연결이 없어도 다른 초기화, 팩터리, 게터, 검증이나 상속이 영향을 줄 수 있다.

| 연결 | 입력 | 행 | 확인 |
| --- | --- | --- | --- |
| 이름이 같은 모든 위치 | 304 | 467 | 생성자별 입력값, 조건과 기본값을 본다. |
| 일부 위치 | 4 | 4 | `AlertDialog.scrollable`, `InputDecoration.floatingLabelAlignment`, `Positioned.bottom`, `Positioned.top` |
| 이름만 일치 | 37 | 42 | 게터, 전달 본문이나 비공개 저장 필드를 본다. |
| 같은 위치 없음 | 7 | 7 | [SM806](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21455) – [SM812](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21541) · `Paint`, `Path` |

일부만 연결된 네 경로에서는 `AlertDialog.adaptive`, `InputDecoration.collapsed`와 `Positioned.directional`을 바로 연결된 생성자와 구분한다. 이름이 일치하는 위치가 있는 513행 중 511행은 일치한 모든 위치에서 인자 타입 표기와 멤버 값 타입 표기가 같다. 예외인 [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401)과 [SM1106](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29018)은 둘 다 `showCursor`다. 서로 다른 두 기본값은 [대조 절차](flutter-sample-controls.md)를 본다.

## 수치 경계와 조건

일치한 인자 토큰을 참조하는 [생성자 단언](flutter-checks.md)을 모은다. 위치마다 표본 한 행에 한 번씩 센다. 전체에서 입력 표기 89개의 132행이 고유 위치 109개에 연결된다. 수치 `D`와 `I`만 보면 143행 중 77행이 고유 위치 82개에 연결되어 행과 위치 쌍은 108개다. 나머지 66행은 이 대조에 연결되는 단언이 없다. 세터, 호출 코드와 부모 제약은 별도 확인한다.

| 기호 | 행·위치 쌍 | 수가 주어진 경우 |
| --- | --- | --- |
| P | 49 | `x > 0` |
| Z | 26 | `x ≥ 0` |
| U | 8 | `perspective ≤ 0.01` |
| M | 1 | `magnificationScale ≠ 0` |
| O | 1 | `0 ≤ opacity ≤ 1` |
| H | 1 | `height`는 자신과 같아야 한다. `NaN`이 제외된다. |
| C | 22 | 다른 인자에 의존한다. 해당 값을 고정한 뒤 서로 충돌하는 조합을 시도한다. |

단독 수치 검사가 있는 67행과 조합 조건이 있는 15행 중 다섯 행은 양쪽에 속한다. 단독 대조 86개에서 산술상 벗어나는 것은 원근 세 행의 상한 대조 네 개다. `ListWheelScrollView`의 두 생성자가 위치 하나씩을 차지한다. 소스 조건과 대조했으며 단언이나 릴리스 빌드를 실행하지 않았다.

| 행 | 고정하거나 각각 바꿀 값 |
| --- | --- |
| [SM783](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21060) | `minSize`, `minimumSize` |
| [SM835](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22069) · [SM836](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22093) · [SM837](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22117) | `radius`, `minRadius`, `maxRadius` |
| [SM922](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24432) | `minLines`, `maxLines`, `expands` |
| [SM1140](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29685) | `itemExtent`, `prototypeItem`, `itemExtentBuilder` |
| [SM1183](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30464) – [SM1186](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30533) | `top`, `bottom`, `height` · `left`, `right`, `width` |
| [SM1198](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30817) – [SM1201](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30886) | `minThumbLength`, `minOverscrollLength` |
