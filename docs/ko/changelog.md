# 변경 이력 (Changelog)

[English](../../CHANGELOG.md) | 한국어 | [简体中文](../zh-CN/changelog.md)

이 프로젝트의 주요 변경 사항을 기록합니다.
형식은 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)를 따르며, 버전은 [Semantic Versioning](https://semver.org/spec/v2.0.0.html)을 준수합니다.

## [Unreleased]

- `dialog` 안에 다른 `dialog`가 있거나, 두 `dialog`의 화면 이름이 같아지거나, 읽을 수 없는 스타일시트(없는 파일의 `@import`, HTTP·HTTPS가 아닌 주소)가 있어도 정적 HTML 사이트를 더 이상 거부하지 않습니다. 그런 스타일시트는 이유와 함께 읽지 못한 것으로 표시합니다. `rel="STYLESHEET"`도 `rel="stylesheet"`와 똑같이 읽습니다.

## [v0.2.1] - 2026-12-20

- 컴파일러 오라클이 TypeScript 7.1 안정 API 하위 경로를 지원해 TypeScript 7.1 이상 프로젝트에서 `dui`가 정상 동작합니다([#1590](https://github.com/de-novo/dui/pull/1590)).
- 컴파일러로 증명된 프레임워크 세션 저장소 사실 추출([#1587](https://github.com/de-novo/dui/pull/1587))과 기존 미모델 CSS 속성의 공용 스타일 개념([#1567](https://github.com/de-novo/dui/pull/1567))을 추가했습니다.
- 브라우저 없이 실행할 때 인라인 크기 격리가 적용돼도 고정된 플렉스 항목의 크기는 따로 확인하고, 위치와 스크롤 범위는 미확정으로 유지합니다.
- 브라우저 없이 실행할 때 크기가 미확정인 알림을 보류하고 화면을 미검증으로 표시하며, 사용자 정의 속성에 유한하지 않은 치수를 쓴 시점을 기록합니다.
- 레이아웃 측정 시 대기 중인 관찰자 콜백과 현재 위치 계산을 분리하고, 이동한 측정 대상과 측정을 막는 상자들을 원인별로 추적합니다.
- 이미지의 너비나 높이가 0으로 확정되면 누락된 이미지의 안내 표시도 해당 크기를 지키며 진단 정보는 유지합니다.
- 경쟁할 논리 축 선언이 없으면 쓰기 방향을 알 수 없어도 물리 축 넘침 값을 유지합니다.
- 평면 요소의 뒷면 표시 속성과 위젯 강조색 때문에 상자 측정이 막히던 문제를 수정했습니다. 큰 실행 보고서에는 앱이 측정을 시도한 요소를 먼저 표시합니다.
- 비ASCII 클래스명 때문에 뒤따르는 빌드 스타일이 사라지던 문제를 수정했습니다. 미검증 화면에서 한 열의 너비를 측정할 수 없어도 그리드 미리보기는 주변 열을 유지합니다.
- 브라우저리스 실행에서 워크스페이스 안의 매핑된 HTML 빌드를 찾고, 사용할 수 없는 브라우저 기능을 올바르게 구분하며, 소스 맵 인덱스의 메모리 사용량을 줄였습니다. 결과를 알 수 없는 화면 스크롤은 미검증으로 남습니다.

## [v0.2.0] - 2026-12-06

### 주요 변경

- **브라우저 없는 실행이 기본값이 됐다.** `dui map`/`dui open`은 정적 소스 모델 결과를 먼저 보여 주고, 앱의 빌드된 클라이언트 JS를 격리된 Node + jsdom 런타임(네트워크 없음, 512 MB 상한, Chromium·에뮬레이터 없음)에서 실행해 실행 결과로 바꿔 끼운다. 실패하면 표시가 붙은 정적 결과를 유지한다. `--no-execute`로 정적 경로만 쓸 수 있다. ([#795](https://github.com/de-novo/dui/issues/795), [#807](https://github.com/de-novo/dui/pull/807), [#817](https://github.com/de-novo/dui/pull/817), [#822](https://github.com/de-novo/dui/pull/822))
- **`dui expand --execute`**: 레이아웃 브리지, 지연 이미지, 정적 HTML 문서, 빌드 단위 결과 캐시(/demo 처음 실행 44.8초 → 4.5초). ([#769](https://github.com/de-novo/dui/pull/769), [#783](https://github.com/de-novo/dui/pull/783), [#786](https://github.com/de-novo/dui/pull/786))
- **기본 언어는 운영체제 설정을 따른다** (`--language` > 상태 > OS > 알 수 없음), 출처와 함께 기록한다. ([#798](https://github.com/de-novo/dui/pull/798))
- **컴파일러 시맨틱 오버레이**: 프로젝트의 TypeScript 7 컴파일러가 `TypeOracle` 뒤에서 slot 타입과 항목 스키마를 보강하고, 실패하면 구문 분석으로 돌아간다. ([#810](https://github.com/de-novo/dui/pull/810))
- **Chrome 대비 렌더링 정확도**: 빌드 CSS 캐스케이드, 글꼴 기준 단위, transform, 반복 배경, 레이아웃 수정으로 측정 대상인 Obora · /demo · dui 사이트 화면이 4px 안 100%(실행 /demo 데스크톱 97.1%), 틀린 값 0이 됐다. 데모 오픈소스 6개 프로젝트에서도 측정한 모든 화면의 틀린 값이 0이 됐고, 증명할 수 없는 값은 알 수 없음으로 남는다. ([#788](https://github.com/de-novo/dui/pull/788), [#792](https://github.com/de-novo/dui/pull/792), [#799](https://github.com/de-novo/dui/pull/799), [#809](https://github.com/de-novo/dui/pull/809), [#819](https://github.com/de-novo/dui/pull/819), [#823](https://github.com/de-novo/dui/pull/823))
- **소스 모델에서 화면 확인 기준을 자동으로 만든다.** 앱별 설정 없이 캡처된 화면을 검증한다. ([#814](https://github.com/de-novo/dui/pull/814))
- **뷰어**: 모델 카드가 transform과 실행 결과 이미지를 그린다. 사람에게 커버리지 비율과 목표치를 보여 주지 않는다(에이전트는 `dui audit`/MCP로 받는다). 지도 캔버스에 키보드 포커스 테두리를 보여 준다. 캡처 카드뿐 아니라 모델로 그린 카드에서도 연결선이 카드 안 링크 요소에서 시작한다. ([#815](https://github.com/de-novo/dui/pull/815), [#820](https://github.com/de-novo/dui/pull/820), [#801](https://github.com/de-novo/dui/pull/801), [#825](https://github.com/de-novo/dui/pull/825))
- **공개 데모 검증을 PR에서도 실행한다.** Pages 빌드와 `verify:pages-demo`가 배포 없이 PR에서 돌고, 데모 배포가 복구됐다. ([#801](https://github.com/de-novo/dui/pull/801))

### 알려진 문제

- Next.js App Router 화면 두 개(next-shadcn-admin `/`, shadcn-store `/landing`)는 아직 펼칠 수 없다. map 단계가 안쪽 컴포넌트의 slot·list를 가리키는 연결을 기록하기 때문이다 — [#828](https://github.com/de-novo/dui/issues/828).
- 데모 오픈소스 6개 프로젝트의 4px 안 위치 일치는 아직 낮다. Next.js App Router 프로젝트는 클라이언트 빌드에 HTML 시작점이 없어 정적 결과로 대신한다.

### Added

- `dui model PROJECT ENTRY.tsx`로 TSX에서 소스 모델을 추출한다. ([#355](https://github.com/de-novo/dui/issues/355))
- 버전 있는 소스 모델, 스키마 버전 1: 화면, 컴포넌트, 슬롯, 분기, 목록, 아이템 스키마, 이동 엣지, 공통 스타일 속성, 디자인 토큰을 담는다. JSON Schema, 참조를 검사하는 Rust 리더, TSX 참조 예제를 함께 둔다(`npm run check:source-model`) ([#353](https://github.com/de-novo/dui/issues/353)).
- 로컬 URL이나 정적 빌드로 웹 화면을 탐색하고 네이티브 소스에서 경로를 찾아 시뮬레이터 캡처를 연결할 수 있다. ([#238](https://github.com/de-novo/dui/pull/238), [#241](https://github.com/de-novo/dui/pull/241), [#243](https://github.com/de-novo/dui/pull/243)).
- 캡처 근거를 검사하고 실패한 칸을 다시 검증하며 PR에서 화면을 비교할 수 있다. ([#199](https://github.com/de-novo/dui/pull/199), [#201](https://github.com/de-novo/dui/pull/201), [#205](https://github.com/de-novo/dui/pull/205)).

- 중첩 스크롤 셸을 포함한 풀페이지 전체 높이 캡처 및 웹 캔버스·GPUI 데스크톱 실제 비율 카드 배치 ([#148](https://github.com/de-novo/dui/pull/148), [#150](https://github.com/de-novo/dui/pull/150)).
- WAI-ARIA 네비게이션 메뉴 펼침, 공식 컴파일러 라우트 레지스트리 조회(`routeTree.gen.ts` `FileRoutesByTo`, React Router 생성 타입), zero-config `dui scan .`, Vite·Next.js·정적 HTML 자동 감지 `dui map .` ([#150](https://github.com/de-novo/dui/pull/150), [#154](https://github.com/de-novo/dui/pull/154)).
- 프레임워크 비종속 HTML/WAI-ARIA 모달·다이얼로그·드로어·팝오버 자동 캡처 및 2D 캔버스 자식 오버레이 노드(`<path>#overlay:<slug>`)·CSS 애니메이션 안정화·콘텐츠 해시 블롭 캐싱 ([#158](https://github.com/de-novo/dui/pull/158), [#162](https://github.com/de-novo/dui/pull/162)).
- GPUI 데스크톱 UX 웹 1:1 정렬: 풀-블리드 캔버스, 플로팅 글래스 레일·인스펙터, 커서 기준 연속 줌, 네이티브 투명 macOS `TitleBar`, 장애물 회피 거터 연결선 및 호버/선택 하이라이트 ([#156](https://github.com/de-novo/dui/pull/156), [#160](https://github.com/de-novo/dui/pull/160)).
- 특정 UI 컴포넌트 라이브러리에 의존하지 않는 프레임워크 단 React 제어 props 및 네이티브 HTML/WAI-ARIA 컨트롤 상태 추출 (`package: "react"`, `package: "html-aria"`) ([#140](https://github.com/de-novo/dui/pull/140)).
- 공식 TypeScript 6/7 AST 폴백(`adapters/vite/parser.mts`, `npm run check:vite7`)으로 Vite 7 정식(Level 2) 지원 추가 ([#133](https://github.com/de-novo/dui/pull/133)).
- Vite 7·8 양쪽에서 동작하는 React Router 7/8 정적 라우트 자동 발견(`createBrowserRouter`, `createHashRouter`, `createMemoryRouter`, 중첩 JSX `<Route>`, `index`, `:param`, `*` splat) 추가 ([#134](https://github.com/de-novo/dui/pull/134), [#135](https://github.com/de-novo/dui/pull/135)).
- 대화형 브라우저 로그인 세션 캡처(`dui auth login <URL> --out FILE`) 추가 — `HttpOnly` 쿠키·`localStorage`·`sessionStorage`를 `0600` 권한의 Playwright 호환 `storageState.json`으로 저장 ([#137](https://github.com/de-novo/dui/pull/137)).
- 공용 컴파일러 오라클 IR, Ink 5 · React Native · Expo Router 5 `tsc` 룰팩 및 공식 6개 툴체인 진단(`dui toolchains`) 추가 ([#124](https://github.com/de-novo/dui/pull/124)).
- SemVer 및 3개 언어 `CHANGELOG` 버전 동기화 CI 가드(`npm run check:version`)를 `check:style`에 연동 ([#131](https://github.com/de-novo/dui/pull/131)).
- 뷰어 UI 설계·검수용 에이전트 스킬(`anti-ui-slop`, `web-design-guidelines`) 등록 ([#132](https://github.com/de-novo/dui/pull/132)).

### Changed

- CLI에서 개발 빌드와 안정 릴리스를 구분하고 홈페이지에는 설치기가 기본으로 선택하는 버전을 표시한다.

- `dui map` / `dui run` CLI 기본값 단순화, 불변 PNG 캐시 및 카드별 GPU 블러 제거로 캔버스 즉시 렌더링 개선 ([#144](https://github.com/de-novo/dui/pull/144), [#145](https://github.com/de-novo/dui/pull/145), [#152](https://github.com/de-novo/dui/pull/152)).
- 생태계·룰팩 라이브러리를 하드 버전 게이트에서 분리: 하드 `>=` 기준선 검사는 핵심 컴파일러·호스트·UI 런타임(`tsc`, `vite` 7+, `react` 18+, `host: "next"` 시 `next` 16+)에만 적용하고, 더 새로운 안정 메이저는 항상 허용하며 룰팩 라이브러리 버전 차이는 스캔 중단 없이 비치명적 `versionNotes`로 기록 ([#136](https://github.com/de-novo/dui/pull/136)).
- 워크스페이스 및 데스크톱 크레이트 버전을 `0.2.0`으로 동기화.

### Removed

- 디자인 다양성을 저해하는 하드코딩 전역 디자인 결함 휴리스틱(`design_lint.rs`, `designAudit`, 라이브 린트, 미사용 합성 DOM 속성)을 제거하고 객관적 렌더 증거 + 향후 `DESIGN.md`/플러그인 검증(`v0.3.0`, [#167](https://github.com/de-novo/dui/issues/167)) 방향으로 전환 ([#164](https://github.com/de-novo/dui/pull/164), [#166](https://github.com/de-novo/dui/pull/166)).
- 실제 코드 기반 렌더링과 성격이 다른 임시 iframe 라이브 마운트(`dui open --live` / `--live-url`, `/live-surface/*`) 및 뷰어 `라이브 열기` 버튼을 제거 ([#169](https://github.com/de-novo/dui/issues/169)).

## [v0.1.0] - 2026-11-23

### Added

- 범용 인증 세션 지원(`storageState.json` · `localStorage` · `sessionStorage` · `extraHeaders` · chunked 응답 지원 `POST authFlow` · `env:` 비밀값 간접 참조/리댁션 · 인증별 캐시 분리) 및 GitHub PR 코멘트용 `dui diff ... --markdown` 출력 ([#128](https://github.com/de-novo/dui/pull/128)).
- iOS Simulator 서피스 어댑터(`host: "ios"`, `xcrun simctl` 스크린샷 + XCUI 접근성 트리 → `RenderNodeSnapshot`) 및 `macos-required` / `no-ios-simulator` 정직 보고 ([#123](https://github.com/de-novo/dui/pull/123)).
- GPUI 데스크톱 뷰어(`apps/desktop`)에 개발자도구형 요소 인스펙터 · 중첩 박스 모델 다이어그램 · 디자인 결함 오버레이 패리티 추가 ([#122](https://github.com/de-novo/dui/pull/122)).

### Changed

- TypeScript 오라클 런타임 요구 사항을 Node 26 고정에서 Node 22+ LTS(`22` / `24` / `26+`)로 완화 ([#126](https://github.com/de-novo/dui/pull/126)).
- `designAudit` 결함을 `(kind, path, width, nodeId)` 기준으로 중복 제거(`occurrences` · `rawTotal` 포함)하고 겹침·터치 타깃·간격 편차 오탐 기준을 강화 ([#126](https://github.com/de-novo/dui/pull/126)).
- 워크스페이스 버전을 `apps/desktop`과 맞춰 `0.1.0`으로 동기화.

### Fixed

- 탐색한 페이지 문서가 HTTP `4xx`/`5xx`(404 · 500 등)를 반환하면 `unverified` (`http-error`)로 실패 처리(`/favicon.ico` 404 오탐 방지) ([#126](https://github.com/de-novo/dui/pull/126)).
- TUI 캡처(`htop`, `fzf`)용 VT100 `CSI b` (`REP`) / `CSI X` (`ECH`), 블록 문자(`▌` `▏` `█`), 소문자 `p`/`q` 글리프 정렬 및 텍스트 셀 대비 샘플링 수정 ([#117](https://github.com/de-novo/dui/pull/117)).

## [v0.0.9] - 2026-11-23

### Added

- Android 모바일 서피스 어댑터(`host: "android"`, `adb screencap` + `uiautomator` XML → `RenderNodeSnapshot`) ([#111](https://github.com/de-novo/dui/pull/111)).
- Electron 45 데스크톱 어댑터(`host: "electron"` + `ipcMocks`) 및 GPUI AccessKit → `RenderNodeSnapshot` 렌더 트리 Diff ([#112](https://github.com/de-novo/dui/pull/112)).
- Radix UI 1 / shadcn/ui 4 선언형 `control` 룰팩 및 Next.js 16 App Router 호스트(Server Component 경계 보고 포함) ([#113](https://github.com/de-novo/dui/pull/113)).
- 6대 디자인·접근성 결함 자동 진단 엔진(AI 정형 JSON + 2D 캔버스 오버레이) 및 병렬 멀티 워커 캡처(`concurrency`) ([#114](https://github.com/de-novo/dui/pull/114)).
- 개발자도구형 요소 인스펙터, 중첩 박스 모델 오버레이(`margin` · `padding` · `border` · `gap` · `borderRadius` · 속성), 요소 간 거리 레드라인 가이드 ([#115](https://github.com/de-novo/dui/pull/115)).

## [v0.0.8] - 2026-11-23

### Added

- 멀티 서피스 추상화 기반(`SurfaceRegistry` · `NoopOracle` · 박스 모델/속성 확장 `RenderNodeSnapshot` IR) ([#107](https://github.com/de-novo/dui/pull/107), [#108](https://github.com/de-novo/dui/pull/108)).
- 번들러 비종속 Universal Web 호스트(`static` / `url` / `command`) ([#109](https://github.com/de-novo/dui/pull/109)).
- Universal TUI 어댑터(`host: "pty"`, 순수 VT100/ANSI 에뮬레이터 → `RenderNodeSnapshot` + 모노스페이스 PNG) ([#110](https://github.com/de-novo/dui/pull/110)).

## [v0.0.7] - 2026-11-22

### Added

- 실 API 프록시 모드(`apiMode: "live"` / `"hybrid"`, 기본 변경 요청 차단), 브랜치 비교(`dui diff --base`), 요소 단위 `renderDiff` + 지연 픽셀 Diff 및 2D 캔버스 인라인 브랜치 변경 하이라이트 ([#81](https://github.com/de-novo/dui/pull/81), [#85](https://github.com/de-novo/dui/pull/85), [#88](https://github.com/de-novo/dui/pull/88), [#92](https://github.com/de-novo/dui/pull/92)).
- 선언형 P2 룰팩 확장(Redux Toolkit 2 · Jotai 3 · XState 5 · React Hook Form 7 · valibot 1) 및 임의 `stateBudget` 제한 제거 ([#90](https://github.com/de-novo/dui/pull/90), [#94](https://github.com/de-novo/dui/pull/94)).

## [v0.0.6] - 2026-11-22

### Added

- 99% UI 상태 커버리지 감사(`dui audit` / MCP `audit` / 뷰어 `/api/audit`) 및 미해결 코멘트 배지 ([#45](https://github.com/de-novo/dui/pull/45)).
- 표준 `URLSearchParams`와 선언형 `kind: "search"` 룰 기반의 라이브러리 비종속 URL 쿼리 파라미터 추적 및 `normalizedQuery` 기록 ([#58](https://github.com/de-novo/dui/pull/58)).
- GPUI 데스크톱 뷰어 `dui live` 실시간 상태 조작, 미검증 HTTP 오류 진단 카드, Figma 키보드 단축키 ([#60](https://github.com/de-novo/dui/pull/60)).

### Changed

- GPUI 데스크톱 뷰어의 디자인 토큰·레이아웃·조작을 웹 캔버스 UI와 1:1 일치시킴 ([#47](https://github.com/de-novo/dui/pull/47), [#49](https://github.com/de-novo/dui/pull/49)).
- 웹·GPUI 뷰어 모두 노드 선택 시 전체 지도를 유지하고 비연관 노드·엣지만 흐리게 처리하도록 개선 ([#51](https://github.com/de-novo/dui/pull/51)).

### Fixed

- GPUI 데스크톱 뷰어의 SQLite `cells.status_json` 파싱(`status` 태그) 및 인스펙터 폭 동기화 오류 수정 ([#53](https://github.com/de-novo/dui/pull/53), [#55](https://github.com/de-novo/dui/pull/55)).

## [v0.0.5] - 2026-11-21

### Added

- SQLite · CLI(`dui comment`) · MCP(`comment_*`) · 뷰어(`/api/comments`) 전반의 화면·상태·폭·전환 리뷰 코멘트 ([#39](https://github.com/de-novo/dui/pull/39)).
- `~/.dui/dui.db`를 직접 읽는 GPUI + `gpui-kit 0.10.0` 네이티브 데스크톱 뷰어(`apps/desktop`, `dui desktop`) ([#41](https://github.com/de-novo/dui/pull/41)).
- 오픈코어 라이선스 경계 구축(`Apache-2.0` 코어 + `ee/LICENSE` 상용 엔터프라이즈) ([#43](https://github.com/de-novo/dui/pull/43)).

## [v0.0.4] - 2026-11-21

### Added

- 행동 기반 전환 리플레이(`dui transitions` / MCP `transitions`) 및 뷰어 내 `extracted` · `inferred` · `verified` 엣지 출처 표시 ([#32](https://github.com/de-novo/dui/pull/32)).
- `dui open` · `dui serve`로 바로 여는 단일 바이너리 내장 웹 뷰어 ([#29](https://github.com/de-novo/dui/pull/29)).
- 태그 기반 버전 표기(`dui --version`), 업데이트 확인·적용(`dui update --check` / `dui update`), `PATH` 자동 설정이 포함된 태그 기반 소스 설치기 ([#29](https://github.com/de-novo/dui/pull/29), [#30](https://github.com/de-novo/dui/pull/30)).
- 화면 지도 Figma 방식 두 손가락 트랙패드 이동, 핀치 줌, 줌 단축키 지원 ([#36](https://github.com/de-novo/dui/pull/36)).

### Changed

- 화면 지도 노드를 실제 캡처 폭과 1:1 크기로 키우고 최대 3배 확대 및 `1:1` 이동 버튼 추가 ([#34](https://github.com/de-novo/dui/pull/34)).

### Fixed

- 모노레포 상위 디렉터리에 호이스트된 `node_modules/typescript` 탐색 지원 ([#30](https://github.com/de-novo/dui/pull/30)).

### Removed

- 내장 뷰어로 대체된 레거시 정적 `graph.html` 및 `history.html` 갤러리 제거 ([#29](https://github.com/de-novo/dui/pull/29)).

## [v0.0.3] - 2026-11-21

### Added

- 모듈 그래프 기반 콘텐츠 해시 캡처 캐시, `--force`, `dui prune` ([#25](https://github.com/de-novo/dui/pull/25)).
- 두 캡처 간 변경 칸 diff(`dui diff` / MCP `diff` / 뷰어 diff 모드), 변경 소스 파일 표기 및 픽셀 차이 오버레이 ([#26](https://github.com/de-novo/dui/pull/26)).
- AccessKit 요소 트리 관찰과 렌더 환경 부재 보고를 포함한 오프스크린 네이티브 GPUI(`gpui-kit`) 렌더링 ([#27](https://github.com/de-novo/dui/pull/27)).
- 공유 `dui live` · MCP `live` 계약 기반 영속 네이티브 `gpui-kit` 라이브 세션 ([#28](https://github.com/de-novo/dui/pull/28)).

## [v0.0.2] - 2026-11-21

### Added

- React, Tailwind CSS, shadcn/ui, React Flow 기반 아카이브 화면 지도 웹 뷰어 ([#15](https://github.com/de-novo/dui/pull/15)).
- `dui inspect` 및 MCP `inspect`를 통한 타입드 컴포넌트 상태 조회 ([#17](https://github.com/de-novo/dui/pull/17)).
- 영속 웹 라이브 세션(`dui live` / MCP `live`) 상태 편집·초기화·스냅샷 저장 및 뷰어 연동 ([#18](https://github.com/de-novo/dui/pull/18), [#19](https://github.com/de-novo/dui/pull/19), [#20](https://github.com/de-novo/dui/pull/20)).
- `dui-core` 순수 도메인 모델 및 저장소 포트 ([#21](https://github.com/de-novo/dui/pull/21)).
- Drizzle 마이그레이션 공유 및 무손실 히스토리 가져오기를 지원하는 로컬 SQLite 메타데이터 저장소 ([#22](https://github.com/de-novo/dui/pull/22)).
- 결정적 계획 및 커버리지 검증 게이트(`npm run check:m1`) ([#23](https://github.com/de-novo/dui/pull/23)).
- 다국어 화면 캡처, 누락 번역·텍스트 넘침·RTL 감사 및 뷰어 `en` / `zh-CN` / `ko` UI 언어 전환 ([#24](https://github.com/de-novo/dui/pull/24)).

## [v0.0.1] - 2026-11-20

### Added

- 초기 `dui` CLI 및 MCP stdio 서버 (`scan`, `run`, `map`, `replay`, `history`, `mcp`).
- 공식 TypeScript 6/7 컴파일러 분석, 타입드 GET 자동 목, Vite 호스트 및 다폭 Chromium CDP 캡처.
- 프로젝트·브랜치·워크트리별 `~/.dui/` 로컬 아카이빙 및 소스 설치기.

[Unreleased]: https://github.com/de-novo/dui/compare/v0.2.1...HEAD
[v0.2.1]: https://github.com/de-novo/dui/compare/v0.2.0...v0.2.1
[v0.2.0]: https://github.com/de-novo/dui/compare/v0.1.0...v0.2.0
[v0.1.0]: https://github.com/de-novo/dui/releases/tag/v0.1.0
[v0.0.9]: https://github.com/de-novo/dui/compare/v0.0.8...v0.0.9
[v0.0.8]: https://github.com/de-novo/dui/compare/v0.0.7...v0.0.8
[v0.0.7]: https://github.com/de-novo/dui/compare/v0.0.6...v0.0.7
[v0.0.6]: https://github.com/de-novo/dui/compare/v0.0.5...v0.0.6
[v0.0.5]: https://github.com/de-novo/dui/compare/v0.0.4...v0.0.5
[v0.0.4]: https://github.com/de-novo/dui/compare/v0.0.3...v0.0.4
[v0.0.3]: https://github.com/de-novo/dui/compare/v0.0.2...v0.0.3
[v0.0.2]: https://github.com/de-novo/dui/compare/v0.0.1...v0.0.2
[v0.0.1]: https://github.com/de-novo/dui/releases/tag/v0.0.1
