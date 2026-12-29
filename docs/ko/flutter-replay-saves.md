[English](../en/flutter-replay-saves.md) | [简体中文](../zh-CN/flutter-replay-saves.md) | 한국어

# Flutter · Compass · 테마, 글자 크기와 소스 저장

[첫 재현](flutter-screen-replay.md) · [순서](flutter-replay-order.md) · [동작](flutter-replay-actions.md) · [데이터](flutter-replay-results.md) · [배치](flutter-replay-geometry.md) · [검증](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

아래 변경은 모두 제안이다. 조사한 원본의 열 간격은 8이다. 저장, 재시작, 갱신, 프레임 실행은 없었다. 변화를 세 원인으로 나눈다. [폼 제출](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L135)은 앱 데이터를 바꾼다. 시스템 설정은 실행 중인 앱의 입력을 바꾼다. 소스 저장은 새 코드 판본 후보를 만든다. 서로를 근거로 추정하지 않는다.

## 동작의 연결 유지

| ID | 변경 | 비교 조건 |
| --- | --- | --- |
| <a id="re01"></a> [`RE01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L36) | `FR10`과 `FR11` 각각에서 기본 배율로 밝게 → 어둡게 → 밝게. | [밝은 테마](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L43)와 [어두운 테마](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L56), 상속 재정의, [상태별 실제 색](flutter-search-layout.md), 비활성 대비와 포커스 덮개를 본다. 인원과 동작 가능 여부를 유지한다. 첫 변화, 전환, 정착 프레임을 나눈다. |
| <a id="re02"></a> [`RE02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L27) | `FR11` · 밝은 테마에서 18에 대한 배율 함수 출력을 18 → 28 → 36 → 42 → 18로 바꾼다. | [참조 계산](flutter-search-layout.md)의 한쪽 여백 `144/7`, 12, `60/7`, 6, `144/7`을 비교한다. 전체 배율 함수와 14, 18에서의 출력을 기록한다. 높이 52 안의 글리프, 기준선, 줄바꿈, 적중 영역, 포커스, 접근성, 다음 가능한 동작을 본다. |
| <a id="re03"></a> [`RE03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L42) | `FR16` · 태그 묶음 전체가 보이게 스크롤한 뒤 밝기만 바꾼다. 밝기를 고정하고 큰 글자로 반복한다. | [테마 확장](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/tag_chip.dart#L39), 칩 채움과 줄바꿈, 이미지 결과별 글자를 본다. 목적지 식별자를 유지하고 스크롤 변화를 남긴다. 같은 논리 카드에서 `FR17`을 반복한다. |
| <a id="re04"></a> [`RE04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L31) | `FR19` · 선택 행 하나를 유지하고 어두운 테마에서 글자를 키운다. 별도로 논리 영역을 고정하고 DPR을 1에서 2로 바꾼다. | 체크 그림, [수와 확인](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L164), 보이는 동작, 줄 잘림을 본다. 논리 좌표에 배율을 두 번 곱하지 않는다. 복원 뒤 같은 경로를 처음부터 재현해 비교한다. |

## 저장, 이전 결과 배제와 복구

[`FR16`](flutter-replay-order.md#fr16) 유럽, 오프셋 0에서 다시 시작한다. [가로 간격](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L153)만 바꾼다. 다른 입력과 [배치 규칙](flutter-replay-geometry.md)을 유지한다. 바이트가 이전과 같아도 요청 세대를 새로 준다.

| ID | 입력 | 필요 근거 |
| --- | --- | --- |
| <a id="r0"></a> `R0` | 고정 소스를 연다. | 첫 모델 성공, 선택 경로, 두 뷰어 프레임을 요구한다. 기준 화면과 다음 동작을 따로 남긴다. |
| <a id="r1"></a> `R1` | 간격 12를 저장하고 완료를 지연한다. | 수락과 대기 상태를 기록한다. 대조용으로 지연 없이도 한 번 진행한다. |
| <a id="r2"></a> `R2` | 간격 16 저장을 먼저 끝낸 뒤 이전 작업을 풀어 준다. | 모델 확정, 뷰어 선택, 보이는 프레임에서 최신 결과를 확인한다. 이전 모델과 이전 그리기 완료를 따로 지연시킨다. 최신 결과가 유지되어야 한다. 카드 입력을 다시 본다. |
| <a id="r3"></a> `R3` | 향후 폐기 가능한 사례에서 같은 위치에 잘못된 식을 넣는다. | 진단과 실패 판본이 보여야 한다. 남겨 둔 `R2`에는 자체 판본과 이전 결과임을 표시한다. 이전 프레임이 없으면 미해결 상태를 보인다. 새 동작을 실패 판본에 귀속하지 않는다. |
| <a id="r4"></a> `R4` | 간격 8을 복원한다. 새 프로세스와 빈 앱 저장소로 반복한다. | 복구를 수락한 뒤에만 이전 실패를 지운다. 같은 입력을 재현한 뒤 `R0`와 비교한다. 경로, 뷰포트, 글꼴, 자산과 시간의 출처를 유지한다. 의도된 초기화를 명시한다. |

| ID | 간격 | 두 번째 x | 폭 | 높이 | 최대 오프셋 |
| --- | --- | --- | --- | --- | --- |
| L01 | 8 | 199 | 171 | 208.582418 | 3591.648352 |
| L01 | 12 | 201 | 169 | 206.142857 | 3542.857143 |
| L01 | 16 | 203 | 167 | 203.703297 | 3494.065934 |
| L02 | 8 | 724 | 696 | 848.967033 | 16323.340659 |
| L02 | 12 | 726 | 694 | 846.527473 | 16274.549451 |
| L02 | 16 | 728 | 692 | 844.087912 | 16225.758242 |

[`grid`](../evidence/flutter/3.50.4/replay/grid.tsv)

[지원 개발 실행기](https://docs.flutter.dev/tools/hot-reload)에서는 [리로드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L176), [재조립](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L1323), [재시작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L191), 새 프로세스 시작을 구분한다. 리로드는 보통 상태를 유지하며 `main`이나 `initState`를 다시 호출하지 않고 재구성한다. 기존 정적 초기값은 남을 수 있다. [테마 초기화](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L43) 변경과 빌드 본문 상수 변경을 나눠 본다. 거부된 리로드, 재시작 필요, 상태 유지, 프로세스 교체를 각각 기록한다. [위젯 테스트 호스트](flutter-host.md)의 자동 리로드를 가정하지 않는다.

자산 하나 누락, 글꼴 변경, 뷰포트 변경, 해제한 리스너에 늦게 도착한 이벤트를 하나씩 바꿔 반복한다. 새 코드 세대, 앱 명령 완료, 뷰어 그리기 완료의 일정은 서로 다르다. 식별자로 명시적으로 연결한다. 아카이브 갱신은 결과 저장까지만 보인다. 보이는 프레임은 [독립 확인](flutter-replay-evidence.md)을 거친다.
