[English](../en/flutter-paint-text.md) | [简体中文](../zh-CN/flutter-paint-text.md) | 한국어

# Flutter 갱신 전후의 줄 측정

[분석 결과](flutter-paint-evidence.md) · [값별 점검](flutter-paint-values.md) · [편집과 선택](flutter-paint-controls.md) · [화면 사례](flutter-paint-cases.md) · [표 읽기](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**같은 문단을 두 번 비교한다.** 먼저 문단을 유지한 채 값을 바꾼다. 같은 값을 처음부터 넣은 새 프로세스와 대조한다. 이전 값 복원과 인자 생략도 따로 남긴다. 상자가 같아도 기준선은 이동할 수 있다.

## 화면에 영향을 주는 입력과 한계

[`StrutStyle`](https://api.flutter.dev/flutter/painting/StrutStyle-class.html)은 표시되는 글리프와 별도로 줄의 기준 치수를 정한다. [널 허용 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L300), 주변 텍스트와 실제 폰트를 유지한다. [`fr3668` 규칙](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L16790)은 빈 값을 부재로 본다. 객체가 있을 때의 기본값에는 `system-ui`, 14 dp, `line-from-bottom`, `minimum`이 있다. `forceStrutHeight=true`이면 `exact`가 선택된다. 모든 텍스트 노드에 이 기본값을 넣으면 안 된다.

| 값 | 기준 판본의 조건 | 측정 대상 |
| --- | --- | --- |
| `fontWeight` · `fontStyle` | [`FontWeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L65)는 1–1000을 검사한다. [읽기 규칙](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/kinds.rs#L311)은 1–1000 정수를 받는다. `ra582–585`의 기본값은 400, `normal`이다. `italic`은 구분한다. | [선택한 서체와 배율 적용 크기](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L48), 상승·하강 거리, 대체 폰트. |
| `height` · `leading` | `ra586–589`에서는 양수 높이에 분배 방식이 필요하고 추가 간격은 0 이상이다. 기본값은 `normal`과 `font`다. 폰트 치수가 없으면 간격이 미결로 남을 수 있다. | [별도 줄 치수](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L82)는 폰트군, 크기, 굵기, 기울기, 줄 높이 중 하나가 필요하다. 추가 간격만으로는 이 경로를 거치지 않는다. |
| [`leadingDistribution`](https://api.flutter.dev/flutter/dart-ui/TextLeadingDistribution.html) | `ra590`은 `even`을 0.5로 바꾸고 `proportional`은 유지한다. 문단과 줄의 값을 독립적으로 기록한다. | [간격 분배와 여백](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/line_strut.rs#L102), 줄 이동량, 기준선과 실제 글자 위치. |

## 논리 픽셀 단위의 첫 기준선

[Flutter 사례](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/scripts/platforms/flutter-host/test/strut_resets_test.dart#L53)는 크기 100의 세 줄에 `paragraph`를 제외하고 별도 줄 치수를 쓴다. [GPUI `28c7a2338`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-strut-resets/README.md)도 같은 선언 입력을 쓴다. [`frames`](../evidence/flutter/3.50.4/paint/frames.tsv)의 390×844, 1× 수치를 소수점 4자리로 반올림했다. 원본에는 두 크기와 두 밀도의 정밀한 값을 남겼다.

| 사례 | 변경 | SDK 이전 | SDK 갱신 | SDK 새 시작 | GPUI 이전 | GPUI 적용 |
| --- | --- | --- | --- | --- | --- | --- |
| `paragraph` | `0.5 → proportional` | 105.0003 | 105.0003 | 120.0005 | 105.0003 | 120.0005 |
| `distribution` | `0.5 → proportional` | 105.7999 | 119.8542 | 119.8542 | 105.7999 | 119.8542 |
| `leading` | `0.3 → font` | 112.2999 | 82.2999 | 82.2999 | 97.2999 | 82.2999 |
| `height` | `1.5 → normal` | 105.7999 | 82.2999 | 82.2999 | 105.7999 | 82.2999 |
| `normal` | `italic → normal` | 83.7006 | 82.2999 | 82.2999 | 83.7006 | 82.2999 |
| `italic` | `normal → italic` | 82.2999 | 83.7006 | 83.7006 | 82.2999 | 83.7006 |
| `weight` | `400 → 700` | 82.2999 | 100.7004 | 100.7004 | 82.2999 | 100.7004 |

- `paragraph`의 `given`과 `cold` 입력 트리는 기록상 같다. 이 사례에서만 두 SDK 화면이 다르다. 양쪽 너비에서 각각 1×는 2,529픽셀, 2×는 8,802픽셀이다. 원인은 미확인이다. SDK 복원 28건 모두 초기 픽셀로 돌아온다.
- `leading`은 변경 전 양쪽 모두 줄 간격이 133이어도 기준선이 15픽셀 다르다. `font`만 지우면 폰트 간격이 남는다. 이전 값을 두고 우선 적용된 값을 지우면 차이가 드러난다.
- `weight`는 400과 700이 숫자 셀 하나를 쓴다. 순서를 둔 비교에서 이 셀을 지우면 텍스트 굵기가 드러난다. 동일한 글자 모양의 출처는 화면만으로 구분할 수 없다.

## 보관 화면의 일치 결과

| [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) | 경계 | 너비 | 이동량 | 기준선 | 높이 | 픽셀 일치 | `visible=0` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `control` | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 | 0/28 | 28/28 |
| `set` | 28/28 | 84/84 | 56/56 | 72/84 | 24/84 | 0/28 | 24/28 |
| `fresh` | 28/28 | 84/84 | 56/56 | 84/84 | 24/84 | 0/28 | 28/28 |
| `absentVsOmitted` | 20/28 | 84/84 | 40/56 | 48/84 | 36/84 | 0/28 | 16/28 |
| `restored` | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 | 0/28 | 28/28 |
| `back` | 28/28 | 84/84 | 56/56 | 84/84 | 84/84 | 28/28 | 28/28 |
| `warmCold` | 28/28 | 84/84 | 56/56 | 72/84 | 84/84 | 24/28 | 24/28 |

[독립 집계](flutter-paint-fields.md)는 좌표 오차 절댓값이 0.001 미만일 때 일치로 본다. `fresh`도 RGB 차이가 2를 넘는 픽셀이 1×에서 999개, 2×에서 1,980개다. 이웃 픽셀 허용치 24에서는 차이가 드러나지 않는다. 줄 치수의 높이와 배치된 조각의 높이는 서로 다른 양일 수 있다. 실제 줄 이동량과 함께 둘 다 보존한다. 이 결과로 일반 폰트 지원을 판정할 수 없다.
