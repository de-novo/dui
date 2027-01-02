# Rust 문서(DOM): 설계

[English](../en/rust-dom.md) | [简体中文](../zh-CN/rust-dom.md) | 한국어

이 설계는 [#2749](https://github.com/de-novo/dui/issues/2749) 작업의 기준이다. 문서 워커를 Rust로 만든 문서 위에서 실행해 jsdom과 jsdom만을 위한 코드를 지울 수 있게 한다. 지금 배포하는 워커는 jsdom을 쓴다. Rust 문서는 내부 개발 빌드(`DUI_RUST_DOM=1`)이고 기본으로 꺼져 있으며, 지원 범위에 대한 주장을 바꾸지 않는다. **기본값 변경과 jsdom 제거는 각각 메인테이너의 승인이 필요하다.**

다른 출처를 적지 않은 수치는 2026-12-30의 `e61158934`에서 잰 값이다. "약"은 추정이다.

## 1. 무엇을 누가 소유하는가

`crates/dui-dom`에는 I/O, 시계, 난수가 없다. 문서의 상태는 이 크레이트만 소유한다. 함수, 클래스, 프로미스, 모듈처럼 페이지가 만든 값은 계속 V8이 소유한다.

| 상태 | `crates/dui-dom/src`의 소유자 |
|---|---|
| 노드, 속성, 트리와 그 버전 | `tree.rs`, `nodes.rs`, `attributes.rs`, `markup.rs`, `lists.rs`, `walker.rs` |
| 이벤트, 리스너, 중단 신호 | `events.rs`, `abort.rs` |
| 스타일시트, 규칙, 계산된 값, 미디어 응답 | `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `selector.rs`, `media.rs` |
| 입력 요소의 값, 폼, 포커스 | `controls.rs`, `focus.rs`, 이후 `forms.rs` |
| 모든 옵저버의 등록, 대기열, 기록 | `observers.rs` |
| 주소, 방문 기록, 쿠키, 저장소 | `window.rs`, `address.rs`, `cookies.rs`, `storage.rs` |
| 무엇이 살아 있는가 | `free.rs` |

두 가지는 여기에 없다.

- **레이아웃 응답.** 위치와 크기는 워커 밖의 `dui-layout`이 계산한다. 문서는 노드 번호로 값을 묻고 읽었다는 사실을 보관한다. 크기를 직접 계산하지 않는다.
- **리소스.** 어떤 바이트가 주소에 응답하는지와 그 근거는 [#2930](https://github.com/de-novo/dui/issues/2930)의 규칙이다. 문서는 결과만 받는다. 텍스트가 있는 시트, 크기가 있는 이미지, 또는 오류다.

**Node로 넘어가는 것.** 숫자, UTF-16 텍스트, 문서 객체의 번호, 호스트가 보관하는 페이지 값의 위치, 텍스트나 객체의 목록뿐이다. JSON도 트리 사본도 없다. `wasm.rs`와 `objects.mts`가 양쪽을 맡는다. 만들지 않은 멤버를 쓰면 그 이름을 밝히고 실행이 끝난다.

## 2. 교체와 삭제

워커의 파일은 모듈 경로로 jsdom을 가져온다. 개발 빌드는 그 경로에 `adapters/rust-dom/engine`의 작은 진입점으로 답하고, `crates/dui-render-browserless/build.rs`가 교체한 파일을 모두 나열한다. 교체의 인터페이스는 이것이 전부다. **워커의 어떤 파일도 자신이 어느 문서 위에서 실행되는지 묻지 않는다.** 전환 전까지 jsdom 빌드의 결과는 같다.

전환은 풀 리퀘스트 세 개로 한다.

1. 기본 빌드가 Rust 문서를 쓴다. 비교를 위해 jsdom은 개발 빌드 하나에 남긴다.
2. 두 번째 승인 뒤에 jsdom, 아래의 파일, `build.rs`의 목록, jsdom의 내부 이름만 다루는 진입점을 지운다.
3. 남은 파일이 문서에 직접 묻는다.

| 삭제 대상 | 파일 | 줄 |
|---|---:|---:|
| `adapters/browserless-execute/layout`: `intersection-options.mts` | 1 | 995 |
| `popover.mts`와 `popover/{buttons,invokers,selectors,state}.mts` | 5 | 871 |
| `run/{replay-gesture,navigation}.mts` | 2 | 652 |
| `time/{opacity,instant-host,focus-host}.mts` | 3 | 601 |
| `document/{shadow-trees.mjs,control-handles,mutation-handles,address-reads}` | 4 | 907 |
| `dedicated/events.mts` | 1 | 127 |
| `host/`: 폼 데이터, 옵저버, range와 email 입력, 샌드박스, 매개변수, 오류, 프레임, 인터페이스, 리플렉션, 미디어 구간, 노드 종류, 하드웨어 | 15 | 1,955 |
| `network/{served-resources,bodies,links,blob-urls}.mts`, `network/blob-urls/signals.mts` | 5 | 589 |
| `fonts/font-descriptors.mts`, `dom/{inner-text,blob-streams}.mjs`, `style/style-blocks.mts`, `style/viewport.mjs`, `style/window-facts/*`(파일 다섯 개) | 10 | 841 |
| **워커 파일** | **46** | 28,698 중 **7,538** |
| `adapters/rust-dom`: `replaced.mts`, `engine/{utils,interfaces,hooks,implementation,environment,reactions}.mts` | 7 | 344 |

- `network/served-resources.mts`는 #2930에서 먼저 Rust로 옮긴다. 그러면 이 목록에서 빠진다.
- **남는 것:** 약 21,150줄이다. `a43a4d2ee`에서는 호스트 코드 16,268줄과 로직 3,602줄이었다. 호스트 코드 중 최대 5,793줄은 요소를 읽거나 바꾸므로 문서가 Rust로 옮겨진 뒤 따라갈 수 있다. 6,075줄은 페이지가 호출하는 클래스와 콜백이고, 2,937줄은 Node, `vm` 또는 V8의 메모리를 쓰며, 1,463줄은 Rust 규칙에 값을 넘기기만 한다([목록](https://github.com/de-novo/dui/issues/2930#issuecomment-8204841069)).
- **#2930이 맡는 것:** `XMLHttpRequest`(546줄)와 `fetch` 전체, 두 문서가 함께 호출하는 로직 약 475줄이다. 타이머와 시계는 옮겨도 이득이 없었다. 따라서 전환 뒤에도 21,150줄의 대부분이 남고, 그다음은 부분마다 따로 결정해야 한다.
- npm 패키지 jsdom은 그것만이 필요로 하는 것과 함께 지운다. 묶은 워커는 jsdom이 있으면 9.0 MB, 없으면 7.2 MB다.
- 삭제할 파일만 호출하는 `adapters/browserless-execute/rules`의 Rust 규칙도 지운다. `dui-dom`이 호출하면 남긴다.

## 3. 객체의 수명

- 문서의 객체에는 번호가 있다. **번호는 다시 쓰지 않는다.** 끝난 객체를 요청하면 실행이 멈춘다. 다른 객체를 돌려주는 일은 없다.
- 페이지가 아직 들고 있는 것은 V8이 정한다. 문서에 아직 필요한 것은 `free.rs`가 정한다. 트리, 포커스, 대기 중인 작업, 기록, 리스너다. 새 필드가 무엇을 붙잡는지 정하지 않으면 컴파일되지 않는다.
- 수집은 상한에 가까운 메모리 확인 지점에서, 또는 문서가 8 MiB를 넘고 마지막 수집 뒤의 한 배 반을 쓸 때만 한다([#3094](https://github.com/de-novo/dui/pull/3094)). 두 번째는 페이지에만 달려 있고 시간과는 무관하므로 두 번 실행해도 같은 순간에 수집한다.
- **자신의 쓰레기를 볼 수 있는 페이지**는 `WeakRef`나 `FinalizationRegistry`를 만든다. 그때는 두 번째 종류의 수집만 한다. 페이지가 매 실행에서 같은 순간에 그것을 보기 때문이다([#3094](https://github.com/de-novo/dui/pull/3094)).
- **중단 신호.** 지금은 신호가 있는 `Request`도 두 문서 모두에서 이런 페이지로 센다. 수집이 그 중단을 잃을 수 있기 때문이다. Rust 문서에서는 신호가 우리 객체이므로, Rust의 `fetch`(#2930)가 요청에서 신호로 가는 연결을 `dui-dom`에 둘 수 있다. 그러면 페이지가 수집을 볼 수 없고 이런 페이지에서는 그 표시가 사라진다. 여기서 읽은 앱 아홉 개의 빌드에 모두 `AbortController`가 있으므로 이것은 전환의 조건이다. `WeakRef`는 네 개에 있고, 화면이 실제로 거기에 닿는지는 세어 봐야 한다.

## 4. #2930의 규칙과 한 모듈

#2930의 담당자와 합의한 내용이다.

1. **워커마다 WebAssembly 모듈 하나, 인스턴스 하나, 메모리 하나.** 지금은 셋이다. 규칙, `XMLHttpRequest`와 `fetch`, 그리고 이 문서다. 모듈 안에서는 JavaScript를 거치지 않고 Rust가 Rust를 호출한다.
2. **바인딩 방법은 두 가지이고 쓰임이 다르다.** 문서의 멤버는 객체의 번호를 찾아 원시 export를 호출하는 평범한 함수다. 호출이 많고 값이 작다. wasm-bindgen은 페이지의 값(프로미스, 콜백, 요청)을 다루는 적은 호출에 쓴다. wasm-bindgen을 거친 속성 하나는 명령 약 3,500개가 들고, 번호를 찾는 빈 원시 export는 155개가 든다.
3. **2026-12-30에 `dui-dom`과 페이지 객체를 한 모듈에 넣어 시험했다.** 빌드한 페이지 일곱 개의 보고서가 metrics와 memory 필드를 빼면 두 모듈일 때와 같았고, 그중 두 개는 이 모듈로 요청을 보냈다. 모듈은 3.42 MB 대신 2.90 MB다. 빈 페이지는 명령이 2.7% 줄고, 일곱 페이지는 중앙값으로 2.3% 줄었으며 가장 나쁜 경우 4.1% 늘었다. 프로필은 LTO 없는 `opt-level = 3`이다. 지금의 크기 우선 프로필로는 앱 두 개에서 9.8% 더 들었다. 트랩은 양쪽을 모두 끝내고, 실행은 이유를 밝히고 끝난다([#3073](https://github.com/de-novo/dui/pull/3073)). 보고서를 쓰는 동안의 트랩은 시험하지 않았다. **증명하지 못한 것:** 한 모듈에서의 페이지 테스트, 그리고 이득 중 얼마가 `panic = "abort"`에서 오는지.
4. **모듈은 문서가 시작한다.** 문서가 window를 만들기 때문이다. 페이지 객체에는 window가 필요하므로 그 import는 뒤에 붙인다. 워커마다 문서 인스턴스는 하나다. 페이지가 만드는 문서도 그 안에 있고, 프레임에는 없다.
5. jsdom 빌드는 Cargo feature로 `dui-dom` 없이 모듈을 링크한다.
6. 모듈 안의 모두가 세 규칙을 지킨다. 페이지의 코드가 실행되는 동안 우리 상태를 빌려 두지 않는다. 패닉이나 트랩은 실행을 끝낸다. 1 MiB 스택 하나를 함께 쓴다.

**옵저버.** 순서, 임계값, 대기열의 규칙은 이미 Rust에 있다(`rules/observers*`, `rules/resize*`, `rules/intersection*`). 이것을 상태를 넘겨받는 함수로 바꾼다. 상태, 번호, 클래스는 `dui-dom`에 있다. #2930은 이 부분을 옮기지 않는다.

**순서:** 모듈의 호스트 값을 설치 호출로 받는다. `dui-dom`과 함께 한 모듈에서 두 바인딩 방법을 쓴다. 둘을 링크하는 크레이트를 하나 둔다. 나머지 규칙은 마지막이다.

**두 번 옮기지 않는다:** #2930은 두 문서가 함께 호출하는 로직을 맡는다. 제공된 리소스, 스타일시트의 텍스트, 모듈 해석, 출처, 이미지, 스크립트 순서다. 이 설계는 2절의 표에 있는 모든 것을 맡는다.

## 5. 필요에 따른 부분

화면이나 이름을 밝힌 패턴이 닿을 때 그 부분을 만든다. 첫 풀 리퀘스트가 그 화면의 이름을 적는다. 크기는 테스트를 뺀 Rust 줄 수다.

비교는 고정한 앱 열 개의 빌드된 페이지, 곧 화면 89개를 두 문서에서 실행한다. Next.js 앱 두 개는 로컬 서버에서, 나머지는 파일에서 실행한다. "스크립트가 실행됨"은 페이지의 스크립트가 양쪽 모두에서 실행됐다는 뜻이다.

| 2026-12-30, main `90d2f24b6`에 세 갈래의 열린 브랜치를 모두 더함 | 화면 |
|---|---:|
| 전체 | 89 |
| 멈춤 | 0 |
| 두 문서 모두 자체 내용이 없음: 서버가 없는 memos | 4 |
| 양쪽에서 스크립트가 실행되고 페이지가 자체 내용을 보임 | 85 |
| 그중 같음 | 52 |
| 그중 다름, 아래에 모두 나열 | 33 |

**33개의 차이는 무엇인가.** 모두 텍스트나 `<noscript>`의 내용에 있다. 빠진 요소는 없다. 이 화면 중 32개는 Rust 문서가 맞고 1개는 틀렸다.

| 차이: jsdom, 그다음 Rust 문서 | 화면 | 누가 맞는가 |
|---|---:|---|
| Next.js의 라이브 영역에서 `clip: rect(0px 0px 0px 0px)`, 그다음 쉼표가 있는 값. 두 앱의 `/_global-error`에는 글꼴 이름의 따옴표도 있다 | 23 | 우리가 맞다. Chrome 159는 쉼표를 쓴다 |
| shadcn-store의 채팅에서 같은 `clip`, 그리고 `border: 0px`, 그다음 `border: none; border-width: 0px`. jsdom이 지어낸 `min-size`도 있다 | 1 | **`border`는 jsdom이 맞다.** Chrome 159는 둘을 `border: 0px`로 합친다. 갈래 B에서 고친다 |
| `<noscript>`를 요소로 읽음, 그다음 텍스트로 읽음 | 5 | [HTML 표준](https://html.spec.whatwg.org/multipage/scripting.html#the-noscript-element)에 따라 우리가 맞다. 스크립트가 실행되는 곳에서는 텍스트다 |
| 따옴표 없는 글꼴 이름, 그다음 따옴표가 있는 `"Segoe UI"`. 두 화면에는 다음 행의 차이도 있다 | 2 | 우리가 맞다. Chrome 159는 공백이 있는 이름의 따옴표를 유지한다 |
| `outline: medium`만, 그다음 `outline: none` | 2 | 우리가 맞다. Chrome 159는 스크립트가 쓴 `none`을 그대로 둔다 |

main만으로는 스크립트가 실행된 화면이 29개, 멈춘 화면이 59개였다. 루트가 빈 페이지는 어느 문서에서나 같고 아무것도 증명하지 못하므로 "자체 내용"을 센다. memos `/explore`는 응답하는 서버와 함께 다시 실행했다. 요소 397개, 그중 둘은 섀도 트리가 있는 `<relative-time>`이고, 차이는 없다.

**앱마다 클릭 하나.** 페이지를 바꾸는 클릭이어야 한다. 그 뒤의 조작 요소와 마크업을 비교한다.

| 앱 | 클릭 | 그 뒤의 조작 요소 | 텍스트 |
|---|---|---|---|
| astro-paper | 테마 전환 | 같음 | 같음 |
| astrowind | 헤더의 메뉴 | 같음 | 같음 |
| large-router | 다른 라우트로 가는 링크 | 같음 | 같음 |
| angular-realworld | 다른 라우트로 가는 링크 | 같음 | `<noscript>`를 빼면 같음 |
| frigate | "Add Camera Group" 버튼, 대화 상자를 연다 | 같음, 21개 | `outline: medium` |
| shadcn-admin | 사이드바의 버튼 | 같음 | `outline: medium` |
| next-shadcn-admin | 첫 화면의 버튼 | 같음 | 쉼표가 있는 `clip` |
| shadcn-vue-admin | 메뉴 버튼, 메뉴를 연다 | 같음 | `outline: medium`, 글꼴 이름의 따옴표 |
| shadcn-store | 메뉴 버튼, 메뉴를 연다 | 같음 | 쉼표가 있는 `clip` |
| memos | 아직 고르지 않음. 서버가 필요하다 | | |

**Next.js를 다룬 것으로 세는 조건**은 스크립트가 두 문서에서 모두 실행되고 클릭이 페이지를 바꾼 것이다. 앞 조건은 화면 24개 모두에서, 뒤 조건은 두 앱 모두에서 성립한다. 이 글의 이전 판은 스크립트가 실행되지 않았는데도 같다고 셌다. 파일에서 실행할 때 워커는 `async` 스크립트가 있는 페이지를 거부한다.

| # | 부분 | 누가 필요로 하는가 | 인수 조건 | 크기, 약 | 필요한 것 |
|---|---|---|---|---:|---|
| 1 | 사용자 정의 요소: `define`, `get`, 파싱하거나 만든 요소의 업그레이드, `connectedCallback`, `disconnectedCallback`, `observedAttributes`가 있는 `attributeChangedCallback` | astrowind: 헤더, 테마 전환, 통계가 이런 요소라 15개 화면 중 14개가 멈춘다. memos: `<relative-time>`, 4개 모두 멈춘다. astro-paper에는 마지막 콜백도 있다 | 그 화면들이 같음; `html_reflection.rs`와 `dom_node_identity.rs`의 사용자 정의 요소 사례 | 450 | 없음 |
| 2 | `::view-transition-*`가 있는 선택자: 정지한 페이지의 어떤 요소와도 맞지 않는다. 라이브러리가 읽는 `mask` 등 단축 속성의 계산된 값. 요소의 `scrollTop`과 `scrollLeft` | astro-paper, 15개 화면 모두. shadcn-store, 4개. shadcn-vue-admin, 대시보드의 차트. 두 Next.js 앱의 채팅 | 그 화면들이 같음 | 150 | 없음 |
| 3 | 섀도 트리: `attachShadow`, 슬롯, 안쪽 스타일, 경계를 넘는 이벤트 | Next.js의 라우트 알림: 24개 화면 중 18개, 스크립트가 실행되는 모든 페이지. memos `<relative-time>` | 그 화면들이 같음; 테스트 10개 | 600 | 자체 클래스가 있는 요소에는 1 |
| 4 | `email`과 `range`의 값과 유효성, 제출 전의 기본 검증 | `email`: astrowind, memos, angular-realworld와 다른 넷. `range`: memos 오디오, frigate | 입력한 뒤의 로그인 폼이 같음; `email_input.rs`와 `range_input.rs`의 주 window 사례 | 350 | 없음 |
| 5 | `new FormData(form, submitter)`, 그 목록과 `formdata` 이벤트 | 대기 상태가 보이는 React와 Next.js의 폼 액션. Shoelace는 이 이벤트에서 필드 값을 더한다 | 그 패턴의 페이지 하나 | 200 | 4 |
| 6 | 팝오버: `popovertarget`, 보이기와 숨기기, `:popover-open`, `toggle` | astro-paper, 글의 목차 | 그 클릭이 같음; 거기에 닿는 `popover.rs`의 사례 | 300 | 없음 |
| 7 | 상자는 있고 문서는 없는 요소로서의 `<iframe>`. 그 window는 이름을 밝히고 거부한다 | memos `/explore`, 비디오를 넣은 메모. dui는 외부 페이지를 불러오지 않는다 | 그 화면이 같음 | 60 | 없음 |
| 8 | `dui-dom` 안의 옵저버 상태 | frigate의 라이브 페이지(`ResizeObserver`), astrowind(`IntersectionObserver`), frigate 설정(`MutationObserver`) | 옮긴 코드에서 그 화면들이 같음 | 500 | 4절 |
| 9 | 스크립트가 만든 시트: `new CSSStyleSheet`, `replaceSync`, 문서와 섀도 트리의 `adoptedStyleSheets` | Vuetify와 아래의 패키지. 정지 상태인 앱 열 개의 화면에는 없다 | Vuetify로 만든 페이지 하나가 같음 | 150 | 섀도 트리에는 3 |

**부분 3의 첫 판에서 빼는 것.** jsdom에는 둘 다 있다. 만들기 전까지는 이름을 밝히고 실행을 끝낸다.

| 뺀 것 | 누가 필요로 하는가 |
|---|---|
| 슬롯 안의 요소에 대한 `::slotted()` | 검색한 패키지 75개 중 6개: Shoelace, Web Awesome, Ionic, Ionicons, Swiper, Framework7. 앱 열 개 중에는 없다 |
| 부분 9 | 같은 여섯 개가 섀도 트리에서 쓴다. 문서에서는 테마에 쓰는 Vuetify, PrimeNG, React Aria, 그리고 두 Next.js 앱이 모두 배포하는 react-resizable-panels |

둘 다 웹 코퍼스에서 다시 센다.

### 집계에 있는 테스트

집계에서 뺀 테스트는 없다. 실패하는 테스트는 [`rust-dom-failing.txt`](../../crates/dui-render-browserless/tests/rust-dom-failing.txt)에 이름으로 나열하며 6절의 항목에 속한다.

## 6. v0.0.1 전에 할 일

**2026-12-31 결정: v0.0.1의 웹에서는 페이지가 보여 주는 것이 하나도 빠지면 안 된다.** 생략 목록은 없다. 아래 항목은 모두 할 일이다. 카드에서 빠진 API의 이름을 밝히는 표시([#3323](https://github.com/de-novo/dui/issues/3323))는 개발 도구이자 출시 기준이며, 앱 열 개와 비교한 경로에서 표시가 하나도 없어야 한다. 빠진 것을 그대로 출시하는 방법이 아니다. 아무 말 없이 내용이 틀리거나 빠지는 것은 표시보다 나쁘다.

보이는 상태가 의존하지 않는 API는 사실에 맞는 작은 답을 주고 표시하지 않는다. 항목을 만들기 전까지 지원하지 않는 호출은 실행을 끝내고 보고서가 이름을 밝힌다.

**전환할 때**는 지금 jsdom이나 현재 워커가 답하므로 전환으로 잃으면 안 된다는 뜻이다. 워커 코드와 그 테스트는 대체 구현이 동작할 때까지 남는다. 순서와 상태는 [#2749](https://github.com/de-novo/dui/issues/2749)에 있다.

| 언제 | 무엇 | 이슈 |
|---|---|---|
| 전환할 때 | `blob:` 주소에 대한 `XMLHttpRequest`, `import`와 스크립트. `Blob`, `File`, `FileReader`는 구현됨 | [#2936](https://github.com/de-novo/dui/issues/2936) |
| 전환할 때 | `onformdata` 속성과 다른 창의 폼. 파일이 든 `FormData`와 요청 본문은 구현됨 | [#2937](https://github.com/de-novo/dui/issues/2937) |
| 전환할 때 | `Blob`으로 만든 `Worker`와 프레임의 worker. 파일로 만든 `Worker`는 만들었다 | [#2938](https://github.com/de-novo/dui/issues/2938) |
| 전환할 때 | `input.files` | [#3325](https://github.com/de-novo/dui/issues/3325) |
| 전환할 때 | 프레임의 window와 문서 | [#3326](https://github.com/de-novo/dui/issues/3326) |
| 전환할 때 | 여러 노드에 걸친 `Range`와 `Selection`. 양 끝점을 설정하고 비교하고 추적할 수 있다. `createContextualFragment`는 범위 시작점의 문맥에 따라 마크업을 읽는다. 여러 노드의 텍스트 읽기, 섀도 트리 안의 선택, 한 노드로 접기는 사유를 표시하고 중단한다. | [#3329](https://github.com/de-novo/dui/issues/3329) |
| 전환할 때 | `buffered`, `played`, `seekable` | [#3331](https://github.com/de-novo/dui/issues/3331) |
| 전환할 때 | 이모지 중간에서 잘린 텍스트 | [#3333](https://github.com/de-novo/dui/issues/3333) |
| 전환할 때 | 쓰는 페이지를 찾지 못한 작은 호출. 예: 월 입력. `::slotted()`가 실행을 끝내지 않아야 한다 | [#3338](https://github.com/de-novo/dui/issues/3338) |
| v0.0.1 전 | 페이지 자신의 저장소를 쓰는 `StorageEvent` | [#3143](https://github.com/de-novo/dui/issues/3143) |
| v0.0.1 전 | `contentEditable` 편집기의 포커스 | [#2728](https://github.com/de-novo/dui/issues/2728) |
| v0.0.1 전 | `blob:` 그림, 파일을 고른 상태 | [#3086](https://github.com/de-novo/dui/issues/3086), [#3335](https://github.com/de-novo/dui/issues/3335) |
| v0.0.1 전 | 개발 서버의 프레임, 실행 후의 `srcdoc` | [#1813](https://github.com/de-novo/dui/issues/1813), [#3134](https://github.com/de-novo/dui/issues/3134) |
| v0.0.1 전 | 컴포넌트 섀도 트리의 텍스트 | [#3144](https://github.com/de-novo/dui/issues/3144), [#3149](https://github.com/de-novo/dui/issues/3149) |
| v0.0.1 전 | 워커의 `OffscreenCanvas`, WebGL 지도 | [#2161](https://github.com/de-novo/dui/issues/2161), [#3337](https://github.com/de-novo/dui/issues/3337) |

모든 worker는 자기만의 문서 인스턴스를 갖고, 그 사이에는 복제된 메시지만 오간다. 한 페이지의 모든 창은 인스턴스 하나를 함께 쓴다([설계](https://github.com/de-novo/dui/issues/2938#issuecomment-8247243678)).

## 7. 한도

조용한 기기 하나에서 첫 화면만, 두 문서를 번갈아 재고, 결정에는 적어도 9회를 쓴다. 평균이 아니라 앱마다 지켜야 한다.

| | 한도 | 첫 수치, 3회 |
|---|---|---|
| 화면의 실제 시간과 프로세서 시간 | jsdom보다 높지 않음 | 양쪽에서 스크립트가 실행된 앱 네 개에서 0.76~1.11초 대비 0.47~0.74초로 33~38% 적고, 프로세서 시간은 27~32% 적다 |
| 프로세스의 최대 메모리 | jsdom보다 높지 않음 | 같은 네 개에서 154~204 MB 대비 148~203 MB |
| 빈 페이지 | jsdom보다 높지 않음 | 이 기기에서 재지 않았다 |
| 텍스트 하나를 60,000번 변경([#2911](https://github.com/de-novo/dui/pull/2911)) | 상한 아래, 최대가 jsdom보다 높지 않음 | 516 MB 대비 453 MB |
| 멤버 읽기 | 1 µs | 0.4~0.8 µs, `querySelector` 1.0. jsdom: 0.1과 0.7 |
| 속성 변경이나 요소 생성 | jsdom보다 높지 않음 | **지키지 못함:** [#3070](https://github.com/de-novo/dui/pull/3070)으로 8.7과 21.7 µs, 그 전에는 19.7과 24.8, jsdom은 6.5와 16.4다. 바쁜 기기에서 200,000번 반복한 값이다. 갈래 C의 일이다 |

**2026-12-30의 프로필.** 1절의 숫자, 텍스트, 객체 형식은 그대로 둔다. 변경에 드는 시간의 대부분은 워커 자신의 옵저버를 위한 기록에 쓰였고, 어떤 페이지도 그것을 볼 수 없다. 이 기록을 Rust에 두면 속성 변경이 8.7 µs가 된다. 그다음 요소 생성에서 가장 큰 비용은 두 문서 모두 소스 위치를 알려고 스택을 읽는 것이다. [#3057](https://github.com/de-novo/dui/pull/3057)이 양쪽에서 이 비용을 줄이므로 한도는 더 빨라진 jsdom과 비교한다.

**열린 채로 있는 페이지.** 2026-12-30에 잰 값이다. 페이지 하나, 저장마다 노드 약 600개 교체, dui가 배포하는 메모리 한도 384 MiB다. "측정값"은 워커가 한도에 대해 세는 양이다.

| 저장 250번 | 끝날 때의 프로세스 | 측정값 |
|---|---:|---:|
| main의 jsdom | 344 MB | 처음 41 MiB, 그 뒤 최대 200, 101 아래로 내려가지 않음 |
| [#3089](https://github.com/de-novo/dui/pull/3089)를 넣은 jsdom | 187 MB | 42~43 MiB |
| #3089를 넣은 Rust DOM | 380 MB | 가장 낮을 때 50~57 MiB, 두 수집 사이에 최대 141 |
| #3089와 [#3094](https://github.com/de-novo/dui/pull/3094)를 넣은 Rust DOM | 235 MB | 가장 낮을 때 46~52 MiB, 최대 64 |

**열린 채로 있는 페이지에서는 "jsdom보다 높지 않음"이라는 한도를 아직 지키지 못한다.** 차이는 약 50 MB다. 줄어들지 않는 WebAssembly 메모리가 18, V8의 힙이 26, 나머지가 10이다. 갈래 C의 [#3093](https://github.com/de-novo/dui/issues/3093)이다.

**`WeakRef`가 있는 같은 페이지, 저장 500번.** 처음에는 문서가 이런 페이지에서 아무것도 해제하지 않았고, 우리 자신의 핸들 표가 교체된 목록을 모두 붙잡았다.

| | 열린 페이지 하나에서의 저장 | 측정값 | 끝날 때의 프로세스 |
|---|---:|---:|---:|
| #3089를 넣은 jsdom | 500 | 42~43 MiB | 187 MB |
| #3089를 넣은 Rust DOM | 158, 그다음 페이지를 다시 연다 | 최대 302 MiB | 471 MB |
| #3089와 [#3094](https://github.com/de-novo/dui/pull/3094)를 넣은 Rust DOM | 500 | 46~73 MiB | 246 MB |

저장 500번의 페이지 테스트가 이것을 지킨다. 다른 이유로 상한에 닿는 페이지도 실패하지 않는다. `{"follow":"reload","because":"memory"}`로 끝나고, 다시 열리며 그 사실을 알린다. 이때 열린 페이지에만 있던 상태는 사라진다.

## 8. 전환을 제안하는 때

다음을 모두, 링크와 함께 #2749에 적는다.

1. 앱 열 개의 모든 화면과, 앱마다 페이지를 바꾸는 클릭 하나가 두 문서에서 같다. 다르면 jsdom의 잘못임이 증명됐다. 보고서는 비교한 화면 수와 전체 화면 수를 밝힌다.
2. 지원하는 프레임워크마다 페이지 하나가 그렇다: React, Next.js, Vue, Svelte, Angular, Astro. 웹 코퍼스도 그렇다. 멈춘 것은 모두 빠진 것의 이름으로 나열한다. 보고서는 세 묶음을 센다: 스크립트와 함께 비교함, 스크립트 없이 비교함, 멈춤.

   웹 코퍼스는 [쇼케이스 목록](../../scripts/showcase-projects.json)의 15개 항목과 [large-router](../../fixtures/large-router)에서 시작한다. 빌드한 HTML 페이지와 지정된 시작 경로, `dui map`이 찾은 구체적인 경로를 센다. CoreUI의 두 항목과 앱 열 개에 겹치는 경로를 포함해 같은 빌드의 경로는 한 번씩만 센다. 빌드에 실패한 프로젝트와 구체적인 주소가 없는 경로 템플릿은 따로 기록한다. 앱 열 개의 구체적인 경로를 포함하며 large-router 매개변수 두 개에는 `one`을 쓴다. 동일한 Next.js 오류 문서는 한 번 센다. 두 Next.js 프로젝트의 매핑이 시간 제한을 넘겨 빌드된 HTML에 없는 클라이언트 경로는 빠질 수 있다. `51fb5c02a`에서 비교한 경로는 397개다. 저장소가 추적하는 스크립트가 있는 HTML 파일 73개 중 65개는 따로 세는 테스트 픽스처다. 나머지 8개는 앞에서 센 large-router 진입점과 사이트, 실험, 증거 자료의 파일 7개다. 두 문서에서 모두 스크립트가 실행돼야 스크립트와 함께 비교한 것으로 센다. 정적 트리가 같다는 사실만으로는 스크립트 실행을 확인할 수 없다.

3. 메인테이너가 집계에서 뺀 것을 제외한 모든 페이지 테스트가 통과한다.
4. 7절의 한도를 지킨다.
5. 자신의 쓰레기를 볼 수 있는 페이지를 셌다. 각각 상한 아래에 머물거나 7절처럼 다시 열린다.
6. jsdom이 보여 주는 화면을 하나도 잃지 않고, 6절에서 "전환할 때"로 표시한 항목을 모두 만들었다.
7. 워커의 메모리, 프로세서, 시간 한도에 Rust 문서에서 통과하는 테스트가 있다.
8. 실제 뷰어에서 라이브 화면, 저장, 재생이 Rust 문서로 동작한다.

그러면 메인테이너가 전환을 결정하고, 나중에 jsdom 제거를 결정한다.

## 9. 갈래

각자의 파일이 있는 갈래 세 개다. `members.rs`와 `names.txt`의 표는 함께 쓴다. 갈래는 자기 부분의 줄만 더하고, 푸시하기 전에 main을 병합한다.

| 갈래 | 부분 | 파일 |
|---|---|---|
| A, 요소 | 1, 3, 6, 7 | `tree.rs`, `nodes.rs`, `markup.rs`, `lists.rs`, `events.rs`, 새 파일 `custom.rs`, `shadow.rs`, `popover.rs` |
| B, 스타일과 폼 | 2, 4, 5, 9 | `selector.rs`, `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `media.rs`, `controls.rs`, `focus.rs`, 새 파일 `forms.rs` |
| C, 경계와 수명 | 8, 4절, 한도, 중단 신호, 비교 | `wasm.rs`, `value.rs`, `free.rs`, `observers.rs`, `abort.rs`, `window.rs`, `adapters/rust-dom`, `build.rs` |

A가 가장 많은 화면을 열기 때문에 먼저다. 갈래가 둘뿐이면 B의 부분 2는 A로, B의 나머지는 C로 간다. 풀 리퀘스트마다 어느 화면을 여는지, 페이지 테스트 수가 어떻게 바뀌는지, `adapters/rust-dom`에 몇 줄을 더하고 빼는지 적는다.
