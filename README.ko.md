# dui

[English](README.md) | [简体中文](README.zh-CN.md) | 한국어

dui는 빌드 결과나 실행 중인 로컬 서버에서 화면과 상태를 찾는다. 웹에서는 빌드된 JavaScript를 브라우저 없이 실행하고 컴파일된 CSS를 읽는다. 먼저 정적 미리보기가 표시될 수 있다. GPUI가 모델을 그리며 픽셀 검증용 캡처는 별도로 실행한다.

[로드맵](docs/ko/roadmap.md) · [지원 범위](docs/ko/supported-frameworks.md) · [변경 이력](docs/ko/changelog.md)

## 설치

[설치기](scripts/install)는 macOS(Apple silicon 또는 Intel)와 Linux(glibc 2.39 이상 기반 x86_64)에서 curl로 최신 정식 릴리스를 내려받고 압축 파일의 SHA-256 체크섬을 검증한 뒤 설치한다. 릴리스 설치기가 없거나 지원하지 않는 대상이면 Git과 C 도구 모음으로 최신 안정 태그 또는 `main`에서 빌드한다. 소스 빌드는 필요한 경우 Rust와 Node.js 26을 임시로 내려받는다. 기본 설치 위치 `~/.local/bin`은 `DUI_INSTALL_DIR`로 변경할 수 있다.

```sh
curl -fsSL https://dui.sh/install | sh
```

웹 프로젝트에서 `dui map .`을 실행하려면 Node.js 26이 `PATH`에 있어야 한다. 설치 스크립트가 임시로 내려받은 도구는 설치가 끝나면 삭제된다.

설치 스크립트는 `dui open --no-open`에 필요한 GPUI WebAssembly 뷰어를 내장한다. 소스 빌드에 필요한 경우 rustup으로 현재 Rust 도구 모음에 `wasm32-unknown-unknown` 타깃을 추가하고 임시로 Trunk 0.22.2를 빌드한다. 기존 번들을 사용하려면 `DUI_GPUI_WEB_DIR`에 [로컬 빌드](docs/ko/render-gpui.md#serve-a-saved-run) 경로를 지정한다. 소스 편집 기능 없이 설치하려면 저장소에서 `DUI_VIEWER_ONLY=1 sh scripts/install`을 실행한다.

<a id="first-run"></a>

## 화면 지도 만들기

[토글 예제](fixtures/toggle)처럼 의존성을 설치한 Vite 프로젝트에서 시작한다. 컴파일된 CSS를 읽고 앱을 실행할 수 있도록 클라이언트를 먼저 빌드한다. 프로젝트 루트에서 다음 명령을 실행한다.

<!-- quickstart:first-run -->
```sh
dui --version
dui map .
dui open --no-open
```

`dui map`은 브라우저를 실행하지 않고 화면 지도를 저장한다. 뷰어 명령이 출력한 로컬 URL에서 지도를 확인한다. 터미널에서 Ctrl+C를 누르면 서버가 종료된다. 정적 빌드가 있다면 출력 디렉터리를 지정한다.

<!-- quickstart:static -->
```sh
dui map . --build-dir dist
```

`dui check-ts .`로 프로젝트 컴파일러를 확인하고 `dui scan .`으로 컴파일러가 파악한 정보를 살펴본다. 실행 중인 개발 서버를 연결하려면 [로컬 뷰어](docs/ko/web-viewer.md#local-viewer)를 참고한다.

<a id="first-capture"></a>

## 픽셀 검증(선택)

캡처하려면 Chrome이나 Chromium을 설치한다. 화면이 준비됐을 때 일치하는 선택자를 `dui.json`에 지정한다.

<!-- quickstart:manifest -->
```json
{ "readySelector": "main h1" }
```

계획된 화면을 캡처하려면 `dui map . --capture`를, 명시한 시나리오를 실행하려면 `dui run . dui.json`을 사용한다. 캡처가 종료 코드 5를 반환하면 출력 디렉터리의 `report.json`을 확인한다.

[캡처 설정과 CLI/MCP 레퍼런스](docs/ko/reference.md) · [npmgraph 예제](examples/npmgraph/README.md) · [아키텍처](docs/ko/architecture.md) · [기여 가이드](CONTRIBUTING.md)

## 라이선스

오픈코어(Open-Core) 모델을 따른다:

- 코어(`ee/` 제외 전체): [Apache License 2.0](LICENSE) — CLI, MCP 서버, 로컬 SQLite 저장소, 웹 뷰어, 로컬 GPUI 데스크톱 뷰어.
- 엔터프라이즈(`ee/`): [dui Enterprise License](ee/LICENSE) — 유료 팀·기업 기능(감사 로그, SSO/RBAC, 원격 팀 동기화 등). 자세한 경계는 [ee/README.md](ee/README.md) 참고.
