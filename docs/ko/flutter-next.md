[English](../en/flutter-next.md) | [简体中文](../zh-CN/flutter-next.md) | 한국어

# 다음 버전의 Flutter 의사결정

[종합 결과](flutter-audit.md) · [주제별 근거](flutter-topics.md) · [시나리오 색인](flutter-scenario-index.md) · [첫 대조](flutter-evidence.md)

**Flutter 기본 경로는 정적 분석으로 유지한다.** [로드맵](roadmap.md)의 Web 우선, Flutter 차순위를 따른다. 통합에 앞서 공식 호스트의 경계를 결정한다. 배포는 계속 보류한다. SDK 검토로 소스 근거와 검증 설계를 제공한다. 실행, 통합과 플랫폼 승인 여부는 미결이다.

이 종합은 [dui `3b73d728c`](https://github.com/de-novo/dui/tree/3b73d728c11e19465c09014ff8276f44bfafede6)와 [고정 인벤토리](flutter-audit.md)를 기준으로 한다. 연결한 측정은 각 판본을 유지한다. [모델 대조](flutter-model.md) 이후 변경된 공통 [글꼴 선택](https://github.com/de-novo/dui/blob/3b73d728c11e19465c09014ff8276f44bfafede6/crates/dui-core/src/font_matching.rs)과 [이미지 메타데이터](https://github.com/de-novo/dui/blob/3b73d728c11e19465c09014ff8276f44bfafede6/crates/dui-core/src/image_header.rs)는 대상 판본에서 다시 확인한다.

## 작업 순서와 완료 조건

| 순서 | 결정 | 다음 단계에 필요한 근거 |
| --- | --- | --- |
| 1 · [#1495](https://github.com/de-novo/dui/issues/1495) | 공식 호스트가 선택한 UI를 안전하게 실행할 수 있는가? | 격리와 라이선스 범위를 결정한다. 실제 한도가 적용된 프로세스 트리의 재현성을 측정한다. 조건이 하나라도 실패하면 근거를 기록하고 정적 탐색 표시를 유지한다. |
| 2 · [#2033](https://github.com/de-novo/dui/issues/2033) | 어떤 사실과 연산을 비교할 수 있는가? | 프로젝트 입력, 인스턴스와 결정의 식별자, 적용 분기, 출처, 미확인 항목과 단위를 고정한다. 이 소스 검토는 독립적으로 진행할 수 있다. 적용 집합이 확정될 때까지 지원율을 계산하지 않는다. |
| 3 · [#2038](https://github.com/de-novo/dui/issues/2038) | 실제 프로젝트 하나가 배포 CLI를 통해 GPUI까지 도달하는가? | [Compass 검색](flutter-evidence.md) 또는 같은 조건을 갖춘 고정 사례를 대조한다. 공식 진입점, 현재 상태, 버전이 있는 Rust 모델, 공통 레이아웃, GPUI와 독립 원본이 필요하다. 의도한 변환 실패 하나를 보이게 유지한다. |
| 4 · [#2048](https://github.com/de-novo/dui/issues/2048) | 후보 판본이 적용 대상 전체를 지원하는가? | 실행 가능한 예제, 매트릭스 항목, 리로드·실패 사례·접근성을 포함한 최신 독립 결과, 언어별 안내와 로드맵의 동일 커밋 회귀 검사가 필요하다. 필수 범위에서 미지원·미확인·누락·오래된 근거가 하나라도 있으면 승인을 보류한다. |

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

## 결정이 필요한 질문

| 미해결 질문 | 제안과 이유 |
| --- | --- |
| Flutter 적용 대상을 어디까지 셀 것인가? | [SDK 진입점](flutter-mobile-scope.md), 패키지 잠금 파일, 생성 파일, 플러그인, 대상, 모드, 기능과 화면 분기를 고정한다. 제외 사유에 근거를 남긴다. 과거 합계 3,269는 행 ID 복구 전까지 별개로 둔다. 당시 빠진 항목의 정체는 미확인이다. |
| 표현할 수 없는 네이티브 최종값은 어떻게 남길 것인가? | [`unmodeledStyle`](flutter-traces.md)에 쓸 버전이 있는 출처 식별자를 정한다. 현행 `cssProperty` 요건으로 네이티브 기록이 막힌다. 입력, 출처, 사유와 선택 상태를 보존한다. CSS를 만들거나 원문을 그리지 않는다. |
| 공통 Rust 결정을 어떻게 셀 것인가? | 표와 연산마다 [분기 식별자](flutter-migration.md) 하나를 쓴다. 경로, 옵션, 구현, 제품 연결과 대조를 나눈다. 문맥 처리만 427개 경로에 연산이 74개다. Rust 40개와 스크립트 34개 진입점이 있어도 74개의 이전이 끝났다고 볼 수 없다. |
| 어떤 원본을 독립 근거로 볼 것인가? | 후보 변환기를 거치지 않고 실제 앱 진입점과 같은 입력으로 원본을 얻는다. 모의 응답, 미관측 네이티브 표면, 글꼴과 시맨틱을 표시한다. 실제 기기 동작은 명시적 독립 검증으로 남긴다. [과거 아카이브 대조 쌍](flutter-host-evidence.md)은 대조군으로 둔다. |
| 장면 승인 전에 무엇이 일치해야 하는가? | 실행 전에 [단계별 기준](flutter-evidence.md)을 정한다. 구조, 단위, 상태, 기하, 픽셀, 동작 전달, 포커스, 읽기 순서와 오류 복구를 따로 판정한다. 필수 항목이 빠지면 해당 사례를 보류한다. |

## 단계별로 남은 근거

| 단계 | 필요한 근거 |
| --- | --- |
| [선언](flutter-roles.md) | 기존 분류의 미결 항목 20,698개를 남긴다. [필드 소비자](flutter-use-gaps.md)와 [추가 읽기](flutter-effect-checks.md)로 다음 구체 분기를 고른다. 한 판본에서 이름이 쓰이지 않았다는 이유만으로 제외할 수 없다. |
| [소스 경로](flutter-style-gaps.md) · [효과](flutter-missing-effects.md) | 정확한 공개 경로가 없는 필드 22개와 세터 1개의 소비자, 조건, 단위, 값 형식과 최종값을 확인한다. 변환되지 않은 사유가 있는 등록 표기 905개도 별도로 추적한다. 중복은 선언 기준으로 확인한다. |
| [모델과 렌더러](flutter-model.md) | 대상 속성 200개 중 5개에는 지원된 구체 GPUI 사례가 없다. `lineStrutFontWeight`, `lineStrutFontStyle`, `caretCornerRadius`, `selectionHandles`와 `selectionHandleColor`부터 본다. 혼합 38개와 긍정 사례만 있는 157개도 정확한 값, 상태와 생산자를 시험한다. |
| [제품 연결](flutter-migration.md) | 탐색 보고서의 `cells`는 비어 있다. 검증용 브리지는 별도 Rust 경로를 호출한다. 같은 인스턴스의 최신 CLI 결과와 모델만 사용한 GPUI 재생이 필요하다. 실행을 끈 경우와 호스트가 없는 경우를 확인한다. |
| [독립 결과](flutter-host-evidence.md) | 저장된 경로 쌍 316개에는 이미지 내용 중복이 있다. 픽셀이 일치해도 대상이 틀리거나 동작이 빠질 수 있다. [사례 ID 849개](flutter-scenario-index.md)에서 구체 변형을 고른다. 제안, 적용 가능, 실행, 검증과 차단 수를 각각 집계한다. |
