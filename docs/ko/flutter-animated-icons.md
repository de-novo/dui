[English](../en/flutter-animated-icons.md) | [简体中文](../zh-CN/flutter-animated-icons.md) | 한국어

# Flutter 애니메이션 아이콘 경로

[아이콘 대조](flutter-icons.md) · [모션](flutter-motion.md) · [시나리오](flutter-resource-scenarios.md)

끝점 28개 중 4개에 경로 명령 누락이 있다. 별개로 이름 4개는 RTL 처리에 차이가 있다. 끝점이 일치해도 중간 프레임에는 독립 근거가 필요하다. 소스와 표를 대조한 결과이며 이번 조사에서 아이콘을 렌더링하지 않았다.

## 프레임 목록


[`AnimatedIcon` 계약](https://api.flutter.dev/flutter/material/AnimatedIcon-class.html)과 [고정 데이터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons_data.dart#L27), [dui 끝점](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json)을 비교한다. 분석기로 상수 14개를 모두 평가하니 두 [라이브러리 집합](flutter-icons.md)에서 크기, 경로, 불투명도, 좌표 표본이 같았다. 경로 72개에 명령 504개, 오프셋 쌍 28,802개와 불투명도 표본 1,772개가 있다. 아래 경로별 표본 수는 등간격 입력에 관한 값이다. 프레임 속도나 지속 시간을 정하지 않는다.

| `AnimatedIcons` | 폭 × 높이 | 경로 | 경로별 표본 | 0에서 표시 | 1에서 표시 | `matchTextDirection` |
| --- | --- | --- | --- | --- | --- | --- |
| [`add_event`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/add_event.g.dart#L9) | 48 × 48 | 5 | 22 | 2 | 1 | `false` |
| [`arrow_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/arrow_menu.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `true` |
| [`close_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/close_menu.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `false` |
| [`ellipsis_search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/ellipsis_search.g.dart#L9) | 96 × 96 | 5 | 49 | 3 | 2 | `false` |
| [`event_add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/event_add.g.dart#L9) | 48 × 48 | 5 | 22 | 1 | 2 | `false` |
| [`home_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/home_menu.g.dart#L9) | 48 × 48 | 5 | 21 | 4 | 5 | `false` |
| [`list_view`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/list_view.g.dart#L9) | 48 × 48 | 12 | 20 | 6 | 6 | `true` |
| [`menu_arrow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_arrow.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `true` |
| [`menu_close`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_close.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `false` |
| [`menu_home`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_home.g.dart#L9) | 48 × 48 | 5 | 21 | 5 | 4 | `false` |
| [`pause_play`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/pause_play.g.dart#L9) | 48 × 48 | 3 | 16 | 2 | 3 | `false` |
| [`play_pause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/play_pause.g.dart#L9) | 48 × 48 | 3 | 16 | 3 | 2 | `false` |
| [`search_ellipsis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/search_ellipsis.g.dart#L9) | 96 × 96 | 5 | 49 | 2 | 3 | `false` |
| [`view_list`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/view_list.g.dart#L9) | 48 × 48 | 12 | 22 | 6 | 6 | `true` |

## 빠진 하위 경로 명령


각 끝점에서 불투명도가 0이 아닌 경로를 남긴다. 여기서 끝점 불투명도는 모두 0 또는 1이다. 표시 경로 92개를 순서대로 비교한다. SDK의 표시 경로 명령은 624개, 표는 618개다. [SVG 문법](https://www.w3.org/TR/SVG2/paths.html#PathDataBNF)에 따르면 닫기 뒤에는 다른 명령이나 끝이 와야 한다. 해당 위치에서 SDK는 `Z` 다음 `M`으로 하위 경로를 시작한다. 표는 `Z` 바로 뒤에 숫자가 온다.

| SDK의 첫 누락 대상 이동 | 진행도 | 표 행 | 누락 `M` |
| --- | --- | --- | --- |
| [`add_event`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/add_event.g.dart#L357) | 1 | [92](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L92) | 2 |
| [`ellipsis_search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/ellipsis_search.g.dart#L1045) | 1 | [171](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L171) | 1 |
| [`event_add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/event_add.g.dart#L357) | 0 | [185](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L185) | 2 |
| [`search_ellipsis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/search_ellipsis.g.dart#L1045) | 0 | [432](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L432) | 1 |

명령과 숫자를 독립 대조한다. 빠진 이동 6개를 감안하면 나머지 연산은 모두 정렬되며 숫자 필드 2,764개는 [소수 셋째 자리 반올림](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L187)을 고려할 때 원본 단위 0.000501 이내로 일치한다. 좌표 없는 닫기 다음 이동이 오는 [명령 묶음](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L195)을 살핀다. [렌더러](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol.rs#L248)는 경로를 SVG에 넣고 [파싱한다](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/vector_image.rs#L126). 거부, 일부 잘림, 안쪽 윤곽 소실을 따로 검사한다. 파싱 성공만으로 전체 윤곽을 검증할 수 없다.

## 진행도와 방향


- [페인팅](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L153)은 진행도를 `[0,1]`로 제한한다. [보간기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L291)는 `progress × (count − 1)`의 인접 표본을 쓴다. 0부터 세어 0.5일 때 표본 21개면 10번, 22개면 10번과 11번의 중간을 대조한다. 제어점과 불투명도를 함께 확인한다. [검증 리더](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L55)는 0 또는 1만 선택하고 [누락 진행도를 0으로 본다](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L99). 별도 근거가 없으면 누락은 미상으로 남긴다.
- SDK [방향 조건](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L121)은 `arrow_menu`, `list_view`, `menu_arrow`, `view_list`의 RTL에서 [회전과 평행 이동](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L156)을 적용한다. 한 변 48인 정사각형에서 `(6, 10)`은 `(42, 38)`이 된다. [검증 스타일](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/content-actions.mjs#L142)은 `contentMirroring`을 보낸다. [심볼 조정](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/symbol_image.rs#L66)만 보면 [RTL](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/image_content.rs#L125)에서 [좌우 반전](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/image_content.rs#L214)해 `(42, 10)`이 된다. 점의 수학적 비교다. 같은 프레임에서 비대칭 부분을 대조한 뒤 가시적 차이를 판단한다.
