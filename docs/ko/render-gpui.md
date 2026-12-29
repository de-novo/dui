[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/render-gpui.md)을 기준으로 본다.

# GPUI 렌더러

<!-- gpui-column:status:start -->
> 상태: 셀 증명 열 기준 실험 구현(8941개 셀 중 7690개가 증명됨: dui가 그중 5921개의 모델을 Chrome과 같게, 1769개를 플랫폼 호스트의 툴킷과 같게 그림. 0개는 Chrome 그림과 다름. 688개는 Chrome이나 호스트의 그림으로 증명할 수 없으며, 이는 dui가 그것을 그리는지와 무관함. 563개는 placeholder로 그리는 미해결 값)이며, 출시된 GPUI WebAssembly 뷰어(`dui.sh/demo/`, `dui open`)를 제공한다.
<!-- gpui-column:status:end -->

GPUI 렌더러 어댑터는 [`adapters/render-gpui/`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 이 크레이트의 단일 스레드 WebAssembly 빌드는 `dui.sh/demo/`와 `dui open`에서 사용하는 출시된 브라우저 뷰어입니다. 별도로 셀 증명 하네스는 macOS에서 실제 화면에 표시되는 GPUI 창을 열고, 해당 프로세스의 창을 직접 식별하고, macOS `screencapture`로 그 창을 캡처한 뒤 PNG를 sRGB로 변환하고 캡처 배율 기준 픽셀 assertion을 검사합니다. 그 macOS 창 캡처 하네스는 GPUI 페인팅을 재구현한 것이 아니며 기본 `dui` 렌더 경로에도 포함되지 않습니다.

<a id="pages-and-local-archives"></a>
## Pages와 로컬 아카이브

[네이티브와 웹 로더](../../adapters/render-gpui/src/viewer/load.rs)는 모델 선택 로직을 공유합니다. 실행 디렉터리, `graph.json`, `overview.json`, `report.json` 또는 모델을 `--map`에 전달합니다. 웹에서는 단일 아카이브에 `?archive=`, 프로젝트 목록에 `?manifest=`를 사용합니다. 디렉터리 URL은 `graph.json`으로 해석됩니다. 둘 다 지정하지 않으면 뷰어는 `./archive/runs.json`을 조회하고 매니페스트를 사용할 수 없으면 번들 쇼케이스로 폴백합니다.

화면은 자체 모델을 지정할 수 있습니다. 로더는 선언된 `expandedModel`, `source-model.json` 옆의 `expanded-model.json`, 원래 소스 모델 순으로 시도합니다. 실행 그래프는 화면의 `sourceModel`에 확장 모델 파일명을 기록할 수도 있습니다. 확장이 없거나 유효하지 않으면 실행의 원래 모델이 폴백으로 남습니다. 뷰어는 사용하기 전에 모델을 검증하고 프래그먼트 루트를 포함한 완전한 화면 컴포넌트를 `dui-layout`에 전달합니다. 데스크톱에서는 `dui desktop`(`apps/desktop`)이 같은 공유 `dui-layout` 다중 루트 기하와 GPUI 페인터로 `expanded-model.json`을 렌더링합니다. 비교 이미지는 이 선택에 관여하지 않습니다.

Pages는 `dui expand --all-screens MODEL --width PX --height PX --out FILE --scrollbar overlay`로 카드 크기마다 유지한 화면을 한 번씩 확장한다. `--execute-timeout-ms 20000`을 함께 넘겨 화면마다 CPU 시간을 기본 10초 대신 20초까지 쓸 수 있게 한다. 이 명령은 같은 디렉터리의 `source-inputs.json` 기본 상태를 사용한다. `graph.json`의 선택적 `viewportModels` 배열은 정확한 `width`와 `height`를 상대 경로의 `expandedModel` JSON 파일에 연결한다. 초기 390×844 모델은 `expanded-model.json`이고 1440×920 모델은 `expanded-model-1440x920.json`이다. 뷰어는 프로젝트를 열 때 둘 다 로드하므로 오프라인에서 크기를 전환해도 선택한 카드와 입력을 유지한다. 해당 크기가 없으면 렌더링 불가로 표시한다. 배열이 없는 아카이브에는 위의 선택 규칙을 적용한다.

데모만 오버레이 스크롤바를 요청한다. CLI 기본값은 미지정이다. Pages는 두 크기 모두에서 `--execute`로 빌드 유형을 알 수 없는 새 프로젝트를 포함한 모든 프로젝트의 샌드박스 실행을 요청한다. 스크립트가 없는 페이지도 문서 생명 주기를 실행한다. 매핑된 대화 상자는 원래 버튼으로 열려야 한다. 모달 표시는 `unverified`로 유지한다. 진단은 실행 화면, 미검증 결과, 정적 대체 화면을 별도로 집계한다. 비공개 실행 입력은 아카이브에 포함하지 않는다.

Node 26, 저장소 의존성, 빌드된 dui CLI, Chromium, Trunk 0.22.2가 설치된 상태에서 저장소 루트에서 다음 명령을 실행합니다. 전체 카탈로그를 빌드하려면 `SHOWCASE_PROJECTS`를 생략합니다.

```sh
rustup target add wasm32-unknown-unknown
SHOWCASE_PROJECTS=dui-site npm run build:pages-demo
npm run verify:pages-demo
cargo run --manifest-path adapters/render-gpui/Cargo.toml --locked --bin dui-render-gpui -- --map site/demo/archive/workspace
```

Trunk는 상대 에셋 URL을 사용해 git 무시 대상인 `site/demo/` 디렉터리에 단일 스레드 앱을 출력합니다. 정적 랜딩 페이지(`site/src/pages/index.astro`)는 실제 GPUI 캡처를 표시하며 `./demo/`로 연결됩니다. 내보낸 근거와 조작 규칙은 [Pages 계약](web-viewer.md#github-pages-demo)을 참고하세요.

저장소 루트에서 `cargo run --locked -p dui-check -- gpui-web-build --viewer`를 실행하면 보고서를 쓰지 않고 `adapters/render-gpui/target/web`을 교체합니다. 아카이브를 준비하기 전에 `site/demo`를 교체하려면 `--viewer` 대신 `--pages`를 사용하세요. 두 플래그를 모두 생략하면 로컬 뷰어를 빌드하고 경과 시간(초), 선택한 Wasm 경로, 바이트 수와 레벨 9 gzip 압축 크기를 `adapters/render-gpui/evidence/web-build.json`에 기록합니다. 캐시된 도구와 의존성을 사용하려면 `--offline`을 추가하세요.

Rust 명령은 상대 URL로 Trunk를 실행합니다. 기존 뷰어를 교체하기 전에 임시 디렉터리에서 생성된 모듈의 참조와 무결성 값을 확인합니다. 빌드에 실패하거나 번들이 올바르지 않으면 기존 디렉터리를 유지합니다.

<a id="serve-a-saved-run"></a>
### 저장된 실행 열기

릴리스 빌드(`tools/check/examples/release/archive.rs`, `DUI_EMBED_GPUI_WASM=1`)는 GPUI WebAssembly 뷰어를 내장합니다. `apps/canvas`는 삭제되었으므로 `DUI_EMBED_GPUI_WASM=1` 없는 일반 로컬 `cargo build -p dui`는 뷰어를 내장하지 않고 Trunk도 호출하지 않으며, 이때 `dui open`은 `DUI_GPUI_WEB_DIR`이나 체크아웃의 `adapters/render-gpui/target/web`에서 찾은 번들을 제공합니다. 로컬 체크아웃에서 GPUI 뷰어를 제공하려면 단일 스레드 번들을 한 번 빌드합니다. CLI 의존성이 설치된 저장소 루트에서 다음 명령을 실행합니다.

```sh
rustup target add wasm32-unknown-unknown
cargo run --locked -p dui-check -- gpui-web-build --viewer
cargo build -p dui --locked
npm ci --prefix adapters/render-gpui/fixtures/workspace
npm run build --prefix adapters/render-gpui/fixtures/workspace
target/debug/dui map adapters/render-gpui/fixtures/workspace --entry App.tsx
DUI_GPUI_WEB_DIR=adapters/render-gpui/target/web target/debug/dui open --no-browser RUN_DIR
```

`RUN_DIR`은 `map` 결과의 `output` 디렉터리로 바꿉니다. 비교하려면 같은 프로젝트의 실행 두 개를 최신 순으로 전달합니다. Workspace 예제를 검증하려면 서버를 실행한 채 다른 터미널에서 아래 `URL`을 출력된 `http://127.0.0.1` 주소로 바꿉니다. 이 선택적 Rust 테스트는 Chromium을 실행합니다. 필요하면 `DUI_CHROMIUM`에 실행 파일 경로를 지정합니다.

```sh
DUI_OPEN_URL="URL" cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::open::workspace -- --ignored --exact --nocapture
```

1440×920과 390×844에서 카드 네 개가 모두 그려질 때까지 기다린 뒤 확장 모델, 댓글·비교 요청, 화면·상태 선택, 인스펙터 탭, 테마, 컨트롤 경계와 비공유 WebAssembly 메모리를 확인합니다. 로컬 실행이 켜져 있으면 선택한 화면의 갱신 번호와 실제로 그려진 번호가 일치할 때까지 기다립니다. `--no-execute`를 쓰면 저장된 미리보기만 검증합니다. 프레임을 저장하려면 `DUI_OPEN_FRAMES`에 비공개 출력 디렉터리를 지정합니다.

미리 빌드한 디렉터리를 바이너리에 패키징하려면 `DUI_EMBED_GPUI_WASM=1 cargo build -p dui --locked`를 실행합니다. 빌드는 기본적으로 `adapters/render-gpui/target/web`을 읽으며, `DUI_GPUI_WEB_DIR`로 덮어쓸 수 있습니다. 빌드 시 상대 경로는 저장소 루트에서, 런타임 경로는 작업 디렉터리에서 시작합니다. [로컬 뷰어 선택과 아카이브 URL](web-viewer.md#local-viewer)을 참고하세요.

<a id="deep-links-and-live-comments"></a>
### 딥 링크와 실시간 코멘트

웹 뷰어는 `?manifest=`와 `?archive=` 외에 다음 쿼리 매개변수를 읽습니다.

| 매개변수 | 동작 |
|---|---|
| `?run=<key>` 또는 `?project=<key>` | 해당 프로젝트나 실행을 엽니다. 둘 다 있으면 `project`가 우선합니다. |
| `?view=compare` | 첫 번째 화면을 선택하고 `Diff` 탭을 엽니다. |
| `?compare=<beforeKey>` | `view=compare`와 같습니다. `dui open`에서는 `/api/diff?before=<beforeKey>&after=<activeKey>&pixels=0`도 가져와 해당 diff를 연결합니다. |

키는 영문자, 숫자, `-`, `_`, `.`로만 이루어지며 최대 128자입니다. 그 외 값은 무시합니다. 정적 호스트에는 `/api/diff` 요청이 가지 않으며 매니페스트의 `diff.json`을 유지합니다.

`dui open`은 코멘트가 있는 저장된 각 실행에 `/archive/runs.json`에서 `"writableComments": true`를 표시합니다. 정적 매니페스트는 이 플래그를 설정하지 않습니다. 쓰기 가능한 실행에서는 `Comments` 탭에 네이티브 코멘트 입력란이 표시되며, 화면에 코멘트가 있으면 해결·재개 컨트롤이 나타납니다. 코멘트 입력란은 한국어 IME 입력을 지원합니다. 조합 중 Enter는 조합을 확정할 뿐 아무것도 전송하지 않으며, 다음 Enter 또는 `Add`가 `{"op":"add","target":{"kind":"screen","path":<route>}}` 본문으로 `POST /api/comments`를 보냅니다. 해결과 재개는 `{"op":"resolve"|"reopen","id":…}`를 보냅니다. 각 쓰기 이후 뷰어는 `/api/comments?run=<key>`를 다시 읽어 인스펙터의 개수와 목록을 갱신합니다. 탭이 보이는 동안 4초마다 `/archive/runs.json`과 활성 실행의 코멘트를 폴링합니다. 실행 목록이 바뀌면 `Archive updated · Reload` 버튼이 나타나고 상태 영역이 이를 알립니다. 정적 호스트는 `/api` 요청, 코멘트 쓰기, 폴링을 보내지 않습니다.

<a id="viewer-switch-gates"></a>
### 뷰어 전환 게이트

저장소 루트에서 이 Rust 테스트를 명시적으로 실행합니다. Chromium과 `ffmpeg`가 필요합니다. 브라우저가 기본 경로 밖에 있으면 `DUI_CHROMIUM`을 설정합니다.

```sh
cargo run --locked -p dui-check -- gpui-web-build --viewer
cargo build -p dui --locked
npm ci --prefix adapters/render-gpui/fixtures/workspace
npm run build --prefix adapters/render-gpui/fixtures/workspace
cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::gates::switch -- --ignored --exact --nocapture
```

[테스트](../../crates/dui/src/chromium/replay_reference/viewer/gates.rs)는 격리된 `HOME`에서 [Workspace 픽스처](../../adapters/render-gpui/fixtures/workspace/App.tsx)를 세 번 매핑하고 `dui open --no-browser`를 시작합니다. 내보낸 실행 하나는 별도의 정적 서버에서 제공합니다. 두 서버를 Chromium으로 1440×920과 390×844에서 검사합니다. Rust가 브라우저 이벤트를 직접 읽어 한글 조합과 잠깐 표시되는 복사 알림을 확인합니다. HTTP 오류, 콘솔 오류, 미처리 예외가 발생하거나 필요한 관찰 결과가 없으면 검사에 실패합니다.

다른 CLI와 뷰어 빌드는 `DUI_BIN`과 `DUI_GPUI_WEB_DIR`로 지정합니다. 보고서, 스크린샷, 동영상은 `adapters/render-gpui/target/gates` 또는 `DUI_GATES_OUT`에 저장합니다. 첫 프레임 시간은 카드 40개를 모두 그린 뒤 합성된 화면을 읽는 시점까지 측정합니다. 원본 파일이 같아도 Rust 인코더의 gzip 크기는 다를 수 있습니다. 아래의 이전 실행 기록에는 [`gates.json`](../../adapters/render-gpui/evidence/gates.json), [1440×920](../../adapters/render-gpui/evidence/gpui-gates-1440x920.png) 및 [390×844](../../adapters/render-gpui/evidence/gpui-gates-390x844.png) 스크린샷과 [동영상](../../adapters/render-gpui/evidence/gpui-gates.mp4)이 있습니다.

2026-12-20 arm64 macOS 26.5.2, Chrome for Testing 161.0.8219.4(device scale 1), Node 26.15.0, Trunk 0.22.2에서 기록한 결과입니다. 아래 모든 검사가 두 뷰포트에서 통과했습니다.

| 검사 | 결과 |
|---|---|
| 키보드와 포커스 | `/`가 검색에 포커스합니다. `Escape`가 필터를 지우고 포커스를 지도로 돌립니다. `ArrowRight`와 `ArrowLeft`가 선택을 이동합니다. `1`, `3`, `2`가 Inspect, Comments, Diff로 전환합니다. `Tab`이 검색, 뷰포트, 테마, 필드, 값, 복사에 닿습니다. |
| 검색의 한국어 IME | CDP 조합 `ㅅ`, `서`, `서우`, `서울`이 조합 중에 40개 카드 City Guide를 5개 카드로 필터링합니다. 입력란은 포커스와 `서울`을 유지하며 확정 전에 `compositionend`가 발생하지 않습니다. 확정 후에도 5개 카드가 유지됩니다. |
| 코멘트의 한국어 IME | `주문 확인`을 조합하고 확정합니다. 조합 중 `POST`가 전송되지 않습니다. Enter 한 번으로 정확히 한 번의 `POST /api/comments`를 보냅니다. |
| 텍스트 선택과 복사 | 선택 필드에 소스 위치 `App.tsx:66:5`가 표시됩니다. 복사는 값 전체를 선택하고 상태 영역에 `Copied`를 보고합니다. |
| 접근성 | `#status`에 `role=status`와 `aria-live=polite`가 있습니다. 이름이 없는 보이는 컨트롤은 없습니다. 캔버스와 지도 텍스트 영역에 레이블이 있습니다. |
| 테마 | 라이트 → 다크 → 라이트. 루트 요소의 `data-theme`이 각 변경을 따릅니다. |
| 딥 링크 | 정적 호스트에서 `?run=workspace&view=compare`가 `/orders`를 Diff 탭으로 엽니다. `dui open`에서는 `?compare=<oldest run>`이 실시간 `/api/diff` 요청을 보내고 Diff로 엽니다. |
| 실시간 코멘트 | `/orders`에 코멘트를 추가하고 해결한 뒤 페이지를 새로고침해도 해결 상태가 유지됩니다. 코멘트 수는 1440×920에서 1 → 2, 390×844에서 2 → 3으로 증가합니다. |
| 실시간 갱신 신호 | 새 `dui map` 실행 후 한 폴링 주기 안에 `Archive updated · Reload`가 표시되고 상태 영역이 이를 알립니다. |
| 정적 호스트 | 요청 17건, `/api` 요청 0건, 404 없음. |
| 레이아웃 | 가로 넘침 0. 캔버스 1개. 보이는 모든 네이티브 컨트롤이 뷰포트 안에 있습니다. |

| 4단계 측정(이 빌드) | 1440×920 | 390×844 |
|---|---:|---:|
| 첫 프레임, 40개 카드 City Guide | 316 ms | 278 ms |
| 페인트 후 사용된 JS 힙 | 1,843,184 | 2,174,128 |
| WASM 선형 메모리(바이트) | 34,472,936 | 31,064,064 |
| WASM 메모리 수 / 공유 수 | 1 / 0 | 1 / 0 |
| `crossOriginIsolated` | false | false |

첫 프레임은 탐색 시작부터 40개 카드가 모두 페인트 완료를 보고한 뒤 두 번째 애니메이션 프레임까지입니다. 각 값은 새 프로필의 단일 실행 결과입니다.

| 초기 리소스(이 빌드) | 원본 바이트 | gzip 레벨 9 바이트 |
|---|---:|---:|
| WASM(`release-wasm`) | 13,550,970 | 5,457,305 |
| 생성된 JavaScript | 163,879 | 23,864 |
| DOM 브리지 | 10,825 | 3,342 |
| HTML | 5,316 | 2,018 |
| 로컬 폴백 폰트 | 3,727,996 | 1,797,276 |
| 합계 | 17,458,986 | 7,283,805 |
| React 뷰어 `apps/canvas`, 빌드된 JS·CSS·HTML 17개 파일 전체 | 1,191,967 | 352,727 |

WASM SHA-256 `3a82b4702bfdab7991d6c03bfa9c2b8eeffe29176f74548c42cb31226e480a98`. React 행은 크기 비교 전용입니다. 같은 40개 카드 지도에서 React 첫 프레임 시간과 메모리는 측정하지 않았습니다.

풀 리퀘스트와 `main` 푸시에서는 [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml)이 GPUI WebAssembly 번들과 `dui` CLI를 빌드하고 `DUI_VIEWER=gpui`, `DUI_GPUI_WEB_DIR`로 11개 검증 스크립트 스위트(`check:viewer`, `check:viewer-renders`, `check:diff`, `check:i18n`, `check:comments`, `check:audit`, `check:transitions`, `check:hot-reload`, `scripts/check-project-hot-reload.mts`, `check:source-inputs`, `check:html-cards`)를 실행합니다. 헤드리스 GPUI PNG 출력([#1494](https://github.com/de-novo/dui/issues/1494)의 6단계)은 별도 후속 과제로 계속 추적합니다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| 크레이트 버전 | `gpui 0.3.0` |
| 소스 리비전 | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 툴체인 | Xcode 26.6 (17F113), rustc 1.100.1, cargo 1.100.1 |
| GPU / 디스플레이 | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| 캡처 뷰포트 입력 | 390×844 및 1440×920 logical pixels |
| 캡처 backing 크기 | 기록 배율에서 780×1688 및 2880×1840 pixels |
| 폰트 배율 | fixture 입력; 기본값 1.0 |

## 현재 셀 결과

<!-- gpui-column:results:start -->
인벤토리는 웹 column과 같습니다. **8941개 셀**이며, [`adapters/render-web/src/cells.ts`](../../adapters/render-web/src/cells.ts)가 모델 validator에서 [`rules/render/web.json`](../../rules/render/web.json)으로 도출합니다. [`rules/render/gpui.json`](../../rules/render/gpui.json)은 각 셀에 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json)의 커밋된 그림 판정(Google Chrome for Testing 161.0.8219.4, `--line-height 24`)과 [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json)의 플랫폼 호스트 증명 결과를 줍니다.

| 결과 | 셀 |
|---|---:|
| 증명됨: dui가 모델을 Chrome과 같게 그립니다 | 5921 |
| 증명됨: dui가 값을 플랫폼 호스트와 같게 그립니다 | 1769 |
| Chrome 그림과 다름 (`assertion-failed`) | 0 |
| 증명 없음: Chrome이 이 값을 그릴 수 없음 (`no-official-renderer-proof`) | 641 |
| 증명 없음: 웹 렌더러가 아직 이 값을 그리지 않음 (`no-official-renderer-proof`) | 0 |
| 증명 없음: 이 값에 대한 웹 렌더러 자체의 그림이 증명되지 않음 (`no-official-renderer-proof`) | 47 |
| 미해결 값, placeholder로 그림 (`placeholder-only`) | 563 |
| **합계** | **8941** |

웹 column이 그 모델에 대한 웹 렌더러의 그림을 Chrome 자체 그림과 대조해 증명하고, dui가 같은 모델을 Chrome이 웹 렌더러를 거쳐 그리는 것과 같게 그릴 때 셀이 증명됩니다. "증명 없음"은 어떤 그림도 그 셀을 증명하지 못한다는 뜻이지, dui가 아무것도 그리지 않는다는 뜻이 아닙니다. Chrome이 그릴 수 없는 값은 대신 플랫폼 호스트의 그림으로 증명합니다(`compare-platform-pictures.mjs --proofs`). dui의 그림이 호스트의 그림과 같고, 모델이 그 값을 선언하며, 그 값 없이 그리면 그림이 달라져야 합니다. 같은 값을 다른 단위, `clamp`, 토큰, 상속으로 쓴 셀은 증명된 그림을 그렇게 그려 바이트까지 같을 때 증명됩니다. 그 밖의 셀은 detail에 호스트에서 찾은 것이나 그 값을 쓰는 호스트 그림이 없다는 것을 적습니다.

일반 Chrome 비교에서는 다른 그림의 인접 픽셀 범위를 색상 채널 하나라도 24보다 더 벗어나는 픽셀이 8개 이하이면 통과합니다. 통과해도 안티앨리어싱이나 색상에 차이가 있을 수 있습니다. 모든 픽셀이 일치하려면 크기가 같고 각 좌표의 모든 채널 값이 같아야 합니다. [글꼴 측정 결과](../../.github/pr-evidence/web-type-controls/rgb.tsv)에는 같은 좌표의 RGB 채널 중 하나라도 차이가 2를 초과하는 픽셀 수와 비율도 기록합니다. 이 수가 0이어도 더 작은 차이가 있을 수 있습니다. unsupported 행마다 `detail`이 그 이유와 dui가 모델에 대해 보고한 내용을 쉬운 말로 적습니다. `npm run check:column`은 그리지 않고 모든 행을 판정과 대조합니다.

두 비교를 모두 통과하면 플랫폼 호스트 항목에 한 번만 집계합니다. Chrome 비교도 계속 필수입니다.

[Android](../../.github/pr-evidence/android-shapes/README.md)와 [SwiftUI](../../.github/pr-evidence/apple-treatments/README.md) 비교 프로그램은 둥근 모서리로 잘랐을 때 어떤 하위 타일이 보이는지 검사한다. 지원 표는 호스트별 관측을 보존하고 겹치는 셀은 한 번만 센다. Android에서는 명시한 대시 길이와 간격도 검사한다. [AppKit](../../.github/pr-evidence/apple-lines/README.md)에서는 글꼴 자체의 행간이 0일 때 명시한 줄 간격을 검사한다. 이 결과로 소스 추출, 채운 도형의 경계 평활화, 기본 대시 패턴, 글머리표, 행 줄무늬, 유리 효과, 자동 행간의 지원을 판단할 수 없다.

자료 보관일은 2026-12-27 KST이다. 선택적으로 재검증할 때는 macOS 26.5와 JDK 21 기반 Android layoutlib 17.1.1을 사용한다. 두 값과 생략 조건 모두 390×844와 1440×920에서 각각 1×와 2×로 모든 픽셀이 일치해야 한다. 값 교체와 삭제는 각각 여덟 픽셀을 초과하는 눈에 띄는 변화를 일으켜야 한다. 검사기는 UTC 재검증 시각을 출력하고 표시된 임시 디렉터리에 모델과 이미지를 보관한다.

Chrome 그림과 다른 셀은 없습니다.
<!-- gpui-column:results:end -->

[Mac Catalyst에서 창에 연결하지 않은 대조군](../../.github/pr-evidence/apple-arrows/README.md)은 사용자 정의 UIKit `Background`에 부호가 있는 `arrowOffset`을 직접 설정한다. 검은 바탕에 흰색 24×12 pt 삼각형을 그리는 주체는 앱이다. 390×844와 1440×920에서 각각 1×와 2×로 네 변을 모두 비교했을 때 +14 pt, −18 pt, 값 생략이 모두 일치했다. `popoverArrowOffset`의 35개 형식은 이 입력에만 해당한다. 색상과 기울기 차이, 너비·높이·변 생략을 포함해 일치하지 않은 직접 대조군 56개도 보관했다. 여백을 검증할 프레젠테이션 컨테이너가 없다. 자동 배치, 기본 팝오버, iPhone 또는 AppKit에 대한 근거로 사용할 수 없다.

[화면 밖 안전 영역과 오버레이 비교](../../.github/pr-evidence/apple-safe/README.md)는 두 쓰기 방향에서 390×844 및 1440×920 포인트, 1× 및 2×로 모델 값 57개를 검증한다. SwiftUI가 비대칭 컨테이너 여백을 제공한다. 자식의 계산된 `writingDirection`에 따라 `start` 또는 `end`가 무시할 물리적 가장자리가 정해진다. 명시한 `ltr`가 상속한 `rtl`보다 우선한다. 창에 연결하지 않은 AppKit 뷰는 앵커 제약과 물리적 여백을 명시한다. 57개 중 15개는 입력값을 직접 비교하고 42개는 동등한 모델 값을 같은 이미지와 비교한다. 5개는 다른 호스트의 기존 검증을 주 근거로 유지한다. 고정 색상과 밝은 테마를 사용하며 자동 배치, 시스템 팝오버, 키보드 및 기기는 검증하지 않는다. macOS에서 `cargo run --locked --quiet -p dui-check -- apple-safe`를 실행한다.

벡터 검사는 값마다 인라인 SVG 하나를 그리고, 그 스타일이 없을 때와 결과가 달라지는 지점의 색을 확인합니다. 예를 들어 채움 규칙마다 안쪽 윤곽의 색을 봅니다. `textShadow` 검사는 같은 캡처에서 글자 내부와 주변의 빈 공간을 이동한 그림자와 대조합니다. 흐림이 0일 때 양수·음수 이동 거리, 색, 겹치는 순서와 상속을 확인합니다. `wordSpacing` 검사는 두 줄을 비교해 공백 뒤의 글자만 24px 이동하는지 확인합니다.

390×844와 1440×920 두 크기에서 fixture가 모두 통과한 셀만 `supported`로 표시합니다. 통과 증명은 exact window capture가 기대 backing 크기를 가지며 모든 assertion sample이 기대 sRGB 색과 RGB 채널 최대 차이 2 이하로 일치함을 뜻합니다. geometry assertion은 같은 fixture 실행이 내보낸 shared `dui-layout` box tree에서 구체화되는 probe recipe이며, fixture는 node 식별자, 색상, text, non-layout paint input 같은 선언된 fact만 제공합니다. assertion된 모든 직선 edge는 기록된 backing scale factor 2에서 정확히 bracketing됩니다. 마지막 inside backing pixel과 첫 outside backing pixel이 인접 sample입니다. 곡선 radius assertion은 elliptical border-edge equation을 풀고, antialiased transition 밖에 있는 normal-offset inside/outside sample을 exact color로 비교합니다.

현재 증명 범위는 의도적으로 좁습니다. width, height, width/height min/max constraint, LTR fixture 방향의 logical row/column padding 및 margin, flex gap, 단순 flex container alignment/distribution/wrapping/growth, 미리 계산된 `dui-layout` 기하 위치에 그리는 inline 축 `justifyItems`(`start`/`center`/`end`/`stretch`) 및 `justifySelf`(`auto`/`start`/`center`/`end`/`stretch` — inline 축 `baseline`은 명시적 unsupported로 유지되며, GPUI 공개 `Style` API가 `justify_items`/`justify_self`를 노출하지 않으므로 `--layout-mode legacy`에서는 폴백 마커를 보고합니다), solid uniform border, percentage radius를 포함한 border radius, opacity, line-height 기반 text layout, sRGB background-color fixture 하나의 length와 clamp 해석을 다룹니다. border-width와 border-color fixture는 absent-style 동작이 아니라 width나 color를 검사하는 셀이므로 `borderStyle: solid`를 선언합니다. shorthand, intrinsic sizing keyword, RTL, grid track, transform, interaction, motion 지원을 의미하지 않습니다.

## 구조

| 경로 | 목적 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 독립 crate manifest. 자체 빈 `[workspace]` table과 lockfile이 있습니다. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 실험용 GPUI model viewer(`--input` 단일 프레임 캡처 모드와 `--map` 대화형 다중 프로젝트 화면 지도). |
| [`adapters/render-gpui/src/bin/dui-render-gpui-web.rs`](../../adapters/render-gpui/src/bin/dui-render-gpui-web.rs) | `?manifest=`(`projects.json` / `runs.json`), `?archive=`(`graph.json` / `overview.json` / `source-model.json`), [딥 링크](#deep-links-and-live-comments)(`?run=`, `?project=`, `?view=compare`, `?compare=`) 및 내장 다중 프로젝트 쇼케이스를 지원하는 단일 스레드 GPUI WebAssembly 뷰어 진입점입니다. |
| [`adapters/render-gpui/src/viewer/`](../../adapters/render-gpui/src/viewer/) | 공유 GPUI 대화형 뷰어(데스크톱 + WASM): 다중 프로젝트 전환기, 선언된 상태·슬롯·오버레이 전환, 인스펙터 탭(`Inspect` / `Diff` / `Comments`), 카메라·필터·검색, `dui-layout` 기반 캔버스 페인팅. |
| [`crates/dui/src/chromium/replay_reference/viewer/gates.rs`](../../crates/dui/src/chromium/replay_reference/viewer/gates.rs) | 명시적 [뷰어 전환 게이트](#viewer-switch-gates) 검사: 정적 및 `dui open` 호스트, 두 뷰포트, 키보드, 한국어 IME, 선택, 접근성, 테마, 딥 링크, 실시간 코멘트 및 갱신 신호. |
| [`adapters/render-gpui/evidence/map-viewer.md`](../../adapters/render-gpui/evidence/map-viewer.md) | WebAssembly + 네이티브 대화형 지도 뷰어 검증, 쇼케이스 근거 및 측정값(1440×920 및 390×844에서 WebGPU 및 WebGL2). |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | `dui-core` parsing과 validation을 사용하는 canonical fixture validator입니다. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | capture harness가 사용하는 schema v1 smoke fixture입니다. |
| [`npm run check:column -- --list`](../../tools/check/src/column/mod.rs) | GPUI column의 render cell 인벤토리: `rules/render/web.json`에 있는 웹 column의 id입니다. |
| [`npm run generate:column`](../../tools/check/src/column/mod.rs) | 웹 column, 그림 판정, 플랫폼 호스트 증명에서 `rules/render/gpui.json`을 다시 생성합니다. |
| [`npm run check:column`](../../tools/check/src/column/mod.rs) | column을 `rules/render/schema.json`에 대해 검증하고 누락, 중복, extra cell을 검사하며, 그리지 않고 모든 행을 판정에서 다시 계산합니다. |
| [`tools/check/src/column/mod.rs`](../../tools/check/src/column/mod.rs) | 각 셀의 행과 그 이유를 쉬운 말로 만듭니다. |
| [`gpui-pictures`](../../tools/check/examples/gpui-pictures/main.rs) | 셀 모델을 `tools/draw-models`와 웹 렌더러를 거친 Chrome으로 그려 그림을 비교합니다. `--verdicts`가 판정을 기록합니다. |
| [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | 커밋된 셀 그림별 판정과 비교에 쓴 Chrome 및 옵션입니다. |
| [`adapters/render-gpui/scripts/platform-proofs.mjs`](../../adapters/render-gpui/scripts/platform-proofs.mjs) | Chrome이 그릴 수 없는 값을 플랫폼 호스트의 그림이 증명하는지 정합니다(`compare-platform-pictures.mjs --proofs`). |
| [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json) | 커밋된 플랫폼 호스트 증명과 각 호스트의 버전 및 옵션입니다. |
| [`npm run docs:column`](../../tools/check/src/column/docs.rs) | 이 문서의 생성 부분을 `gpui-column` 표시 사이에 씁니다. `--check`는 오래된 부분이 있으면 실패합니다. |
| [`gpui-fixtures`](../../tools/check/examples/gpui-fixtures/main.rs) | `validate-fixture`(`GPUI_VALIDATOR`)로 소스 모델과 뷰어 메타데이터를 검사합니다. `--layout`을 추가하면 `dui-render-gpui`(`GPUI_BINARY`)가 네이티브 창을 열고 390×844에서 새로 기록한 논리 좌표로 줄바꿈, 최대 너비, 링크 상속을 검증합니다. 픽셀은 비교하지 않습니다. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. 빌드된 fixture binary와 Screen Recording 권한이 필요합니다. |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | 프로세스가 소유한 화면상 GPUI 창을 식별하는 CoreGraphics window-list probe입니다. |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | pixel 검사 전에 compact probe recipe를 shared-layout evidence에 대해 구체화합니다. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 캡처된 PNG의 pixel assertion runner: exact dimension과 기본 channel tolerance ≤ 2의 RGB sample/region을 검사합니다. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI platform column: renderer 환경과 모든 cell 결과를 JSON 데이터로 담습니다. |

## 명령

텍스트 변환기 테스트를 위해 먼저 `npm run build:native-map`을 실행합니다. 오프라인 명령 `gpui-pictures stripes RUNS HOST`, `gpui-pictures corners RUNS HOST_DIR`, `gpui-pictures text RUNS HOST`는 Chrome을 열지 않고 저장된 플랫폼 비교 결과를 검사합니다. AppKit 텍스트에서는 `--draw-omissions`로 진단용 대조군을 증거 기록과 별도로 그립니다.

화면 없이 비교 로직을 검사하려면 `cargo test --locked -p dui-check --example gpui-pictures`를 실행합니다. 실제 그림을 대조할 때는 `draw-models`를 빌드하고 Web 렌더러 의존성을 설치합니다. 필요한 경우 `DUI_CHROME`으로 기준 브라우저를 지정합니다. Rust가 모델 준비, 두 도구 실행, PNG 비교, 셀 판정 병합을 담당합니다. `adapters/render-web`의 기존 Node 진입점은 Chrome에 기준 그림을 그리도록 요청합니다. 기본 뷰어와 매핑 명령은 브라우저를 실행하지 않습니다.

처음에는 비어 있는 `--out` 디렉터리를 사용합니다. 다음 실행부터는 `.dui-gpui-pictures.json`을 검증한 뒤 이전 그림을 교체합니다. 파일이 바뀌었거나 예전 실행에 목록이 없으면 다른 디렉터리를 사용합니다. `--json`과 `--verdicts`는 `models/`, `dui/`, `chrome/` 밖에 두고 작업 목록과 경로를 구분합니다. `--out results --json results/rows.json`처럼 지정할 수 있습니다. `--json`과 `--verdicts`에는 서로 다른 파일을 지정합니다. 두 이름이 같은 파일을 가리키거나 조건에 맞는 그림이 없으면 그리기 전에 중단합니다.

<!-- gpui-column:commands:start -->
```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 --verdicts

# Compare selected models again and keep the other verdicts.
cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Replay the AppKit alignment and Core Animation copy controls at both sizes and scales.
npm run build:native-map
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host appkit-values --metric-lengths

# Optional offscreen Apple and Android publication, from the repository root.
# Use the native map and draw-models built above, with JDK 21 and macOS 26.5.
# Reuse a configured DUI_ANDROID_HOST or provision layoutlib in scratch.
if [ -z "$DUI_ANDROID_HOST" ]; then
  export DUI_ANDROID_HOST="$(mktemp -d)"
  sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
fi
export DUI_DRAW_FONTS="$(mktemp -d)"
cp "$DUI_ANDROID_HOST/fonts/Roboto-Regular.ttf" adapters/render-gpui/fonts/DroidSansFallback.ttf adapters/render-gpui/fonts/RobotoMono.ttf "$DUI_DRAW_FONTS/"
cargo build --locked -p dui-core --example expand_controls --target-dir target
# Omit --record to replay without writing the platform ledger.
cargo run --locked --quiet -p dui-check -- shape-controls --record

# Regenerate and validate the GPUI column and these documents.
npm run generate:column
npm run docs:column
npm run support:matrix
npm run check:column
npm run docs:column -- --check
npm run support:matrix -- --check

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
cargo run --locked -p dui-check --example gpui-fixtures

# Optional native windows for logical bounds at 390x844.
cargo run --locked -p dui-check --example gpui-fixtures -- --layout

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```
<!-- gpui-column:commands:end -->

비교 그림은 `adapters/render-gpui/target/` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 판정, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## shared layout 모드

shared-layout rollout([layout](layout.md) §10) 이후 viewer는 자체 Taffy tree 대신 `dui-layout`으로 geometry를 계산합니다. Text는 GPUI 자체 text system으로 측정하므로 measuring과 painting에 사용하는 font가 일치합니다. binary는 모든 box와 `textLines` fragment를 한 canvas pass에서 정확한 shared-layout 좌표에 그립니다. re-layout, re-wrapping, re-alignment가 없으며 `--bounds-out`은 box tree에서 직접 기록합니다. 내보낸 evidence에는 resolved border/padding edge와 node-relative text fragment가 포함되어 proof probe가 renderer가 그리는 같은 geometry에서 materialize됩니다. CSS-styled control은 CSS box로 그리고, native-looking chrome은 author box styling이 없고 `appearance`가 `none`이 아닌 control로 제한됩니다. readiness line은 `layoutMode`(`shared` 또는 `legacy`)과 fixed Hangul/CJK/emoji probe 및 모든 measured/painted run에서 누락된 `.notdef` glyph 수를 세는 `glyphCoverage` object를 보고합니다. `--layout-mode legacy`는 before/after evidence를 위해 rollout 이전 경로를 유지하고, shared layout이 실패하면 renderer는 stderr warning과 함께 그 경로로 fallback합니다. Placeholder strip은 legacy recorder 및 web oracle과 마찬가지로 geometry box를 export하지 않습니다.

이 rollout의 `dui-layout` 변경(additive, minimal)은 placeholder node를 renderer가 실제로 그리는 canonical height-fixed single-line strip으로 모델링한 것입니다(`nowrap`, 12px line box 하나와 4px vertical inset, 총 16px). canonical strip의 content는 absolute positioning되며 wrap되지 않기 때문입니다.

## 알려진 구현 공백

- GPUI는 Taffy 기반 flexbox/grid 일부를 제공하지만 브라우저 CSS 엔진이 아닙니다. 소스 모델의 여러 CSS-like 값은 GPUI API에 직접 대응하지 않으므로 먼저 어댑터 수준에서 정확히 구현해야 합니다.
- percentage border width는 unsupported입니다. CSS Backgrounds 3는 `<line-width>`에 percentage 기준을 두지 않으며 source model도 별도 기준을 정의하지 않습니다.
- `fontSize`와 `color` glyph 셀은 deterministic glyph-pixel sample에 shared font contract가 필요하므로 아직 증명되지 않습니다. line-height geometry 증명이 그 공백을 메우지 않습니다.
- GPUI는 CSS `zoom`을 반영한 레이아웃 픽셀로 웹 양식의 글자를 측정합니다. 기준선을 계산한 다음 뷰어 배율을 적용합니다. [입력 컨트롤 텍스트 테스트](../../adapters/render-gpui/tools/draw-models/src/tests/control_rows.rs)는 15 px Arial 글자를 줄 높이가 18.999 px인 여러 줄 입력란, 16 px인 한 줄 입력란, `normal`인 여러 줄 입력란에 그리고 인라인 텍스트와 픽셀 위치를 비교합니다. `cargo test --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml web_controls_keep_the_baseline_of_the_unscaled_line`을 실행하면 직접 그린 화면과 지도에서 그린 화면을 모두 검사합니다. 이 예제로 다른 글꼴과 글리프까지 검증할 수는 없습니다. `cargo run --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --example control-rows -- NEW_DIRECTORY`로 [로컬 웹 프로젝트](../../adapters/render-gpui/tools/draw-models/examples/control-rows.rs)를 만들고 해당 디렉터리에서 `dui map .`을 실행할 수 있습니다.
- 일반 paint-order transform, RTL writing direction, 독립 per-edge border style, 점선/파선/이중선/groove/ridge/inset/outset border, table display, fixed/sticky positioning, backdrop blur, 점 패턴 배경, box-shadow parsing, letter spacing, 독립 line spacing, optical font sizing, isolation, interaction condition, motion playback은 증명되지 않았습니다.
- logical margin과 padding은 현재 LTR fixture 방향에서만 증명되었습니다. RTL 정확성은 별도로 구현하고 증명하기 전까지 unsupported입니다.
- 개별 셀 항목이 달리 말하지 않는 한 grid track list, `minmax`, intrinsic sizing keyword, 대부분의 keyword 값, token inheritance/unresolved 동작, 상태 의존 `when` 조건, role, layer, motion은 unsupported입니다.
