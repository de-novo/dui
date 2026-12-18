# GPUI 렌더러

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)
> **오래된 번역 플레이스홀더**: 이 문서는 영문판의 공유 레이아웃 업데이트를 아직 반영하지 않았습니다. [영문 원문](../en/render-gpui.md)을 기준으로 삼으십시오. 영문이 권위 있는 소스입니다.
>
> 2026-12-18: 영어판에 렌더러와 뷰어 전체(맵, 카드, 사이드바, 인스펙터)를 하나의 GPUI 앱으로 만들어 데스크톱은 네이티브, 브라우저는 WebAssembly로 돌리고, GPUI는 `dui-layout`이 계산한 위치에만 그린다는 결정과, 네이티브 스택도 에뮬레이터 없는 공식 도구 실행을 목표로 한다는 결정이 추가되었다(#1493, #1494, #1495). 이 번역은 아직 반영하지 않았다.

> 상태: dui 0.4 G3 실험 구현. 1382개 셀 중 377개에 공식 렌더러 증명이 있고 1005개는 아직 unsupported입니다.

GPUI 렌더러 어댑터는 [`adapters/render-gpui/`](../../adapters/render-gpui/)의 독립 Rust 크레이트입니다. 스키마 v1 소스 모델을 읽고 Zed의 공식 UI 프레임워크인 GPUI로 그립니다. 증명 경로는 macOS에서 실제 화면에 표시되는 GPUI 창을 열고, 해당 프로세스의 창을 직접 식별하고, macOS `screencapture`로 그 창을 캡처한 뒤 PNG를 sRGB로 변환하고 캡처 배율 기준 픽셀 assertion을 검사합니다. GPUI 페인팅을 재구현한 것이 아니며 기본 `dui` 렌더 경로에도 포함되지 않습니다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| 크레이트 버전 | `gpui 0.2.2` |
| 소스 리비전 | `69e2130295c2649963eb639fc70b4f2ee8ea1624` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 툴체인 | Xcode 26.6 (17F113), rustc 1.93.1, cargo 1.93.1 |
| GPU / 디스플레이 | Apple M1 Pro, Metal 4, built-in Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| 캡처 뷰포트 입력 | 390×844 및 1440×920 logical pixels |
| 캡처 backing 크기 | 기록 배율에서 780×1688 및 2880×1840 pixels |
| 폰트 배율 | fixture 입력; 기본값 1.0 |

## 현재 셀 결과

생성된 전체 인벤토리는 **1382개 셀**입니다. 셀 식별자는 Android 인벤토리 규칙과 같으며 grouped track keyword 대신 `tracks:fr`, `tracks:auto`, `tracks:min-content`, `tracks:max-content`를 사용합니다. [`rules/render/gpui.json`](../../rules/render/gpui.json)은 현재 **supported 377개**, **unsupported 1005개**를 기록합니다.

| unsupported 이유 | 개수 |
|---|---:|
| `no-official-renderer-proof` | 33 |
| `not-implemented` | 972 |
| **unsupported 합계** | **1005** |

390×844와 1440×920 두 크기에서 fixture가 모두 통과한 셀만 `supported`로 표시합니다. 통과 증명은 exact window capture가 기대 backing 크기를 가지며 모든 assertion sample이 기대 sRGB 색과 RGB 채널 최대 차이 2 이하로 일치함을 뜻합니다. geometry assertion은 logical geometry로 표현하고 기록된 backing scale factor 2를 곱한 뒤 sample합니다. assertion된 모든 edge는 해당 배율에서 정확히 bracketing됩니다. 마지막 inside backing pixel과 첫 outside backing pixel이 인접 sample입니다.

현재 증명 범위는 의도적으로 좁습니다. width, height, width/height min/max constraint, LTR fixture 방향의 logical row/column padding 및 margin, flex gap, sRGB background-color fixture 하나에 대한 length와 clamp 해석만 다룹니다. shorthand, intrinsic sizing keyword, RTL, grid track, transform, interaction, motion 지원을 의미하지 않습니다.

## 명령

```sh
node adapters/render-gpui/scripts/generate-cell-fixtures.mjs
node adapters/render-gpui/scripts/check-fixtures.mjs
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
GPUI_PROOF_CONCURRENCY=4 node adapters/render-gpui/scripts/run-cell-proof.mjs
node adapters/render-gpui/scripts/check-cell.mjs --cell style.width=length:px
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs
```

증명 출력은 `adapters/render-gpui/target/` 아래의 빌드 산출물이며 커밋하지 않습니다. 커밋된 fixture, assertion, check 명령, column 항목이 반복 가능한 증명 입력입니다.

## 알려진 구현 공백

- GPUI는 Taffy 기반 flexbox/grid 일부를 제공하지만 브라우저 CSS 엔진이 아닙니다. 소스 모델의 여러 CSS-like 값은 GPUI API에 직접 대응하지 않으므로 먼저 어댑터 수준에서 정확히 구현해야 합니다.
- 일반 paint-order transform, RTL writing direction, 독립 per-edge border style, 점선/파선/이중선/groove/ridge/inset/outset border, table display, fixed/sticky positioning, backdrop blur, 점 패턴 배경, box-shadow parsing, letter spacing, 독립 line spacing, optical font sizing, isolation, interaction condition, motion playback은 증명되지 않았습니다.
- logical margin과 padding은 현재 LTR fixture 방향에서만 증명되었습니다. RTL 정확성은 별도로 구현하고 증명하기 전까지 unsupported입니다.
- 개별 셀 항목이 달리 말하지 않는 한 grid track list, `minmax`, intrinsic sizing keyword, 대부분의 keyword 값, token inheritance/unresolved 동작, 상태 의존 `when` 조건, role, layer, motion은 unsupported입니다.
