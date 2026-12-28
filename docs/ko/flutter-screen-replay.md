[English](../en/flutter-screen-replay.md) | [简体中文](../zh-CN/flutter-screen-replay.md) | 한국어

# Flutter · Compass · 첫 화면부터 다음 동작까지

[순서](flutter-replay-order.md) · [동작](flutter-replay-actions.md) · [데이터](flutter-replay-results.md) · [배치](flutter-replay-geometry.md) · [소스 저장](flutter-replay-saves.md) · [검증](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

**첫 질문** · 유럽과 두 날짜를 고른 뒤 인원 하나를 더하면 같은 제출 버튼이 활성화되고, 제출한 뒤 올바른 결과 격자가 열리며 첫 가시 카드를 누를 수 있는가? [공식 사례](https://docs.flutter.dev/app-architecture/case-study)의 [실제 기본 진입점](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L17)에서 시작한다. [순서대로](flutter-replay-order.md) 첫 예약을 만들고 돌아온다. [선택 경로의 짧은 시나리오](flutter-search-scenarios.md)는 부분 비교에 쓴다.

**상태** · 정적 분석과 다시 계산한 예상값까지다. 앱 프레임, 상호작용 결과, 이 프로젝트의 변환, 호스트 허용, 시간 측정, 독립 대조는 모두 `unverified`다. 프로젝트 빌드나 실행, 기기 사용, 렌더러 실행, 배포, 출시는 없었다. 이 사례는 별도 지원 지위를 갖지 않고 시연 수도 차지하지 않는다.

## 첫 대조

| 지점 | 경로 성공 시 예상 | 반례 |
| --- | --- | --- |
| [`FR01–05`](flutter-replay-order.md#fr01) | 로컬 제공자, 인증된 홈, 빈 일정, 비활성 검색. | 저장된 경로, 다른 진입점, 대체 데이터, 활성 콜백이면 조건이 다르다. |
| [`FR06–11`](flutter-replay-order.md#fr06) | 날짜가 있을 때 0 → 1로 활성 여부가 바뀐다. `L01`은 전후 프레임 `(20, 768, 350, 52)`를 예상한다. | 요소 교체, 문구 이동, 이전 접근성 동작 잔류를 각각 확인한다. [입력 대조](flutter-replay-actions.md)를 본다. |
| [`FR12–17`](flutter-replay-order.md#fr12) | 제출 수락 한 번, 목적지 39건, 첫 카드 `D002`다. `L01`은 전체 6개, 일부 2개를 예상한다. | [가시 항목 차이](flutter-replay-geometry.md), 덮개가 가로챈 입력, 잘못된 다음 화면은 해당 부분의 실패다. |
| [`FR18–23`](flutter-replay-order.md#fr18) | `A0021` 전환, 한 번 확인, 생성 점검, 홈 이동, 저장 예약 조회. | [반복 참조](flutter-replay-results.md), 이전 요약과 부모 추가 쓰기를 이동 성공과 구분한다. |
| [`RE01–04` · `R0–4`](flutter-replay-saves.md) | 해당 시 상태를 유지한다. 변경 뒤 두 앱 크기와 두 뷰어를 확인한다. | 독립 [모듈 근거](flutter-replay-evidence.md)를 요구한다. 최신 아카이브와 이전 가시 프레임이 공존할 수 있다. |

## 재현할 입력

1. [개발 진입](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_development.dart#L18), [통합 테스트](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L57), 별도 호스트 위젯을 세 진입으로 구분한다. 기본 진입 경로는 첫 경우만 쓴다. 실제 [명세](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L9), 앱 잠금 파일, 생성 부분, 대상, 빌드 모드, 글꼴과 플러그인 등록을 확인한다. 조사한 앱 루트에 추적된 잠금 파일은 없다. `go_router ^16.0.0`과 `material_ui: any`로는 해석된 판본을 고정할 수 없다. 상단 두 패키지 판본은 별도 비교 출처다.
2. 새 [로컬 제공자 트리](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99), 기본 경로, 복원값과 이전 저장 없음, 영어 LTR, 밝은 테마, 일반 대비, 표준 밀도, 굵게 재정의 없음, 전통 포커스, 고정 글꼴, 원래 배율과 Android 대상을 쓴다. 논리 픽셀 `390 × 844` 다음 `1440 × 920`, DPR 1, 인셋 없음이다. iOS 대상도 별도로 반복한다. [표면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1441)과 실제 본문은 각각 기록한다.
3. UTC 환경에서 앱 시각 `2026-06-15 12:00 UTC`를 제안한다. 달력과 스케줄러 입력은 별도로 고정한다. 현재 달의 [전체 날짜](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L79)와 실제 포인터 적중을 확인한다. 원본은 [빗나감 경고를 끄고](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L74) [첫 카드](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L108)와 [첫 체크](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L115)를 고른다. 문구 일치를 신뢰하기 전 소스 키, 슬롯, 부모, 마운트 인스턴스와 프레임을 대조한다.

4. 동작별로 유한 프레임 예산과 제한 시간을 둔다. 입력 전, 첫 반응, 관련 전환, 예상 조건을 만족한 안정 프레임을 남긴다. [안정 대기](https://api.flutter.dev/flutter/flutter_test/WidgetTester/pumpAndSettle.html)는 [예약 프레임](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L721)을 본다. 무기한 애니메이션은 계속 프레임을 예약할 수 있고 응답 대기 중에는 예약이 없을 수 있다. 앱 효과의 한도는 따로 둔다.
5. 네트워크를 차단한다. 알려진 [자산 입력](flutter-compass-assets.md)과 명시한 대체값만 쓴다. [호스트 허용](flutter-host.md)을 먼저 확인한다. 데스크톱 위젯 테스트는 선택한 진입을 조사할 수 있지만 표준 실행기는 루프백을 쓴다. 앱 시각, 플러그인, 난수, 메모리, 제한 시간, 기기 일치에는 독립 근거가 필요하다. 대상 APK, AAB, IPA만으로 위젯 관측이 성립하지 않는다.

## 고정 입력으로 다시 계산

| 표 | 행 | 읽는 기준 |
| --- | --- | --- |
| [`project`](../evidence/flutter/3.50.4/replay/project.tsv) | 161 | [앱](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) 기준 상대 경로다. 크기, Git 블롭 ID와 SHA-256으로 바이트를 확인한다. 라이브러리 111개, [테스트와 도우미](flutter-search-tests.md) 44개, 프로젝트 파일 2개, 로컬 자산 4개다. |
| [`continents`](../evidence/flutter/3.50.4/replay/continents.tsv) | 7 | 가로 목록 순서로 지역을 1부터 센다. 수, 양 끝, 격자 행, 활동과 저녁 없는 그룹을 담는다. |
| [`destinations`](../evidence/flutter/3.50.4/replay/destinations.tsv) | 137 | 소스 `D`와 `A` 순번은 1부터다. 필터 안 인덱스, 행과 열은 0부터다. 소스 행은 객체 시작점이다. 대시는 없음이다. |
| [`repeated`](../evidence/flutter/3.50.4/replay/repeated.tsv) | 239 | 반복 값을 첫 출현 순서로 묶는다. 전체, 목적지별, 구간별 수와 0부터 시작하는 구간 인덱스를 남긴다. |
| [`bounds`](../evidence/flutter/3.50.4/replay/bounds.tsv) | 12 | 행마다 한 조건이다. 예상 검색 외곽 폭, 활동 문구 폭, 체크 왼쪽과 확인 오른쪽을 포함한다. |
| [`grid`](../evidence/flutter/3.50.4/replay/grid.tsv) | 252 | 화면 조건 × 열 간격 × 지역이다. 행 간격은 8이다. 기준 8과 제안 12, 16을 쓴다. 끝 하단은 이론상 최대 오프셋 기준이고 가시 수는 오프셋 0 기준이다. 소수 6자리로 한 번만 반올림하며 동률은 짝수로 한다. |
