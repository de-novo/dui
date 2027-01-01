[English](../en/render-web.md) | [简体中文](../zh-CN/render-web.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/render-web.md)을 기준으로 본다.

> 선택적 비교 검증용 문서다. 기본 뷰어는 GPUI를 사용한다. [실행 계약](roadmap.md)을 따른다.

# 웹 셀과 참조 페이지

`adapters/render-web`에는 `web` 플랫폼 열의 셀이 있다. 셀마다 모델 하나와 HTML·CSS로 쓴 참조 페이지 하나가 있다. dui가 모델을 그리고 Chrome이 참조 페이지를 그린 뒤 두 그림을 비교한다.

## 렌더러

이 플랫폼 열의 공식 렌더러는 Google Chrome이다. 생성기는 정확한 Chrome 버전과 머신 환경을 `rules/render/web.json`에 기록한다. Chrome은 장치 배율 1의 헤드리스 390×844 및 1440×920 뷰포트에서 참조 페이지를 그린다.

## 증명 방식

생성한 각 픽스처는 Rust 크레이트 `adapters/render-web/model-validator`를 통해 `dui-core` 검증을 통과해야 한다. 참조 페이지는 CSS만으로 쓰며 dui의 렌더러에서 아무것도 가져오지 않는다. 조건, role, layer, motion, token, 상속, unresolved placeholder, 길이 단위, 그리드 트랙, transform 픽스처는 셀에 필요한 상호작용 또는 환경 입력을 추가한다.

`rules/render/web.json`의 판정은 `gpui-pictures cells`에서 나온다. 이 명령은 dui가 직접 그린 셀을 Chrome이 그린 같은 참조 페이지와 두 크기에서 비교한다. 색상 채널 차이가 24를 넘는 픽셀은 8개까지 허용한다. 값의 효과가 보여야 한다. 값을 빼면 참조 그림과 dui의 그림이 모두 원래 참조 그림과 그보다 많이 달라져야 한다. dui가 그리지 않는 값이 있다고 보고해서도 안 된다. 일부러 틀리게 만든 그림 여섯 장도 그리며, 하나라도 알아채지 못하면 실패한다. 통과하지 못하는 셀은 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json)에 적는다.

- `failing`: 135개 셀은 지원하지 않는다(`picture-check-failed`). 묶음마다 이유와 이슈가 있다. 이 가운데 하나가 통과하면 확인이 실패한다.
- `cannotShow`: `role.list`와 `role.routeOutlet` 두 셀은 정의상 어떤 픽셀도 바꾸지 않는다. 지원으로 세며, 이유는 각 행에 적혀 있다. 셀마다 테스트가 하나씩 지정되어 있어서, 그 테스트가 사라지거나 셀이 그림을 바꾸면 확인이 실패한다.

이에 따라 8,700개 셀 중 5,580개가 지원으로 남는다.

PNG 파일만으로는 증명이 아니다. `gpui-pictures cells` 명령이 증명 진입점이며 셀마다 `rules/render/web.json`에 기록된다.

## 명령

```sh
npm --prefix adapters/render-web run generate
npm --prefix adapters/render-web run check:fixtures
```

판정을 쓰는 비교는 저장소 루트에서 실행한다. 브라우저는 `DUI_CHROME`으로 지정한다.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.width=length:px
```

`generate`는 `schemas/source-model.v1.schema.json`과 `dui-core`가 받는 값에서 전체 셀 목록을 도출하고 `adapters/render-web/fixtures` 아래에 픽스처를 쓰며 `rules/render/web.json`을 다시 생성한다. 커밋된 `web.json`의 셀이 더 이상 도출되지 않으면, 호출이 `--drop <cell>`로 그 셀을 지정하지 않은 한 아무것도 쓰기 전에 실패한다. `check:fixtures`는 픽스처를 다시 생성하고 커밋된 파일과 다르면 실패한다. 이미 자기 파일이 있는 셀은 모델을 `fixtures/cells`에, 캡처 사양을 `fixtures/specs`에 그대로 둔다. 다른 모든 셀은 `fixtures/cell-sets`에 있는 속성 계열 셀 묶음의 항목이며(예: `style.border*` 셀은 `style.border.json`), 열 행은 그 셀을 `<묶음 파일>#<셀>`로 가리킨다. 한 셀이 두 형식에 모두 저장되어 있으면 생성기가 실패한다. Chrome은 3D로 돌린 상자를 페이지 위치에 따라 조금 다르게 래스터화하므로, 사양에 `capture.stagesInTurn`이 있는 셀은 기준과 베이스라인을 차례로 대상 위치에서 캡처해 그 픽셀을 비교한다.

Rust 크레이트 `model-validator`는 셀을 도출하고 열의 순서를 정하며 픽스처를 저장한다. 각 셀의 모델과 캡처 사양은 TypeScript 장면(`dist/generate.js`)에 요청한다. 공용 장면에서 드러나지 않는 값의 장면은 Rust로 [`shown/scenes.rs`](../../adapters/render-web/model-validator/src/shown/scenes.rs)에 있다. 이 장면에는 시험하는 값 아래에 다른 값이 있어서, 시험하는 값을 빼면 그림이 달라진다. Chrome 그림으로 증명할 수 없는 셀은 이유와 함께 [`unproven-cells.json`](../../adapters/render-web/model-validator/unproven-cells.json)에 적혀 있고, 새로 생기는 셀도 여기에 적는다. 그중 일부에는 Chrome이 해석하지 못하는 CSS 선언도 적혀 있다. `cargo run --locked -p dui-check --example gpui-pictures -- unparsed`는 Chrome에 이 선언들을 다시 물어보고, 하나라도 해석하면 실패한다. 그러면 그 셀을 증명할 수 있기 때문이다. `keywords`, `probe`, `validate` 명령은 다른 도구에 답한다. `keywords`는 모든 속성의 단어를 출력하고 `probe`는 속성이 받는 값을 알려 준다.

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

unresolved 값은 라벨 있는 placeholder로 그린다. 네이티브 속성 지원으로 세지 않고 placeholder로 증명한다.

이미지 맞춤·선언 비율과 히트 테스트는 설계 노트에 기록된 maintainer 결정을 기다리므로 셀 목록 밖에 남아 있다.
