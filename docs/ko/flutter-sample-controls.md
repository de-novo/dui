[English](../en/flutter-sample-controls.md) | [简体中文](../zh-CN/flutter-sample-controls.md) | 한국어

# Flutter 스타일 입력 재현 대조군

[개요](flutter-sample-values.md) · [표본 520행](flutter-sample-index.md) · [별칭 타입](flutter-alias-types.md) · [별칭 조회](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

각 쌍에서 SDK 버전, 생성자, 생략값, 실제 수신자, 프레임, 상태, 부모 제약, 단위와 [모델 쓰기](flutter-evidence.md)를 기록한다. 원래 사실과 SDK에서 독립적으로 구한 값을 대조한다. 아래는 계산 결과, 소스에서 예상되는 값이나 저장된 출력이다. 호스트 실행, 픽셀 일치와 플랫폼 판정은 미검증이다.

## 알파의 두 단위

[SM1001](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26283)은 [OpacityLayer.alpha](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2147)에 `0.5`를 넣는다. 저장한 `opacity`는 `0.00196078431372549`로 `0.5 / 255`와 일치한다. 레이어의 타입은 널 허용 정수다. 세터와 [장면 제출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2161)은 널이 아님을 단언한다. `255`면 위치 이동만 하는 분기를 탈 수 있다.

단위 구간의 입력은 [SM1164](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30038)를 쓴다. 자식 하나와 [RenderOpacity](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L893)를 두고 [SDK 양자화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L505)를 한 번 적용한다. 아래 수치와 별도로 [자식이 그려지는지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L962), 접근성 의미가 유지되는지 확인한다.

| `opacity` | `alpha` | `alpha / 255` |
| --- | --- | --- |
| 0 | 0 | 0 |
| 0.5 | 128 | 0.5019607843137255 |
| 1 | 255 | 1 |

## 슬리버 겹침과 터치 순서

[SM1027](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26910), [SM1213](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L31231), [SM1224](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L31658)와 [SM1291](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33507)은 `3`을 저장하고 `zIndex = 3`을 출력한다. [열거형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L160)의 선택지는 이름 두 개다. [ScrollView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L125), [일반](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L79) 및 [내용에 맞춰 줄이는](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L395) 뷰포트의 기본값은 `firstIsTop`이다. 식별자 `0–4`의 자식을 겹쳐서 스크롤 위치, 증가 방향, 경계와 겹침을 고정하고 비교한다.

| `SliverPaintOrder` | [그리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1389) | [터치 판정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1401) |
| --- | --- | --- |
| `firstIsTop` | [`4 → 0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2288) | [`0 → 4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2333) |
| `lastIsTop` | [`0 → 4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2306) | [`4 → 0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/rendering/viewport_test.dart#L2356) |

링크는 SDK 테스트의 기댓값이다. 터치 대조에서는 여러 자식이 경로에 들어가게 했다. 전파를 멈추는 자식이 있으면 관측 경로가 달라진다. 탐색 순서와 실제 첫 수신자를 따로 기록한다. 부모의 깊이 상수 하나로는 두 순서를 확인할 수 없다.

## 플렉스와 휠 제약

- [SM1121](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29292)의 `flex.value = 1.5`에서 `grow = 1.5`가 나온다. [Flexible](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5951)의 `flex`는 정수, 기본값은 `1`이며 기본 맞춤은 느슨하다. 가로 크기가 제한된 플렉스에 꽉 채우는 두 자식을 두고 남는 논리 길이를 `300`으로 고정한다. 계수 `1/2`와 `2/2`를 비교하면 [배분](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1251)은 `100/200`과 `150/150`이다. 느슨한 맞춤으로는 따로 바꾼다. 상한이 같아도 여유가 남을 수 있다.
- [SM1020](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26811)과 [SM1021](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26825), [SM1146](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29775)과 [SM1147](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29789), [SM1155](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29911)와 [SM1156](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29925)을 짝짓는다. 단언이 활성화되면 [원근 경계](flutter-fixture-style.md)는 `0.003`과 `0.01`을 허용하고 `0`과 `1.5`를 거부한다. 유효한 원근을 고정한 채 확대 배율과 확대 여부를 독립적으로 바꾼다. 다른 쓰기에서 수치가 나와도 미해결 출력을 남긴다.

## 초기 상태와 이후 관측

| 입력 | 비교 절차 | 나누어 볼 항목 |
| --- | --- | --- |
| [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) · [SM1106](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29018) | 둘 다 거짓과 투명한 `caretColor`를 저장한다. 인자 생략 시 [EditableText](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L996)는 `readOnly`의 반대값에서 시작한다. [RenderEditable](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L364)은 통지 객체가 없으면 초기값이 거짓인 객체를 만든다. | 명시한 거짓, 생략, 명시한 참을 비교한다. 이어서 포커스, 선택 변경, 깜박임 시점과 [전달된 통지 객체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L6024)를 확인한다. |
| [SM1292](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33521) · [SM1293](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33542) | 숨김 입력에서 `maintainSize`를 바꾼다. 크기를 유지할 때 단언을 켠 [생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L246)는 `maintainAnimation`과 `maintainState`도 참이어야 한다. 저장한 기록에는 이 값들이 없다. | 명시한 유효 조합과 기본값으로 잘못된 조합을 비교한다. 대체 하위 트리, 유지 상태, 크기, 포커스, 접근성 의미와 터치 판정을 확인한다. |
| [SM912](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24235) | 현재 상태 집합으로 [스위치 외곽선](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L986)을 결정한다. 선택과 비활성 상태를 각각 바꾼다. | `2 dp`는 후보 하나다. 널 결과와 테마 대체를 보존한다. |
| [SM1134](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29568) | 시간을 고정하고 애니메이션이 없을 때와 `0.5`일 때 [이미지 불투명도](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L437)를 읽는다. | 생략 시 `1.0`이다. 수치는 한 프레임만 나타낸다. |
| [SM1282](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33303) | 글자 크기 `12`와 `24`에서 [배율 없음](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L32), 선형 배율과 앱이 공급한 배율 정책을 비교한다. | 한 크기에서 `1`이라도 다른 크기에서 같은 비율임을 보장하지 않는다. 줄바꿈과 넘침을 보존한다. |
| [SM864](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22702) · [SM988](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25861) · [SM1244](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32097) | `0`에서 [가운데 정렬](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L755), `700`에서 [글꼴 두께](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L95), `10`에서 [고정 열](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L136)을 확인한다. | 객체나 정책, 실제 글꼴과 기하를 확인한다. 같은 숫자라도 [가변 열](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L197)에서는 비율이다. |
