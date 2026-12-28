[English](../en/flutter-replay-evidence.md) | [简体中文](../zh-CN/flutter-replay-evidence.md) | 한국어

# Flutter · Compass · 판단에 필요한 근거

[첫 재현](flutter-screen-replay.md) · [순서](flutter-replay-order.md) · [동작](flutter-replay-actions.md) · [데이터](flutter-replay-results.md) · [배치](flutter-replay-geometry.md) · [소스 저장](flutter-replay-saves.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

이 사례에 제안한 대조는 모두 **Planned**다. [12개 모듈 책임](https://github.com/de-novo/dui/blob/9cbdf956112f51adc679b3f187e951453766772f/docs/en/modules.md)은 제품 하나에 적용한다. 별도 출시나 새 크레이트를 뜻하지 않는다. 제품, 소스 모델, 탐색 그래프, 어댑터 데이터와 아카이브 판독기 버전을 분리한다. 비교마다 모듈, 플랫폼, 사례, 판본, 명령, 결과, 공백, 다음 단계를 남긴다. 여기서 제품 명령은 실행하지 않았다.

## 첫 차이 찾기

| 모듈 | 시험 경계 | 오판을 드러낼 조건 |
| --- | --- | --- |
| 소스 분석 | 진입, [선언](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L66), 슬롯, 가능한 동작, 위치, 분기 조건과 빠진 타입. | 마운트되지 않은 분기와 동명 선언 두 곳을 남긴다. 실제 출현은 따로 확인한다. |
| 실행 런타임 | [공식 호스트](flutter-host.md), 실제 호출과 순서, 차단 입력, 자원 제한, 취소. | 자산과 쓰기를 따로 지연한다. 두 응답 전에 예약 프레임이 끝날 수 있다. |
| 플랫폼 어댑터 | 측정 단위, 명시 상태, 슬롯과 출처를 사실로 변환한다. 원본 위치, 관측 ID와 미해결 입력을 남긴다. | 동명 [행](flutter-replay-results.md)을 바꾸거나 근거 소스를 뺀다. 둘 다 변환 신뢰 전에 검출한다. |
| 공통 모델 | 버전 모델, [컨트롤](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/source_model/control.rs#L12), 부분, 슬롯 순서, 명시 변수와 출처. | [상태 집합](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/source_model/control.rs#L22)은 없으면 거짓이다. 모르는 상태는 따로 남긴다. 깨진 참조를 거부한다. |
| 상태 머신 | 입력 시도, 성공 전이와 효과의 순서를 남긴다. 화면이 같아도 이력이 다르면 경로를 유지한다. | `FR05`와 [`RA01`](flutter-replay-actions.md#ra01)을 비교하고 다른 저장소에서 반복한다. |
| 스타일 엔진 | [결정값](flutter-search-model.md), 우선순위, 테마, 대체값, 밀도, 애니메이션 단계와 단위를 비교한다. | 선택된 덮개만 바꾼다. 표현할 수 없는 승자는 해당 시 `unmodeledStyle`에 남긴다. 선언 원문을 그리지 않는다. |
| 레이아웃 엔진 | `dui-layout`에서 [슬롯 경계](flutter-replay-geometry.md), 글자 묶음, 기준선, 잘림, 적중 영역, 스크롤 위치를 본다. | 600과 601을 오간 뒤 새 계산과 최종 배치를 비교한다. 적중과 그리기를 나눠 본다. |
| 렌더러 | GPUI는 전달 좌표에 모델 내용만 그린다. 영역 픽셀과 [알려진 그리기 한계](flutter-paint-evidence.md)를 비교한다. | 글자 원점을 일부러 옮긴다. 중복 배치, 빠진 잉크, 미지원 잘림을 구체적 이유와 함께 드러낸다. |
| 뷰어 | 데스크톱과 WebAssembly가 각각 선택 경로, 활성 판본, 실제 프레임을 보인다. | 한 뷰어에서만 [`R1`](flutter-replay-saves.md#r1)을 지연한다. 양쪽의 최신 가시 영역을 비교한다. |
| 저장소 | 확정 아카이브를 원래 판독기와 호환되는 새 판독기로 다시 연다. | 형식 식별자를 바꾸거나 연결된 스냅샷을 손상시킨다. 마이그레이션, 명시 거절 또는 미해결 근거를 요구한다. |
| CLI / MCP | 두 인터페이스에서 앱, 선택 상태, 소스 링크, 버전 출력과 한계가 맞아야 한다. | 고정 [네이티브 아카이브](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui/src/native_map.rs#L268)는 셀이 비어 있을 수 있다. 명령 성공만으로 대조를 닫지 않는다. |
| 검증 | 독립 호스트 근거, 소스 계산, 실제 모델과 각 가시 프레임은 같은 입력을 쓴다. | 기준 하나를 빼거나 시간을 바꾸거나 서로 다른 판본을 짝짓는다. 오차 측정 전에 비교를 무효로 한다. |

## 전이를 꾸미지 않는 투영

[상태 머신](state-machine.md)으로 근거를 어떻게 투영할지 정한다. [동작 계획](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/action_replay.rs#L11)의 16단계 제한, [동작 종류](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/action_replay.rs#L24), [마크업 관측](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine/recorded/trace.rs#L89)은 다른 입력 경로의 특성이다. 23개 지점에는 데이터와 프레임 경계가 포함된다. 이 분석에 실행 가능한 Flutter 재현 기록은 없다.

| 필드 | 수집 제안과 거부 시험 |
| --- | --- |
| [`Replay`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L55) | 시도마다 다른 ID, 확정 판본 하나, 고정 환경과 [방문 0](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L168)의 초기 관측을 쓴다. 저장 사이에 판본을 바꾼다. 중복 시도와 판본 혼합을 [거부](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L130)한다. |
| [`Observation`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L19) | 경로, 폼, 모달, 명령 영역별로 출처와 관측 소유자를 남긴다. 활성 경로, 알려진 변수와 가능한 동작을 적는다. 중복 영역과 명시한 빈 경로를 [거부](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L139)한다. 경로가 없으면 미상이다. |
| [`Step`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L43) | 동작, [통제 표본](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L28), 출처, 관측 조건, 순서 있는 효과와 결과를 연결한다. 포인터, 콜백, 쓰기, 리스너, 이동과 표시 시점을 남긴다. 알림마다 가시 프레임이 있지는 않다. 실제 사용자 세션을 저장하지 않는다. |
| [`Gap`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L35) | 비활성이 확인되면 `Disabled`, 확인된 미시도 경로는 `Unvisited`, 필수 응답이 없으면 `MissingResponse`, 시도 실패는 `Failed`다. 성공적으로 관측한 오류 화면은 도달 상태일 수 있다. 동작 근거가 없으면 미검증이다. |
| [`project`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L173) | 공백은 방문을 유지한다. 성공은 [관측을 찾고](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L157) 키가 같아도 방문을 늘린다. 방문 0부터 비활성 → 처리 후 같음 → 응답 누락 → 처리 후 변경은 0 → 0 → 1 → 1 → 2다. 마지막 관측을 빼 거부를 본다. |

## 독립 근거 유지

1. 별도로 허용된 기준 호스트에서 원본 앱의 요소, 렌더 객체, 접근성과 프레임을 남긴다. 실제 입력을 사용한다. 글꼴과 자산 해시, 같은 논리 경계를 확인한다. 실제 장치가 필요한 플랫폼 뷰, IME, 플러그인은 분리한다.
2. 모델, 배치, 렌더러 출력, 뷰어별 표시 영역을 독립 확인한다. 같은 출현, 슬롯, 상태를 맞춘다. 진입부터 첫 유효 화면, 입력부터 가시 응답, 저장부터 최신 화면, 최대 메모리와 시간 초과를 초기 및 반복 실행별로 남긴다. 허용 오차는 영역별로 미리 정한다.
3. 측정하지 않은 결과는 `unverified`로 유지한다. 실제 그리기 불가는 이유와 `unrenderable`을 남긴다. 문구 변경, 칩 누락, 기준선 이동, 이전 프레임을 시험한다. 이를 놓치는 대조로 해당 효과를 인정할 수 없다. [지원](platform-inventory.md), 이후 [시연](https://github.com/de-novo/dui/issues/2247), [출시](roadmap.md#release-gate)를 따로 결정한다.
