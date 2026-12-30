[English](../en/render-web.md) | [简体中文](../zh-CN/render-web.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/render-web.md)을 기준으로 본다.

> 선택적 비교 검증용 문서다. 기본 뷰어는 GPUI를 사용한다. [실행 계약](roadmap.md)을 따른다.

# 웹 렌더 어댑터

`adapters/render-web`는 `web` 플랫폼에서 스키마 v1 소스 모델을 DOM과 CSS로 그린다.

모델에 증명된 부모 색상이 없으면 `color: inherit`를 실제 CSS 상속 선언으로 보존한다. 따라서 렌더링된 자식은 링크나 버튼 색상 같은 UA 오버라이드가 아니라 부모 요소의 사용된 폴백 색상을 사용한다. 누락된 부모 선언은 여전히 알 수 없으므로 자식은 unresolved로 표시된 채로 둔다. 증명된 문서 `color` 선언이 이 상속 사슬을 초기화한다.

## 렌더러

이 플랫폼 열의 공식 렌더러는 Google Chrome이다. 확인 하네스는 정확한 Chrome 버전과 머신 환경을 `rules/render/web.json`에 기록한다. 픽스처는 장치 배율 1의 헤드리스 390×844 및 1440×920 뷰포트에서 캡처한다. 여기서 Chrome을 쓰는 이유는 웹 플랫폼 렌더러이기 때문이며 #502 비교 경로와 분리되어 있다.

모든 렌더 페이지는 탐색 전에 Chrome DevTools Protocol로 `prefers-color-scheme`을 고정한다. 에뮬레이션 값은 호출자가 명시한 `colorScheme`, 확장이 증명한 문서 색상 scheme, 문서 scheme을 증명할 수 없을 때 렌더러가 기록하는 동일한 visible light fallback 순서다. 따라서 렌더는 호스트 OS appearance를 따르지 않는다. geometry 비교는 Chrome reference에 기록된 color scheme으로 렌더링하고, 기존 reference가 그 입력을 직렬화하지 않은 경우에는 알려진 reference 캡처 기본값(light)을 출력에 명시한다. 렌더러 placeholder(`.dui-placeholder`)로 그려진 상자는 배경 불일치가 아니라 placeholder 이유와 함께 background-not-comparable로 계산된다.

## 증명 방식

생성한 각 픽스처는 Rust 크레이트 `adapters/render-web/model-validator`를 통해 `dui-core` 검증을 통과해야 한다. 그 다음 `src/browser/`(`src/join-browser.ts`가 페이지 스크립트 하나 `dist/browser.js`로 합친다)의 DOM 렌더러가 모델을 Chrome에 그린다. 하네스는 뷰포트마다 Chrome DevTools Protocol로 PNG를 캡처하고, 어댑터 출력을 독립적인 정적 HTML 참조 영역과 비교한다. 색 비교는 RGB 채널 최대 차이 2까지 허용하고, 기하학은 캡처 배율에서 정확히 비교한다. 조건, role, layer, motion, token, 상속, unresolved placeholder, 길이 단위, 그리드 트랙, transform 픽스처는 셀에 필요한 상호작용 또는 환경 입력을 추가한다.

`rules/render/web.json`의 판정은 다른 확인에서 나온다. `gpui-pictures cells`는 dui가 직접 그린 셀을 Chrome이 그린 같은 참조 페이지와 두 크기에서 비교한다. 색상 채널 차이가 24를 넘는 픽셀은 8개까지 허용한다. 값을 빼면 참조 그림이 달라져야 하고, dui가 그리지 않는 값이 있다고 보고해서도 안 된다. 일부러 틀리게 만든 그림 여섯 장도 그리며, 하나라도 알아채지 못하면 실패한다. 통과하지 못하는 셀은 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json)에 적는다.

