[English](../en/flutter-replay-geometry.md) | [简体中文](../zh-CN/flutter-replay-geometry.md) | 한국어

# Flutter · Compass · 다음 입력 대상 찾기

[첫 재현](flutter-screen-replay.md) · [순서](flutter-replay-order.md) · [동작](flutter-replay-actions.md) · [데이터](flutter-replay-results.md) · [소스 저장](flutter-replay-saves.md) · [검증](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

모든 수치는 래스터화 전 계산한 조건부 논리 픽셀이다. [폼 계산](flutter-search-layout.md)에 미디어와 본문의 같은 폭 `W`, 가용 본문 높이 `H`, 상단 안전 공간 `T`, 나머지 인셋 0과 LTR을 쓴다. 전환마다 실제 제약과 오프셋을 다시 잰다. [`FR03–19`](flutter-replay-order.md#fr03)에서 채집한다.

## 폼과 머리글

[화면 여백](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L38)에서 가로 `X`와 세로 `V`를 얻는다. [본문](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L36) 안쪽 폭은 `B = W − 2X`다. 머리글 끝 `Z = T + V + 64 + 24`에서 가로 목록이나 정지한 [완료 결과 격자](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L87)가 시작한다. [최소 높이](flutter-search-layout.md) `F = T + 480 + 2V`에서 `H > F`이면 빈 공간이 남는다. 표에서 초과분 `max(0, F − H)`과 제출 상단 예상치 `Y`를 따로 본다.

| ID | W | H | T | X | V | B | Z | F | 초과 | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | 390 | 844 | 0 | 20 | 24 | 350 | 112 | 528 | 0 | 768 |
| L02 | 1440 | 920 | 0 | 20 | 24 | 1400 | 112 | 528 | 0 | 844 |
| L03 | 600 | 844 | 0 | 20 | 24 | 560 | 112 | 528 | 0 | 768 |
| L04 | 601 | 844 | 0 | 100 | 64 | 401 | 152 | 608 | 0 | 728 |
| L05 | 839 | 844 | 0 | 100 | 64 | 639 | 152 | 608 | 0 | 728 |
| L06 | 840 | 844 | 0 | 20 | 24 | 800 | 112 | 528 | 0 | 768 |
| L07 | 390 | 844 | 47 | 20 | 24 | 350 | 159 | 575 | 0 | 768 |
| L08 | 390 | 528 | 0 | 20 | 24 | 350 | 112 | 528 | 0 | 452 |
| L09 | 390 | 527 | 0 | 20 | 24 | 350 | 112 | 528 | 1 | 452 |
| L10 | 601 | 608 | 0 | 100 | 64 | 401 | 152 | 608 | 0 | 492 |
| L11 | 601 | 607 | 0 | 100 | 64 | 401 | 152 | 608 | 1 | 492 |
| L12 | 390 | 574 | 47 | 20 | 24 | 350 | 159 | 575 | 1 | 499 |

[`bounds`](../evidence/flutter/3.50.4/replay/bounds.tsv)

[날짜](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L25)와 [인원](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L27)은 `Z + 164`와 `Z + 252`에서 시작한다. [가로 목록](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L51)은 초기 오프셋 0에서 폭 140인 항목 `i`를 `X + 148i`에 둔다. `L01`에서 처음 둘은 온전하다. 세 번째는 316에서 시작해 뷰포트와 74만큼 겹친다. 실제 뷰포트 잘림과 덮는 층을 본다. 가로 목록 여백이 오른쪽 끝을 계속 가리지는 않는다.

[검색 영역](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L28)은 간격 10과 폭 40인 [홈 컨트롤](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/home_button.dart#L20)과 한 행이다. 폼과 완료 결과 바깥 폭은 `B − 50`이고 [진행 또는 오류 분기](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L59)는 `W − 50`이다. 글자를 재기 전에 [내부 여백과 테두리](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L35)를 다시 뺀다. 안내 아이콘과 전체 검색 문구를 따로 본다. 고정 높이 64 안에서 줄바꿈에 따른 글자 영역과 적중 범위를 확인한다.

## 스크롤과 잘림

[격자](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L150)는 2열이다. 가로 간격 `g = 8`, 세로 간격 8인 이 조건의 [타일 크기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L392)는 `w = (B − g) / 2`와 `h = 222w / 182`다. [항목](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L158) `i`의 열은 `c = i mod 2`, 행은 `r = floor(i / 2)`다. [위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L247)는 `x = X + c(w + g)`와 `y = Z + r(h + 8) − offset`이다. 머리글도 같이 움직인다. 데이터가 있으면 `n = ceil(items / 2)`와 [격자 길이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L257) `E = n(h + 8) − 8`을 쓴다. 이론상 끝 오프셋은 `max(0, Z + E − H)`다. 호스트의 초기 추정과 실제 끝을 구별한다.

| ID | 지역 | w | h | 끝 오프셋 | 전체 | 일부 | 마지막 교차 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | Europe | 171 | 208.582418 | 3591.648352 | 6 | 2 | D029 |
| L01 | Australia | 171 | 208.582418 | 0 | 2 | 0 | D133 |
| L02 | Europe | 696 | 848.967033 | 16323.340659 | 0 | 2 | D009 |
| L02 | Australia | 696 | 848.967033 | 40.967033 | 0 | 2 | D133 |
| L04 | Europe | 196.5 | 239.686813 | 4253.736264 | 4 | 2 | D024 |
| L04 | Australia | 196.5 | 239.686813 | 0 | 2 | 0 | D133 |

[`grid`](../evidence/flutter/3.50.4/replay/grid.tsv)

정지 시 `y < H`이고 `y + h > 0`이면 교차, 사각형이 모두 들어오면 전체다. 경계에 닿기만 하면 면적은 없다. 경계 양쪽과 홀수 마지막 행을 본다. 그려진 부분, 지연 캐시, 접근성, 포인터 적중을 구분한다. `L02` 유럽 첫 행은 뷰포트 아래로 이어진다. 잘린 뒤 보이는 안쪽을 겨냥하고 적중을 검증한다. 밖에 있는 문구나 캐시된 자손만으로 노출을 증명할 수 없다.

## 그리기, 선택과 터치

| ID | 표면 | 확인 |
| --- | --- | --- |
| <a id="rg01"></a> [`RG01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L21) | [이미지](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L26), 반경 10, 높이에 맞춤. | 바이트 없음, 통제한 디코드 실패, 바이트 있음은 따로 본다. 맞춤, 정렬, 전경, 잉크, 잘림과 오류 기호를 기록한다. 이미지와 글자를 덮는 [탭 층](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L54)을 확인한다. |
| <a id="rg02"></a> [`RG02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L32) | 카드 내용. | 양옆과 아래 12를 두고 제목, 간격 6, 두 간격이 4인 [태그 줄바꿈](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L42)을 잰다. 글자 잘림과 탭 가능성을 구분한다. 탭이 성공해도 픽셀이 빠질 수 있다. |
| <a id="rg03"></a> [`RG03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L26) | 활동 행. | `B` 안에서 높이 80, 썸네일 80, 간격 각각 20, 선택 영역 24다. 글자 폭은 `B − 144`다. 시간 문구와 [2줄 및 말줄임](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L52)을 확인한다. [행 사이](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L39)에 20을 두고 마지막 뒤에는 두지 않는다. 제목과 여백은 따로 잰다. |
| <a id="rg04"></a> [`RG04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L21) | 직접 그린 선택 표시. | 선언한 24 × 24 칸은 `W − X − 24`에서 시작한다. 중앙, 경계 바로 안팎을 본다. 잉크 반경 24와 [기호 크기](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L41) 14를 구분한다. 적중 영역, [전환](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L44), 역할, 이름, 선택 상태, 포커스, 키보드, 접근성 동작을 각각 잰다. |
| <a id="rg05"></a> [`RG05`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L155) | 스크롤 밖의 확인 행. | 왼쪽 여백은 `X`, 오른쪽 여백은 `V`다. `L01`은 20과 24, `L04`는 100과 64다. 예상 오른쪽 경계 `W − V`는 행이 들어가는 경우다. 하단 안전 영역과 높이 효과를 따로 본다. 글자 확대와 RTL로 반복한다. |
