# dui 아키텍처

[English](../en/architecture.md) | [简体中文](../zh-CN/architecture.md) | 한국어

> 번역 갱신 중. 상세 규칙과 검사 명령은 [영어 원문](../en/architecture.md)을 따른다.

<a id="rust-policy"></a>

**DUI 내부에서 Rust로 구현할 수 있는 것은 Rust로 구현한다.** 제품 코드, 런타임 동작, 어댑터, 개발 도구, 생성기, 검증, 테스트와 픽스처에 모두 적용한다. 가능한 곳에서는 Rust를 WebAssembly로 컴파일한다. 자동 생성한 바인딩을 우선한다. 호스트나 공식 도구가 다른 언어를 요구하면 해당 언어로는 진입점과 값 전달만 구현하고 이유를 PR에 기록한다. 기존 비 Rust 코드는 이전 대상이다. 플랫폼과 관계없이 필요한 코드는 길어지더라도 모두 옮기고, 쓰지 않는 코드는 옮기지 않고 삭제한다(2026-12-30 결정). 기존 경로를 제거하기 전에 동등성을 검증하고 알려진 차이는 실제 플랫폼과 대조한다. 개발자 앱은 자체 빌드 산출물을 실행한다.

현재 커밋을 기준 브랜치와 비교하려면 `cargo run --locked -p dui-check -- rust-policy origin/main`을 실행한다. PR 검사는 이름 변경을 포함해 새 `.mjs` 경로를 거부한다. `.mjs`를 삭제하는 변경에서는 로직을 Rust로 직접 이관하고 실행용 `.mts`를 추가하지 않는다. 타입 선언(`.d.mts`)은 허용한다. 기존 TypeScript 파일로 로직을 옮겨도 이관으로 인정하지 않는다. 검토자는 호스트 바인딩이 꼭 필요한지, Rust로 구현할 로직이 남아 있는지 확인한다.

`npm ci --prefix fixtures/toggle` 다음에 `npm run check:capture`를 실행해 Vite 배포 빌드와 계측 빌드, 경로 탐색을 검증한다. Rust 도구가 저장소의 TypeScript 컴파일러로 어댑터를 컴파일한 뒤 생성된 모듈을 불러온다. `cargo test --locked -p dui-check --example vite-probes`로 Node VM에서 실제 브라우저 런타임의 대기 중인 타이머를 검사한다.

<a id="web-dependencies"></a>

**Web 동작은 원칙적으로 dui가 Rust로 직접 구현한다(2026-12-28 결정).** 기존 의존성은 유지한다. 통상적인 Web API 작업마다 외부 대안을 조사할 필요는 없다. dui는 Web API 바인딩과 동작, DOM과 이벤트 생명주기, 상태 전이, CSS 해석과 모델 변환, 레이아웃과 렌더링 모델, 빌드와 핫 리로드 연동, 결정론과 실행 제어를 담당한다.

직접 구현하고 유지하는 비용이 매우 높고 표준화된 입출력으로 분리할 수 있는 독립 영역에서만 새 의존성을 검토한다. GPU와 셰이더 처리, 글꼴 셰이핑, 코덱, 국제화, JavaScript 엔진 등이 해당한다. GPU 백엔드에 그리기 연산을 맡겨도 WebGL과 WebGPU의 바인딩, 상태, 유효성 검사, 오류와 결과 읽기 동작은 dui가 담당한다.

상위 프로젝트가 안정적으로 유지보수되고 통합, 업데이트, 호환성 관리의 장기 비용이 직접 구현하고 유지하는 비용보다 낮을 때만 새 의존성을 채택한다. PR에 지원 중인 릴리스나 유지보수 브랜치, 주요 버그와 보안 문제 대응, 도구 체인과 플랫폼 호환성 관리 등 근거의 날짜와 링크를 남긴다. 인기나 최근 커밋 한 건만으로 판단하지 않는다. 일률적인 기간 제한도 두지 않는다. 관리가 부실하거나 근거가 부족하거나 직접 유지하기가 더 쉬우면 Rust로 구현한다.

