# 모듈 경계와 버전

[English](../en/modules.md) | [简体中文](../zh-CN/modules.md) | 한국어

각 행은 하나의 책임을 나타내며 한 크레이트가 여러 역할을 맡을 수 있다. [의존성 규칙](architecture.md#engine-boundaries)과 `dui-ports`의 세 인터페이스(`TypeOracle`, `Host`, `Renderer`)를 유지한다. 독립 소비자나 의존성 경계가 필요할 때만 크레이트를 분리한다.

| 모듈 | 구현 위치 | 책임과 검사 |
|---|---|---|
| 공통 모델 | `dui-core`, `dui-expand` | 사실을 검증하고 모델을 결정적으로 확장한다. 잘못된 참조를 거부한다. |
| 소스 분석 | `dui-lang-html`, `dui-lang-typescript` | 후보와 위치를 추출한다. 타입이 없을 때를 검사하고 관측과 후보를 구분한다. TypeScript에서 Rust는 유효한 질의 중 처음 2048개를 파일별로 묶고 호출자의 메타데이터를 복원한다. 스냅샷 갱신을 계획하고 UTF-8과 UTF-16 오프셋을 변환하며 파서 오류를 덮는 타입 전용 구간을 합치고 모듈 해석 결과와 JSX 출처를 선택한다. Rust는 검사기 응답을 깊이와 크기가 제한된 값 구조로 변환하고 상수 별칭을 추적하며 JSON 증거를 대조하고 저장소와 fetch 사실을 기록한다. 타입은 프로젝트의 공식 컴파일러만 판정한다. Node 호스트는 활성 스냅샷과 컴파일러 객체를 보유하고 요청 단위로 핸들을 제공하며 ECMAScript Unicode 속성, 로캘 정렬과 프로세스 표본을 제공한다. Rust는 메모리를 합산하고 요청 전체에 하나의 제한 시간을 적용한다. `dui scan`의 사실도 Rust가 읽는다. 그 호스트인 `adapters/typescript/compiler-host.mts`는 활성 컴파일러를 보유하고 핸들로 받은 호출에 답하기만 한다. `npm ci` 후 `cargo test --locked -p dui-lang-typescript --lib semantic_oracle`과 `cargo test --locked -p dui-lang-typescript --test compiler_parse_resolve --test route_outlets`를 실행한다. [#2271](https://github.com/de-novo/dui/issues/2271) |
| 실행 런타임 | `dui-render-browserless`, `adapters/browserless-execute` | DOM, 이벤트, 큐를 관리한다. 실행 한도, 실패, 취소를 검사한다. 가져오기가 거부된 뒤 같은 모듈의 새 버전으로 최신 결과가 복구되는지 검사한다. 다른 스크립트의 오류는 유지한다. Rust는 응답 유형을 검사하고 해결되지 않은 가져오기를 추적한다. 호스트는 각 예외를 해당 세대와 연결한다. Unix에서는 Rust CLI가 워커마다 별도 프로세스 그룹을 관리한다. CLI를 강제 종료하면 실행 중인 빌드 서버 진입점과 시작 도중 서버가 중단된 페이지가 2초 안에 종료되는지 검사한다. `TMPDIR`에 심볼릭 링크가 있어도 서버 워커의 `HOME`은 쓰기가 허용된 전용 디렉터리와 같은 물리 경로를 사용해야 한다. Rust는 만료 시각과 등록 순서로 서버 타이머를 처리하고 호스트 작업 중에는 가상 시간을 멈추며 반복 콜백 횟수를 제한한다. Node는 실제 콜백, 비동기 컨텍스트, 코덱 훅을 유지한다. `cargo test --locked -p dui-render-browserless --lib server`로 규칙과 빌드된 진입점을 검사한다. 두 워커 모두 호스트에 세 번 제어를 넘긴다. Rust는 메모리 압박이 생기면 그때부터 마지막 차례까지 수집을 요청하며 마지막에는 항상 수집한다. 수집 후 힙과 외부 메모리의 최종 합계가 한도를 넘을 때만 실패한다. 두 보고서 모두 최댓값을 처음 기록한 표본을 유지한다. 갱신으로 문서를 열었을 때 남은 공간의 50%를 쓰면 문서 워커는 2초 동안 새 입력이 없을 때 재시작한다. 75%에 도달하면 즉시 재시작한다. Rust는 네 가지 압축·해제 코덱 쌍의 바인딩을 생성한다. 호스트는 진행 중인 쓰기와 플러시를 추적해 두 읽기 사이에 타이머가 실행될 수 있게 한다. 서버, 문서, 선택적 참조 캡처는 초기 시각과 시드 기반 값에 같은 Rust 규칙을 사용한다. 각 호스트는 읽기 위치를 따로 유지하고 네이티브 바인딩을 설치한다. Rust는 두 서버 인터페이스에 전달할 최종 메서드, 헤더, 쿠키, 쿼리 교체 값, 출처와 기록된 경로 일치 규칙을 작성한다. Node는 빌드에서 나온 정규식을 적용하고 URL, 요청, 응답과 스트림을 연결한다. Rust가 서버 생성 계약을 준비하고 선언된 서버 리소스를 분류한다. 절대 URL에 응답이 없다고 명시한 경우에도 경로에 대한 응답보다 우선한다. Rust는 경로, 열기 플래그, 자산 이름이 제한된 루트 안에 머무는지 판단한다. Rust는 소스 맵을 해독하고, 개발자가 작성한 파일인지 판단하며, 각 요소의 출처를 분류한다. Node는 파일을 읽고, 호스트는 살아 있는 요소를 보관한다. Node가 링크를 확인하고 실제 내보내기 값을 불러오며 호스트 입출력을 연결한다. Rust가 선언된 리소스 응답을 선택하고 요청과 GraphQL 증거를 확인하며 인라인 로드의 크기를 제한한다. 실행 중인 페이지는 로컬 빌드 자산과 범위가 지정된 갱신을 요청할 수 있다. 응답이 없는 fetch는 외부 연결을 열지 않는다. Node가 실제 응답과 신호, 페이지 이벤트를 연결한다. |
| 상태 머신 | `dui-core::state_machine`, `dui-app::explorer` | 코어가 전이를 구성하고 앱이 탐색을 조율한다. 같은 화면에서 갈라지는 이력을 재현한다. |
| 스타일 엔진 | `dui-built-css`, `dui-css`, `dui-remote-cache` | 빌드된 선언을 해석한다. 캐스케이드 결과와 미해결 값을 검사한다. |
| 레이아웃 엔진 | `dui-layout`, `dui-layout-reads` | 배치와 글자 위치를 계산한다. 측정값을 처음부터 실행한 결과와 비교한다. |
| 렌더러 | `adapters/render-gpui` | 재배치 없이 모델 좌표에 그린다. 픽셀을 비교하고 그릴 수 없는 항목을 기록한다. |
| 플랫폼 어댑터 | `dui-native-map`, `dui-loopback`, `adapters/native-map` | 네이티브 입력을 변환하거나 로컬 응답을 얻는다. 출처와 호스트 제한을 확인한다. |
| 브라우저 연결 | `dui-chromium` | 명시적으로 켠 캡처와 개발 검사를 위해 Chromium을 찾아 시작하고 명령을 보낸다. 끊긴 연결, 잘린 응답, 거부된 명령을 검사한다. |
| 뷰어 | `apps/desktop`, `adapters/render-gpui/src/viewer`, `crates/dui/src/viewer` | 선택과 리비전을 관리한다. 데스크톱과 WebAssembly에서 최신 화면을 각각 검증한다. |
| 저장소 | `dui-storage` | 실행 결과와 캐시를 저장한다. 업그레이드와 과거 실행 다시 열기를 검사한다. |
| CLI / MCP | `dui`, `dui-app` | CLI가 어댑터를 연결하고 앱이 실행 절차를 조율한다. 명령과 도구 출력을 검사한다. |
| 검증 | `tools/check`, `tools/live-check` | 독립 근거와 대조한다. 의도한 불일치와 오래된 결과를 탐지하는지 검사한다. |

실측 룩 생성기를 실행하기 전에 Rust의 `wasm32-unknown-unknown` 대상을 설치하고 `npm run build:native-map`을 실행한다. Rust 예제 `look-tools`는 Apple 측정값을 읽고 색상 토큰을 검사하며 틴트를 추론한다. 기록된 측정값으로 UIKit 페이지 점, 페이지 표시기, 새로고침 표시기, 스크롤 막대와 텍스트 커서를 생성한다. UIKit 세그먼트, AppKit 상자, 행 선택 영역, 이미지 프레임, 텍스트 영역, 상태 항목, 슬라이더, 진행 막대와 진행 링을 만들고 두 표에서 비활성 색상과 모션 조건을 확장한다. Rust는 UIKit 패널의 생성 순서를 정하고 불투명한 시스템 색상을 선택하며 알림창, 액션 시트, 메뉴, 팝오버, 사전 및 글꼴 패널, 붙여넣기 버튼, 공유 시트, 파일 선택기와 문서 시작 화면을 생성한다. Rust는 나머지 하단 시트, 색상 선택기와 텍스트 서식 항목을 생성한 뒤 측정값에 따라 분할 화면, 내비게이션 배경과 휴대전화 및 태블릿 탭 스타일을 적용한다. Rust는 Apple 컨트롤의 크기별 변경 사항을 판정하고 실측 글리프 레이어를 조립한다. AppKit 그림자 분포와 버튼 상태를 계산하고 색상을 검증하며 UIKit 행과 스테퍼 스타일을 생성한다. TypeScript 바인딩은 표와 측정값을 JSON으로 Rust에 전달한다. 예제 [`apple-looks`](../../crates/dui-native-map/examples/apple-looks.rs)는 iPhone과 Mac Catalyst 사례의 병합, 줄 높이와 틴트 음영을 포함한 UIKit 표와 AppKit 표 전체를 Rust로 생성한다. Mac에서는 다른 틴트로 호스트의 사례를 그리고 달라지는 색상도 기록한다. Node와 Wasm 빌드가 필요 없다. `cargo run -p dui-native-map --example apple-looks -- uikit`를 실행하면 파일을 쓰지 않고 생성한 표를 저장된 표와 비교한다. [`gtk-looks`](../../crates/dui-native-map/examples/gtk-looks.rs) 예제는 같은 방식으로 `adwaita`와 `gtk` 표를 만들고, GTK 호스트가 측정한 사실, 그림에서 읽은 값과 애니메이션 곡선을 기록한다.

Rust는 기록된 측정값으로 AppKit 열 브라우저, 눈금자, 스크러버를 생성한다. `cargo run -p dui-native-map --example apple-looks -- appkit`를 실행하면 파일을 쓰지 않고 전체 표를 비교한다.

Rust AppKit 생성기는 측정된 경계에서 펼침 표시, 경로 화살표와 규칙 편집기 버튼을 계산한다. 테스트는 글리프 13개를 기록된 AppKit 표와 비교한다.

Rust 예제 `android-looks`는 기록된 측정값으로 Android 프레임워크 컨트롤과 Material Components의 두 디자인, 곧 Material 3와 그 이전 디자인, 그리고 Jetpack Compose의 룩을 생성한다. `cargo run -p dui-native-map --example android-looks --`에 `android-views`, `android-material`, `android-material2`, `compose` 중 하나를 주어 실행하면 파일을 쓰지 않고 해당 표를 기록된 표와 비교한다. 예제 `native-map-tools`의 테스트는 모든 플랫폼 변환기를 툴킷에서 기록한 측정값과 대조한다. 이 예제의 Wasm 빌드를 Node 프로세스 하나(`adapters/native-map/widget-proofs.mts`)로 호출한다. `npm run build:native-map`으로 빌드한 뒤 `cargo test -p dui-native-map --example native-map-tools`를 실행한다.

`cargo run --locked -p dui-check -- borrowed-controls`로 상위 룩에서 상속한 컨트롤을 확인한다. `--write`를 추가하면 `scripts/platforms/borrowed-controls.json`을 갱신한다. 새로 미검증 상태가 된 컨트롤이 있으면 갱신을 거부한다. CI는 전체 목록을 기록된 파일과 대조한다.

`cargo test --locked -p dui-check --example apple-proofs`로 기록된 심벌 모드와 AppKit 및 Catalyst 측정 단위를 검증한다. 실시간 비교에는 SDK 증거와 기존 Node 모델 변환기가 필요하다.

Rust 예제 `gpui-pictures platform`은 dui가 그린 플랫폼 컨트롤을 각 호스트의 기록된 그림과 비교한다. 텍스트와 그 색, 위치를 판정하고, 그림이 증명하는 내용은 `--proofs`로 기록한다. `--metric-lengths`는 다른 단위로 쓴 길이를 다시 실행한다. `gpui-pictures sizes MODELS`는 AppKit 컨트롤이 스스로 차지하는 크기를 검사하며 macOS에서만 실행된다. 네이티브 입력 변환기는 아직 `adapters/native-map/widget-proofs.mts`를 거쳐 Node에서 실행된다. 측정한 위젯 정보로 트리를 만드는 일은 Rust가 맡는다. `adapters/render-gpui/scripts`의 스크립트는 Android 레이아웃 검사, 기록된 증거, 다른 플랫폼 스크립트, Pages 검증에 쓰인다.

Rust 예제 `motion-host`는 Apple 프레임워크의 작은 측정값을 기록한다. Xcode가 설치된 macOS에서 `cargo run --locked -p dui-check --example motion-host -- record NAME --write`에 `copy-delay`, `tile-fade`, `glass-joins`, `continuous-corners`, `swiftui-shapes`, `appkit-frames` 중 하나를 주어 실행하면 픽스처 하나를 갱신한다. `appkit-frames`는 플래그 없이도 파일을 쓴다. `uikit-names`는 콘텐츠 표를 UIKit과 비교하며 아무것도 쓰지 않는다.

iOS 패널의 참조 화면을 수집하려면 Xcode가 설치된 macOS에서 영어가 기본 언어인 시뮬레이터를 부팅하고 `DUI_SIMULATOR`에 해당 UDID를 지정한 뒤 `cargo run --locked -p dui-check --example ios-panels -- capture`를 실행한다. Swift 호스트가 UIKit 패널을 표시한다. 오프라인에서 `cargo run --locked -p dui-check --example ios-panels -- measure`를 실행하면 잘라낸 이미지가 교체되고 iPhone 및 iPad 표가 갱신된다. 밝은 모드나 어두운 모드의 사진이 없으면 이전 측정값을 유지한다. 표에는 기존 출처 식별자가 남는다.

Rust는 기록된 폼과 라디오 그룹의 프레임으로 제목, 컨트롤과 카드 행을 배치한다. 토큰 필드는 크기별 일반 텍스트 기준선과 각 스타일을 비교해 측정한다.

Rust는 기록된 스크롤바의 방향, 손잡이 위치와 불투명도를 확인한 뒤 두 축을 생성한다. 스테퍼는 각 한계값에서 구분선의 색을 따로 유지한다.

Rust는 기록된 네 가지 스타일에서 목록과 섹션의 배치를 계산한다. 테스트는 구분선 위치, 연속 선택 영역, 사이드바 글자색과 배지 위치를 비교한다.

Rust는 표 머리글과 행에 같은 열 측정값을 사용한다. 기록 대조에는 너비를 나누는 열, 계층별 들여쓰기, 선택 영역 연결과 정렬 화살표가 포함된다.

분할 창과 탭 사이드바는 측정한 유리 테두리와 그림자 분포를 공유한다. 대조할 때 글꼴 패널의 별도 그림자도 확인한다.

AppKit 패널 검사는 찾기와 바꾸기 행, 시트 크기, 글꼴 도구와 중요 경고의 그리기 명령을 대조한다.

메뉴 측정값으로 단축키 열, 상태 표시, 팔레트 간격과 팝오버 화살표 위치를 계산한다. 화살표가 중앙을 벗어나면 측정 오류를 반환한다.

AppKit 게이지는 기록된 눈금 크기를 읽고 양방향 임계값을 검사하며 다른 Apple 호스트와 액세서리 모양을 공유한다.

Rust는 공통 크기 측정값으로 AppKit 세그먼트 컨트롤, 분할 버튼과 탭 뷰를 생성한다. 기록된 사례로 콤보 화살표, 창 조명과 각 방향의 페이지 여백을 대조한다.

AppKit 룩 생성기는 기록된 사례에서 서랍 테두리, 스와이프 동작과 제안 목록을 생성한다. `cargo run -p dui-native-map --example apple-looks -- appkit`로 전체 표를 비교한다.

저장소 루트에서 네이티브 렌더러의 요소 경계를 대조한다. 모델에는 `dui layout-boxes`를 사용한다. SwiftUI 비교는 파일만 읽고 2픽셀을 초과하는 차이를 보고한다. 이 진단만으로 픽셀 일치를 입증할 수 없다.

```sh
dui layout-boxes MODEL.json --component ID --width 390 --height 844 --color-scheme light --tree-out tree.json --out web.json
cargo run --locked -p dui-check --example platform-bounds -- compare web.json SwiftUI.json --out report.json
```

## 버전 결정

제품 버전은 `dui` 하나로 관리한다. 루트 워크스페이스와 데스크톱 패키지는 [Cargo.toml](../../Cargo.toml)을 따른다. [GPUI](../../adapters/render-gpui/Cargo.toml) 등 별도 빌드 구성, 픽스처, 내부 도구의 버전은 제품 출시를 뜻하지 않는다. 외부 소비자가 생기고 별도 출시 주기가 필요할 때만 독립 SemVer를 검토한다. 먼저 공개 API, 관리 주체, 호환성 검사를 문서화한다.

[소스 모델](source-model.md) v1과 [탐색 그래프](state-machine.md) v1은 따로 관리한다. 호환되는 추가는 현 형식을 유지한다. 호환성이 깨지면 해당 형식의 버전을 올리고 기존 픽스처를 보존해 이전 리더, 마이그레이션 또는 명시적 거부를 검사한다. 제품 버전만 바뀌면 형식은 유지한다.

[DB 마이그레이션](../../crates/dui-storage/src/migrations.rs)은 순서를 따르고 [MCP 프로토콜](../../crates/dui/src/mcp.rs)은 날짜를 쓴다. 도구 데이터 호환성은 별도로 추적한다. 뷰어 메시지, 저장 아카이브, 독립 소비자가 있는 어댑터 API의 호환성을 깨기 전에 생산자와 리더 버전을 문서화하고 식별자가 없으면 추가한 뒤 버전 간 조합을 검사한다. 내부 Rust 포트는 함께 변경한다.

## 모듈별 근거

PR 근거에 모듈, 플랫폼, 사례, 리비전, 명령, 결과, 공백, 다음 단계를 기록한다. 아래 단계는 그 범위에만 적용한다. 작업 상태는 보드, 생성된 판정은 매트릭스, 출시는 [출시 조건](roadmap.md#release-gate)을 따른다.

- **Planned** — 사례 정의
- **Experimental** — 시제품
- **Implemented** — 실제 제품 경로와 회귀 검사
- **Verified** — 독립 비교
- **Stable** — 지원 리비전과 복구 사례에서 반복 검증.

Rust 2024로 구현한다. Rust 밖에는 필수 호스트 연결부만 둔다. 기존 구현을 제거하기 전에 결과, 실패 동작, 자원 제한, 성능을 대조한다. 아래에서 해당하는 검사와 변경한 크레이트의 테스트를 실행한다.

관측된 GraphQL 요청에 대해 `crates/dui/src/graphql_shape`가 프로젝트 파일을 탐색하고 스키마를 비교한 뒤 요청 순서대로 응답 구조를 증명합니다. 기존 `adapters/graphql-shape/proof.mts` 바인딩은 번들에 포함된 GraphQL 라이브러리를 불러와 파싱, 인트로스펙션, 검증을 수행합니다. `dui`는 세 단계를 각각 직접 자식 프로세스로 실행하고 전체에 CPU 시간 10초를 할당합니다. 확장 데이터가 깊게 중첩되어도 JSON에서 같은 키로 해석되는 `__schema` 표기는 동일한 근거를 제공합니다. 유효한 스키마가 서로 다른 결과를 내면 응답은 미증명 상태로 남습니다. `cargo test --locked -p dui --test browserless_expand_cli graphql_mocks`로 확인합니다.

```sh
npm run check:version
npm run check:deps
npm run support:matrix -- --check
```

상태 프로브는 `crates/dui-lang-typescript/src/instrument`가 프로젝트의 공식 컴파일러가 제공한 위치에 삽입합니다. 소스가 그 위치와 더 이상 맞지 않으면 거부합니다. Vite 호스트는 완성된 텍스트를 받으며 아무것도 파싱하지 않습니다. `crates/dui/src/host/build.rs`가 빌드와 Nitro용 스테이징 사본을 준비하고, `crates/dui/src/universal_web`의 루프백 서버가 정적 결과를 제공합니다. `adapters/vite/host.mts`는 빌드와 플러그인을 프로젝트의 Vite에 전달합니다.

```sh
cargo test --locked -p dui-lang-typescript --lib instrument
cargo test --locked -p dui --bin dui -- host:: universal_web::
npm run check:capture
```

Vite 경로 탐색은 `crates/dui/src/vite_routes`가 담당합니다. 파일을 선택하고 선언을 읽어 캡처 매니페스트를 구성합니다. 바인딩 `adapters/vite/discover.mts`는 지정된 파일을 프로젝트의 Vite로 파싱해 노드를 나열합니다. Vite 7에는 파서가 없으므로 `crates/dui/src/vite_typescript.rs`가 프로젝트의 공식 TypeScript로 파싱하고 노드에 같은 이름을 붙입니다. `crates/dui/src/vite_package.rs`는 설치된 Vite를 찾고 버전을 확인합니다. Vue 경로와 모델은 `crates/dui/src/vue`가 읽습니다. 프로젝트의 Vue 컴파일러는 `adapters/vue/model.mts`를 통해 호출하고, 스크립트와 표현식은 프로젝트의 공식 TypeScript로 파싱합니다.

```sh
cargo test --locked -p dui --bin dui -- vite_routes::
```

`crates/dui/src/vue`에서 Vue 라우트 선택, 템플릿 변환, 표 근거 처리를 수행합니다. 프로젝트 컴파일러 바인딩이 구문 트리를 제공하고 Node가 설치된 로캘에 따라 라우트 이름을 정렬합니다. `crates/dui/src/route_inventory/navigation`은 Svelte와 Angular의 선언형 링크를 해석하고 동적 호출을 불투명한 구문 근거로 기록합니다. `crates/dui/src/route_inventory`의 나머지 코드는 라우트 표를 찾고 모델을 작성합니다. `adapters/vite/route-bridge/src/table.rs`는 WebAssembly로 격리된 워커 안에서 실행 중인 라우트 객체를 읽습니다. `adapters/route-inventory`에는 작은 TypeScript 파일 하나가 남아 있습니다. esbuild는 Node 패키지이므로 `bundle.mts`가 프로젝트에 설치된 esbuild를 호출합니다.

```sh
npm ci --prefix fixtures/web-frameworks/vue
cargo test --locked -p dui --bin dui -- route_inventory::navigation:: vue::tests:: --include-ignored
cargo test --locked -p dui --test framework_route_inventory
```

Astro 페이지 모델은 `crates/dui/src/astro_map`에서 만듭니다. Rust가 정적 빌드를 읽고 각 라우트를 페이지 소스와 연결하며, 정적 텍스트가 정확히 하나만 바뀐 편집만 반영합니다. 그 밖의 편집이 영향을 주는 페이지는 다음 빌드까지 숨깁니다. Node 프로세스는 실행하지 않습니다.

```sh
cargo test --locked -p dui --bin dui -- astro_map
```

<a id="web-worker-evidence"></a>

## Web 워커의 판단 검증

`cargo test --locked -p dui-check --example worker-rules`로 Rust의 판단을 직접 테스트한다. `cargo test --locked -p dui-render-browserless`로 번들에 포함된 워커가 규칙을 어떻게 적용하는지 확인한다.

**Rust로 작성한 브라우저 인터페이스.** `XMLHttpRequest`와 `fetch`는 [page crate](../../adapters/browserless-execute/page)에 Rust로 작성되어 있고 Node 안에서 WebAssembly로 실행됩니다. 페이지는 `Proxy`나 함수를 통해 호출합니다. 둘은 요청의 정보, 상태의 응답, 저장된 파일, 기록을 함께 사용합니다. 실제 `Request`와 `Response` 객체는 엔진에 남아 있습니다. 객체, 오류, 응답은 페이지의 realm에 속하며, 요청을 다시 참조할 수 있는 페이지의 값은 `WeakMap`에 두므로 요청이 수거됩니다. 이 crate는 페이지의 주소에 무엇이 있는지도 찾습니다. 빌드의 파일, 상태의 응답, 또는 기록된 사본입니다. panic이나 trap이 발생하면 실행이 `host-code-failed`로 끝나고 페이지는 이를 잡을 수 없습니다. [생성기](../../tools/check/examples/page-objects.rs)가 `bindings.js`와 `compiled.json`을 씁니다. `cargo run --locked -p dui-check --example page-objects`로 바이트 단위로 비교하고, `-- --test`로 수거와 모든 실패 방식을 검사하며, 변경한 뒤에는 `-- --write`를 사용합니다. 페이지에 보이는 동작은 `cargo test --locked -p dui-render-browserless --test page_network`로 검사합니다.

**Rust DOM에서 실행하는 문서 워커.** `crates/dui-dom`은 [#2749](https://github.com/de-novo/dui/issues/2749)에서 만드는 Rust DOM의 시작이고 `adapters/rust-dom`은 그 JavaScript 쪽이다. 배포하는 워커는 jsdom을 쓰며 이 코드를 담지 않는다. `dui-render-browserless`를 빌드할 때 `DUI_RUST_DOM=1`을 설정하면 이 DOM에서 페이지를 실행한다. 이 빌드는 `adapters/browserless-execute`의 파일을 그대로 쓰되 jsdom 내부를 다루는 파일만 바꾼다. 바꾸는 파일과 대신 쓰는 파일은 `crates/dui-render-browserless/build.rs`의 표에 있다. 아직 만들지 않은 API를 쓰는 페이지는 그 API 이름을 알리며 실패한다. 이 빌드에서는 문서와 page crate의 브라우저 인터페이스가 WebAssembly 모듈 하나다. 빌드가 page crate를 `dom` 기능으로 컴파일하며 그 결과는 커밋하지 않는다. 빌드에는 Rust `wasm32-unknown-unknown` 타깃과 `wasm-bindgen` 0.2.130(`cargo install --locked wasm-bindgen-cli --version 0.2.130`)이 필요하고, 하나라도 없으면 한 줄로 알리고 멈춘다.

```sh
cargo test --locked -p dui-dom
DUI_RUST_DOM=1 cargo test --locked -p dui-render-browserless --lib rust_dom
cargo run --locked -p dui-check --example rust-dom -- suites target/dom-suites
cargo run --locked -p dui-check --example rust-dom -- check target/dom-suites
cargo run --locked -p dui-check --example rust-dom -- compare fixtures/large-router/dist
```

`suites` 명령은 두 DOM에서 문서 워커 테스트를 실행하고 없는 API를 이름별로 나열한다. 마지막 명령은 빌드한 앱의 첫 화면을 두 DOM에서 비교하고 시간과 메모리 외에 다른 값이 있으면 실패한다. 먼저 앱을 빌드한다. `npm ci --prefix fixtures/large-router && npm run build --prefix fixtures/large-router`.

`check` 명령은 이 테스트를 Rust DOM에서만 실행한다. [`rust-dom-failing.txt`](../../crates/dui-render-browserless/tests/rust-dom-failing.txt)에 적힌 테스트만 정확히 실패해야 통과한다. 워크플로 `rust-dom.yml`이 이 명령을 실행한다. 새로 통과하는 테스트가 생기면 같은 풀 리퀘스트에서 그 줄을 직접 지우거나 `check --write target/dom-suites`로 지운다. 줄은 직접 추가하고 풀 리퀘스트에 이유를 적는다. 거부되는 값을 일부러 요청하는 테스트는 파일의 두 번째 구역에 적으며, 이 테스트는 통과해야 한다.

**가져오기 맵.** [Rust 규칙](../../adapters/browserless-execute/rules/import_maps.rs)은 문서의 맵을 병합하고 범위와 지정자를 선택하며 대상 주소를 벗어나는 경로를 거부한다. 성공한 해석 결과는 워커별로 보관한다. 호스트는 JSON 파싱, URL 직렬화, 스크립트 이벤트를 담당한다. 클라이언트 워커를 다시 생성한 뒤 `cargo test --locked -p dui-render-browserless --test import_maps`를 실행한다.

**Canvas 기록.** [Canvas 규칙](../../adapters/browserless-execute/rules/canvas)은 그리기 상태와 경로 인수를 검증하고 아핀 변환을 계산하며 프레임 거부 사유를 선택한다. 워커는 실제 객체를 관리하고 관찰 가능한 JavaScript 변환을 수행하며 래스터화 없이 명령을 기록한다. `cargo test --locked -p dui-render-browserless --test canvas_records`로 번들에 포함된 컨텍스트의 상태와 오류 순서를 확인한다.

**HTTP 본문과 응답.** [교환 규칙](../../adapters/browserless-execute/network/exchange/mod.rs)은 요청 본문 증거의 크기를 제한하고 디코딩하며, 기록된 응답에서 페이지에 보일 필드를 고른다. 기본 콘텐츠 유형을 선택하고 실시간 업데이트의 리디렉션과 헤더를 결정한다. 호스트는 실제 본문, 헤더 목록과 응답 객체를 읽어 바이트와 문자열로 전달한다. `cargo test --locked -p dui-render-browserless --test http_exchange`로 번들에 포함된 워커의 본문 종류, 스트림, 인코딩, 오류와 중단 처리를 확인한다.

**저장소와 페이지 요청.** [저장소 규칙](../../adapters/browserless-execute/rules/storage.rs)은 최초 읽기, 쿠키 경계와 키 비교를 처리한다. [이벤트 스트림 파서](../../adapters/browserless-execute/rules/event_stream.rs)는 미완성 줄과 재연결 상태를 유지한다. [HTTP 규칙](../../adapters/browserless-execute/rules/http.rs)은 요청 메서드와 헤더, 응답 본문과 캐시 지시문을 판정한다. 워커는 실행 중인 객체를 유지하고 이벤트를 전달하며 로컬 응답을 읽는다. Node와 OpenSSL이 있는 환경에서 `cargo test --locked -p dui-render-browserless --test page_network`로 기존 문서 워커와 루프백 픽스처를 검사한다. 이 검사만으로 강제 가비지 컬렉션을 적용한 번들 워커와의 동등성을 입증할 수 없다.

**시드로 만든 키.** [키 규칙](../../adapters/browserless-execute/key-rules/lib.rs)은 애플리케이션의 키, 서명, 암호화된 메시지 가운데 무엇을 바꿀지 정하고 시드에서 값을 계산합니다. 규칙은 OpenSSL의 소수 판정, 다이제스트, 곡선 위의 점이 필요하면 멈춥니다. 호스트는 그 답을 주고 RSA 거듭제곱을 적용하며 살아 있는 키 객체를 보관합니다. `cargo test --locked -p dui-render-browserless --test document_worker seeded_keys`를 실행해 바이트를 기록된 다이제스트와 비교하세요.

**전용 워커.** [워커 규칙](../../adapters/browserless-execute/rules/dedicated.rs)은 수명 주기와 포트의 순서를 정하고, 각 스크립트의 출처를 확인해 없으면 이유를 밝히며, 전역 연산을 나열하고 워커가 보안 컨텍스트인지 결정한다. 거부된 값의 코드를 실행하지 않고 설명할 말을 고른다. 호스트는 VM 컨텍스트, 메시지와 Promise를 보관한다. HTTPS 페이지와 일반 HTTP 페이지에서 각각 blob으로 워커를 시작하고 `isSecureContext`를 페이지와 비교한다. `cargo test --locked -p dui-render-browserless --test dedicated_workers`를 실행한다.

**애플리케이션 오류.** [스택 필터](../../adapters/browserless-execute/application_stack.rs)는 문서와 서버의 호출 스택에서 워커 프레임을 제거한다. 누락된 의존성은 로더만 확인할 수 있다. 가져오기에 실패한 경우와 애플리케이션에서 같은 메시지로 예외를 발생시킨 경우를 비교한다. [문서 규칙](../../adapters/browserless-execute/rules/error.rs)은 두 오류의 출처를 구분한다.

**실행 입력.** [문서 옵션](../../adapters/browserless-execute/rules/options.rs)은 중복 인자 중 처음 등장한 값을 선택한다. 값이 빠지거나 반복될 때 뷰포트와 실행 모드가 어떻게 선택되는지 확인한다. 호스트가 기존 런타임에서 경로를 해석하고 숫자를 변환한다.

**레이아웃 읽기.** 페이지를 열어 자식 요소를 측정하고 같은 경로의 요소를 교체한 뒤 다시 저장한다. 새 보고서를 처음부터 실행한 결과와 비교한다. [읽기 기록](../../adapters/browserless-execute/rules/readback.rs)은 값을 알 수 없었던 읽기 순서를 유지하고 유효 기간이 끝난 조회를 제거한다. 경로로 측정을 요청할 수 있다. [스냅샷 규칙](../../adapters/browserless-execute/rules/rectangles.rs)은 현재 문서에서 근거를 확인한 뒤에만 좌표를 재사용한다. 측정한 값이 0인 경우, 상자가 없는 경우, 응답을 읽을 수 없는 경우를 구분한다.

**기하 정보와 관찰자.** 호스트는 실행 중인 요소를 보관하고 접근자와 콜백을 순서대로 호출한다. Rust가 [사각형이나 측정값](../../adapters/browserless-execute/rules/geometry.rs)을 선택하고 [텍스트 추정치와 지원하는 SVG 경계](../../adapters/browserless-execute/rules/measurement.rs)를 계산하며 [스크롤 위치](../../adapters/browserless-execute/rules/scroll.rs)를 확인한다. 곡선 경로의 극값을 측정할 수 없으면 경계를 미확정으로 남긴다. 스크롤, 스타일 변경, 관찰 대상을 교체하는 콜백의 전후로 [교차](../../adapters/browserless-execute/rules/intersection.rs) 및 [크기 변경](../../adapters/browserless-execute/rules/resize.rs) 알림을 비교한다. 측정 대기 중에는 해당 측정값으로 관찰된 전이를 입증할 수 없다.

**기록 시점.** [시간 선택 규칙](../../adapters/browserless-execute/rules/moments.rs)은 작업이 끝나지 않은 시점부터 이후의 모든 시점을 제외한다. 실행을 마쳤지만 선택지 수가 한도를 넘었다면 마지막 관측이 남는지 확인한다. 실행이 끝나지 않았다면 먼저 완료된 관측과 잘림 보고를 확인한다.

**가상 큐.** [Rust 큐](../../adapters/browserless-execute/rules/tasks.rs)는 실행 예정 시각, 우선순위, 삽입 순서에 따라 작업을 정렬한다. [실행 제어기](../../adapters/browserless-execute/rules/tasks/drive.rs)는 다음 콜백, 포커스 확인 또는 스냅샷을 선택한다. 반복 타이머는 콜백을 호출하기 전에 같은 핸들로 다시 등록한다. Promise 후속 처리에서 해당 핸들을 취소할 수 있다. 실행 한도에 도달하면 대기 중인 작업이 보고서에 남는다. [전달 기록](../../adapters/browserless-execute/rules/delivery/batch.rs)은 완료되거나 취소된 이벤트와 대기 중인 작업 참조를 구분한다. 요청 경로와 데이터는 노출하지 않고 시각과 발생 순번을 기록한다. 워커 호스트는 실행 중인 콜백, 객체, 관찰자를 보관하고 호출자의 실행 영역에서 값을 변환하며 요청된 동작을 수행한다. 리스너가 포커스를 원래 요소로 되돌려도 포커스 확인 중에 등록된 Promise 작업을 실행한 뒤 다음 타이머를 선택한다. 문서별 포커스 확인은 반복 작업과 전체 작업에 각각 한 번씩 집계된다. 한 번에 처리할 수 있는 기본 한도는 반복 작업 512건과 전체 작업 8192건이다. 리스너가 다시 확인을 요청했을 때 어느 한도에 걸려도 예정 시각을 유지하고 대기 중인 작업을 보고한다. 앞선 포커스 확인에서 연쇄 실행 한도에 걸린 타이머도 취소할 수 있다. 확인 자체로 가상 시각이 바뀌지는 않는다. 안정화 후 리스너와 후속 Promise 작업이 변경한 부분은 통합 문서에 시간 의존으로 표시한다. 타이머를 큐에서 꺼낸 뒤 콜백이 시작되기 전에 스냅샷 기록이 실패하면 해당 기록을 재생에 사용할 수 없다. 페이지와 프레임의 타이머 스크립트, 채널 순서, 재생 후 복구를 확인한다.

이미 관찰한 시각에 포커스가 바뀌면 마지막 포커스 확인에서 리스너의 Promise 작업을 마친 뒤 같은 시각의 화면을 완성한다. 기록한 시각을 다시 열어도 같은 변경이 보여야 한다. 포커스 확인과 타이머가 끝나도 별도의 관찰자가 섀도 루트를 계속 관찰한다. 문서에서 분리된 섀도 트리의 변경 기록은 화면의 안정 시각을 늦추지 않는다. 호스트를 다시 연결하면 관찰자가 변경을 반영한다. 기록된 응답을 처리하는 동안이나 그 직후 포커스를 확인할 때 blur 리스너가 대기 중인 요청을 직접 취소할 수 있다. 두 경로 모두 지정한 사유로 요청이 거절된다. 늦은 타이머가 응답 없는 요청의 제한 시간에 도달하면 해당 요청은 대기 상태로 남는다. [포커스 사례](../../crates/dui-render-browserless/src/tests/scheduling/focus.rs)를 참고한다.

**동작 사이의 재생.** 타이머를 시작한 다음, 대기 중인 이벤트가 실행되기 전에 메시지 포트를 닫는다. 다음 화면에서 가능한 동작을 새 실행과 비교한다. [메시지 규칙](../../adapters/browserless-execute/rules/posting.rs)은 전달 시점에 수신 포트를 다시 확인한다. [안정화 규칙](../../adapters/browserless-execute/rules/settling.rs)은 단계 사이에 호스트 콜백과 타이머를 처리하고, 한 단계가 실패하면 마지막으로 완료한 관측을 유지한다. 한 번의 탐색에서 최대 128개 동작을 실행한다.

**재생 대상.** [탐색 규칙](../../adapters/browserless-execute/rules/document/survey.rs)은 실제 트리를 한 번 순회하는 범위를 제한하고, 어떤 id가 대상을 가리킬 수 있는지 정하며, 제외한 요소를 이유별로 센다. [스타일 규칙](../../adapters/browserless-execute/rules/document/painted.rs)은 계산된 값에서 표시 여부, 잘림과 가림을 판단하고, [제스처 규칙](../../adapters/browserless-execute/rules/document/gesture.rs)은 각 이벤트와 그 특성을 고른다. 호스트는 트리를 순회하고 상자를 측정하며 이벤트를 보낸다. 페이지에 같은 id를 가진 요소를 하나 더 추가하고, 대상이 그 id에서 트리 안의 위치로 바뀌는지 확인한다.

**열린 페이지와 따라가는 페이지.** [페이지 규칙](../../adapters/browserless-execute/rules/page.rs)은 시작 단계의 순서와 실패를 정하고, 스크립트를 제공된 파일에 연결하며, 업데이트 클라이언트의 메시지를 식별하고, 로그인 양식을 제출할 수 있는지와 그 결과를 결정한다. 호스트는 요소, Promise와 양식 값을 보관한다. 시작 단계 하나를 실패시키고, 보고서가 그 단계를 밝히는지와 이후 스크립트가 실행되지 않았는지 확인한다.

**시간 측정과 애니메이션.** [시간 기록 조회](../../adapters/browserless-execute/rules/user_timing.rs)는 남아 있는 표식 중 가장 최근 것을 읽는다. 조회 도중 페이지의 접근자가 기록을 바꿀 수 있다. [스크립트 애니메이션 규칙](../../adapters/browserless-execute/rules/effects.rs)은 오프셋을 계산하고 키프레임을 생성하며 완료 후 유지할 효과를 결정한다. [트랙 규칙](../../adapters/browserless-execute/rules/effects/track.rs)은 불투명도 키프레임을 표본 계산용 숫자로 변환한다. 애니메이션을 일찍 끝낸 뒤 이전 화면을 다시 연다. 그 화면에 기록된 시작 시각이 바뀌지 않았는지 확인한다. 사용 중인 Promise, 접근자, 신호와 이벤트 대상은 원래의 JavaScript 실행 영역에 둔다.
