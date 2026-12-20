# GPUI 렌더러
> 2026-12-20 · 이 번역에는 `?view=compare`·`?compare=` 딥 링크, `dui open` 실시간 댓글(`writableComments`) 계약과 #1494 단계 1–6 결과·측정값·Go 권고가 아직 반영되지 않았습니다. [영어 원문](../en/render-gpui.md)을 참고하세요.
> 2026-12-20 · 이 번역에는 `dui open`의 GPUI WebAssembly 번들 선택, Canvas 대체 동작 및 로컬 보관 파일 로딩이 아직 반영되지 않았습니다. [영어 원문](../en/render-gpui.md)을 참고하세요.
> 2026-12-20 · 이 번역에는 Pages 데모의 GPUI WebAssembly 전환과 확장 모델 우선 로딩이 아직 반영되지 않았습니다. [영어 원문](../en/render-gpui.md)을 참고하세요.

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/render-gpui.md)을 기준으로 본다.

> 상태: dui 0.4 G3 실험 구현. 1983개 셀 중 368개에 공식 렌더러 증명이 있고 1615개는 아직 unsupported입니다.
>
> 목표 역할(2026-12-18 결정): 이 어댑터는 데스크톱과 웹의 GPUI viewer가 사용하는 단일 GPUI renderer의 출발점입니다. GPUI 0.3 업그레이드와 웹 빌드는 [#1494](https://github.com/de-novo/dui/issues/1494)에서 추적합니다.
>
> 앱 경계(2026-12-20 결정, [#1611](https://github.com/de-novo/dui/issues/1611)): 이 렌더러가 모든 상호작용 화면(`dui open`, `dui desktop`, `dui.sh/demo/`)에서 HTML 근사 렌더러와 기본 캡처 PNG 카드를 대체하며, 버전이 붙은 소스 모델을 `dui-layout` 기하 위치에 그대로 그립니다. 정적 `dui.sh` 랜딩·문서 페이지만 HTML로 남습니다. `--capture` PNG는 선택적 픽셀 검증 증거로 남습니다. [로드맵](roadmap.md#gpui-app-boundary)을 봅니다.

GPUI 렌더러 어댑터는 [`adapters/render-gpui/`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 증명 경로는 macOS에서 실제 화면에 표시되는 GPUI 창을 열고, 해당 프로세스의 창을 직접 식별하고, macOS `screencapture`로 그 창을 캡처한 뒤 PNG를 sRGB로 변환하고 캡처 배율 기준 픽셀 assertion을 검사합니다. GPUI 페인팅을 재구현한 것이 아니며 기본 `dui` 렌더 경로에도 포함되지 않습니다.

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

생성된 전체 인벤토리는 **1983개 셀**입니다. 셀 식별자는 Android 인벤토리 규칙과 같으며 grouped track keyword 대신 `tracks:fr`, `tracks:auto`, `tracks:min-content`, `tracks:max-content`를 사용합니다. [`rules/render/gpui.json`](../../rules/render/gpui.json)은 현재 **supported 368개**, **unsupported 1615개**를 기록합니다.

| unsupported 이유 | 개수 |
|---|---:|
| `no-official-renderer-proof` | 41 |
| `not-implemented` | 1574 |
| **unsupported 합계** | **1615** |

390×844와 1440×920 두 크기에서 fixture가 모두 통과한 셀만 `supported`로 표시합니다. 통과 증명은 exact window capture가 기대 backing 크기를 가지며 모든 assertion sample이 기대 sRGB 색과 RGB 채널 최대 차이 2 이하로 일치함을 뜻합니다. geometry assertion은 같은 fixture 실행이 내보낸 shared `dui-layout` box tree에서 구체화되는 probe recipe이며, fixture는 node 식별자, 색상, text, non-layout paint input 같은 선언된 fact만 제공합니다. assertion된 모든 직선 edge는 기록된 backing scale factor 2에서 정확히 bracketing됩니다. 마지막 inside backing pixel과 첫 outside backing pixel이 인접 sample입니다. 곡선 radius assertion은 elliptical border-edge equation을 풀고, antialiased transition 밖에 있는 normal-offset inside/outside sample을 exact color로 비교합니다.

현재 증명 범위는 의도적으로 좁습니다. width, height, width/height min/max constraint, LTR fixture 방향의 logical row/column padding 및 margin, flex gap, 단순 flex container alignment/distribution/wrapping/growth, solid uniform border, percentage radius를 포함한 border radius, opacity, line-height 기반 text layout, sRGB background-color fixture 하나의 length와 clamp 해석을 다룹니다. border-width와 border-color fixture는 absent-style 동작이 아니라 width나 color를 검사하는 셀이므로 `borderStyle: solid`를 선언합니다. shorthand, intrinsic sizing keyword, RTL, grid track, transform, interaction, motion 지원을 의미하지 않습니다.

## 구조

| 경로 | 목적 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 독립 crate manifest. 자체 빈 `[workspace]` table과 lockfile이 있습니다. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 실험용 GPUI model viewer. 실제 창을 열고 구현된 부분집합을 그리며 unsupported node와 unresolved style은 보이는 placeholder가 됩니다. |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | `dui-core` parsing과 validation을 사용하는 canonical fixture validator입니다. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | capture harness가 사용하는 schema v1 smoke fixture입니다. |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | 생성된 per-cell source-model fixture와 capture assertion입니다. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | merged schema를 바탕으로 canonical `dui-core` style validator를 probe해 canonical cell inventory를 생성합니다. |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | per-cell fixture와 assertion을 다시 생성합니다. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | inventory와 proof report에서 `rules/render/gpui.json`을 다시 생성합니다. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | column을 `rules/render/schema.json`에 대해 검증하고 누락, 중복, extra cell을 검사합니다. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 모든 fixture를 canonical `dui-core` source-model parsing 및 validation으로 검증합니다. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver. 빌드된 fixture binary와 Screen Recording 권한이 필요합니다. |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | 프로세스가 소유한 화면상 GPUI 창을 식별하는 CoreGraphics window-list probe입니다. |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | 하나의 cell proof를 두 필수 viewport 크기에서 다시 실행합니다. |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | 생성된 모든 cell proof를 실행하고 `target/cell-proof/report.json`을 씁니다. |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | pixel 검사 전에 compact probe recipe를 shared-layout evidence에 대해 구체화합니다. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 캡처된 PNG의 pixel assertion runner: exact dimension과 기본 channel tolerance ≤ 2의 RGB sample/region을 검사합니다. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI platform column: renderer 환경과 모든 cell 결과를 JSON 데이터로 담습니다. |

## 명령

```sh
# Regenerate the per-cell fixtures and assertions.
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs

# Validate all fixtures with dui-core.
node adapters/render-gpui/scripts/check-fixtures.mjs

# Build the standalone fixture crate and validator.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml

# Run every generated proof. Adjust concurrency down on a busy machine.
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs

# Re-run one cell proof exactly.
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

증명 출력은 `adapters/render-gpui/target/` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 fixture, assertion, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## shared layout 모드

shared-layout rollout([layout](layout.md) §10) 이후 viewer는 자체 Taffy tree 대신 `dui-layout`으로 geometry를 계산합니다. Text는 GPUI 자체 text system으로 측정하므로 measuring과 painting에 사용하는 font가 일치합니다. binary는 모든 box와 `textLines` fragment를 한 canvas pass에서 정확한 shared-layout 좌표에 그립니다. re-layout, re-wrapping, re-alignment가 없으며 `--bounds-out`은 box tree에서 직접 기록합니다. 내보낸 evidence에는 resolved border/padding edge와 node-relative text fragment가 포함되어 proof probe가 renderer가 그리는 같은 geometry에서 materialize됩니다. CSS-styled control은 CSS box로 그리고, native-looking chrome은 author box styling이 없고 `appearance`가 `none`이 아닌 control로 제한됩니다. readiness line은 `layoutMode`(`shared` 또는 `legacy`)과 fixed Hangul/CJK/emoji probe 및 모든 measured/painted run에서 누락된 `.notdef` glyph 수를 세는 `glyphCoverage` object를 보고합니다. `--layout-mode legacy`는 before/after evidence를 위해 rollout 이전 경로를 유지하고, shared layout이 실패하면 renderer는 stderr warning과 함께 그 경로로 fallback합니다. Placeholder strip은 legacy recorder 및 web oracle과 마찬가지로 geometry box를 export하지 않습니다.

이 rollout의 `dui-layout` 변경(additive, minimal)은 placeholder node를 renderer가 실제로 그리는 canonical height-fixed single-line strip으로 모델링한 것입니다(`nowrap`, 12px line box 하나와 4px vertical inset, 총 16px). canonical strip의 content는 absolute positioning되며 wrap되지 않기 때문입니다.

## 알려진 구현 공백

- GPUI는 Taffy 기반 flexbox/grid 일부를 제공하지만 브라우저 CSS 엔진이 아닙니다. 소스 모델의 여러 CSS-like 값은 GPUI API에 직접 대응하지 않으므로 먼저 어댑터 수준에서 정확히 구현해야 합니다.
- percentage border width는 unsupported입니다. CSS Backgrounds 3는 `<line-width>`에 percentage 기준을 두지 않으며 source model도 별도 기준을 정의하지 않습니다.
- `fontSize`와 `color` glyph 셀은 deterministic glyph-pixel sample에 shared font contract가 필요하므로 아직 증명되지 않습니다. line-height geometry 증명이 그 공백을 메우지 않습니다.
- 일반 paint-order transform, RTL writing direction, 독립 per-edge border style, 점선/파선/이중선/groove/ridge/inset/outset border, table display, fixed/sticky positioning, backdrop blur, 점 패턴 배경, box-shadow parsing, letter spacing, 독립 line spacing, optical font sizing, isolation, interaction condition, motion playback은 증명되지 않았습니다.
- logical margin과 padding은 현재 LTR fixture 방향에서만 증명되었습니다. RTL 정확성은 별도로 구현하고 증명하기 전까지 unsupported입니다.
- 개별 셀 항목이 달리 말하지 않는 한 grid track list, `minmax`, intrinsic sizing keyword, 대부분의 keyword 값, token inheritance/unresolved 동작, 상태 의존 `when` 조건, role, layer, motion은 unsupported입니다.
