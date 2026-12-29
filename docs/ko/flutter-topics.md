[English](../en/flutter-topics.md) | [简体中文](../zh-CN/flutter-topics.md) | 한국어

# Flutter 주제별 분석 자료

클래스는 [위젯 찾기](flutter-widget-lookup.md), 메서드, 생성자, 설정자나 전역 함수는 [인수 찾기](flutter-arguments.md)에서 시작한다. 비슷한 이름은 선언 라이브러리와 패키지 잠금 파일로 구분한다. 관측한 문제는 [대조 기록](flutter-evidence.md)에서 처음 어긋난 단계를 찾는다.

## 판단 기준, 프로젝트와 실행

| 주제 | 문서 |
| --- | --- |
| 시작 | [모바일 분석](flutter-audit.md) · [다음 버전의 Flutter 의사결정](flutter-next.md) · [대조 기록](flutter-evidence.md) · [시나리오 목록](flutter-scenario-index.md) |
| 프로젝트 사례 | [프로젝트 사례 · Compass 검색](flutter-search.md) · [프로젝트 사례 · 테스트 근거의 범위](flutter-search-tests.md) · [프로젝트 사례 · 검색 화면의 기하와 색](flutter-search-layout.md) · [프로젝트 사례 · 제출 컨트롤의 dui 경로](flutter-search-model.md) · [프로젝트 사례 · 검색 재현 시나리오](flutter-search-scenarios.md) · [· Compass · 첫 화면부터 다음 동작까지](flutter-screen-replay.md) · [· Compass · 한 경로의 진행 순서](flutter-replay-order.md) · [· Compass · 겉으로 비슷한 동작 구별](flutter-replay-actions.md) · [· Compass · 레코드, 그려진 행과 선택](flutter-replay-results.md) · [· Compass · 다음 입력 대상 찾기](flutter-replay-geometry.md) · [· Compass · 테마, 글자 크기와 소스 저장](flutter-replay-saves.md) · [· Compass · 판단에 필요한 근거](flutter-replay-evidence.md) |
| 플랫폼 선택 | [모바일 소스 범위와 플랫폼 선택](flutter-mobile-scope.md) · [Flutter의 Android·iOS 플랫폼 분기](flutter-platform-choices.md) · [분기 선택식 외부의 플랫폼 읽기와 쓰기](flutter-platform-reads.md) · [Android와 iOS의 Flutter 적응형 컨트롤](flutter-adaptive.md) · [적응형 입력과 자식 호출](flutter-adaptive-inputs.md) · [적응형 동작 시나리오](flutter-adaptive-scenarios.md) |
| 공식 호스트 | [모바일 빌드 근거](flutter-builds.md) · [모바일 시뮬레이터 없는 Flutter 실행](flutter-host.md) · [프레임별 관측 사실](flutter-observations.md) · [참조 호스트와 보존된 비교 자료](flutter-host-evidence.md) · [호스트 시나리오](flutter-host-scenarios.md) |
| 경로 | [CLI의 Flutter 화면 발견](flutter-routes.md) · [탐색과 화면 상태](flutter-navigation.md) · [Compass 소스 대조](flutter-compass.md) · [경로 시나리오](flutter-route-scenarios.md) |
| 공통 모델 | [입력과 공통 모델](flutter-model.md) · [값 변환과 Rust 판단 기준](flutter-conversion.md) · [변환 경로와 제품 연결 범위](flutter-migration.md) · [근거 추적 사례](flutter-traces.md) · [SDK와 DUI 등록표의 양방향 대조](flutter-registry.md) · [등록표와 연결 기준](flutter-registry-fields.md) · [등록 경로의 읽기와 쓰기](flutter-registry-access.md) · [생성자 필드와 지연되는 의존 관계](flutter-registry-storage.md) · [입력 타입과 수신 값 비교](flutter-registry-values.md) · [정의와 분기별 모델 쓰기](flutter-registry-writes.md) · [등록 경로 대조 시나리오](flutter-registry-cases.md) · [생성자 대조 후 남은 값의 출처](flutter-origins.md) · [값 출처 표 읽기](flutter-origin-fields.md) · [시스템과 엔진에서 오는 값](flutter-origin-system.md) · [객체 값과 기본값](flutter-origin-objects.md) · [기하 값과 읽을 수 있는 시점](flutter-origin-geometry.md) · [사용 중 값이 바뀌는 경로](flutter-origin-session.md) · [이름만 일치했던 생성자 쌍](flutter-origin-spelling.md) · [테마와 스타일 입력](flutter-bundles.md) · [테마와 스타일 시나리오](flutter-bundle-cases.md) · [그리기 전 값 선택](flutter-bundle-controls.md) · [스타일 표 밖의 UI 입력](flutter-bundle-extra.md) · [테마 근거표 읽기](flutter-bundle-fields.md) · [화면 재현 근거](flutter-paint-evidence.md) · [검증이 부족한 값 형태](flutter-paint-values.md) · [갱신 전후의 줄 측정](flutter-paint-text.md) · [편집·포커스·선택](flutter-paint-controls.md) · [편집과 배치 화면 비교 시나리오](flutter-paint-cases.md) · [비교표 읽기](flutter-paint-fields.md) |
| 사례 근거 | [입력별 검증 자료](flutter-fixtures.md) · [간접 일치와 반례](flutter-fixture-joins.md) · [스타일 표본과 별칭 대조](flutter-fixture-style.md) · [사례가 있는 경로 474개](flutter-fixture-cases.md) · [431개 경로의 SDK 추가 확인](flutter-fixture-followup.md) · [직접 스타일 기록 밖의 화면 영향](flutter-screen-effects.md) · [화면 공간과 방향](flutter-context-boxes.md) · [뷰포트와 위치](flutter-context-scrolling.md) · [그리기, 이미지와 글꼴](flutter-context-paint.md) · [컨트롤 상태와 오버레이](flutter-context-controls.md) · [화면 부위와 컨트롤](flutter-screen-parts.md) · [쓰이는 곳에 따라 달라지는 값](flutter-screen-values.md) · [화면 환경과 전환](flutter-screen-states.md) · [터치, 내용과 다음 동작](flutter-screen-input.md) · [화면 근거표](flutter-screen-fields.md) |
| SDK 값 대조 | [표본 입력과 SDK 값](flutter-sample-values.md) · [스타일 표본별 SDK 조회](flutter-sample-index.md) · [스타일 입력 재현 대조군](flutter-sample-controls.md) · [별칭 타입과 값 결정](flutter-alias-types.md) · [타입 관계별 별칭 조회](flutter-alias-index.md) |
| 소스 근거 | [SDK 선언별 조회](flutter-records.md) · [소스 기록의 열](flutter-record-fields.md) · [선언별 판정](flutter-decisions.md) · [연산별 근거](flutter-operation-fields.md) · [연산 확인 사례](flutter-operation-cases.md) · [공개 접근 경로 조회](flutter-access-paths.md) · [접근 경로 판정 규칙](flutter-access-rules.md) · [상속과 외부 정의](flutter-access-bases.md) · [접근 경로 대조 사례](flutter-access-cases.md) |

