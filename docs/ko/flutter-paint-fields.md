[English](../en/flutter-paint-fields.md) | [简体中文](../zh-CN/flutter-paint-fields.md) | 한국어

# Flutter 비교표 읽기

[분석 결과](flutter-paint-evidence.md) · [값별 점검](flutter-paint-values.md) · [줄과 기준선](flutter-paint-text.md) · [편집과 선택](flutter-paint-controls.md) · [화면 사례](flutter-paint-cases.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

UTF-8 표 9개, 데이터 5,606행이다. 탭으로 나누고 JSON 따옴표와 키 내부 공백을 유지한다. `-`는 없음 또는 해당 없음을 뜻한다. 플래그는 1과 0을 쓴다. 배열은 0, 파일 행은 1부터 센다. 식별자는 이 판본 안에서 쓴다. 이미지·제품 파일·판정은 바꾸지 않았다.

## 정확한 값 대조

| 표 | 행 | 키와 필드 |
| --- | --- | --- |
| [`properties`](../evidence/flutter/3.50.4/paint/properties.tsv) | 202 | Flutter 출처가 있는 [행렬 속성](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/support-matrix.v1.json)을 묶는다. `geometry`, `inherited`, `effects`는 메타데이터다. `receivers`는 [기록 대상](../evidence/flutter/3.50.4/registry/destinations.tsv), `nested`는 [묶음 경로](flutter-bundle-fields.md)와 속성 쌍을 센다. 47,760쌍은 입력을 공유할 수 있다. `outside`는 추가 호스트 키만 센다. |
| [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) | 3,661 | `pv`로 공백이 포함된 전체 키와 [GPUI](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/render/gpui.json), [선행 비교](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/render/web.json)의 위치를 잇는다. 두 사유, [이미지 기록](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/fixtures/picture-verdicts.json), 채택 출처와 사례를 유지한다. 805개 사례의 `#`는 `cells`의 정확한 멤버를 가리킨다. 속성 표의 `first`와 `last`는 행 범위다. |
| [`host`](../evidence/flutter/3.50.4/paint/host.tsv) | 520 | `ph`는 [호스트 판정](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/fixtures/platform-verdicts.json)을 `pv`와 잇는다. 첫 공백만 기준으로 나눈다. `top`은 가장 강한 Flutter 결과와 동률인 행 전부, `chosen`은 채택한 변형이다. `series`는 호스트와 키가 공유하는 필수 비교 수다. `textMask=text` 두 행이 일치 8건을 공유한다. |
| [`outputs`](../evidence/flutter/3.50.4/paint/outputs.tsv) | 147 | 혼합 또는 전부 미지원인 속성 43개에서 대상이 있는 [`case`](../evidence/flutter/3.50.4/registry/writes.tsv)마다 읽기 규칙과 분기, 출력 형태, 일치 셀, 수신자 수를 남긴다. `lookup`은 입력 키와 리터럴, `constant`는 리터럴, `reader`는 형태만 남긴다. |

[종합 판정 순서](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/tools/check/src/column/mod.rs#L275)는 미결 접미사와 앞 상태를 차례로 확인한다. 여기서는 앞 상태가 `no-official-renderer-proof`이거나 이미지가 일치해야 [호스트 선택](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/tools/check/src/column/mod.rs#L175)이 가능하다. 키순으로 정렬해 연결된 비교가 모두 일치하는 첫 적격 변형을 고른다. 이미지가 일치하고 적격 호스트가 없으면 공통 비교를 유지한다. [행렬](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/tools/check/src/matrix/evidence.rs#L170)은 플랫폼별로 따로 묶는다. 이 표의 Flutter 기록은 `direct`, `equivalent`, `noVisibleEffect` 순으로 본다. 이 판본에는 Flutter 불일치 판정이 없다.

대상 기록의 [선언](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/inputs/declarations/values.rs#L107), [변환](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/convert.rs#L68), [종류](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/foundation/kinds.rs#L249)를 본다. `dp signedDp positiveDp flutterBlurRadius`는 `length:dp`, `number positive nonnegative positiveInteger quarterTurns fontWeight`는 `number`, `rgba`는 `color`로 연결한다. `constant`와 `keyword`는 문자열을 유지하거나 단위를 포함한 타입 형태를 얻는다. `form`은 선별한 속성에만 적용한다. 규칙이 있어도 최종값은 확인해야 한다.

## 기존 이미지 재점검

물리 픽셀마다 RGB 채널별 절대 차이 중 최댓값을 쓴다. `changed`는 0 초과 수, `gt2`는 2 초과 수, `peak`는 최댓값, `delta`는 합이다. `visible`은 양방향으로 상대 이미지의 3×3 이웃 채널 범위를 24씩 넓혀 각 채널을 검사한다. 하나라도 벗어나면 픽셀당 한 번 센다. [영역 비교](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/picture-diff.mjs#L4)에서도 절대 위치와 창 전체 기준 이웃을 쓴다. 차이가 0이라는 의미는 비교법에 따라 달라진다.

| 표 | 행 | 재현 키 |
| --- | --- | --- |
| [`frames`](../evidence/flutter/3.50.4/paint/frames.tsv) | 280 | [줄 치수 기록](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-strut-resets/results.json)의 `index`와 `frame`을 쓴다. 파일 해시 490개를 대조했다. `file`과 `data`는 해당 폴더 기준이다. `pxHash`는 PNG 파일 해시다. `rect`는 x, y, 너비, 높이다. 줄 순서로 치수를 적었다. GPUI 기준선은 `origin`에서 잉크 오프셋을 뺀다. |
| [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) | 448 | 28그룹 × 비교 16개다. 같은 `index`에서 `frameA`와 `frameB`를 고른다. `archived=1`은 기존 비교 쌍이다. 그룹당 12쌍을 재점검하고 4쌍을 추가했다. `rect`는 일치 표시다. 다른 치수는 줄 3개나 이동량 2개 중 일치 수다. |
| [`blend`](../evidence/flutter/3.50.4/paint/blend.tsv) | 52 | [효과 기록](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-layer-blend/attribution.json)의 `index`, 노드, `facts.jsonl`의 `active`와 `deleted` 행을 쓴다. 입력 해시 12개를 대조했다. `area`에 `dpr`을 곱한다. 두 엔진을 연산 적용·생략별로 비교한다. `effect`는 일괄 제거 시 바뀐 위치 수, `positions`는 마스크 일치다. `singleVisible singlePeak controlPeak`는 기존 점수다. |

접두사 `n`은 SDK다. `before given restored`는 같은 문단, `cold`는 변경값으로 처음 시작, `absent`는 SDK 인자 생략이다. 접두사 `d`는 GPUI다. `before given` 외에 `omitted`는 직접 제거, `ordered`는 두 선언 유지, `removed`는 순서 대조군에서 제거한 경우다. [입력과 순서의 한계](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/strut-resets/models.mts)를 함께 본다.

## 전체 이미지가 없는 점수 기록

[`caret`](../evidence/flutter/3.50.4/paint/caret.tsv)는 [이전](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret/before.tsv)과 [편집](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret/editable.tsv)의 264행을 `line`, 크기, 배율, 모델, 원본, UTF-16 위치, 경계로 연결한다. `change`는 차이 수를 비교한다. 마지막 5개 필드는 창과 모델 기준으로 [모서리 점수](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/corners.json) 16건을 연결한다. 반경 단위는 물리 픽셀이다. 두 빨강 오차는 실제 그리기와 원 면적 추정을 가리킨다.

[`order`](../evidence/flutter/3.50.4/paint/order.tsv)에는 [순서 점수](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/layers.json) 32건이 있다. `changed`는 두 SDK 상태를 비교한다. [5개 차이를 순서대로](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-caret-proof/layers.mts#L82) 읽는다. `over`만 위쪽 순서와 비교한다. `implicit under removed bare`는 아래쪽 순서와 비교한다. 이 수치로 차이 위치를 특정할 수 없다.
