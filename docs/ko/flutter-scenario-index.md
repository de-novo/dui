[English](../en/flutter-scenario-index.md) | [简体中文](../zh-CN/flutter-scenario-index.md) | 한국어

# Flutter 시나리오 목록

[생성자별 시나리오와 SDK 직접 호출](flutter-widget-runs.md)

[종합 결과](flutter-audit.md) · [다음 판단](flutter-next.md) · [대조 기록](flutter-evidence.md) · [위젯 찾기](flutter-widget-lookup.md)

**문서 `33`개, 분류 `31`개에 중복 없는 사례 ID `849`개가 있다.** 각 ID는 질문이나 대조 제안이다. 한 사례가 여러 컨트롤, 분기, 환경과 실패 입력을 다룰 수 있다. 이 수는 계획의 규모다. 이 조사에서는 Flutter 앱이나 위젯 테스트를 실행하지 않았다.

<a id="supplements"></a>

## 서로 겹치는 대조

849개 ID는 아래 집계 규칙을 쓴다. 다른 단위는 서로 다른 질문을 다룬다. 출현, 상태와 판본으로 맞춘다. 합계나 지원 비율을 만들지 않는다.

| 단위 | 필요한 근거 선택 |
| --- | --- |
| [`WC`](flutter-widget-runs.md) · 697 | 생성자 또는 프레임워크 범위다. 7,526개 [위치](flutter-widget-roles.md#lookup) 중 하나와 75개 대조 방법 중 해당 항목을 고른다. |
| [`FX01–74` · `FI01–65`](flutter-screen-effects.md) | 주변 연산이나 영향받는 부분을 따른다. 등록 입력 905개는 각각 216개와 689개로 갈린다. 이 구분에 속하는 주변 연산은 62개다. |
| [`FP01–17`](flutter-paint-cases.md) | [실제 값 형식](flutter-paint-values.md)을 확인하고 입력 중 글자, 선택, 효과와 잘림을 따로 비교한다. |
| [`FR01–23`](flutter-replay-order.md) · [`RA01–13`](flutter-replay-actions.md) | 실제 진입에서 시작한다. 다른 입력, 경로, 시각, 오류 조건은 앞부분을 재현해 시작한다. |
| [`RB01–04`](flutter-replay-results.md) · [`RG01–05`](flutter-replay-geometry.md) | 행 식별, 수, 잘림, 그리기와 실제 대상을 대조한다. |
| [`RE01–04` · `R0–4`](flutter-replay-saves.md) | 앱 데이터, 환경 변경과 코드 저장은 분리한다. 전체 [경로](flutter-screen-replay.md)는 관측과 실패 대조를 포함한 확인 지점 54개다. |

## 먼저 볼 사례

| 질문 | 사례 | 판단 |
| --- | --- | --- |
| 공식 호스트가 실제로 실행할 수 있는 것은 무엇인가? | [B01](flutter-builds.md#case-b01) · [B02](flutter-builds.md#case-b02) · [O01](flutter-host-scenarios.md#case-o01) · [O16](flutter-host-scenarios.md#case-o16) · [O17](flutter-host-scenarios.md#case-o17) · [O18](flutter-host-scenarios.md#case-o18) | 기본 실행을 허용하기 전에 진입점, 의존성, 재현성과 프로세스 한도를 확인한다. |
| 한 화면에서 비활성 상태부터 제출까지 이어지는가? | [PS01](flutter-search-scenarios.md#case-ps01) · [PS02](flutter-search-scenarios.md#case-ps02) · [PS03](flutter-search-scenarios.md#case-ps03) · [PS04](flutter-search-scenarios.md#case-ps04) · [PS05](flutter-search-scenarios.md#case-ps05) | 같은 표시 인스턴스를 유지한다. 처음 가능한 동작, 저장 결과와 경로 요청을 기록한다. |
| 스타일이 바뀌어도 상태가 보존되는가? | [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) · [PS15](flutter-search-scenarios.md#case-ps15) · [O11](flutter-host-scenarios.md#case-o11) · [O12](flutter-host-scenarios.md#case-o12) | 현재 화면에서의 변경, 기준 복원과 새 실행을 비교한다. |
| 독립적인 입력 경로의 결과가 맞는가? | [PS18](flutter-search-scenarios.md#case-ps18) · [A12](flutter-input.md#case-a12) · [T03](flutter-traces.md#case-t03) · [T04](flutter-traces.md#case-t04) | 포인터, 키보드, 시맨틱 전달을 확인한다. 수락된 상태와 콜백은 따로 기록한다. |
| 그럴듯한 프레임이 누락을 감추는가? | [T01](flutter-traces.md#case-t01) · [T02](flutter-traces.md#case-t02) · [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) · [PS24](flutter-search-scenarios.md#case-ps24) · [O20](flutter-host-scenarios.md#case-o20) | 최종 이미지가 비슷해도 효과, 값이나 단위가 빠지거나 근거가 오래되면 거부한다. |

아래 범위는 첫 사례로 연결된다. 다른 사례를 인용하려면 [`PS18`](flutter-search-scenarios.md#case-ps18)처럼 해당 문서 주소 끝에 `#case-`와 소문자 ID를 붙인다. 언어가 달라도 같은 ID를 쓴다. 대조 기록에는 플랫폼, 변형, 상태와 근거 판본을 덧붙인다.

## 빌드, 호스트, 탐색과 프로젝트 · 70

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [B01–B06](flutter-builds.md#case-b01) | 6 | 빌드 진입점, 모드, 에셋, 변형과 리로드 |
| [O01–O20](flutter-host-scenarios.md#case-o01) | 20 | 진입점, 마운트된 구조, 프레임, 한도와 최신성 |
| [N01–N20](flutter-route-scenarios.md#case-n01) | 20 | 프로젝트 탐색, 경로, 리디렉션과 화면 식별 |
| [PS01–PS24](flutter-search-scenarios.md#case-ps01) | 24 | Compass 검색, 제출, 테마, 글자 배율과 거부 |

## 컨트롤과 위젯 선택 · 200

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [C01–C82](flutter-scenarios.md#case-c01) | 82 | 컨트롤 계열. [전환 행](flutter-transitions.md)과 함께 읽는다. |
| [W01–W55](flutter-widget-scenarios.md#case-w01) | 55 | 나머지 공개 위젯과 올바른 호스트 |
| [S01–S10](flutter-state.md#case-s01) | 10 | 상태 조합, 우선순위와 환경 |
| [WL01–WL21](flutter-widget-comparisons.md#case-wl01) | 21 | 위젯 조회, 전달, 게터 예외와 경로 소유자 |
| [AP01–AP32](flutter-adaptive-scenarios.md#case-ap01) | 32 | 플랫폼 선택, 적응형 컨트롤과 분기 변경 |

## 입력, 조건과 소비자 · 143

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [D01–D16](flutter-argument-cases.md#case-d01) | 16 | 생략, 인자 식별, 해석값과 접근자 |
| [V01–V43](flutter-boundaries.md#case-v01) | 43 | 범위, 기본값, 단위와 예외 입력 |
| [Q01–Q20](flutter-guard-cases.md#case-q01) | 20 | 생성 조건과 단언 안에서만 생기는 실패 |
| [J01–J16](flutter-callback-scenarios.md#case-j01) | 16 | 함수 시그니처, 호출, 빌더와 비동기 결과 |
| [UC01–UC24](flutter-use-scenarios.md#case-uc01) | 24 | 실제 읽기, 호출 대상과 필드 의존 관계 |
| [EC01–EC24](flutter-effect-scenarios.md#case-ec01) | 24 | 반대 접근자, 상태 공개, 클립과 호스트 전용 참조 |

## 기하, 그리기, 환경과 에셋 · 138

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [G01–G10](flutter-layout.md#case-g01) · [G11–G20](flutter-scroll.md#case-g11) · [G21–G30](flutter-text.md#case-g21) | 30 | 상자 제약, [스크롤과 슬리버](flutter-scroll.md), [텍스트 기하](flutter-text.md) |
| [P01–P20](flutter-paint.md#case-p01) | 20 | 그리기 순서, 클립, 경로, 그라데이션과 합성 |
| [M01–M20](flutter-motion.md#case-m01) | 20 | 시간축, 곡선, 컨트롤러, 중단과 시뮬레이션 |
| [E01–E32](flutter-environment-scenarios.md#case-e01) | 32 | 테마 우선순위, 색, 밀도, 미디어와 글자 배율 |
| [R01–R36](flutter-resource-scenarios.md#case-r01) | 36 | 에셋 선택, 이미지, 글꼴, 아이콘과 셰이더 |

## 언어와 패키지 판본 · 79

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [L01–L05](flutter-packages.md#case-l01) | 5 | 컨트롤 사례의 로케일과 호환성 변형 |
| [Z01–Z48](flutter-locale-scenarios.md#case-z01) | 48 | 로케일 변경, 대리자, 메시지, 형식과 달력 |
| [PK01–PK26](flutter-package-scenarios.md#case-pk01) | 26 | 독립 패키지, 테마 브리지와 영향받은 소비자 |

## 수명, 입력과 네이티브 경계 · 196

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [U01–U36](flutter-lifecycle-scenarios.md#case-u01) | 36 | 키, 요소 재사용, 수명 주기, 복원과 프로세스 종료 |
| [A01–A20](flutter-input.md#case-a01) | 20 | 히트 테스트, 시맨틱, 동작과 접근성 대상 검사 |
| [I01–I48](flutter-interaction-scenarios.md#case-i01) | 48 | 포인터, 제스처, 드래그, 키보드, 단축키와 포커스 |
| [Y01–Y44](flutter-edit-scenarios.md#case-y01) | 44 | 편집, 선택, 입력기, 포매터, 폼과 자동 완성 |
| [X01–X48](flutter-native-scenarios.md#case-x01) | 48 | 채널, 플러그인, 내장 뷰, 텍스처와 얻지 못한 결과 |

## 모델, 변환과 근거 · 23

| ID | 개수 | 비교 대상 |
| --- | --- | --- |
| [H01–H12](flutter-style-gaps.md#case-h01) | 12 | 수신 경로가 없는 공개 스타일 후보 |
| [K01–K07](flutter-conversion.md#case-k01) | 7 | 변환 단위, 한계, 누락 문맥과 모델 값 |
| [T01–T04](flutter-traces.md#case-t01) | 4 | 표현, 재조회, 제어되는 상호작용과 접근성 동작 |

## 중복을 빼는 기준

1. 위 표에서 ID별 대표 행 하나를 센다. `V`와 `L`은 구분점 앞 ID를 쓴다. `H`는 대조 행을 세고 관련 선언 `23`행은 범위로 둔다. `T`는 절 제목 네 개, `G`는 겹치지 않는 세 범위를 합친다.
2. 컨트롤 연결, 전환 행, 배치 범위, 패키지 변경과 소비자 표는 ID를 재사용한다. [`F001–F334`](flutter-signatures.md)는 시그니처 식별자다. 연결 흐름과 데이터 변형, [공식 테스트 소스](flutter-search-tests.md), [저장된 사례](flutter-bindings.md)와 [이미지 대조](flutter-host-evidence.md)는 이 수에 넣지 않는다.
3. 한 ID에 여러 실행이 필요할 수 있다. 적용 플랫폼마다 유한 선택지, 유효한 교차 조건, 경계와 음성 대조군을 펼친다. 범위 밖 대조를 제외할 때에는 근거를 남긴다. 적용 여부가 불명확하면 미결로 둔다. 사례 수가 맞아도 [지원 검증](https://github.com/de-novo/dui/issues/2048)을 입증할 수 없다.