## 위젯과 선언

| 주제 | 문서 |
| --- | --- |
| 위젯 | [위젯 찾기](flutter-widget-lookup.md) · [위젯 집계와 조회 예시](flutter-widget-counts.md) · [다른 경로에 도달하는 Flutter 위젯 입력](flutter-widget-paths.md) · [위젯 입력에서 도달하는 등록 필드](flutter-widget-fields.md) · [위젯 입력과 수신 경로가 다른 경우](flutter-widget-exceptions.md) · [위젯 조회 시나리오](flutter-widget-comparisons.md) |
| 입력별 대조 | [위젯 입력과 검증 항목 대응표](flutter-widget-roles.md) · [상태와 상호작용 대조](flutter-widget-state.md) · [스타일과 레이아웃 대조](flutter-widget-paint.md) · [콘텐츠, 접근성, 환경 대조](flutter-widget-context.md) |
| 위젯 시나리오 | [생성자별 위젯 시나리오](flutter-widget-runs.md) · [Cupertino 위젯 시나리오](flutter-widget-cupertino-runs.md) · [Material 시나리오 A–C](flutter-widget-material-a-c-runs.md) · [Material 시나리오 D–I](flutter-widget-material-d-i-runs.md) · [Material 시나리오 J–R](flutter-widget-material-j-r-runs.md) · [Material 시나리오 S](flutter-widget-material-s-runs.md) · [Material 시나리오 T–Z](flutter-widget-material-t-z-runs.md) · [Widgets 시나리오 A–B](flutter-widget-widgets-a-b-runs.md) · [Widgets 시나리오 C–D](flutter-widget-widgets-c-d-runs.md) · [Widgets 시나리오 E–K](flutter-widget-widgets-e-k-runs.md) · [Widgets 시나리오 L–P](flutter-widget-widgets-l-p-runs.md) · [Widgets 시나리오 Q–S](flutter-widget-widgets-q-s-runs.md) · [Widgets 시나리오 Sliver](flutter-widget-widgets-slivers-runs.md) · [Widgets 시나리오 T–Z](flutter-widget-widgets-t-z-runs.md) |
| 컨트롤 | [위젯 목록과 SDK 범위](flutter-widget-catalog.md) · [컨트롤 바인딩과 누락](flutter-bindings.md) · [모바일 시나리오](flutter-scenarios.md) · [전환 검증 사례](flutter-transitions.md) · [상태·테마·텍스트 결정 과정](flutter-state.md) · [컨트롤 외 위젯 사례](flutter-widget-scenarios.md) |
| SDK 범위 | [선언과 실제 소유자](flutter-declarations.md) · [API 색인 대조](flutter-index.md) · [선언 역할](flutter-roles.md) · [소스 영역별 관측 기준](flutter-areas.md) · [스타일 후보와 빠진 경로](flutter-style-gaps.md) · [스타일 후보 · 정확한 키가 없는 경로 23개](flutter-missing-paths.md) · [스타일 경로 누락과 실제 효과](flutter-missing-effects.md) |
| 인자 규칙 | [선언·인수 조회](flutter-arguments.md) · [멤버 쓰기와 검사가 있는 읽기](flutter-argument-access.md) · [선언 시나리오](flutter-argument-cases.md) · [열거형의 값 범위와 기본값](flutter-enums.md) · [생성자 공백](flutter-construction.md) · [입력 위치 조회](flutter-input-paths.md) · [생략, 기본값과 널](flutter-input-defaults.md) · [입력 위치별 값 비교](flutter-input-probes.md) |
| 값 영역 | [값·전달·유효성 검사](flutter-values.md) · [경계값 사례](flutter-boundaries.md) · [콜백 인수와 결과](flutter-callables.md) · [콜백 시그니처 색인](flutter-signatures.md) · [콜백 시나리오](flutter-callback-scenarios.md) |

