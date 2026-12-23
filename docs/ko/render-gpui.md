# GPUI 렌더러

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 상태: dui 0.4 G3 실험 구현. 8737개 셀 중 5745개가 증명되었습니다. dui가 그중 5737개의 모델을 Chrome과 같게, 8개를 플랫폼 호스트의 툴킷과 같게 그립니다. 0개는 Chrome 그림과 다릅니다. 2452개는 Chrome의 그림으로 증명할 수 없으며, 이는 dui가 그것을 그리는지와 무관합니다. 540개는 placeholder로 그리는 미해결 값입니다.
>
> 목표 역할(2026-12-18 결정): 이 어댑터는 데스크톱과 웹의 GPUI viewer가 사용하는 단일 GPUI renderer의 출발점입니다. GPUI 0.3 업그레이드와 웹 빌드는 [#1494](https://github.com/de-novo/dui/issues/1494)에서 추적합니다.

GPUI 렌더러 어댑터는 [`adapters/render-gpui/`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 증명 경로는 각 셀의 모델을 뷰어와 같은 painter로 창 없이 그리고(`tools/draw-models`), 같은 모델을 웹 렌더러를 거쳐 Chrome으로 그린 뒤 두 그림을 비교합니다. GPUI 페인팅을 재구현한 것이 아니며 기본 `dui` 렌더 경로에도 포함되지 않습니다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| 크레이트 버전 | `gpui 0.3.0` |
| 소스 리비전 | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84), Apple M1 Pro |
| 툴체인 | rustc 1.100.1, cargo 1.100.1 |
| 비교 Chrome | Google Chrome for Testing 161.0.8219.4 |
| 비교 옵션 | `--line-height 24`, 390×844 그림 |

## 현재 셀 결과

인벤토리는 웹 column과 같습니다. **8737개 셀**이며, [`adapters/render-web/src/cells.ts`](../../adapters/render-web/src/cells.ts)가 모델 validator에서 [`rules/render/web.json`](../../rules/render/web.json)으로 도출합니다. [`rules/render/gpui.json`](../../rules/render/gpui.json)은 각 셀에 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json)의 커밋된 그림 판정 결과를 줍니다.

| 결과 | 셀 |
|---|---:|
| 증명됨: dui가 모델을 Chrome과 같게 그립니다 | 5737 |
| 증명됨: Chrome은 이 값을 그릴 수 없고, dui가 플랫폼 호스트와 같게 그립니다 | 8 |
| Chrome 그림과 다름 (`assertion-failed`) | 0 |
| 증명 없음: Chrome이 이 값을 그릴 수 없음 (`no-official-renderer-proof`) | 2259 |
| 증명 없음: 웹 렌더러가 아직 이 값을 그리지 않음 (`no-official-renderer-proof`) | 5 |
| 증명 없음: 이 값에 대한 웹 렌더러 자체의 그림이 증명되지 않음 (`no-official-renderer-proof`) | 188 |
| 미해결 값, placeholder로 그림 (`placeholder-only`) | 540 |
| **합계** | **8737** |

