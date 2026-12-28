[English](../en/flutter-search-layout.md) | [简体中文](../zh-CN/flutter-search-layout.md) | 한국어

# Flutter 프로젝트 사례 · 검색 화면의 기하와 색

[프로젝트 입력](flutter-search.md) · [모델 대조](flutter-search-model.md) · [재현](flutter-search-scenarios.md)

원문에서 도출한 예상값이다. 이 계산에 한해 [Compass](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L24) `a5bccd247`, Flutter `3.50.4`, 독립 [Material 패키지](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L90) `1.5.0`을 고정한다. Android 또는 iOS, 표준 밀도, 보통 대비, 굵게 설정 없음, LTR, 영어, 테마 전환 완료를 전제로 한다. 먼저 실제 앱 잠금 파일을 확인한다. 래스터화 전 논리 픽셀 단위로 유지한다.

## 버튼의 위치

유한한 [본문](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/scaffold.dart#L1139)에 [양식 전체](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L35)를 넣는다. 여기서는 본문 너비와 [미디어 너비](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L39)가 모두 `W`다. `H`는 스캐폴드가 인셋을 처리한 뒤 사용 가능한 높이다. `T`는 [헤더 안전 영역](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L124)이 추가한 위쪽 공간이다. 가로 인셋 영, 전체 너비의 열, 추가 상속 여백 없음을 가정한다. 조건이 바뀌면 다시 계산한다.

| 항목 | 산출 근거 |
| --- | --- |
| `X` · `V` | 가로·세로 화면 여백은 `600 < W < 840`일 때만 [100과 64](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L62)다. 경계 포함 그 밖에는 [20과 24](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L11)다. [제출 위쪽](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L54)은 24로 고정된다. |
| `T + V + 64 + 24` | [헤더](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L39)는 [검색창](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L33)과 [높이 40 컨트롤](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/home_button.dart#L21)을 한 행에 둔다. 더 높은 쪽을 쓴다. |
| `140 + 88 + 88` | [대륙](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L30)은 로딩과 실패 중에도 고정 높이다. [날짜](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L39)와 [인원](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L32)은 각각 `24 + 64`다. |
| `24 + 52 + V` | [자식](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L61)이 높이 52를 요청한다. 버튼 세로 여백이 영이면 [최소 높이 40](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L89)과 [최소 적중 프레임 48](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/constants.dart#L27)보다 크다. [외형 제약](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L479), [바깥 프레임](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L702), [적중 동작](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L742)을 따로 확인한다. |
| `F = T + 480 + 2V` | 고정 높이 합이다. [남는 공간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1250)은 `max(0, H − F)`, [넘침](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1329)은 `max(0, F − H)`다. 버튼이 보여도 넘침이 양수면 전체가 맞지 않는다. |
| `(X, Y, B, 52)` | 본문 기준 제출 프레임이다. [너비 채움](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L873)으로 `B = W − 2X`다. 위쪽 `Y = max(H, F) − V − 52`다. 픽셀 반올림 전에 [열](https://api.flutter.dev/flutter/widgets/Column-class.html)과 [제약 규칙](https://docs.flutter.dev/ui/layout/constraints)을 적용한다. |

| W | H | T | X | V | B | F | 남는 공간 | 넘침 | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 390 | 844 | 0 | 20 | 24 | 350 | 528 | 316 | 0 | 768 |
| 390 | 844 | 47 | 20 | 24 | 350 | 575 | 269 | 0 | 768 |
| 600 | 844 | 0 | 20 | 24 | 560 | 528 | 316 | 0 | 768 |
| 601 | 844 | 0 | 100 | 64 | 401 | 608 | 236 | 0 | 728 |
| 839 | 844 | 0 | 100 | 64 | 639 | 608 | 236 | 0 | 728 |
| 840 | 844 | 0 | 20 | 24 | 800 | 528 | 316 | 0 | 768 |
| 1200 | 800 | 0 | 20 | 24 | 1160 | 528 | 272 | 0 | 724 |
| 390 | 529 | 0 | 20 | 24 | 350 | 528 | 1 | 0 | 453 |
| 390 | 528 | 0 | 20 | 24 | 350 | 528 | 0 | 0 | 452 |
| 390 | 527 | 0 | 20 | 24 | 350 | 528 | 0 | 1 | 452 |
| 390 | 480 | 0 | 20 | 24 | 350 | 528 | 0 | 48 | 452 |
| 601 | 608 | 0 | 100 | 64 | 401 | 608 | 0 | 0 | 492 |
| 601 | 607 | 0 | 100 | 64 | 401 | 608 | 0 | 1 | 492 |

## 글자 배율에 따라 바뀌는 가용 너비

[Compass](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L27)는 `labelLarge`를 크기 18, 굵기 400으로 둔다. [병합](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L618)과 [지역별 기하](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L1867)를 확인한다. 기본 [버튼](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L103)은 [생성된 여백](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L84)을 쓴다. 이 [Material 3 기본값](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L492)에서 `s = textScaler.scale(18)`, `r = s / 14`로 둔다. [한쪽 여백](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L492)은 비율 1, 2, 3에서 각각 24, 12, 6으로 [보간](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L306)되며 범위 밖은 고정된다. [표준 밀도](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3376)에서 세로 여백은 영이다.

| `s` | `r` | 한쪽 여백 | `B = 350` 내부 폭 |
| --- | --- | --- | --- |
| 12 | 6/7 | 24 | 302 |
| 14 | 1 | 24 | 302 |
| 18 | 9/7 | 144/7 | 2162/7 |
| 27 | 27/14 | 90/7 | 2270/7 |
| 28 | 2 | 12 | 326 |
| 36 | 18/7 | 60/7 | 2330/7 |
| 42 | 3 | 6 | 338 |
| 54 | 27/7 | 6 | 338 |

각 행은 한 글자 크기에서 배율 함수가 낸 값이다. 그대로 표시할 때 한쪽 여백은 `144/7`로 약 20.57이다. [텍스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L753)는 실제 배율 함수를 따로 참조한다. 원래 함수, 14와 18에서의 출력, 상속한 글꼴 메트릭, 줄 상자·기준선·잘림을 기록한다. 높이 52인 슬롯만으로 글리프가 들어가는지 알 수 없다. DPR을 1에서 2로 바꿀 때 앱 크기는 고정한다.

## 정지 상태와 입력 중의 색

[시스템 테마 선택](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L34)은 [밝기](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/app.dart#L1027)를 따른다. 전환 끝점에서 [밝은 색상표](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/colors.dart#L19)와 [어두운 색상표](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/colors.dart#L31)를 구분한다. 한 상태에서 위젯 스타일·상속한 버튼 스타일·기본값의 [해석 결과](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L388) 중 처음 널이 아닌 값을 쓴다. 여기는 별도 버튼 재정의가 없다. [전경색](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L607)이 [상속 텍스트 스타일](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/material.dart#L471)의 레이블 색을 교체한다.

| 상태 | `RRGGBBAA` | 밝게 | 어둡게 |
| --- | --- | --- | --- |
| [`enabled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L31) | `primary` / `onPrimary` | `101010ff` / `fff7faff` | `fff7faff` / `101010ff` |
| [`disabled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L28) | `onSurface` × 0.12 / [0.38](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L38) | `1010101f` / `10101061` | `ffffff1f` / `ffffff61` |
| [`pressed`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L46) | `onPrimary` × 0.10 | `fff7fa1a` | `1010101a` |
| [`hovered`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L49) | `onPrimary` × 0.08 | `fff7fa14` | `10101014` |
| [`focused`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L52) | `onPrimary` × 0.10 | `fff7fa1a` | `1010101a` |

첫 두 행은 배경과 전경이다. 나머지는 해석 순서대로 오버레이만 표시한다. [불투명도](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L345)는 알파 바이트를 반올림한다. 합성 전 값과 픽셀을 구분한다. [높이 효과](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L66)는 비활성 다음 누름 순으로 0, 그다음 호버 1, 나머지 0이다. [모양](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L121)은 스타디움이다. 입력값으로 일시적인 잉크 픽셀을 예측할 수 없다. [테마 보간](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/app.dart#L1085), [잉크 팩터리](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L508), 상태, 클립과 시각을 기록한다.