## 선언에서 효과까지

| 주제 | 문서 |
| --- | --- |
| 조건식 | [생성자 조건과 검사](flutter-checks.md) · [위젯 계층 생성자 검사](flutter-widget-checks.md) · [엔진과 프레임워크 생성자 검사](flutter-sdk-checks.md) · [경계값과 예외 시나리오](flutter-guard-cases.md) · [생성자 조건별 조회](flutter-predicates.md) · [생성자 예외](flutter-throws.md) · [공개 생성자 기록 밖의 검사](flutter-predicate-targets.md) · [SDK 전체의 검사 위치](flutter-guards.md) · [조건 자료와 읽는 법](flutter-guard-fields.md) · [비교 입력과 실행 순서](flutter-guard-runs.md) · [다시 던지기와 단언 이탈](flutter-rethrows.md) · [소스 분기와 입력](flutter-branches.md) · [분기표와 연결 규칙](flutter-branch-fields.md) · [값별 패턴 선택](flutter-switches.md) · [유한 값과 추가 조건의 사례](flutter-branch-finite.md) · [값 집합이 열린 대상의 사례](flutter-branch-open.md) · [소스 분기 재현 계획](flutter-branch-runs.md) |
| 조건별 사례 | [영과 부호](flutter-predicate-zero.md) · [한계와 유한성](flutter-predicate-bounds.md) · [관계와 인덱스](flutter-predicate-pairs.md) · [개수와 구조](flutter-predicate-collection.md) · [시간과 텍스트](flutter-predicate-time.md) · [배타적 입력](flutter-predicate-exclusive.md) · [입력 간 의존성](flutter-predicate-required.md) · [모드와 타입](flutter-predicate-modes.md) · [상태와 진단](flutter-predicate-lifecycle.md) |
| 소비 경로 | [선언의 사용처](flutter-consumers.md) · [생성자 입력과 필드 읽기](flutter-field-uses.md) · [재정의와 수신자 검사](flutter-dispatch.md) · [공식 예제와 테스트의 입력 사용](flutter-sample-uses.md) · [간접 읽기와 읽기 미확인 필드](flutter-field-review.md) · [효과 확인이 남은 입력](flutter-use-gaps.md) · [사용처 검증 시나리오](flutter-use-scenarios.md) |
| 값 전달 | [호출과 수신자를 지나는 값](flutter-handoffs.md) · [입력 경로 선택과 열 설명](flutter-handoff-fields.md) · [분기를 찾지 못한 입력](flutter-handoff-limits.md) · [비교 범위와 나머지 피연산자](flutter-handoff-operands.md) · [API 경계를 넘는 값의 검증 사례](flutter-handoff-cases.md) |

