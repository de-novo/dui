[English](../en/supported-frameworks.md) | [简体中文](../zh-CN/supported-frameworks.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/supported-frameworks.md)을 기준으로 본다.

# dui가 분석하고 렌더링할 수 있는 범위

이 문서는 개별 작업 경로를 설명한다. 프레임워크 데모는 사용 예시이며 [웹 지원 판정](roadmap.md#web-qualification)에 반영하지 않는다. 모든 공개 웹 API와 기능에는 독립적인 [동작 검증 근거](platform-inventory.md#web-api)가 필요하다. 배포 조건을 충족한 플랫폼은 아직 없다.

이 표는 `main` 개발판 기준이다. 기본 설치판에서는 [검증된 첫 캡처](../../README.ko.md#first-run)를 실행하고, 개발판 명령을 고르기 전에 표시된 버전을 확인한다.

타입을 알아낼 때 dui는 프로젝트의 공식 컴파일러에 질의한다. 화면 지도를 만들 때는 플랫폼 렌더러로 실행 중인 앱을 관찰할 수도 있다. 한 프로젝트에서 두 경로를 함께 쓸 수 있다. [아키텍처](architecture.md) · [화면 지도 명세](web-viewer.md)

| 작업 | 입력과 결과 | 검증 근거 |
|---|---|---|
| 타입이 있는 UI 상태 추출 | `dui scan`은 프로젝트의 TypeScript 프로그램을 읽는다. 규칙은 특정 심볼을 찾아 컴파일러가 제공하는 타입으로 상태 슬롯, 경로 매개변수 등의 정보를 추출한다. | [추출기](../../crates/dui/src/typescript/extract.rs) · [규칙 검사](../../tools/check/examples/cli-cases/rules.rs) |
| 웹에서 이동 가능한 페이지 탐색 | `dui map`에 로컬 URL(`--url`)이나 정적 빌드(`--build-dir`)를 넘기면 dui가 브라우저 없이 서버가 보낸 HTML의 동일 출처 링크를 따라간다. `--capture`를 주면 Chromium이 렌더링된 페이지의 링크를 따라가며 지정한 너비로 페이지를 캡처한다. 실행 중인 Angular 앱에는 URL을 쓸 수 있다. Vue Router, SvelteKit, Astro, Preact는 빌드한 예제 앱으로 정적 빌드 경로를 검사한다. | [URL 검사](../../tools/check/examples/cli-cases/map_url.rs) · [빌드한 앱 검사](../../tools/check/examples/cli-cases/frameworks.rs) |
| 빌드가 없는 Astro 앱의 지도 만들기 | `dist/`가 없으면 `dui map`은 `src/pages`의 페이지 파일(`.astro`, `.md`, `.mdx`, `.html`)을 나열한다. **나오는 것:** 주소가 고정된 페이지마다 화면 하나, 매개변수가 있는 페이지 파일마다 화면 하나. `--server`를 쓰면 고정 페이지는 개발 서버가 보낸 내용을 보여 준다. 서버가 없으면 카드는 기다리며 `No build and no server`라고 표시한다. **나오지 않는 것:** `getStaticPaths`가 돌려주는 주소. dui는 이 함수를 실행하지 않는다. `--server`를 쓰면 이미 읽은 페이지의 링크로 카드를 열 수 있다. 일치하는 링크가 없으면 주소를 알 수 없는 이유가 카드에 나온다. `public/`의 파일과 통합 기능이 추가하는 페이지는 나열하지 않는다. Astro 설정의 `srcDir`, `base`, `trailingSlash`, `i18n`은 읽지 않았다고 한 번 알린다. 빌드가 생기면 지도가 열려 있는 동안에도 빌드의 모든 페이지가 나온다. | [페이지 읽기](../../crates/dui/src/astro_map/source_pages.rs) · [테스트](../../crates/dui/src/astro_map/tests.rs) |
| 프레임워크 라우트 목록 작성 | 브라우저를 쓰지 않는 기본 지도에서 SvelteKit 프로젝트는 빌드가 만든 라우트 매니페스트를 평가하고, Angular 프로젝트는 지연 로딩을 포함한 라우터 설정을 실행한다. 둘 다 프로젝트의 빌드 도구가 산출물을 만든 뒤 dui의 격리된 브라우저리스 워커 안에서 이루어진다. Angular 프로젝트에 `@angular/compiler`가 있으면 라우트보다 먼저 불러온다. 주입을 쓰는 가드가 있는 라우트 파일은 npm이 부분 컴파일 상태로 배포하는 패키지를 가져오기 때문이다. `source-model.json`은 고정 라우트와 매개변수 라우트, 입증할 수 있는 소스 컴포넌트와 레이아웃 체인을 기록한다. 찾지 못한 컴포넌트는 명시적으로 남긴다. 선언된 리디렉션은 대상 카드에 표시하는 리디렉션 간선이 되고, 와일드카드 라우트는 진단이 된다. 템플릿 확장은 언어 어댑터가 생길 때까지 자리표시자로 남는다. | [라우트 목록 어댑터](../../crates/dui/src/route_inventory.rs) · [회귀 테스트](../../crates/dui/tests/framework_route_inventory/main.rs) |
| 네이티브 화면 선언 탐색 | `dui map`은 프로젝트의 TypeScript 도구로 React Navigation과 Expo Router 선언을, Dart 분석기로 Flutter 경로를 읽는다. Xcode가 있는 macOS에서는 앱의 인덱스 스토어와 swift-syntax로 SwiftUI 화면을 읽는다([규칙](roadmap.md#swiftui-screen-discovery), 실험 단계). 카드마다 소스 위치를 표시한다. 기기 없이 실행할 수 있으며 이 단계의 캡처 시도는 0건이다. | [탐색 어댑터](../../adapters/native-map) · [오픈소스 앱 검사](../../tools/check/examples/cli-cases/native.rs) |
| 네이티브 컴포넌트 소스 미리보기 | `dui map`은 제한된 UI 기본 요소를 제공하고 `swiftc` 또는 `kotlinc`로 SwiftUI·Compose 컴포넌트를 컴파일한다. 관찰한 상태와 스위치를 저장하고, 지원하지 않는 호출이 있으면 그 이유를 저장한다. 뷰어는 아직 이를 보여 주지 않는다([#2781](https://github.com/de-novo/dui/issues/2781)). 별도 도구로 독립 HTML 파일을 만들 수도 있다. | [상태 기록](../../crates/dui/src/native_map/previews/scene.rs) · [상태 검사](../../tools/check/examples/cli-cases/components.rs) · [HTML 내보내기 도구](../../scripts/source-preview.mts) · [HTML 검사](../../scripts/check-source-preview.mts) · [지도에서 열기](web-viewer.md#portable-source-map) |
| 네이티브 모바일 UI 캡처 | Android는 연결한 기기나 에뮬레이터를, iOS는 macOS의 시뮬레이터에 설치한 앱을 사용한다. 촬영한 PNG를 소스 카드에 연결하려면 `dui map attach`를 쓴다. 가져온 칸은 미검증(`unverified`)으로 남고 검증 커버리지는 늘지 않는다. 캡처에 필요한 실행 환경이 없으면 해당 칸을 렌더 불가(`unrenderable`)로 표시하고 이유를 기록한다. | [Compose 에뮬레이터 검사](../../tools/check/examples/cli-cases/compose.rs) · [iOS 시뮬레이터 검사](../../.github/workflows/ios-simulator.yml) · [캡처 연결 검사](../../tools/check/examples/cli-cases/native.rs) |
| 데스크톱·터미널 UI 캡처 | GPUI 예제는 선언된 상태를 렌더링하고 요소 트리를 기록한다. Electron 호스트는 Chromium으로 웹 렌더러의 콘텐츠를 캡처하며 IPC 목을 지정할 수 있다. 가상 터미널에서 명령을 실행하면 문자 격자와 PNG를 얻는다. | [GPUI](../../tools/check/examples/gpui-kit/capture.rs) · [Electron](../../tools/check/examples/cli-cases/electron.rs) · [터미널](../../tools/check/examples/cli-cases/terminal.rs) |

## 라이브러리 규칙의 역할

예를 들어 TypeScript 규칙은 Zustand의 `create`를 스토어로, Zod의 `object`를 스키마로 인식한다. 각 호출의 타입은 컴파일러가 제공한다. 패키지의 설치 여부만으로는 화면이 어떤 상태를 사용하는지 알 수 없다. 인식하는 패키지와 심볼은 기본 규칙에서 확인할 수 있으며 프로젝트별 규칙은 `rulePacks`로 추가한다. [기본 규칙](../../rules/web.json) · [매니페스트 명세](../reference.md)

실험 단계의 `@ui-sdk/core` 규칙 팩은 프로젝트의 TypeScript 컴파일러로 `definePrimitive` 상태 객체 형태와 슬롯 `present` 술어를 읽는다. `usePrimitive` 옵션을 통해 컴파일러가 확인한 React 상태 슬롯이 제어하는 상태 키만 결과를 계획한다. 해석하는 술어는 상태 키 자체, 그 부정, 또는 문자열·숫자·불리언·null 리터럴과의 엄격한 동등/비동등 비교다. 다른 식은 상태를 추측하지 않고 한계가 명시된 정보로 남긴다. 제어되는 상태가 이렇게 연결되지 않는 정의, 예를 들어 현재의 `createParts` JSX 약식도 같은 계획 한계를 보고한다. 현재 스캔은 프로젝트 소스의 `definePrimitive` 객체 리터럴을 읽고, 설치된 UI SDK 패키지 안의 구현 본문은 읽지 않는다. UI SDK에는 안정 메이저 버전이 없으므로 `stacks.toml` 항목도 실험 단계다. [UI SDK 규칙](../../rules/ui-sdk.json) · [프리미티브 검사](../../tools/check/examples/cli-cases/primitives.rs)

웹 캡처의 범위는 브라우저가 도달할 수 있는 페이지로 정해진다. 템플릿 언어에 대한 규칙이 없어도 페이지를 지도에 표시할 수 있다. 숨은 경로를 찾거나 컴포넌트 입력을 읽거나 타입을 바탕으로 상태를 계획하려면 각 작업에 맞는 소스 근거가 필요하다. 로그인이 필요하거나 들어오는 링크가 없는 페이지는 세션이나 진입점을 지정해야 할 수 있다. [화면 지도 명세](web-viewer.md)

## 컴파일러와 호스트 요구 사항

설계 기준은 공식 TypeScript 7이다. 현재 CLI에는 공식 안정판 6.x 프로젝트용 호환 경로도 있다. `dui check-ts PROJECT`로 프로젝트의 컴파일러를 확인한다. TypeScript 스캔은 설치된 React·React DOM의 안정판 18+와 Vite 7+를 검사하고, Next 호스트에서 Next.js가 설치되어 있으면 16+를 검사한다. 라이브러리 규칙은 버전에 따라 진단 메모를 남기고 스캔을 계속할 수 있다. [컴파일러 검사](../../crates/dui/src/cli.rs) · [스캔 버전 검사](../../crates/dui/src/typescript/versions.rs)

dui가 프로젝트의 `node`로 실행하는 것에는 Node 22.20 이상 또는 24.4 이상이 필요하다. 브라우저 없는 페이지 실행, `dui map`의 라우터 빌드, 타입 팩트가 해당한다. 페이지 워커는 22.20과 24.4에 추가된 `vm` 모듈의 `moduleRequests`를 읽는다. Node 23에는 없다. 프로젝트의 도구는 더 새로운 버전을 요구할 수 있다. Vite 8은 22.12를, 페이지 워커에 포함된 jsdom 31은 22.22.2와 24.15를 명시한다. 더 오래된 버전이면 이유에 필요한 버전과 찾은 버전을 표시한다. [버전 규칙](../../crates/dui-render-browserless/src/node.rs)

`dui check-ts PROJECT`는 Rust로 설치된 매니페스트를 읽고 컴파일러를 선택한다. 이 탐색 단계에서 Node를 실행하지 않는다. 선택한 패키지의 `tsc --version`을 실행하고 설치 정보와 대조한다. 컴파일러 실행기에 따라 Node가 필요할 수 있다. TypeScript 6 래퍼는 실제 API 버전을 확인할 때 여전히 Node를 쓴다. 팩트 추출, 시맨틱, Vite 및 네이티브 어댑터는 아직 Node 탐색 모듈을 쓴다. 설치된 컴파일러가 없으면 다운로드 없이 `unsupported`를 반환한다. [탐색 코드](../../crates/dui-lang-typescript/src/discovery.rs) · [CLI 테스트](../../crates/dui/tests/check_ts_cli.rs)

`dui toolchains`는 설치된 `tsc`, `rustc`, `go`, `swiftc`, `kotlinc`, `dart`의 버전을 확인한다. 이 검사에 성공하면 해당 도구를 사용할 수 있다는 뜻이다. 타입 정보 추출, 화면 탐색, 렌더링의 검증 근거는 위 표에서 각각 확인할 수 있다. 예정된 작업은 로드맵에서 관리한다. [도구 설치 검사](../../crates/dui-app/src/compiler_oracle.rs) · [로드맵](roadmap.md)


## 언어 어댑터 (기본 파이프라인)

[실행 계약](roadmap.md)에 따라 각 플랫폼이 빌드나 실행 호스트에서 얻는 입력과 정적 근거만 있는 항목을 구분한다.

어댑터가 매핑하는 것은 다음과 같다.

- 레이아웃 요소를 모델의 레이아웃 타입으로
- 선언된 상태와 데이터 슬롯
- 화면 이동(라우터, 링크, 목적지)
- 스타일 문법을 공통 스타일 속성(spacing, color, typography, radius, size, layout)으로, 토큰 이름은 토큰 층에 남김

스타일 난이도:

- 증명된 소스 사실, 인라인 스타일, 표준 CSS declaration은 바로 매핑한다. 웹에서 CSS 증거는 compiled/built CSS artifact에서만 오며, 어떤 스타일링 라이브러리에도 parser, palette, special case를 두지 않는다.
- 보통: 테마, 디자인 토큰, CSS 변수는 정의 파일에서 해석한다.
- 어려움: CSS 파일과 CSS Modules는 캐스케이드, 우선순위, 미디어 쿼리가 필요하다. 브라우저 없는 가벼운 CSS 해석기가 이를 근사한다. 런타임 CSS-in-JS 값은 슬롯처럼 다룬다.

기본 어댑터 경로는 브라우저나 에뮬레이터를 실행하면 안 되고, 무거운 렌더러로 카드를 채우는 폴백을 쓰면 안 된다. [절대 하지 않는 것](../en/architecture.md#never-default-path)을 본다.
