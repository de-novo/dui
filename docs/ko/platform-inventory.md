[English](../en/platform-inventory.md) | [简体中文](../zh-CN/platform-inventory.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/platform-inventory.md)을 기준으로 본다.

# 플랫폼 목록

[Flutter 모바일 분석](flutter-audit.md) · [React Native 모바일 UI](react-native-ui.md) · [iOS UI](ios-ui.md) · [Android UI](android-ui.md) · [모바일 시연 후보](mobile-demos.md) · [모바일 첫 대조](mobile-comparison.md)

저장소 루트에서 `cargo run --locked -p dui-check --example flutter-words -- SDK`를 실행해 [Flutter 표시 문구](../../rules/input/flutter-words.v1.json)를 확인한다. `SDK`에 Flutter SDK 경로를 지정한다. 파일을 다시 쓰려면 `--write`를 덧붙인다.

[iOS 패널 분석](ios-controls.md#panels)은 측정 후에도 제약이 남은 7종과 기본 외형이 없는 5종을 구분한다.

데모 사용 여부와 무관하게 [참조 자료](../../scripts/platforms/sources.json)로 수집 범위를 정한다. 선택 사항인 스냅샷 생성에는 Python 3.10 이상, Xcode SDK 26.5, Cargo 캐시의 GPUI 0.3.0, JDK 17 (`javap`), Gradle 캐시의 `androidx.compose.material3:material3-android:1.5.0`이 필요하다. 기존 입력은 건너뛴다. 최신 자료를 받으려면 새 디렉터리를 사용한다. SDK 자료는 로컬에 보관한다.

`cargo run --locked -p dui-check -- icon-tables --check DIR`로 [아이콘 테이블](../../rules/icons) 6개를 비교한다. `--check`를 빼면 다시 생성한다. 두 모드 모두 고정된 원본 중 없는 파일을 `DIR`(기본값 `target/icon-sources`)에 내려받는다. [이동 명령 6개 누락](flutter-animated-icons.md)은 아직 해결되지 않았다.

저장소 루트에서 `cargo run --locked -p dui-check --example motion-host -- samples compose flutter`를 실행하면 두 프레임워크의 모션 측정값을 [samples.json](../../fixtures/native-motion/samples.json)에 기록한다. Compose는 `DUI_GRADLE`과 `JAVA_HOME`, Flutter는 `DUI_FLUTTER`를 설정한다. 한쪽만 지정하면 다른 쪽의 기존 측정값은 유지된다.

`JAVA_HOME`(JDK 21)과 `DUI_GRADLE`을 설정한 뒤 `cargo run --locked -p dui-native-map --example android-looks -- shapes --write`로 Compose의 `material-shapes.v1.json`과 `compose-polygons.json`을 다시 기록한다. `--write`를 빼면 파일을 바꾸지 않고 비교한다.

Node 플랫폼 도구는 `dui-native-map`의 WebAssembly 빌드를 사용한다. Rust 타깃은 한 번만 설치한다. 처음 사용하기 전과 변환기를 변경한 뒤에는 저장소 루트에서 `npm run build:native-map`을 실행한다.

```sh
rustup target add wasm32-unknown-unknown
npm run build:native-map
cargo run --locked -p dui-native-map --example native-input-coverage -- --write
npm run support:matrix -- --check
python3 scripts/platforms/snapshot.py target/sdk-inputs
python3 scripts/platforms/catalog.py target/sdk-inputs target/platforms
python3 -B scripts/platforms/test_catalog.py
cargo test -p dui-native-map --example native-map-tools
cargo test -p dui-core --test native_style_fixtures
```

첫 명령은 측정한 Cupertino 색상을 확인한다. 표를 갱신하려면 `--write`를 덧붙인다. 두 번째 명령은 Flutter 호스트의 기록으로 경로 표본을 다시 만든다. 세 번째 명령은 스크롤 물리 표본을 같은 방식으로 만든다. `TAKEN.json`을 생략하면 `DUI_FLUTTER`로 기록한다. 마지막 두 명령은 그 호스트를 실행해 컨트롤과 스타일 사례를 기록과 비교한다. 새로 기록하려면 `--write`를 덧붙인다.

```sh
cargo run --locked -p dui-native-map --example flutter-records -- cupertino
cargo run --locked -p dui-native-map --example flutter-records -- routes TAKEN.json
cargo run --locked -p dui-native-map --example flutter-records -- physics TAKEN.json
cargo run --locked -p dui-native-map --example flutter-records -- controls
cargo run --locked -p dui-native-map --example flutter-records -- controls --styles
```

Rust가 규칙 파일을 선택하고 주변 정보를 검증한다. `context-proof.mts`는 실행 중인 변환기와 Node 파일 API를 연결한다. Wasm 빌드에는 파일 시스템과 모듈 로더가 없다. 인수가 `--write`와 정확히 일치할 때만 주변 정보 픽스처를 갱신한다.

Rust [GTK 외형 도구](../../crates/dui-native-map/examples/look/gtk)는 두 GTK 테마의 팔레트, 기호, 창 테두리, 제목 표시줄, 툴팁, 메뉴, 팝오버, 대화상자, 달력, 색상 및 글꼴 선택기, 키보드 단축키, 목록, 그리드, 표, 트리를 생성한다. 같은 등록부에서 버튼, 선택 컨트롤, 입력 필드, 창 구획, 슬라이더와 진행 표시기를 생성한다. 기록된 장면 순서대로 채색과 글자 색상을 대조한다. 새 관측 없이 두 표를 비교하려면 `cargo run -p dui-native-map --example gtk-looks -- adwaita`와 `cargo run -p dui-native-map --example gtk-looks -- gtk`를 실행한다.

Linux(WGPU) 또는 macOS(Metal)에서 호환 GPU로 `cargo run --locked --quiet -p dui-check -- gpui-style --record`를 실행하면 GPUI Style 비교 결과를 새로 기록한다. 이전 결과를 교체하며 실제 기록한 플랫폼만 근거로 인정한다. `--record`를 빼면 GPU 없이 저장된 결과를 검증한다. [비교 절차](../en/platform-inventory.md#compare-gpui-style-with-native-gpui)

오프라인 단계에서 Webref·Chromium 자료와 SDK 스냅샷을 합쳐 출처별 해시, 후보 목록, [변환 규칙](../../rules/input/native.v1.json) 보고서를 생성한다. 후보에는 메서드, 오버로드, 화면 표시와 무관한 API도 포함된다. 수집 범위는 제한적이다. Apple은 플랫폼별 모듈 4개를 대상으로 iOS 공개 심볼 그래프와 macOS 선언을 읽는다. Compose는 모듈 9개, Qt와 WinUI는 타입 색인과 일부 기본 타입 멤버를 수집한다. 이름이 누락돼도 미지원이라고 단정할 수 없다. 마크업, 어노테이션과 SDK 변경이 추출에 영향을 줄 수 있다.

`unchecked`는 미판정, `unmapped`는 측정된 CSS 중 대응이 없는 항목이다. 네이티브 규칙에는 허용하는 값 형식이 지정돼 있다. 렌더러별 분수는 해당 개념의 [기존 모델 테스트](support-matrix.md) 중 지원하는 항목의 비율이다. 빈칸은 기록된 테스트가 없다는 뜻이다. 이 수치로 앱 실행 여부나 픽셀 일치도를 판단할 수 없다.

`concepts.csv`의 한 행은 dui 스타일 속성 하나다. 입력 열에는 CSS 간접 적용을 포함한 경로가, 렌더러 열에는 등록 테스트 중 지원하는 건수의 비율이 나온다. 빈칸은 기록이 없다는 뜻이다. `concept-inputs.csv`에서 각 연결을 원본 선언까지 추적한다. 후보 하나가 여러 속성에 영향을 줄 수 있다. 후보 ID는 플랫폼, 종류, 경로, 선언 식별자, 출처 파일을 해시하므로 이 값이 바뀌면 다시 확인한다. 구현 이슈는 공통 모델 개념별로 묶는다. 미판정 후보는 근거가 확인될 때까지 별도로 관리한다.

<a id="web-api"></a>

## 웹 API 목록과 동작 검증

저장소 루트에서 [버전을 고정한 공개 입력](../../scripts/platforms/reference/web-inputs.v1.json) 두 개를 한 번 내려받아 로컬에 보관한다. [Rust 검사 도구](../../tools/check/src/web_api/mod.rs)는 의존성이 캐시되어 있으면 오프라인으로 실행된다. 파일이 바뀌었거나 출력 디렉터리가 이미 있으면 중단한다. 데모 결과를 읽지 않는다.

```sh
mkdir -p target
base=$(mktemp -d target/web-api.XXXXXX)
rev=d6710620eff8d1e783500c0592c596caefe93d44
curl -fsSL "https://codeload.github.com/w3c/webref/tar.gz/$rev" -o "$base/webref.tgz"
tar -xzf "$base/webref.tgz" -C "$base" --strip-components 1 "webref-$rev/ed"
curl -fsSL https://registry.npmjs.org/@mdn/browser-compat-data/-/browser-compat-data-8.1.14.tgz -o "$base/bcd.tgz"
tar -xzf "$base/bcd.tgz" -C "$base" package/data.json
cargo test --locked -p dui-check web_api
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/index"
```

`sources.json`에는 Webref 파일 해시를 기록한다. `inventory.jsonl`은 명세, 테스트 경로, IDL 시그니처, CSS, 요소, 이벤트, 정의, 알고리즘과 호환성 레코드의 원본 경로와 JSON 포인터를 보존한다. `window.json`은 각 Window 속성을 오버로드, 부분 인터페이스, 믹스인, 별칭, [암시적으로 생성되는 컬렉션 메서드](https://webidl.spec.whatwg.org/#es-iterable)를 포함한 선언에 연결한다. `cases.json`은 [동작 사례 ID](../../fixtures/web-api/cases.json)를 `window.json`의 0부터 시작하는 인덱스에 연결한다. `summary.json`은 수집 결과나 테스트 경로가 없는 명세를 표시한다. 이 수치들은 서로 겹치므로 합산해 지원율의 분모로 쓸 수 없다.

`realms.jsonl`은 부분 선언과 믹스인을 거쳐 각 선언이 적용되는 호스트와 [전역 인터페이스](https://webidl.spec.whatwg.org/#Global)를 추적한다. 경로마다 [노출 범위](https://webidl.spec.whatwg.org/#Exposed), `SecureContext`, `CrossOriginIsolated` 조건을 따로 확인한다. 전역 인터페이스가 null이거나 대상 객체가 없거나 조건이 충돌하면 미해결 상태로 남긴다. `summary.json`의 `realms`에는 충돌과 `window.json` 원본 연결의 대조 결과를 기록한다. 이 픽스처의 런타임 관측은 Window에서만 수행한다.

`globals.jsonl`에서 각 환경에 필요한 속성 검사를 확인한다. 한 행은 전역 환경, 수신 객체, 속성이 놓이는 위치와 이름을 식별한다. `paths`를 따라 `realms.jsonl`과 원본 기록에서 각 선언, 오버로드, 믹스인 포함 관계를 확인한다. 경로별 노출 범위와 실행 환경 조건을 따로 유지한다. `windowProbe`는 Window에서 같은 위치를 검사하는 기존 항목의 인덱스다. 값이 null이면 연결된 Window 관측값이 없다. `summary.json`의 `realms.byGlobal`에는 미해결 경로를 포함한 환경별 집계가 있다.

위 명령을 고정된 입력으로 실행하면 10개 환경에서 속성 위치 31,065개를 얻는다. 이 중 Window에 11,167개가 있다. Window 외부의 검사 19,898개 중 607개는 Window에 같은 위치가 없다. 전역 환경 간 중복을 빼면 388개다. 여러 환경에 공통으로 있는 인터페이스도 멤버별로 확인한다. 예를 들어 `FileSystemFileHandle.createSyncAccessHandle`과 `MediaSource.handle`은 전용 워커에서 검사해야 한다.

인스턴스 행의 `derivedReceivers`에서 상속된 [재정의할 수 없는 속성](https://webidl.spec.whatwg.org/#LegacyUnforgeable)을 확인한다. 추가 검사 206개에는 각각 특정 인스턴스가 필요하다. 이 중 100개는 Window 외부에 있고 52개는 보안 컨텍스트가 필요하다. `originWindowProbe`는 선언 위치만 가리킨다. 파생 인스턴스를 얻어 그 객체에 직접 정의된 속성의 설명자를 확인하는 작업은 따로 남는다. 이 수치로는 런타임 동작이나 지원율의 분모를 확정할 수 없다.

고정한 입력으로 생성한 목록에서 아래 명령을 실행하면 여러 환경이 공유하는 인터페이스에 속한 두 워커 멤버를 찾을 수 있다. 마지막 열은 0부터 센 `realms.jsonl`의 행 번호다. `FileSystemFileHandle`은 8417행, `MediaSource`는 13245행이며 둘 다 프로토타입에 속한다. `realms.constraints`에 기록된 충돌 경로 18개는 별도로 검토한다.

```sh
jq -r 'select(.global == "DedicatedWorkerGlobalScope" and .windowProbe == null and
  (.name == "createSyncAccessHandle" or .name == "handle")) |
  [.receiver, .name, .place, .paths[0].realmRow] | @tsv' "$base/index/globals.jsonl"
```

명세의 디렉터리를 Web Platform Tests와 대조하려면 [버전을 고정한 매니페스트](../../scripts/platforms/reference/web-platform-tests.v1.json)를 받는다. 오프라인 명령은 압축을 푼 JSON의 해시를 확인하고 메타데이터만 읽는다.

```sh
wpt=ca6f678db45f6b493e1e3df506a1998c00ec84ea
curl -fsSL "https://github.com/web-platform-tests/wpt/releases/download/merge_pr_66729/MANIFEST-$wpt.json.gz" -o "$base/manifest.json.gz"
echo "2354b43b0295bcebd3a222b8d3133a76a66a9c3eff1584c208a469e5fb1c13ee  $base/manifest.json.gz" | shasum -a 256 -c -
gzip -dc "$base/manifest.json.gz" > "$base/manifest.json"
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt" --wpt "$base/manifest.json"
```

`wpt-sources.jsonl`은 원본 경로, Git 객체 ID, 항목 종류, 순서대로 나열한 URL, 파일을 포함하거나 제외하는 명세 ID를 보존한다. 디렉터리 이름을 경로 단위로 정확히 비교하고 명세별 제외 규칙을 적용하며 일치하는 명세가 없는 파일도 남긴다. 생성된 변형과 쿼리 문자열은 별도 항목으로 구분한다. 보조 파일과 비교 대상 참조는 테스트 수에 더하지 않는다. `wpt-summary.json`에는 집계, 연결되지 않은 항목, 누락 경로와 다른 저장소를 기록한다. 연결 해시는 `명세 ID`, 종류, 원본 경로, 루트 기준 URL을 NUL로 구분하고 LF로 끝낸 UTF-8 레코드를 중복 제거하고 정렬해 계산한다. 적용 여부와 테스트 결과는 별도 검증이 필요하다.

[검토한 Window 테스트](../../scripts/platforms/reference/web-window-tests.v1.json)를 실행하려면 앞에서 지정한 `base`와 `wpt`를 유지한다. `curl`과 `jq`를 사용해 테스트 실행기와 URL 매개변수 테스트 11개를 로컬 디렉터리에 내려받는다. [Rust 검증 도구](../../tools/check/src/web_api/wpt/replay.rs)는 캐시된 의존성과 `PATH`에 있는 Node로 오프라인에서 동작한다. 파일과 매니페스트의 경로를 확인한 뒤 `dui map`을 실행하고 390×844와 1440×920에서 `dui expand --execute`를 실행한다. `dui`와 `dui-check`는 Cargo 대상과 프로필을 동일하게 설정해 함께 빌드한다. 검증 도구는 자신의 실행 파일과 같은 디렉터리에 있는 CLI를 사용한다. 화면을 펼칠 때 실행 캐시와 리소스 캐시를 모두 끈다.

```sh
plan=scripts/platforms/reference/web-window-tests.v1.json
for file in resources/testharness.js $(jq -r '.tests | keys[]' "$plan"); do
  curl -fsSL --create-dirs "https://raw.githubusercontent.com/web-platform-tests/wpt/$wpt/$file" -o "$base/wpt-input/$file" || exit 1
done
npm ci --no-audit --no-fund
cargo build --locked -p dui -p dui-check
cargo run --locked --offline -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt-window" --wpt "$base/manifest.json" --run-window "$base/wpt-input"
```

`wpt-window.json`에서 CLI 버전과 해시, 입력, 실행 환경, 화면 크기, 하위 테스트별 결과를 확인한다. 각 크기에서 테스트 실행기가 완료되고 예정된 하위 테스트 98개가 모두 기록되어야 한다. CLI는 검증 경고 없이 두 번의 실행이 일치한다고 보고해야 한다. 저장된 실행 보고서, 메트릭, CLI 요약이 일치해야 한다. 모델에서 URL, 파일 제공 디렉터리, 결정적 실행을 위한 입력값이 같은지 확인한다. 예상하지 못한 실행 진단이 있으면 결과를 무효로 처리한다. JSON 키가 중복된 자료는 무효다. 실행 트리의 이름 순서, 상태, 진단 정보가 생성된 모델과 일치해야 한다. 하위 테스트가 실패하거나 실행 결과를 확정할 수 없으면 종료 코드는 0이 아니다. 해당 결과 디렉터리를 확인한 뒤 새 디렉터리에서 다시 실행한다. 메타데이터용 `wpt-summary.json`의 실행 건수는 0으로 유지된다. Window 결과만으로 API 지원을 판정할 수 없다.

같은 입력으로 [전용 워커 경로](https://github.com/de-novo/dui/issues/2078) 11개를 별도로 실행한다. 새로운 페이지마다 로컬 클래식 워커를 하나 시작한다. 워커는 `importScripts`로 검증된 테스트 실행기와 스크립트를 불러온다. 페이지는 `fetch_tests_from_worker`의 완료를 기다리고 수신한 메시지를 기록한다.

```sh
cargo run --locked --offline -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt-worker" --wpt "$base/manifest.json" --run-worker "$base/wpt-input"
```

`wpt-worker.json`에서 각 화면 크기별로 예정된 하위 테스트 98개를 확인한다. [Rust 검증기](../../tools/check/src/web_api/wpt/replay/worker.rs)는 준비된 앱과 프로젝트, 스크립트 해시, 가져온 순서를 확인한다. 워커는 하나여야 하며 메시지 수와 순서별 기록, 실행 트리, 생성한 모델이 정확히 일치해야 한다. 메시지가 누락되거나 늦게 도착한 경우, 경로를 검증하지 못한 경우, 테스트가 실패하거나 실행 결과를 확정할 수 없는 경우 종료 코드는 0이 아니다. 테스트 실행기는 `SharedWorker`도 확인한다. 이 API가 없으면 `missingBrowserApis`에 남긴다. 이 테스트 묶음은 전용 워커만 다룬다. Window 보고서와 다른 전역 환경의 기록은 별도로 관리한다.

`params.pair-realm`은 내부 시퀀스의 길이가 0, 1, 2, 3인 입력을 검사한다. 길이가 잘못된 경우 예외 이름, 생성자, 프로토타입과 `instanceof` 결과를 페이지의 `TypeError`와 대조한다. 길이가 올바른 입력도 독립적으로 확인한다. `url.opaque-query`는 프래그먼트 유무에 따라 마지막 쿼리 항목을 지우기 전후의 경로와 최종 URL을 기록한다. 엔진 간 차이는 [URL 표준](https://url.spec.whatwg.org/#urlsearchparams)에 근거해 조사한다. 다수결로 적합성을 판단할 수 없다.

빌드 결과를 검증하려면 도구와 프로젝트 의존성을 설치한다. `--fixture`는 [Rust 검사 코드](../../fixtures/web-api/src/lib.rs)를 WebAssembly로 컴파일하고 호스트 바인딩을 생성한다. Chromium은 `--capture`에서만 실행한다. 필요하면 `DUI_CHROMIUM`에 실행 파일을 지정한다. 같은 빌드를 독립적으로 캡처한 결과와 `dui map`, `dui expand --execute`로 실행한 결과를 대조한다. 정적 대체 화면은 관측 근거로 사용할 수 없다.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci
cargo build --locked -p dui
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/fixture" --fixture
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/chromium" --capture
```

WebKit이나 Gecko 등 독립 엔진의 결과를 재검증하려면 새 브라우저 컨텍스트에서 요청을 로컬로 가로챈다. `https://dui.invalid/`에 `fixture/app` 파일만 제공하고 `/`를 `index.html`에 연결한다. 다른 요청은 모두 차단한다. 페이지 로드 이벤트와 이어지는 마이크로태스크가 끝나면 `DUI_00000_`부터 `body > div`의 텍스트 전체를 문서 순서대로 수집한다. 더 이른 시점의 기록에는 완료되지 않은 사례가 있을 수 있다. `$base/reference.json`에 객체 하나를 저장한다. `version`은 `1`, `browser`는 엔진 이름과 버전, `origin`은 `https://dui.invalid/`로 지정한다. 파일 해시를 확인한 뒤 `fixture/assets.json`의 내용을 `assets`에 복사한다. `cells` 배열에는 너비마다 `width`, `height`, 오류 배열 `errors`, 원본 텍스트 조각 배열 `fragments`를 담은 객체를 넣는다. 매번 새 출력 디렉터리를 사용한다. 빌드 불일치, 페이지 오류, 사례 누락이나 화면 크기 불일치가 있으면 재검증을 중단한다.

엔진 이름에는 `WebKit 27.2`처럼 버전을 명시한다. 조각을 합쳐 복원한 내용까지 포함해 JSON 객체의 어느 단계에서든 키가 중복되면 근거를 무효로 처리한다. 사전 조건을 확인할 때 잘못된 원시값이 반환되면 그 값도 기록한다. 스케줄러가 없거나 예외를 던지면 영향을 받는 사례를 표시하고 독립적인 관측값은 보존한다. 출력이 불완전하면 해당 실행을 무효로 처리한다.

`comparison.json`에 빌드 식별 정보와 차이를 기록하고 `comparison-<width>.json`에 양쪽 관측값을 보존한다. 속성 설명자 쌍은 참조 엔진, dui 순서다. `F`는 함수, `D`는 데이터, `G`는 읽기 접근자, `B`는 읽기와 쓰기 접근자, `S`는 쓰기 접근자만 존재, `M`은 속성 부재, `R`은 대상 객체 부재, `E`는 검사 오류를 뜻한다. 반환값, 예외, 이벤트 순서를 포함한 동작은 별도로 비교한다. 양쪽 모두 관측값이 없어도 조사 대상이다.

오버로드된 생성자들은 같은 인터페이스 객체에 연결한다. 노출된 콜백 인터페이스는 객체와 정적 상수를 목록에 넣는다. 전달받은 콜백의 연산에 해당하는 프로토타입 메서드는 없다. Rust 픽스처는 `undefined`, `null`, `false`를 구분해 기록한다. 메서드가 없으면 영향을 받는 사례를 `unavailable`로 표시하고 독립적인 관측값은 보존한다.

보고서에 dui 실행 파일 해시, 엔진 버전, 운영체제, 아키텍처, PATH에서 찾은 Node와 V8, Rust, wasm-bindgen 버전을 기록한다. 두 실행에서 관측한 출처는 로컬 캡처에 사용한 포트까지 같아야 한다. 환경별로 결과를 분리한다. 입력이 같아도 호스트가 바뀌면 노출되는 API가 달라질 수 있다. `descriptorDifferences`는 양쪽 코드가 다른 건수다. `descriptorInconclusiveEqual`은 양쪽 모두 같은 이유로 대상이나 속성이 없거나, 쓰기 접근자만 있거나, 검사할 수 없는 건수다.

```sh
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/replay" --reference "$base/reference.json"
```

종료 코드가 성공이면 요청한 측정이 끝났다는 의미다. [배포 조건](roadmap.md#release-gate)은 충족되지 않았다. [#2047](https://github.com/de-novo/dui/issues/2047)에서 모든 실행 환경, 확장 기능, 조건과 적용할 [Web Platform Tests](https://web-platform-tests.org/)를 대조할 때까지 `supportDenominator`는 `null`로 유지한다. Window 관측만으로는 워커, 권한, 장치 동작, 렌더링 등 많은 사례가 미검증으로 남는다. 이 검사는 지원 표의 판정을 올리지 않는다.

## 카탈로그와 출시된 SDK 비교

[고정한 출처](../../scripts/platforms/reference/pins.json)에 각 입력의 버전, 범위, 파일 이름, 출처와 SHA-256 해시를 기록한다. 이 선택 검사는 제품 동작에 영향을 주지 않는다. SDK 자료와 생성 파일은 로컬에서만 보관한다. 먼저 카탈로그 스냅샷을 수집한다. 목록에 있는 추가 배포 압축 파일은 지정된 이름으로 `target/sdk-releases`에 둔다. GPUI는 카탈로그의 `style.rs`를 사용한다. Android의 XML 참조를 확인할 때는 해당 버전의 소스 압축 파일도 사용한다.

심볼 그래프는 두 26.5 SDK가 설치된 Xcode로 만든다. Flutter 3.50.4와 Dart 3.14.4를 사용하고 `DART_PACKAGES`는 `analyzer` 14.8.0을 사용하는 별도 Dart 패키지의 패키지 설정 파일로 지정한다. 수집기는 JDK 21과 로컬의 `kotlin-compiler-embeddable` 및 `kotlin-stdlib` 2.5.0 JAR을 사용한다. SDK 클래스를 로드하지 않고 선언을 읽는다. 실행할 때마다 새 출력 디렉터리를 사용한다.

```sh
export PYTHONPATH=scripts/platforms
python3 -B -m reference.apple target/sdk-releases iOS
python3 -B -m reference.apple target/sdk-releases macOS
"$FLUTTER_ROOT/bin/cache/dart-sdk/bin/dart" --packages="$DART_PACKAGES" \
  scripts/platforms/reference/flutter.dart "$FLUTTER_ROOT" > target/sdk-releases/flutter-sdk.jsonl
python3 -B -m reference.collect target/sdk-inputs target/sdk-releases target/sdk-facts \
  --javap "$JAVA_HOME/bin/javap" --kotlin-compiler "$KOTLIN_COMPILER" --kotlin-stdlib "$KOTLIN_STDLIB"
cargo run --locked -p dui-check -- inventory target/sdk-facts target/sdk-audit
python3 -B -m unittest reference.test_readers
"$FLUTTER_ROOT/bin/cache/dart-sdk/bin/dart" --packages="$DART_PACKAGES" \
  scripts/platforms/reference/flutter_test.dart
cargo test --locked -p dui-check inventory
```

`declarations.jsonl`은 원래 선언 주체, 식별자, 버전, 분류와 사유를 보존한다. `catalogIds`로 `candidates.jsonl`을, 입력 키로 `binding-details.json`을, 모델 속성으로 `model.json`을 조회한다. 역색인은 `by-property.json`이다. `web-grammar.json`에는 값의 참조 관계, 단위 종류, 확인하지 못했거나 모호한 용어를 기록한다. `android-xml-links.json`은 연결 대상이 모호하거나 없는 경우를 포함해 문서의 참조 관계를 보존한다. 속성을 참조했다는 사실만으로 변환을 입증할 수 없다.

Swift 기록은 매개변수와 반환 타입, 제네릭 제약, 사용 가능 여부를 구분한다. Dart는 명시한 타입과 인자 형식을 기록하고 GTK는 C 심벌과 접근자의 양방향 관계를 기록한다. `relatedDeclarations`에서 같은 플랫폼 안의 생성자 필드, 속성 식별자, 선언이 속한 타입 등 대상을 특정할 수 있는 참조를 확인한다. 참조가 있어도 변환이나 렌더링의 근거를 다른 항목에 적용하지 않는다. Dart 시그니처가 중복되거나 QML 내보내기가 모호하면 대조를 보류한다.

Android와 Compose에서는 아카이브와 바이너리 이름으로 JVM 멤버를 선언한 타입을 찾는다. 카탈로그는 JVM의 `descriptor`와 Kotlin 소스의 `signature`를 따로 기록한다. 중첩 클래스의 `$` 구분자는 유지한다. 타입 변수이거나 중첩 이름이 모호하면 디스크립터가 없을 수 있다. Compose는 클래스와 파일 파사드 메타데이터를 `declaringClass`에, 합성 멤버·브리지·열거 상수 표시를 `abiFlags`에 기록한다. JVM 메서드가 공개됐다는 사실만으로 Kotlin 소스의 접근 가능 여부를 확정할 수 없다. 소스를 대조할 때는 Kotlin 메타데이터에서 공개 여부를 확인하고 소스 선언 형식이 일치하는지 검사한다.

`summary.json`에서 연결되지 않은 카탈로그 항목, 미분류 SDK 선언과 스타일 입력 후보를 구분한다. 공식 선언, 모델 값, 소스 변환, GPUI 렌더링, 해당 플랫폼 원본과의 직접 일치, 회귀 테스트를 각각 기록한다. 컴파일된 CSS 값 쌍으로 소스 경로를 검사한다. 네이티브 표본은 이미 해석한 사실에서 시작한다. 렌더러 예제가 일치해도 그 값이 특정 API에서 왔다고 단정할 수 없다. 부분 확인과 미확인은 확인 완료로 세지 않는다. 관련 입력, 값, 단위, 조건, 상속, 조합을 모두 검토할 때까지 `completeStyleCount`는 null이다. `registered.json`은 등록된 입력과 모델 예제만 다룬다. 두 목록에는 중복이 있어 개수를 따로 집계한다.

## SDK 선언과 플랫폼별 사용 가능 여부

- Android SDK 37.1의 [`TextView.setMinimumFontMetrics`](https://developer.android.com/reference/android/widget/TextView#setMinimumFontMetrics(android.graphics.Paint.FontMetrics))는 `Paint.FontMetrics`를 받는 메서드다. 카탈로그는 메서드 시그니처와 XML 속성을 따로 기록한다.
- [Material 3 속성](https://developer.android.com/reference/kotlin/androidx/compose/material3/package-summary#LocalMinimumInteractiveComponentEnforcement) `LocalMinimumInteractiveComponentEnforcement`는 `current.txt`에 없지만 1.5.0의 `InteractiveComponentSizeKt`에는 사용 중단 경고가 붙은 공개 게터가 있다. 스냅샷에서 Kotlin 메타데이터를 확인하고 카탈로그에서 문서의 소스 파일과 심볼을 대조한다. 분류는 `unconverted:surroundings`로 유지한다.
- Flutter 3.50.4의 `CircularProgressIndicator`와 `LinearProgressIndicator`는 `material.ProgressIndicator`에서 `color`와 `valueColor`를 상속한다. 상속 링크마다 색인에 일치하는 속성이 하나만 있어야 한다. 수신 타입별 입력 이름 4개를 유지한다.
- macOS에서는 선언 스캔을 AppKit과 SwiftUI 심볼 그래프로 보완한다. 가져온 Objective-C 메서드(`NSView.addConstraint(_:)`와 `addConstraints(_:)`)와 다른 모듈 타입의 확장(`AppKit@Foundation`의 `NSAttributedString.Key.superscript`, `SwiftUI@SwiftUICore`의 `View.alternatingRowBackgrounds(_:)`)을 포함한다.

SDK 26.5로 Swift 6.3.3 타입 검사를 실행하면 다음 기존 입력은 거부된다. 매핑 수와 연결된 입력 수에서 제외하고 실제 선언만 센다. 렌더링 검증 범위는 늘어나지 않는다.

| 사용할 수 없는 입력 | 이유 | 실제 선언 |
|---|---|---|
| `iOS/SwiftUI.View.alternatingRowBackgrounds(_:)` | iOS에서 사용할 수 없으며 macOS 14부터 제공 | `macOS/SwiftUI.View.alternatingRowBackgrounds(_:)` |
| `iOS/UIKit.NSParagraphStyle.addTabStop(_:)` | 불변 타입에 추가 메서드가 없음 | `iOS/UIKit.NSMutableParagraphStyle.addTabStop(_:)` |
| `iOS/UIKit.NSParagraphStyle.removeTabStop(_:)` | 불변 타입에 삭제 메서드가 없음 | `iOS/UIKit.NSMutableParagraphStyle.removeTabStop(_:)` |

## 오프라인 변환

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node adapters/native-map/offline-styles.mts < facts.json
```

모션 변환에는 `node adapters/native-map/offline-styles.mts --motion`을 사용한다. 표준 입력으로 `{"target": NODE, "facts": [...]}`를 받는다.

Android 명령은 UTF-8 레이아웃 XML의 계층, 미대응 속성, 원문 범위를 보존한다. 등록된 필드의 리소스 참조는 미확정으로 남긴다. 두 번째 명령은 요소 하나의 입력 배열을 순서대로 받는다. 각 입력은 플랫폼, 소속이 명시된 경로, 값, 선택적 단위와 [스타일 출처](source-model.md)인 `from`을 제공한다. 길이는 확인된 모델 단위로, 색상은 RGBA 4바이트로 전달한다. 미확정 입력에는 원문과 이유가 남는다. 두 명령은 선언 조각을 스키마로 검증한다. 기본 매핑 경로에는 연결되지 않았으며 네이티브 레이아웃, 캐스케이드, 수정자 순서와 렌더링은 검증하지 않는다.

Android의 부분별 색상 속성 14개는 해당 부분의 `background`만 지정한다. [색상 테스트](../../crates/dui-native-map/tests/android_colors.rs)에 각 속성과 적용 대상이 있다. 13개는 RGBA를 직접 변환하고 `focusedSearchResultHighlightColor`는 포커스 상태의 `searchResultHighlightColor`를 사용한다. [`textColorHighlight`](https://developer.android.com/reference/android/R.attr#textColorHighlight)는 색상 또는 색상으로 해석되는 참조를 받는다. `selectedText` 배경은 알파를 유지한 채 텍스트의 `when.highlight = "selection"` 스타일로 합쳐진다. 도형의 단색 채우기, 이미지, 그라데이션, 잘못된 색상이나 미확정 참조는 선택 색상을 지정하지 않는다. 뷰 배경과 선택 핸들은 계속 드로어블을 받는다.

CSS `word-spacing`과 Flutter `painting.TextStyle.wordSpacing`은 모델의 `wordSpacing`에 연결된다. 웹은 `normal`과 음수를 포함한 길이를 지원하며 백분율은 미확정으로 남긴다. Flutter 오프라인 변환에는 `dp` 단위를 명시해야 한다. GPUI는 공백 처리 후 줄 너비를 측정할 때와 글리프를 배치할 때 모두 단어 구분자에 간격을 적용한다.

벡터 그리기 입력도 확정된 값만 받는다. Android 벡터 드로어블과 Compose `VectorPath`의 선 두께는 단위 없는 뷰포트 좌표이며, 모델은 이를 그림의 사용자 단위로 저장한다. Flutter, Core Animation, SwiftUI의 선 두께는 `dp`와 양수가 필요하다. 이들 플랫폼에서 0은 가장 가는 선이나 기본값을 뜻하기 때문이다. `evenOdd`, `Round` 같은 상수와 참/거짓 값은 레지스트리 항목에 적힌 값으로만 변환한다. `Shape.trim(from:to:)`은 속성 두 개를 설정하므로 아직 변환하지 않는다.

[글자 그림자 모델](source-model.md#6-스타일)은 `textShadow` 속성 하나를 쓴다. 아래 네이티브 입력은 오프라인 변환기에 전달하는 확정된 값이다. 색상은 RGBA 바이트 네 개로 나타낸다. 필수 필드가 누락되거나 지원 범위를 벗어나면 목록 전체를 미확정으로 남긴다.

| 입력 | 값과 단위 | 순서와 변환 |
| --- | --- | --- |
| [CSS `text-shadow`](https://www.w3.org/TR/css-text-decor-3/#text-shadow-property) | `none` 또는 쉼표로 구분한 목록. 각 항목에는 이동 거리와 선택 사항인 흐림 반경 및 색상을 지정한다. | 첫 그림자가 맨 위에 오므로 그릴 때 순서를 뒤집는다. |
| [`androidx.compose.ui.text.TextStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/TextStyle), [`androidx.compose.ui.text.SpanStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/SpanStyle) | `{offset: {x, y}, blurRadius, color}`, `px` | 한 층 |
| [`painting.TextStyle.shadows`](https://api.flutter.dev/flutter/painting/TextStyle/shadows.html) | `[{offset: {dx, dy}, blurSigma, color}]`, `dp` | 그리는 순서를 유지한다. `2 × blurSigma`를 `blur`로 저장한다. |
| [`Gtk.text-shadow`](https://docs.gtk.org/gtk4/css-properties.html) | `[{x, y, blur, color}]`, `px` | `color`는 선택 사항이다. 그릴 때 순서를 뒤집는다. |
| [Android `TextView`](https://developer.android.com/reference/android/widget/TextView#attr_android:shadowRadius) | `R.attr.shadowColor`, `shadowDx`, `shadowDy`, `shadowRadius` | XML 실수는 그리기 좌표의 픽셀 단위다. [반경이 0](https://developer.android.com/reference/android/graphics/Paint#setShadowLayer(float,float,float,int))이면 그림자를 지운다. |
| [React Native `TextStyle`](https://reactnative.dev/docs/text-style-props#textshadowoffset) | `textShadowColor`, `textShadowOffset: {width, height}`, `textShadowRadius` | 한 층. 이동 거리와 반경에 `dp`가 필요하다. |
| [`UIKit.NSAttributedString.Key.shadow`](https://developer.apple.com/documentation/uikit/nsshadow) | `{shadowOffset: {width, height}, shadowBlurRadius, shadowColor}`, `dp` | 논리 좌표로 확정된 한 층을 전달한다. |
| [`UIKit.UILabel`](https://developer.apple.com/documentation/uikit/uilabel/shadowcolor) | `shadowColor`, `shadowOffset: {width, height}` | 이동 거리는 논리 단위 `dp`를 쓰고 흐림은 없다. 색상이 명시적으로 `null`이면 그림자를 지운다. |

같은 선언의 관련 필드를 동일한 `from`과 함께 한 번씩 전달한다. XML은 한 요소 안의 속성만 묶고 첫 번째 관련 속성부터 마지막 관련 속성까지 원문 범위를 기록한다. 필드가 중복되거나 빠진 묶음은 각 필드의 출처를 `unresolvedStyle`에 남긴다. 색상은 단위 없이 전달한다. 변환기는 UIKit에서 확정된 논리 포인트를 `dp`로 표시한다. 모델의 `pt`는 조판에 쓰는 길이다. GPUI는 흐림 효과를 근사하며 네이티브 툴킷과의 픽셀 일치는 검증하지 않았다.