## 그리기와 상태

| 주제 | 문서 |
| --- | --- |
| 수신자 조회 | [수신자별 구현 찾기](flutter-implementations.md) · [수신자 표와 일관성 검사](flutter-implementation-fields.md) · [매개변수 식별, 기본값과 타입 축소](flutter-implementation-types.md) · [최초 참조 경로가 비어 있는 입력](flutter-implementation-unread.md) · [외부 재정의의 매개변수 근거](flutter-implementation-samples.md) · [본문에서 읽지 않는 인수의 검증 사례](flutter-implementation-effects.md) · [수신자와 호출 검증 사례](flutter-implementation-cases.md) |
| 추가 근거 | [효과를 추가로 확인할 선언](flutter-effect-checks.md) · [선언을 사용하는 추가 공식 소스](flutter-extra-callers.md) · [게터, 설정자와 효과 측정](flutter-accessors.md) · [효과와 재조회 시나리오](flutter-effect-scenarios.md) |
| 소스 영역별 | [효과 확인 · 엔진과 그리기](flutter-effect-engine.md) · [효과 확인 · 제스처와 시맨틱](flutter-effect-input.md) · [효과 확인 · Material과 Cupertino](flutter-effect-design.md) · [효과 확인 · 위젯 트리와 컨트롤](flutter-effect-widgets.md) · [효과 확인 · 페인팅과 렌더링](flutter-effect-render.md) · [효과 확인 · 기반 기능, 서비스와 도구](flutter-effect-services.md) · [효과 확인 · 모바일 진입점 밖](flutter-effect-other.md) |
| 배치와 그리기 | [레이아웃 근거](flutter-layout.md) · [스크롤과 슬리버 기하](flutter-scroll.md) · [텍스트, 글꼴과 행 지표](flutter-text.md) · [그리기, 그림 기록과 리소스](flutter-paint.md) · [애니메이션과 프레임 근거](flutter-motion.md) |
| 테마와 환경 | [테마 결정 과정](flutter-themes.md) · [테마 입력 색인](flutter-theme-index.md) · [색과 서체의 출처별 결정](flutter-palette.md) · [이름 있는 색상 비교](flutter-swatches.md) · [뷰와 화면 환경 입력](flutter-environment.md) · [글자 확대와 변경 알림 경계](flutter-scaling.md) · [환경 비교 시나리오](flutter-environment-scenarios.md) |

## 상호작용, 언어와 네이티브 연결