- `failing`: 194개 셀은 지원하지 않는다(`picture-check-failed`). 묶음마다 이유와 이슈가 있다. 이 가운데 하나가 통과하면 확인이 실패한다.
- `equalityOnly`: 764개 셀은 같음만 확인됐다(equality only). dui의 그림은 Chrome과 같지만 이 장면에는 값의 효과가 나타나지 않는다. 이유 `equality-only`를 붙여 `unverified`로 저장한다. 기능이 줄었다는 뜻이 아니며, 지원으로 세지 않고 릴리스 게이트도 충족하지 않는다. 이 가운데 하나에 효과가 나타나면 확인이 실패한다.
- `provenByTest`: 이런 셀만 있는 속성과 역할 가운데 25개는 이름을 적어 둔 테스트가 정해진 한계 안에서 효과를 증명한다. 증명이 없는 여섯 개는 미검증이다. `gridRowSpan`, `fontFeatures`, `fontVariationAxes`, `strokeDashOffset`, `strokeMiterlimit`, `role.list`가 여기에 든다.

이에 따라 8,941개 셀 중 4,974개가 지원으로 남는다. DOM 렌더러의 확인은 그 렌더러를 제거할 때까지 새 확인과 함께 실행한다([#2903](https://github.com/de-novo/dui/issues/2903)). 판정은 쓰지 않는다.

PNG 파일만으로는 증명이 아니다. `gpui-pictures cells` 명령이 증명 진입점이며 셀마다 `rules/render/web.json`에 기록된다.

## 명령

```sh
npm --prefix adapters/render-web run generate
npm --prefix adapters/render-web run check:fixtures
npm --prefix adapters/render-web run check
npm --prefix adapters/render-web run check:cell -- style.width=length:px
```

판정을 쓰는 비교는 저장소 루트에서 실행한다. 브라우저는 `DUI_CHROME`으로 지정한다.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.width=length:px
```

`generate`는 `schemas/source-model.v1.schema.json`과 `dui-core`가 받는 값에서 전체 셀 목록을 도출하고 `adapters/render-web/fixtures` 아래에 픽스처를 쓰며 `rules/render/web.json`을 다시 생성한다. 커밋된 `web.json`의 셀이 더 이상 도출되지 않으면, 호출이 `--drop <cell>`로 그 셀을 지정하지 않은 한 아무것도 쓰기 전에 실패한다. `check`는 모든 픽스처를 검증하고, 열 파일을 `rules/render/schema.json`에 대해 검증하고, 모든 셀이 정확히 한 번 있는지 확인하고, 지원 셀을 Chrome에 그려 픽셀 단정을 평가한다. 이미 자기 파일이 있는 셀은 모델을 `fixtures/cells`에, 캡처 사양을 `fixtures/specs`에 그대로 둔다. 다른 모든 셀은 `fixtures/cell-sets`에 있는 속성 계열 셀 묶음의 항목이며(예: `style.border*` 셀은 `style.border.json`), 열 행은 그 셀을 `<묶음 파일>#<셀>`로 가리킨다. 한 셀이 두 형식에 모두 저장되어 있거나, 저장된 픽스처를 가리키는 열 행이 없으면 `check`는 실패한다. Chrome은 3D로 돌린 상자를 페이지 위치에 따라 조금 다르게 래스터화하므로, 사양에 `capture.stagesInTurn`이 있는 셀은 기준과 베이스라인을 차례로 대상 위치에서 캡처해 그 픽셀을 비교한다.

Rust 크레이트 `model-validator`는 셀을 도출하고 열의 순서를 정하며 픽스처를 저장한다. 각 셀의 모델과 캡처 사양은 TypeScript 장면(`dist/generate.js`)에 요청한다. Chrome 그림으로 증명할 수 없는 셀은 이유와 함께 [`unproven-cells.json`](../../adapters/render-web/model-validator/unproven-cells.json)에 적혀 있고, 새로 생기는 셀도 여기에 적는다. 그중 일부에는 Chrome이 해석하지 못하는 CSS 선언도 적혀 있다. `cargo run --locked -p dui-check --example gpui-pictures -- unparsed`는 Chrome에 이 선언들을 다시 물어보고, 하나라도 해석하면 실패한다. 그러면 그 셀을 증명할 수 있기 때문이다. `keywords`, `probe`, `validate` 명령은 다른 도구에 답한다. `keywords`는 모든 속성의 단어를 출력하고 `probe`는 속성이 받는 값을 알려 준다.

이 크레이트는 의도적으로 루트 Cargo 워크스페이스 밖에 있고 자체 lock 파일을 가진다. TypeScript 패키지도 자체 lock 파일을 가진다. 의존성 버전은 정확히 고정되며 `dependency-catalog.json`에 표현된다.

## 구조화된 값 상속

`filter`, `transform`, `fillLayers`, `maskLayers`, `gridAutoRows`, `gridAutoColumns`, `gridTemplateRows`, `gridTemplateColumns`의 `inherit` 셀에서 부모는 비어 있지 않은 목록을 갖는다. 자식에는 검사할 속성의 선언이 하나만 있다. Chrome 참조는 부모의 실제 값을 자식에 직접 지정한다. 대조군에서는 자식의 해당 선언만 제거한다.

[오프라인 비교 도구](../../tools/check/examples/gpui-pictures/cells/inherit.rs)는 dui로 셀을 390×844와 1440×920에서 세 번 그린다. `inherit`를 쓴 것, 실제 값을 직접 지정한 것, 선언을 뺀 것이다. 상속한 그림과 값을 직접 지정한 그림은 정확히 일치해야 한다. Chrome은 셀의 참조 페이지와 대조군 페이지를 그린다. 양쪽 모두 선언을 빼면 256개 이상의 픽셀에서 RGB 채널 중 하나가 2를 초과해 달라져야 한다. 값이 있을 때와 없을 때 모두, 같은 좌표의 각 RGBA 채널 차이는 dui와 Chrome 사이에서 2 이하여야 한다. dui가 그리지 않은 값이 있다고 보고하면 실패한다. 결과표에는 최대 채널 차이를 기록한다.

`DUI_CHROME`으로 Chrome 빌드를 지정하고 저장소 루트에서 아래 명령을 실행한다.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models
cargo run --locked --release -p dui-check --example gpui-pictures -- inherit \
  --tool adapters/render-gpui/target/debug/draw-models
```

## 범위 메모

웹에 단일 네이티브 API가 없는 곳에는 어댑터가 플랫폼 의미를 직접 구현한다: 중립 flex/grid 매핑, 점 무늬, 다섯 부분 그림자 필드, 픽스처 글자 배율을 쓰는 `sp` 길이, 순서 있는 transform 연산, `lineSpacing`, layer 순서, role, 조건 선언, motion 트리거/easing이다. unresolved 값은 라벨 있는 placeholder로 그린다. 네이티브 속성 지원으로 세지 않고 placeholder로 증명한다.

캡처 전에(`render-model`, 그 geometry 박스, `check`) render-web은 스타일시트의 CSS transition과 유한 CSS animation을 Web Animations(`document.getAnimations()`, 각 `CSSTransition`과 `CSSAnimation`의 `finish()`)로 끝 상태까지 진행한다. 그래서 캡처는 Chrome 레퍼런스와 모델이 설명하는 안정된 페이지를 보여 주고, 같은 모델은 같은 측정값을 낸다([#942](https://github.com/de-novo/dui/issues/942)). 스타일시트 텍스트는 고쳐 쓰지 않는다. 스타일시트가 멈춰 둔 animation은 그 자리에 둔다. 무한 CSS animation에는 끝 상태가 없으므로 시작 시점에 고정하고, `render-model` 출력과 해당 geometry 박스(`styleAnimation`)에 이유와 함께 unresolved로 보고한다. dui 자체 motion 기록은 픽스처가 시간을 제어하는 일반 Web Animations이며 건드리지 않는다.

이미지 맞춤·선언 비율과 히트 테스트는 설계 노트에 기록된 maintainer 결정을 기다리므로 셀 목록 밖에 남아 있다.