의존성을 추가로 제안할 때는 경계와 비용을 설명하고 성능을 측정하며 [클린룸 규칙과 출처](../../CONTRIBUTING.md#2-clean-room-rule), [직접·전이 의존성의 라이선스](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation)를 확인한다. 고정 입력, 격리, 네트워크 차단, 자원 한도, 브라우저 없는 기본 실행과 외부 Node가 필요 없는 단일 바이너리 목표를 유지한다. 제품 CLI와 독립 브라우저로 동작을 검증한다. [Web 전체 승인 기준](roadmap.md#web-qualification)은 그대로 적용한다. 라이브러리나 데모로 지원을 판정할 수 없다. 위 예시는 도입 승인이나 라이선스 예외를 뜻하지 않는다.

<a id="layout-text-data"></a>

**레이아웃용 텍스트 데이터.** [Rust 생성기](../../tools/check/examples/text-data/main.rs)는 각 입력을 [고정된 해시](../../tools/check/examples/text-data/pins.rs)와 대조한다. `dui-layout`은 `rules/text`에 저장된 단어 사전과 하이픈 규칙을 읽는다. 원본을 내려받는 작업은 생성기에서만 수행한다. 로컬 사본을 검증하려면 원본 `<script>dict.txt`와 `hyph-<name>.tex` 파일을 `DIR`에 넣고 아래 두 명령을 실행한다. `--from DIR`을 빼면 고정된 버전의 파일을 HTTPS로 내려받는다. `--check`를 빼면 검증을 마친 뒤 선택한 데이터와 라이선스 고지를 다시 생성한다.

```sh
cargo run --locked -p dui-check --example text-data -- words --from DIR --check
cargo run --locked -p dui-check --example text-data -- hyphenation --from DIR --check
```

[모듈 경계와 버전](modules.md)

<a id="engine-boundaries"></a>

**재사용 가능한 엔진 경계**([구현 순서](roadmap.md#web-implementation-order), [#2180](https://github.com/de-novo/dui/issues/2180)). 현재 `dui-core`는 순수한 판단과 버전 데이터를 담당하고 `dui-ports`는 통합 인터페이스를 정의한다. `dui-css`는 스타일을 해석하고 `dui-layout`은 배치를 계산한다. Web 워커에는 Wasm으로 컴파일한 Rust 규칙과 함께 Node와 jsdom이 남아 있다. 아래 계약에 따라 실제 화면에 필요한 부분부터 독립적으로 테스트할 수 있는 Rust 모듈로 분리한다. 독립된 사용처나 의존성 경계 때문에 필요할 때만 크레이트를 만든다.

| 책임 | 계약 |
|---|---|
| JS 실행 | 주어진 빌드를 정해진 한도 안에서 실행한다. 해당 리비전의 완료, 실패 또는 취소를 보고한다. |
| DOM과 이벤트 | 실행 중인 노드, 콜백 식별 정보, 포커스와 이벤트 큐는 런타임에 둔다. 관측 결과와 출처를 값으로 제공한다. |
| 리소스와 상태 | 교체 가능한 런타임 바인딩을 통해 시간, 난수 시드, 입력 동작, 기록한 응답과 범위가 한정된 저장소를 제공한다. 기본 실행은 결정론적으로 유지하고 네트워크를 차단하며 자원을 제한한다. |
| CSS | 관측한 사실에 따라 컴파일된 선언을 해석한다. 누락된 값과 출처를 보존한다. |
| 레이아웃과 텍스트 | 모델 입력과 명시된 측정값으로 공통 상자 기하 정보, 줄바꿈과 텍스트 위치를 계산한다. |
| 렌더링 | 주어진 위치에 버전 모델을 그린다. 그릴 수 없는 항목은 따로 보고한다. |

기존 `Host` 포트는 개발자의 빌드나 서버를 나타낸다. 런타임 바인딩은 어댑터 안에 둔다. `TypeOracle`, `Host`, `Renderer`와 6절의 단방향 의존성, 단일 `dui` 바이너리를 유지한다. 후보 추출, 탐색 정책, 카드와 보고서는 실행 엔진 밖에 둔다. 향후 브라우저나 편집기도 이 계약을 재사용할 수 있다. 이번 결정으로 새 실행 모드를 추가하지 않는다.

제어된 입력과 그 출처([#1753](https://github.com/de-novo/dui/issues/1753))부터 시작한다. 실행 관측을 재현 가능한 상태 전이([#2043](https://github.com/de-novo/dui/issues/2043))로 변환한다. 리비전의 결과를 내보내기 전에 이전 작업의 결과를 거부한다([#1931](https://github.com/de-novo/dui/issues/1931)). 같은 리비전과 입력으로 부분 갱신과 전체 재계산을 비교한다. 상태 식별 정보, 근거, 배치와 그려진 결과까지 대조한다. 각 경계를 독립적으로 검사하고 제공하는 실행 경로에서도 검증한다. 입력 크기, 경과 시간, 최대 메모리와 갱신마다 반복한 작업량을 기록한다. 측정하지 않은 단계는 명시한다.

[상태 추출과 재현](state-machine.md)에서 공통 모델, 탐색 규칙과 검증 사례를 정의한다.

[실행 계약](roadmap.md)은 현재 동작과 전환 목표를 구분한다. `dui-core`는 입출력 없이 같은 입력에 같은 결과를 낸다. `dui-ports`가 경계를 정의하고 CLI가 어댑터를 연결한다. `dui-layout`이 좌표와 텍스트 위치를 결정하고 GPUI는 모델을 그린다.

[결정 사항](../en/architecture.md#4-finalized-decisions-2026-11-20) · [의존성과 검사](../en/architecture.md#6-dependency-direction-and-enforcement) · [작업 절차](workflow.md)

<a id="62-automated-checks-ci-fails-on-any-violation"></a>
### 6.2 자동 검사 중 린트와 코어 순수성

전체 검사 목록은 [영어 원문](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation)에 있다.

- **린트**(`Source style`의 `style-lints` 작업): Clippy가 작업 공간의 모든 crate를 테스트와 예제까지 검사하고 경고가 하나라도 있으면 실패한다. `unwrap_used`는 모든 제품 코드에서, `iter_over_hash_type`은 `dui-core`에서 금지한다. `wildcard_enum_match_arm`은 루트 파일에 적은 crate에서만 금지한다. 아직 막지 않는 것은 [#2996](https://github.com/de-novo/dui/issues/2996)에 적은 crate의 이 린트와, `apps/desktop`, `adapters/render-gpui`처럼 따로 관리하는 Cargo 작업 공간의 모든 린트다. Rust 버전은 고정하고 PR로만 올린다. 로컬에서는 `cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used`와 `cargo clippy --locked --workspace --all-targets -- -D warnings`를 실행한다.
- **코어 순수성**(`npm run check:deps`): `dui-core` 소스에는 단위 테스트를 포함해 `std::fs`, `std::io`, `std::net`, `std::process`, `std::env`, `SystemTime`, `Instant::now`, `thread_rng`, `rand::`를 쓸 수 없다. 글자만 확인하므로 다른 crate를 거친 호출은 찾지 못한다.

<a id="63-project-owned-design-audit"></a>
### 6.3 프로젝트가 제공하는 디자인 검사

Rust 예제 `cli-cases`는 별도 임시 프로젝트에서 실제 CLI 출력을 검사한다. `npm run check:design-audit`로 캡처한 노드를 프로젝트 명세와 비교하고 검사기 실패도 확인한다. `npm run check:box-model`, `npm run check:settle`, `npm run check:query-params`, `npm run check:audit`도 같은 도구를 쓴다. 마지막 두 명령에는 `npm ci --prefix fixtures/toggle`로 예제를 설치한다. 감사에는 빌드한 뷰어 경로 `DUI_GPUI_WEB_DIR`와 Chrome 경로 `DUI_CHROMIUM`도 필요하다.

npm 스크립트 `check:android`, `check:ios`, `check:tui`, `check:p2-rules`, `check:tsx-model`, `check:large-router`, `check:html-model`은 브라우저 없이 `cli-cases`의 다른 검사를 실행한다. `check:electron`, `check:universal-web`, `check:branch-diff`, `check:reliability`, `check:vite7`, `check:map-mocks`, `check:real-api`, `check:ui-sdk-primitives`, `check:radix-nextjs`, `check:auth-pr-diff`, `check:m1`, `check:i18n`, `check:transitions`, `check:fact-overlays`에는 Chrome도 필요하다. `check:comments`, `check:diff`, `check:example`, `check:viewer`, `check:viewer-renders`, `check:map-thumbnails`에는 Chrome과 `DUI_GPUI_WEB_DIR`에 빌드한 뷰어가 필요하다. `check:browserless-map`, `check:hot-reload`, `check:source-inputs`에는 브라우저가 필요 없고, `DUI_GPUI_WEB_DIR`에 빌드한 뷰어만 있으면 된다. `check:jsx-locals`, `check:field-shape`, `check:state-attributes`, `check:factory-defaults`, `check:svg-card-geometry`, `check:shadow-host-boundaries`, `check:astro-hot-reload`는 이 뷰어를 Chrome에서 연다. `check:desktop-search`에는 Chrome이 필요하며 `apps/desktop`도 빌드한다. `check:swift-map`은 Xcode가 있는 macOS에서 실행한다. 열한 검사에는 npm 스크립트가 없다. `cargo run --locked -p dui-check --example cli-cases -- web-frameworks ASTRO_DIR`은 프레임워크 앱 네 개를 빌드해 Chrome으로 캡처하고, `-- compose`는 `ANDROID_SERIAL`로 지정한 일회용 Android 에뮬레이터에서 스위치를 누른다. `-- map-url`은 실행 중인 서버를 Chrome으로 탐색하고, `-- project-hot-reload --binary DUI --project DIR --entry FILE --edit-file FILE --token TEXT`는 임의 프로젝트의 소스 수정이 반영되는 시간을 잰다. `-- responsive-preview`는 `npm ci --prefix fixtures/replay` 후 Chrome에서 실행 중인 렌더러의 중단점을 바꾸고, `-- native-map-viewer ARCHIVE`는 네이티브 소스 지도의 아카이브를 뷰어에서 연다. `-- viewer-links`는 큰 라우터의 링크를 키와 클릭, 탭으로 따라간다. `-- viewer-at-rest`는 건드리지 않은 지도가 카드를 모두 그린 뒤 그리기를 멈추는지 확인한다. `-- quickstart INSTALLED DEVELOPMENT`는 두 `dui` 프로그램으로 README의 순서를 실행한다. `-- source-preview-map`은 Swift 6과 Kotlin 2가 필요하며 컴포넌트 미리보기를 뷰어에서 연다. `-- native-map T3CODE ORCA COMPASS`는 고정한 버전의 앱 세 개를 소스에서 지도로 만든다.

macOS 워크플로는 고정한 iOS 예제에 `cargo run --quiet --locked -p dui-check -- swift-map-summary MAP GRAPH_COPY`를 실행한다. `HA_IOS_COMMIT`에는 고정 리비전을, `GITHUB_STEP_SUMMARY`에는 비공개 파일을 지정한다. 명령은 진단을 기록하고 그래프를 복사한 뒤 탐색 결과를 판정한다. 이관 브랜치는 두 파일을 러너에만 보관하고 두 아티팩트 업로드를 모두 건너뛴다. Xcode가 인덱스를 제공한다. 화면 검증에는 별도의 시뮬레이터 증거가 필요하다.

`npm run check:component-preview`에는 Swift 6, Kotlin 2, JDK가 필요하고 브라우저는 필요 없다. 미리보기 픽스처의 지도를 만들고 저장된 상태에서 스위치를 누른다. `npm run capture:component` 뒤에 `-- DIR`을 붙이면 Jetpack Compose로 빌드한 Kotlin 픽스처를 `ANDROID_SERIAL`로 지정한 일회용 Android 에뮬레이터에서 캡처하고, 그림과 출처를 새 폴더에 저장한다.

`dui audit RUN_DIR --design MANIFEST`로 신뢰하는 매니페스트를 명시한 경우에만 프로젝트 코드를 실행한다. 캡처 매니페스트에 다음 필드를 추가한다.

```json
{ "designSpec": "./tokens.json", "plugins": ["./token-check.mjs"] }
```

경로는 매니페스트 디렉터리 안의 파일을 가리켜야 한다. Rust가 매니페스트와 저장한 보고서를 읽는다. 렌더 트리가 비어 있지 않은 검증된 셀마다 그 디렉터리에서 매니페스트 순서대로 각 플러그인을 한 번씩 실행한다. 실제 경로가 `.mjs`로 끝나는 플러그인만 CLI가 Node.js로 실행한다. 다른 실행 파일은 직접 실행하며 자체 런타임이 필요할 수 있다. 플러그인은 호출자의 로컬 권한으로 실행된다. 호출마다 표준 입력으로 JSON 객체 하나를 받고 표준 출력으로 JSON 객체 하나를 보낸다. 표준 출력과 표준 오류의 합계 한도는 8 MiB다.

- 입력에는 `version`(1), `index`(0부터 시작하는 셀 위치), `path`, `width`, `state`, `locale`, `scenario`, `renderTree`, `keyboard`, `dismissal`, `designSpec`이 들어간다. `keyboard`와 `dismissal`은 근거가 없으면 `null`이다. `designSpec`은 설정한 `path`와 `content`를 갖는다. `.json`은 JSON으로, `DESIGN.md` 같은 파일은 UTF-8 텍스트로 읽는다.
- 출력에는 `findings`가 필요하며 미검증 사유 목록인 `unverified`를 추가할 수 있다. 각 항목에는 `rule`, `severity`(`info`, `warning`, `error`), `nodeId`, `rect`, `summary`, `measured`, `expected`가 필요하다. `specRef`는 선택 사항이다. 노드 ID와 사각형은 캡처에서 같은 노드와 일치해야 한다.
- 커버리지 보고서의 `designAudit`에 셀 위치와 플러그인 경로가 들어간다. 정상 통과 시 종료 코드는 0, 발견 사항이나 근거 누락은 5, 잘못된 설정은 2, 플러그인 실행 실패나 잘못된 응답, 30초 시간 초과는 3이다.

[예제 검사기](../../examples/design-audit/token-check.mjs)는 [프로젝트 명세](../../examples/design-audit/tokens.json)에서 태그, 계산된 스타일 속성과 토큰을 읽는다. 계산된 스타일 문자열과 6자리 sRGB 16진 색상을 비교한다.

```sh
dui run examples/design-audit examples/design-audit/dui.json ./capture
dui audit ./capture --design examples/design-audit/dui.json
```

`cargo test --locked -p dui --test design_audit_cli`로 [실행형 플러그인 테스트](../../crates/dui/tests/design_audit_cli.rs)를 실행한다. Rust 검사기를 빌드한 뒤 CLI의 `PATH`를 비우고 플러그인 호출과 보고서, 종료 코드를 확인한다.
