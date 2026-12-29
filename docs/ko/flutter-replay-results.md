[English](../en/flutter-replay-results.md) | [简体中文](../zh-CN/flutter-replay-results.md) | 한국어

# Flutter · Compass · 레코드, 그려진 행과 선택

[첫 재현](flutter-screen-replay.md) · [순서](flutter-replay-order.md) · [동작](flutter-replay-actions.md) · [배치](flutter-replay-geometry.md) · [소스 저장](flutter-replay-saves.md) · [검증](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

먼저 목적지로 [목적지](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json)와 [활동](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json)을 연결한다. 원본 배열 위치를 유지하고 [지역 이름](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L16)을 정확히 맞춘다. [필터](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/view_models/results_viewmodel.dart#L70)는 순서를 유지하고 `Australia`와 `Oceania`를 구분한다. [로컬 활동 읽기](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/activity/activity_repository_local.dart#L19) 뒤에 [낮과 저녁 분리](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L70)가 온다. 아래 건수는 읽기 성공을 전제로 고정 데이터에서 직접 다시 계산했다.

| 지역 | 카드 | 처음 | 마지막 | 행 | 활동 | 낮 | 저녁 | 지역 내 고유 참조 | 저녁 없음 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Europe | 39 | D002 | D131 | 20 | 778 | 659 | 119 | 762 | 1 |
| Asia | 29 | D005 | D132 | 15 | 574 | 474 | 100 | 570 | 0 |
| South America | 12 | D003 | D106 | 6 | 238 | 202 | 36 | 230 | 0 |
| Africa | 11 | D017 | D137 | 6 | 219 | 191 | 28 | 210 | 0 |
| North America | 36 | D001 | D136 | 18 | 714 | 604 | 110 | 674 | 0 |
| Oceania | 8 | D016 | D122 | 4 | 160 | 135 | 25 | 159 | 0 |
| Australia | 2 | D042 | D133 | 1 | 40 | 35 | 5 | 40 | 0 |

[`continents`](../evidence/flutter/3.50.4/replay/continents.tsv) · [`destinations`](../evidence/flutter/3.50.4/replay/destinations.tsv) · [`repeated`](../evidence/flutter/3.50.4/replay/repeated.tsv)

목적지 137건의 참조는 고유하다. 활동 2,723건은 `any` 1,424건, `morning` 569건, `afternoon` 307건, `evening` 242건, `night` 181건이다. 낮 그룹 2,300건과 저녁 그룹 423건을 예상한다. 전체 활동 참조는 고유 2,578개다. 목적지와 참조를 함께 묶으면 키 2,721개다. 출현을 모두 유지한다.

## 반복 값의 서로 다른 영향

| 출처와 그룹 | 위치로 선택 | 비교 |
| --- | --- | --- |
| <a id="k02"></a> [`K02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L242) | `D002`의 `A0021`과 `D043`의 `A0854`가 `scenic-boat-tour`를 공유한다. | 목적지 필터가 나눈다. [카드 선택](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/view_models/results_viewmodel.dart#L105) 시 초기화를 본다. 여행 사이에 선택이 넘어가면 안 된다. |
| <a id="k34"></a> [`K34`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L3842) | `D017` · `botswana` · 낮 2와 11 · `A0321`과 [`A0332`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L3974). | 앞 행을 켜고 뒤 행까지 스크롤해 다시 끈다. 지연 재생성 전후의 각 출현을 비교한다. |
| <a id="k69"></a> [`K69`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L21146) | `D089` · `okavango-delta` · 낮 12와 16 · `A1763`과 [`A1768`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L21206). | 이 참조만 선택해 확인한다. 선택 참조 1개와 같은 목적지 일치 행 2개를 예상한다. 예약 항목 두 곳을 따로 본다. |

[`D017`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json#L146)과 [`D089`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json#L794)는 `Africa`에서 모두 `Okavango Delta`로 보인다. 이름만 보고 고르면 다른 중복 사례를 시험할 수 있다. 반복 그룹은 94개로 239건을 포함한다. 마지막 2개 사례만 목적지 안에서 반복되는 쌍이다. [키가 있는 항목](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L41)은 각각 별도의 여백 안에 있고 [체크박스 키](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L61)도 각 행 안에 있다. 키 재사용만으로 형제 키 오류를 확정하지 않는다. 판본, 목적지, 구간, 소스 위치와 순번으로 레코드를 찾고 인스턴스, 키, 프레임을 연결한다. 선택은 [집합](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L112)으로 관리한다. 일치하는 두 [행 표시](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L43)는 같은 값을 읽는다. [예약 필터](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66)는 일치 행 전체를 소스 순서대로 유지한다.

## 화면 사이 상태

| 출처 | 조건 | 예상 차이 |
| --- | --- | --- |
| <a id="rb01"></a> [`RB01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json#L1055) | `D118` · `slovenia` · 저녁 없음. | [빈 제목](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_title.dart#L28)을 예상한다. [여백 목록](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L28)은 선언에 남는다. 0행에서도 [슬리버 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_padding.dart#L174)로 끝 여백 24 + 24를 잰다. |
| <a id="rb02"></a> [`RB02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L53) | 유효한 날짜와 목적지에 일치하지 않는 이전 참조 하나를 주입한다. | 비어 있지 않아도 [필터](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66) 뒤 0이 될 수 있다. 실제 예약 본문을 본다. 목적지 누락과 미등록 목적지는 [조회](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L101) 경로가 다르다. |
| <a id="rb03"></a> [`RB03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/booking/booking_repository_local.dart#L45) | 새로 순차 로드한 뒤 정확히 한 번 생성에 성공한다. | 초기값은 `D001`과 첫 활동 4건, ID 0이다. [저장 복사본](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/booking/booking_repository_local.dart#L28)은 1을 받는다. [반환 객체](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L94)는 [ID](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/booking/booking.dart#L18)가 없을 수 있다. 별도 요약 읽기를 남긴다. |
| <a id="rb04"></a> [`RB04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L51) | 로드 중, 생성 성공, 생성 실패, 조회 실패 때 `share-button` 가능 여부를 본다. | 예약 존재 여부를 따른다. 본문 오류는 [생성 재시도](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L76)와 [닫고 홈 이동](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L86)이 다르다. 공유 전 멈춘다. |
