[English](../en/flutter-next.md) | [简体中文](../zh-CN/flutter-next.md) | 한국어

# 다음 버전의 Flutter 의사결정

[종합 결과](flutter-audit.md) · [주제별 근거](flutter-topics.md) · [시나리오 색인](flutter-scenario-index.md) · [첫 대조](flutter-evidence.md) · [스타일 목록 밖의 입력](flutter-public-inputs.md)

**Flutter 기본 경로는 정적 분석으로 유지한다.** [로드맵](roadmap.md)의 Web 우선, Flutter 차순위를 따른다. 통합에 앞서 공식 호스트의 경계를 결정한다. 배포는 계속 보류한다. SDK 검토로 소스 근거와 검증 설계를 제공한다. 실행, 통합과 플랫폼 승인 여부는 미결이다.

기존 결과의 출처 판본을 유지한다. 이전 결과를 쓰기 전에 후보의 [인벤토리](flutter-audit.md), [글꼴 선택](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/crates/dui-core/src/font_matching.rs)과 [이미지 메타데이터](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/crates/dui-core/src/image_header.rs)를 확인한다.

<a id="first-screen"></a>

## 한 화면 변화부터 시작

이번 갱신은 [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 기준이다. [시각 우선순위](roadmap.md#visual-priority)와 [모듈 경계](modules.md)를 따른다. [실제 진입점](flutter-screen-replay.md)에서 첫 유효 화면을 남기고 다음 동작을 확인한 뒤 범위를 넓힌다. 화면, 접근성이나 다음 동작에 필요한 선행 조건만 다룬다. 독립 비시각 동작은 보류한다.

| 질문 | 시작 | 차이가 생기면 멈출 기준 |
| --- | --- | --- |
| 어떤 인수인가? | 697개 항목에서 [정확한 호출](flutter-widget-roles.md#lookup)을 찾는다. 실제 패키지 판본, 생략, null, 조건, 직접 예, [누락](flutter-widget-runs.md#no-supply)을 본다. | 다른 생성자, 이름만 연결, 결정 출처 없는 상속값, SDK 불일치. |
| 다음 동작이 가능한가? | [`FR10–17`](flutter-replay-order.md#fr10) · 같은 폼에서 인원을 추가하고 제출한 뒤 특정 카드에 이른다. 실행한 처리, 변화, 다음 입력을 받는 요소를 확인한다. | 반영 없는 콜백, 안 보이는 대상, 이전 처리기, 확인하지 않은 접근성 동작. |
| 어디서 어긋나는가? | [수신자와 모델](flutter-paint-evidence.md#other-starts)을 추적하고 [공통 배치](flutter-replay-geometry.md)와 GPUI별 표시 프레임을 독립 비교한다. | 단위 누락, 미지원 값, 기준선 변경, 잘못된 잘림, 숨은 대체, 중복 배치. |
| 변경 후 결과를 믿을 수 있는가? | [테마, 글자 크기와 복구](flutter-replay-saves.md)를 같은 입력의 [새 재현](flutter-evidence.md#three-checks)과 대조한다. | 한쪽 뷰어라도 이전 그림, 설명 없는 상태 소실, 재현할 수 없는 성공. |

여기서는 소스 연결과 대조 제안을 제공한다. 앱 대조는 **Planned**다. [목록](flutter-scenario-index.md#supplements)에서 사례, 대조와 실행을 구별한다. 시각 지원 뒤 [프레임워크마다 프로젝트 2개](https://github.com/de-novo/dui/issues/2247)로 별도 시연한다. 이 조사로 시연 선정, 플랫폼 인정, 공개가 결정되지 않는다.

## 작업 순서와 완료 조건

| 순서 | 결정 | 다음 단계에 필요한 근거 |
| --- | --- | --- |
| 1 · [#1495](https://github.com/de-novo/dui/issues/1495) | 공식 호스트가 선택한 UI를 안전하게 실행할 수 있는가? | 격리와 라이선스 범위를 결정한다. 실제 한도가 적용된 프로세스 트리의 재현성을 측정한다. 조건이 하나라도 실패하면 근거를 기록하고 정적 탐색 표시를 유지한다. |
| 2 · [#2033](https://github.com/de-novo/dui/issues/2033) | 어떤 사실과 연산을 비교할 수 있는가? | 프로젝트 입력, 인스턴스와 결정의 식별자, 적용 분기, 출처, 미확인 항목과 단위를 고정한다. 이 소스 검토는 독립적으로 진행할 수 있다. 적용 집합이 확정될 때까지 지원율을 계산하지 않는다. |
| 3 · [#2038](https://github.com/de-novo/dui/issues/2038) | 실제 프로젝트가 두 뷰어에 도달하는가? | 제공 CLI를 거쳐 [앱 순서](flutter-screen-replay.md), 버전 모델, 공통 배치, 드러나는 미지원 사례와 독립 기준을 유지한다. |
| 이후 · [#2048](https://github.com/de-novo/dui/issues/2048) | Flutter 전체 검증을 통과했는가? | 적용 사례 전체, 예제, 안내서, 지원표와 최신 독립 결과를 따로 요구한다. 같은 후보에서 검증된 Web 근거를 다시 확인한다. 필수 미해결 근거가 남으면 전체 승인을 막는다. |

## 실행을 막는 조건

[공식 호스트 조사](flutter-host.md)는 디버그 테스트 진입점과 [Android 또는 iOS 빌드](flutter-builds.md)를 구분한다. 위젯 테스트는 에뮬레이터나 시뮬레이터 없이 선택한 하위 트리를 마운트하고 요소, 렌더 객체, 기하와 시맨틱을 조사하며 프레임을 표본화할 수 있다. 별도 테스트 진입점에서는 시작 절차와 네이티브 의존성이 생략될 수 있다. 대체한 것을 모두 기록한다. 릴리스 아카이브만으로 실시간 트리를 얻을 수 없다.

| 조건 | 현재 결과 | 제안 |
| --- | --- | --- |
| 시간과 난수 | 자동 바인딩은 UTC `2015-01-01`에 시작한다. 다른 시계, 비동기 작업, 격리 실행 단위와 시드 없는 값은 미확인이다. | 새 프로세스마다 입력을 고정한 뒤 하나씩 바꾼다. 이벤트, 타이머, 상태, 기하와 프레임 출력을 비교한다. |
| 네트워크 | 기본 `HttpClient`는 `400`을 반환한다. 표준 도구는 루프백 리스너와 WebSocket을 쓴다. 탐색 중 의존성 복원을 온라인으로 재시도할 수 있다. | 네트워크 금지를 유지한다. 준비 단계와 모든 하위 프로세스에 독립 근거가 필요하다. 루프백 예외를 가정하지 않는다. |
| 자원 | M1, 16 GB의 시간과 메모리는 미측정이다. 테스트 시간 제한만으로 총 경과 시간이나 최대 메모리를 보장할 수 없다. | 먼저 한도를 정한다. 캐시 유무별 준비, 첫 프레임, 상호작용, 내보내기, 취소, 프로세스 트리 최대 메모리, 기한과 정리를 기록한다. 실패와 모든 표본을 보존한다. |
| 라이선스 | 프레임워크와 엔진 소스는 BSD 3-Clause다. 도구 산출물, 플러그인, 글꼴과 예제는 별도 확인이 필요하다. | 실제 의존성마다 라이선스와 출처를 기록한다. 검토하지 않은 파일은 배포 대상에서 제외한다. |

## 첫 모델·검증 작업

같은 인스턴스에서 통제한 상태 변화부터 시작한다. 속성을 더하기 전에 한 쓰기 경로와 실제 소비자를 추적한다. 첫 대조와 확대 검토는 이 순서로 진행한다.

| # | 질문 | 제안과 거부 조건 | 사례 |
| --- | --- | --- | --- |
| 1 | 어느 프로젝트와 프레임의 값인가? | 판본, 인스턴스와 프레임으로 [빌드 사실](flutter-builds.md)과 [실행 관측](flutter-observations.md)을 연결한다. 초기, 로딩, 준비와 오류를 나눈다. 대체 루트를 앱 전체로 제시하면 거부한다. | [B01](flutter-builds.md#case-b01) · [O01](flutter-host-scenarios.md#case-o01) · [O16](flutter-host-scenarios.md#case-o16) · [O17](flutter-host-scenarios.md#case-o17) · [O18](flutter-host-scenarios.md#case-o18) |
| 2 | 선언과 실제 적용은 무엇인가? | 패키지, [공개 인자](flutter-argument-cases.md), 생략, 재정의, 상태와 [필드 소비자](flutter-consumers.md)를 해석한다. 디버그 단언과 릴리스 결과를 나눈다. 게터를 쓰기 근거로 쓰면 거부한다. | [D02](flutter-argument-cases.md#case-d02) · [D03](flutter-argument-cases.md#case-d03) · [Q03](flutter-guard-cases.md#case-q03) · [T01](flutter-traces.md#case-t01) · [T02](flutter-traces.md#case-t02) |
| 3 | 어디에서 변경을 수락했는가? | [컨트롤 상태](flutter-transitions.md), 포커스, 콜백, 소유자와 다음 프레임을 연결한다. 공개된 시맨틱 동작과 핸들러 등록을 나눈다. 모양에서 탭을 추정하거나 콜백을 확정된 변경으로 보면 거부한다. | [PS01](flutter-search-scenarios.md#case-ps01) · [PS03](flutter-search-scenarios.md#case-ps03) · [PS04](flutter-search-scenarios.md#case-ps04) · [PS05](flutter-search-scenarios.md#case-ps05) · [T03](flutter-traces.md#case-t03) · [T04](flutter-traces.md#case-t04) |
| 4 | 갱신 뒤에도 같은 UI인가? | [식별](flutter-identity.md), 상속 테마, 실제 글자 배율, 논리 단위, 제약, 글꼴과 줄 상자를 확인한다. 배율 중복, 오래된 프레임이나 GPUI의 공통 기하 재계산을 거부한다. | [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) · [PS15](flutter-search-scenarios.md#case-ps15) · [PS16](flutter-search-scenarios.md#case-ps16) · [O20](flutter-host-scenarios.md#case-o20) |
| 5 | 어떤 누락이 대조에 영향을 주는가? | [누락된 잉크 효과](flutter-search-model.md), 단위 누락과 플랫폼 소유 표면을 나눈다. 소스나 상태가 바뀌면 채점을 중지한다. 독립 실패 근거를 남긴다. | [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) · [PS24](flutter-search-scenarios.md#case-ps24) · [O19](flutter-host-scenarios.md#case-o19) · [X48](flutter-native-scenarios.md#case-x48) |
| 6 | 남은 효과는 무엇부터 확인하는가? | [모바일 선택 조건](flutter-platform-choices.md)과 [편집](flutter-editing.md)에서 커서 노출, 선택, 글자 기하와 뷰 인셋을 본다. 네이티브 입력기와 접근성은 실제 플랫폼에서 별도로 검증한다. 모의 응답을 시스템 동작 근거로 쓰면 거부한다. | [H03](flutter-style-gaps.md#case-h03) · [H06](flutter-style-gaps.md#case-h06) · [H07](flutter-style-gaps.md#case-h07) · [O04](flutter-host-scenarios.md#case-o04) · [AP31](flutter-adaptive-scenarios.md#case-ap31) · [Y41](flutter-edit-scenarios.md#case-y41) |

<a id="shared-conversion"></a>

## 기존 화면의 이관 대조 한 건

[#2272](https://github.com/de-novo/dui/issues/2272)는 [`FX16`](flutter-context-scrolling.md#fx16)을 [연산 표](../evidence/flutter/3.50.4/effects/operations.tsv)에서 찾는다. [보관 예 `SC101`](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/fixtures/native-surroundings/flutter.json#L104)은 가용 폭 400, 최대 폭 150, 간격 10이다. 트랙 3개와 스타일 항목 7개가 예상값이다. [입력 판독기](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/adapters/native-map/scroll-facts.mjs#L131)가 폭과 간격을 선택하고 [Rust 계산](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/crates/dui-native-map/src/placement/viewport/mod.rs#L112)이 열 수를 반환한다. [220과 221 대조](flutter-widget-runs.md#no-supply)는 최대 폭 100의 별도 경계 제안이다.

이 판본의 [연산 74개](flutter-screen-fields.md)는 Rust 직접 진입 40개, 계산을 위임하는 스크립트 진입 25개, 어댑터 자체 계산 9개다. 연산은 한 번씩 센다. 호출부 이관을 인정하기 전 같은 입력으로 전체 결과와 순서, 단위, 폭 누락, 간격 생략, 잘못된 값, 시간, 최대 메모리와 취소를 비교한다. 시각 판단에는 독립 화면과 다음 동작도 요구한다. 여기서 이관, 실행이나 성능 대조는 하지 않았다.

## 결정이 필요한 질문

| 미해결 질문 | 제안과 이유 |
| --- | --- |
| Flutter 적용 대상을 어디까지 셀 것인가? | [SDK 진입점](flutter-mobile-scope.md), 패키지 잠금 파일, 생성 파일, 플러그인, 대상, 모드, 기능과 화면 분기를 고정한다. 제외 사유에 근거를 남긴다. 과거 합계 3,269는 행 ID 복구 전까지 별개로 둔다. 당시 빠진 항목의 정체는 미확인이다. |
| 표현할 수 없는 네이티브 최종값은 어떻게 남길 것인가? | [`unmodeledStyle`](flutter-traces.md)에 쓸 버전이 있는 출처 식별자를 정한다. 현행 `cssProperty` 요건으로 네이티브 기록이 막힌다. 입력, 출처, 사유와 선택 상태를 보존한다. CSS를 만들거나 원문을 그리지 않는다. |
| 공통 Rust 판단은 어떻게 세는가? | [분기 식별자](flutter-migration.md), [호출부와 계산](#shared-conversion), 제품 도달과 가시 비교를 구분한다. |
| 어떤 원본을 독립 근거로 볼 것인가? | 후보 변환기를 거치지 않고 실제 앱 진입점과 같은 입력으로 원본을 얻는다. 모의 응답, 미관측 네이티브 표면, 글꼴과 시맨틱을 표시한다. 실제 기기 동작은 명시적 독립 검증으로 남긴다. [과거 아카이브 대조 쌍](flutter-host-evidence.md)은 대조군으로 둔다. |
| 장면 승인 전에 무엇이 일치해야 하는가? | 실행 전에 [단계별 기준](flutter-evidence.md)을 정한다. 구조, 단위, 상태, 기하, 픽셀, 동작 전달, 포커스, 읽기 순서와 오류 복구를 따로 판정한다. 필수 항목이 빠지면 해당 사례를 보류한다. |

## 단계별로 남은 근거

| 단계 | 필요한 근거 |
| --- | --- |
| [선언](flutter-roles.md) | 기존 미분류 역할 20,698개를 보존한다. [판단 검토](flutter-decisions.md)는 18,634개에서 본문 경로, 2,064개에서 다른 근거를 찾았다. 효과를 확정하기 전 선택 분기를 검증한다. |
| [소스 경로](flutter-missing-paths.md) · [영향](flutter-screen-effects.md) | 정확한 공개 스타일 키가 없는 필드 22개와 설정자 1개를 유지한다. 미변환 항목 905건 모두에 확인 방식을 정했고 그중 14건은 보류다. 실제 결정값, 분기, 단위를 재확인한다. |
| [모델과 렌더러](flutter-model.md) | 대상 속성 200개 중 5개에는 지원된 구체 GPUI 사례가 없다. `lineStrutFontWeight`, `lineStrutFontStyle`, `caretCornerRadius`, `selectionHandles`와 `selectionHandleColor`부터 본다. 혼합 38개와 긍정 사례만 있는 157개도 정확한 값, 상태와 생산자를 시험한다. |
| [제품 연결](flutter-migration.md) | 탐색 보고서의 `cells`는 비어 있다. 검증용 브리지는 별도 Rust 경로를 호출한다. 같은 인스턴스의 최신 CLI 결과와 모델만 사용한 GPUI 재생이 필요하다. 실행을 끈 경우와 호스트가 없는 경우를 확인한다. |
| [독립 결과](flutter-host-evidence.md) | 저장된 경로 쌍 316개에는 이미지 내용 중복이 있다. 픽셀이 일치해도 대상이 틀리거나 동작이 빠질 수 있다. [사례 ID 849개](flutter-scenario-index.md)에서 구체 변형을 고른다. 제안, 적용 가능, 실행, 검증과 차단 수를 각각 집계한다. |