| 주제 | 문서 |
| --- | --- |
| 상태와 수명 주기 | [요소 식별과 상태 소유권](flutter-identity.md) · [상태 소유자 색인](flutter-state-index.md) · [앱 생명주기, 프레임 전달과 리로드](flutter-lifecycle.md) · [상태 복원과 보존 경계](flutter-restoration.md) · [복원 선언 색인](flutter-restoration-index.md) · [식별, 생명주기와 복원 시나리오](flutter-lifecycle-scenarios.md) |
| 리소스 | [모바일 자산 구성과 조회](flutter-assets.md) · [이미지 선택, 디코딩과 캐시 근거](flutter-images.md) · [글꼴 선택과 텍스트 배치 근거](flutter-fonts.md) · [아이콘 식별, 글꼴과 변형](flutter-icons.md) · [애니메이션 아이콘 경로](flutter-animated-icons.md) · [프래그먼트 프로그램과 필터 근거](flutter-shaders.md) · [Compass 자산과 반복 항목 식별](flutter-compass-assets.md) · [자산 시나리오](flutter-resource-scenarios.md) |
| 접근성과 터치 | [접근성 계약](flutter-semantics.md) · [입력과 접근성 상호작용 검사](flutter-input.md) · [모바일 상호작용 추적](flutter-interaction.md) · [모바일 포인터 패킷](flutter-pointers.md) · [감지 위젯과 인식기 인벤토리](flutter-detectors.md) · [제스처 판정과 경계](flutter-recognition.md) · [탭·드래그·밀어내기·순서 변경](flutter-drag.md) · [모바일 상호작용 시나리오](flutter-interaction-scenarios.md) |
| 물리 키보드와 포커스 | [하드웨어 키 이벤트](flutter-key-events.md) · [논리 키 식별자](flutter-logical-keys.md) · [물리 키 식별자](flutter-physical-keys.md) · [모바일 단축키](flutter-shortcuts.md) · [포커스와 순회](flutter-focus.md) |
| 편집 | [모바일 텍스트 편집](flutter-editing.md) · [키보드 설정과 반환 액션](flutter-keyboard.md) · [텍스트 입력 연결과 델타](flutter-ime.md) · [편집 동작과 비동기 결과](flutter-edit-actions.md) · [자동 완성 힌트와 그룹](flutter-autofill.md) · [편집 단위·필터·길이 제한](flutter-formatting.md) · [폼 상태와 검증](flutter-forms.md) · [편집 증거](flutter-edit-evidence.md) · [편집 시나리오](flutter-edit-scenarios.md) |
| 언어와 지역 | [로케일 결정과 변경](flutter-locales.md) · [번역 클래스](flutter-locale-index.md) · [메시지 키와 치환](flutter-messages.md) · [앱 메시지](flutter-app-locale.md) · [날짜·숫자·복수형 데이터](flutter-formats.md) · [날짜·시각 컨트롤](flutter-calendars.md) · [로케일·달력 시나리오](flutter-locale-scenarios.md) |
| 패키지 변경 | [패키지와 로케일 차이](flutter-packages.md) · [호환 테마와 대리자](flutter-compatibility.md) · [독립 패키지의 대비와 표현형 버튼](flutter-expressive.md) · [패키지 선언 변경](flutter-package-deltas.md) · [변경된 Flutter 패키지 선언의 소비자](flutter-package-consumers.md) · [패키지가 컨트롤에 미치는 영향](flutter-package-effects.md) · [패키지 검증 시나리오](flutter-package-scenarios.md) |

## 선언 라이브러리별 인수 표

| 주제 | 문서 |
| --- | --- |
| 네이티브 호출 | [모바일 경계 인수 색인](flutter-native-arguments.md) · [시스템 채널 목록](flutter-channel-index.md) · [채널 메서드 대조](flutter-channel-methods.md) · [모바일 채널 근거](flutter-channels.md) · [모바일 플러그인 선택과 등록](flutter-plugins.md) · [Compass 플러그인 경로와 화면 효과](flutter-compass-plugins.md) |
| 내장 콘텐츠 | [플랫폼 뷰와 모델 경계](flutter-platform-views.md) · [Flutter의 Android 뷰 합성](flutter-android-views.md) · [안의 UIKit 뷰](flutter-uikit-views.md) · [외부 텍스처 근거](flutter-textures.md) · [네이티브 경계 시나리오](flutter-native-scenarios.md) |
| `material` | [`material A–C`](flutter-args-material-a-c.md) · [`material D–I`](flutter-args-material-d-i.md) · [`material J–R`](flutter-args-material-j-r.md) · [`material S`](flutter-args-material-s.md) · [`material T–Z`](flutter-args-material-t-z.md) |
| `widgets` | [`widgets A–D`](flutter-args-widgets-a-d.md) · [`widgets E–K`](flutter-args-widgets-e-k.md) · [`widgets L–P`](flutter-args-widgets-l-p.md) · [`widgets Q–S`](flutter-args-widgets-q-s.md) · [`widgets T–Z`](flutter-args-widgets-t-z.md) |
| `cupertino` · `dart:ui` | [`cupertino`](flutter-args-cupertino.md) · [`dart:ui`](flutter-args-dart-ui.md) |
| `painting` · `rendering` | [`painting`](flutter-args-painting.md) · [`rendering 1`](flutter-args-rendering-1.md) · [`rendering 2`](flutter-args-rendering-2.md) |
| 기타 인수 표 | [`foundation`](flutter-args-foundation.md) · [`gestures`](flutter-args-gestures.md) · [`services`](flutter-args-services.md) · [`animation · physics · scheduler · semantics · web · widget_previews`](flutter-args-others.md) |
