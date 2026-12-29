[English](../en/flutter-paint-values.md) | [简体中文](../zh-CN/flutter-paint-values.md) | 한국어

# Flutter 검증이 부족한 값 형태

[분석 결과](flutter-paint-evidence.md) · [줄과 기준선](flutter-paint-text.md) · [편집과 선택](flutter-paint-controls.md) · [화면 사례](flutter-paint-cases.md) · [표 읽기](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

속성 200개 중 157개는 구체적인 예시가 모두 지원된다. 시험하지 않은 입력의 결과는 알 수 없다. 나머지 43개에는 구체적인 예시 774개가 있다. 직접 기록할 수 있는 대안 87개를 읽기 방식, 선택 분기, 리터럴로 대조했다. [`outputs`](../evidence/flutter/3.50.4/paint/outputs.tsv)의 출력 147개에서 속성과 값의 조합 90개를 얻었다.

| 형태 대조 | 지원 | 공식 근거 없음 | 대체 표시 | 합계 |
| --- | --- | --- | --- | --- |
| 직접 후보 | 59 | 31 | 0 | 90 |
| 직접 일치 없음 | 551 | 123 | 10 | 684 |
| 합계 | 610 | 154 | 10 | 774 |

59개 중 Flutter 근거가 채택된 것은 14개다. 33개는 공통 비교, 12개는 다른 호스트를 썼다. `length:dp`가 일치해도 크기, 부호, 필드 검사, 단위 변환, 부위, 조건, 우선순위를 확인해야 한다. 직접 일치가 없는 미지원 예시 133개에는 `elevation`의 `rem`, `sp`도 있다. [Flutter 선언](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L12159)은 `dp`를 쓴다. 이 두 단위 때문에 Flutter 높이 처리를 바꿀 직접적인 근거는 없다.

## 분리해 확인할 구체적인 값 31개

`onlyNeg`는 지원된 구체적인 예시가 없는 속성 5개다. `mixed`는 두 결과가 함께 있다. 다른 혼합 속성 28개에는 미지원 직접 후보가 없다. 아래 행마다 `pv`로 [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv)를, `ra`로 [기록 대안](flutter-registry-writes.md)을 찾는다.

| 속성 | 분류 | ID | 값 | 규칙 | 사유 |
| --- | --- | --- | --- | --- | --- |
| `blendMode` | mixed | `pv2589–2601` | `plus`, `modulate`, `clear`, `source`, `destination`, `source-in`, `source-out`, `source-atop`, `destination-over`, `destination-in`, `destination-out`, `destination-atop`, `xor` | `ra031` | `upstream` |
| `elevationLight` | mixed | `pv2760` | `overhead` | `ra110` | `upstream` |
| `leadingDistribution` | mixed | `pv2780` | `proportional` | `ra272`, `ra383`, `ra390`, `ra606`, `ra616` | `upstream` |
| `lineStrutFontWeight` | onlyNeg | `pv2827` | `number` | `ra582–583` | `noWinner` |
| `lineStrutFontStyle` | onlyNeg | `pv2833` | `normal` | `ra584–585` | `noWinner` |
| `lineStrutFontStyle` | onlyNeg | `pv2834` | `italic` | `ra585` | `notUsed` |
| `lineStrutLineHeight` | mixed | `pv2840` | `normal` | `ra586` | `upstream` |
| `lineStrutLeading` | mixed | `pv2845` | `font` | `ra588` | `upstream` |
| `lineStrutLeadingDistribution` | mixed | `pv2851` | `proportional` | `ra590` | `upstream` |
| `anchorPlacement` | mixed | `pv2982` | `auto` | `ra041`, `ra502` | `notUsed` |
| `scrollbarPlacement` | mixed | `pv2995` | `right` | `ra161`, `ra519`, `ra543` | `noWinner` |
| `scrollbarPlacement` | mixed | `pv2998–2999` | `top`, `bottom` | `ra161`, `ra519`, `ra543` | `notUsed` |
| `caretCornerRadius` | onlyNeg | `pv3262` | `length:dp` | `ra181` | `noWinner` |
| `selectionHighlightHeight` | mixed | `pv3284` | `auto` | `ra187` | `noWinner` |
| `caretLayer` | mixed | `pv3530` | `above-text` | `ra286`, `ra396` | `noWinner` |
| `selectionHandles` | onlyNeg | `pv3622–3623` | `drops`, `pins` | `ra398–401` | `notUsed` |
| `selectionHandleColor` | onlyNeg | `pv3627` | `color` | `ra190` | `notUsed` |

`upstream`은 앞 단계 판정 실패(18), `noWinner`는 호스트 기록이 있지만 채택 가능한 근거 없음(6), `notUsed`는 호스트 기록 없음(7)이다. `onlyNeg`의 7개를 포함한 값 13개는 [줄 측정](flutter-paint-text.md)과 [편집](flutter-paint-controls.md)에서 다룬다.

## 팝업 배치·스크롤 막대·높이

| 컨트롤 | Flutter | dui |
| --- | --- | --- |
| [`OptionsViewOpenDirection`](https://api.flutter.dev/flutter/widgets/OptionsViewOpenDirection.html) | 기본값은 [`down`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L180)이다. [`mostSpace`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L609)는 화면 가림 영역과 변환을 반영한 뒤 입력란 좌표에서 공간을 비교한다. 같으면 아래로 연다. 최대 높이의 하한은 `kMinInteractiveDimension`이다. | [선호 방향](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/anchor/preferred_side.rs#L22)에 `auto` 전용 분기가 없다. [영역과 대안](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/anchor.rs#L347)도 확인한다. 넘칠 때 뒤집는 동작만으로는 양쪽에 다 들어가는 경우 더 넓은 쪽을 고르는지 알 수 없다. |
| [`ScrollbarOrientation`](https://api.flutter.dev/flutter/widgets/ScrollbarOrientation.html) | [생략](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L484) 시 세로는 읽기 방향의 끝 쪽, 가로는 아래쪽에 놓는다. 축이 맞지 않으면 디버그 검사가 실패한다. | [배치](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/scrollbar_placement.rs#L24)의 기본값도 세로 RTL은 왼쪽, 가로는 아래쪽이다. 손잡이를 보이게 한다. 기본 방향을 제거하기 전에 반대 방향을 명시해 본다. 여백과 트랙도 따로 본다. |
| [`Material.elevation`](https://api.flutter.dev/flutter/material/Material/elevation.html) | [기본값은 0.0](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L196)이고 음수는 디버그 검사에 걸린다. 높이 애니메이션이 끝나면 같은 윤곽·그림자색으로 비교한다. | `ra110`이 기본 조명 `overhead`를 준다. [그림자 계산](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/light_shadow.rs#L191)에는 양수 높이와 양수 장면 단위가 필요하다. 그림자 범위·색조·채우기를 따로 본다. |

## 레이어 합성 연산 13개

[`Paint.blendMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1456)를 [`ra031`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L11319)에서 [합성 연산](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/blend/operator.rs#L38)까지 추적한다. [기존 비교](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/README.md)는 불투명도 80%인 부모 아래에서 [`saveLayer`](https://api.flutter.dev/flutter/dart-ui/Canvas/saveLayer.html)를 썼다. 원본과 대상 순서, 투명 영역, 그룹 경계와 잘림을 유지한다. 도형 하나에 연산을 적용하는 경우는 따로 비교한다.

[`blend`](../evidence/flutter/3.50.4/paint/blend.tsv)는 보관된 `modes`와 `omitted`의 390×844, 1440×920 화면을 각각 1×, 2×에서 본 영역 52개다. 한꺼번에 생략하면 52개 영역 모두 두 엔진에서 바뀐 픽셀 위치가 같다. 엔진 간 채널 최대 차이는 연산이 있을 때 2, 없을 때 1이다. `dstATop` 영역 4개 모두 이웃 픽셀 기준의 변화 수는 다르다. [개별 제거 기록](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/attribution.json)에는 점수만 있고 여기에는 제거 화면 52개가 따로 없다. 일괄 생략을 재점검해도 개별 제거까지 검증할 수 없다. 키 13개 모두 [종합 판정](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-layers.test.mts#L148)은 보류한다.