웹 column이 그 모델에 대한 웹 렌더러의 그림을 Chrome 자체 그림과 대조해 증명하고, dui가 같은 모델을 Chrome이 웹 렌더러를 거쳐 그리는 것과 같게 그릴 때만 셀이 증명됩니다. "증명 없음"은 Chrome의 어떤 그림도 그 셀을 증명할 수 없다는 뜻이지, dui가 아무것도 그리지 않는다는 뜻이 아닙니다. Chrome이 그릴 수 없는 값은 대신 플랫폼 호스트의 그림으로 증명합니다(`compare-platform-pictures.mjs --proofs`, [`fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json)에 기록). dui의 그림이 호스트의 그림과 같고, 모델이 그 값을 선언하며, 그 값 없이 그리면 그림이 달라져야 합니다. 그 밖의 셀은 detail에 호스트에서 찾은 것이나 그 값을 쓰는 호스트 그림이 없다는 것을 적습니다.

두 그림은 다른 그림의 이웃 픽셀 범위를 색 채널에서 24보다 더 벗어나는 픽셀이 8개 이하일 때 같습니다. 따라서 안티에일리어싱은 세지 않습니다. unsupported 행마다 `detail`이 그 이유와 dui가 모델에 대해 보고한 내용을 쉬운 말로 적습니다. `check-column.mjs`는 그리지 않고 모든 행을 판정과 대조합니다.

## 구조

| 경로 | 목적 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 독립 crate manifest. 자체 빈 `[workspace]` table과 lockfile이 있습니다. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 실험용 GPUI model viewer. 실제 창을 열고 구현된 부분집합을 그리며 unsupported node와 unresolved style은 보이는 placeholder가 됩니다. |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | `dui-core` parsing과 validation을 사용하는 canonical fixture validator입니다. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | capture harness가 사용하는 schema v1 smoke fixture입니다. |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | 생성된 per-cell source-model fixture와 capture assertion입니다. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | 셀 인벤토리를 나열합니다. 웹 column의 셀 id입니다. |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | per-cell fixture와 assertion을 다시 생성합니다. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | 웹 column과 그림 판정에서 `rules/render/gpui.json`을 다시 생성합니다. |
| [`adapters/render-gpui/scripts/column-cells.mjs`](../../adapters/render-gpui/scripts/column-cells.mjs) | 각 셀의 행을 정합니다. supported이거나, 이유를 쉬운 말로 적은 unsupported입니다. |
| [`adapters/render-gpui/scripts/compare-chrome-pictures.mjs`](../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) | 각 모델을 dui로, 그리고 웹 렌더러를 거쳐 Chrome으로 그려 비교하고, `--verdicts`로 셀 모델마다 판정을 기록합니다. |
| [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | 커밋된 셀 모델별 판정입니다. 비교에 쓴 Chrome과 옵션, 그리고 그림마다 한 줄입니다. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | column을 `rules/render/schema.json`, 인벤토리, 그림 판정에 대해 그리지 않고 검사합니다. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 소스 모델은 `dui-core`로, 아카이브 메타데이터는 GPUI 뷰어의 파서로 검사합니다. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. 빌드된 fixture binary와 Screen Recording 권한이 필요합니다. |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | 프로세스가 소유한 화면상 GPUI 창을 식별하는 CoreGraphics window-list probe입니다. |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | 하나의 cell proof를 두 필수 viewport 크기에서 다시 실행합니다. |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | 생성된 모든 cell proof를 실행하고 `target/cell-proof/report.json`을 씁니다. |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | pixel 검사 전에 compact probe recipe를 shared-layout evidence에 대해 구체화합니다. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 캡처된 PNG의 pixel assertion runner: exact dimension과 기본 channel tolerance ≤ 2의 RGB sample/region을 검사합니다. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI platform column: renderer 환경과 모든 cell 결과를 JSON 데이터로 담습니다. |

## 명령

```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --verdicts

# Compare some models again; the verdicts of the others are kept.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

비교한 그림은 `adapters/render-gpui/target/` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 판정, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## shared layout 모드

shared-layout rollout([layout](layout.md) §10) 이후 viewer는 자체 Taffy tree 대신 `dui-layout`으로 geometry를 계산합니다. Text는 GPUI 자체 text system으로 측정하므로 measuring과 painting에 사용하는 font가 일치합니다. binary는 모든 box와 `textLines` fragment를 한 canvas pass에서 정확한 shared-layout 좌표에 그립니다. re-layout, re-wrapping, re-alignment가 없으며 `--bounds-out`은 box tree에서 직접 기록합니다. 내보낸 evidence에는 resolved border/padding edge와 node-relative text fragment가 포함되어 proof probe가 renderer가 그리는 같은 geometry에서 materialize됩니다. CSS-styled control은 CSS box로 그리고, native-looking chrome은 author box styling이 없고 `appearance`가 `none`이 아닌 control로 제한됩니다. readiness line은 `layoutMode`(`shared` 또는 `legacy`)과 fixed Hangul/CJK/emoji probe 및 모든 measured/painted run에서 누락된 `.notdef` glyph 수를 세는 `glyphCoverage` object를 보고합니다. `--layout-mode legacy`는 before/after evidence를 위해 rollout 이전 경로를 유지하고, shared layout이 실패하면 renderer는 stderr warning과 함께 그 경로로 fallback합니다. Placeholder strip은 legacy recorder 및 web oracle과 마찬가지로 geometry box를 export하지 않습니다.

이 rollout의 `dui-layout` 변경(additive, minimal)은 placeholder node를 renderer가 실제로 그리는 canonical height-fixed single-line strip으로 모델링한 것입니다(`nowrap`, 12px line box 하나와 4px vertical inset, 총 16px). canonical strip의 content는 absolute positioning되며 wrap되지 않기 때문입니다.

## 가장 많이 다른 속성

그림이 Chrome과 다른 셀이 가장 많은 속성입니다.

| 속성 | 셀 |
|---|---:|

