# GPUI 렌더러

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 상태: dui 0.4 G3 실험 구현. 이 기기에는 GPUI 의존 트리를 빌드하고 공식 렌더러 픽셀 증명을 만들 여유 디스크가 충분하지 않으므로 아직 지원하는 렌더 셀이 없다.

GPUI 렌더러 어댑터는 [`adapters/render-gpui/`](../../adapters/render-gpui/)에 있는 독립 Rust 크레이트다. 스키마 v1 소스 모델을 읽어 Zed의 공식 UI 프레임워크인 GPUI로 그린다. 의도한 증명 경로는 macOS에서 Metal 백엔드를 쓰는 실제 GPUI 창을 만들고, 플랫폼 캡처 하네스로 그 창을 캡처하는 것이다. GPUI 페인팅을 다시 구현하는 것이 아니며 기본 `dui` 렌더 경로에도 포함되지 않는다.

## 렌더러 환경

| 항목 | 기록 값 |
|---|---|
| 렌더러 | GPUI (`zed-industries/zed`, crates.io `gpui`) |
| 크레이트 버전 | `gpui 0.2.2` |
| 소스 리비전 | `69e2130295c2649963eb639fc70b4f2ee8ea1624` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 도구체인 | Xcode 26.6 (17F113), rustc 1.93.1, cargo 1.93.1 |
| GPU / 디스플레이 | Apple M1 Pro, Metal 4, 내장 Liquid Retina XDR 3456×2234 Retina, backing scale factor 2.0 |
| 캡처 뷰포트 입력 | 390×844 및 1440×920 논리 픽셀 |
| 글자 배율 | 픽스처 입력, 기본값 1.0 |

## 현재 셀 결과

완전히 생성한 인벤토리에는 **1,378개 셀**이 있다. [`rules/render/gpui.json`](../../rules/render/gpui.json)에서는 1,378개 전부가 현재 `unsupported`다.

| 이유 | 수 | 여기서의 뜻 |
|---|---:|---|
| `not-implemented` | 1,041 | 어댑터에 그 값이나 기능의 구현 경로가 아직 없다. |
| `no-official-renderer-proof` | 337 | 어댑터에 명목상 구현 경로는 있지만 공식 렌더러에서 빌드, 렌더, 캡처, 검사를 거치지 않았다. |
| **합계** | **1,378** | **지원 0개** |

이 구분은 구현 진행 신호일 뿐이다. 증명이 아니다. 어떤 셀도 `supported`로 표시하지 않았다.

## 배치

| 경로 | 목적 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 독립 크레이트 매니페스트. 자체 빈 `[workspace]` 표와 lockfile이 있다. |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 실험용 GPUI 모델 뷰어. 실제 창을 열고 부분 집합을 그린다. 지원하지 않는 노드와 미해결 스타일은 보이는 placeholder가 된다. |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | 캡처 하네스가 쓰는 스키마 v1 스모크 픽스처. |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | 병합된 스키마와 `accepts` 값 표로 표준 셀 인벤토리를 만든다. |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | `rules/render/gpui.json`을 다시 만든다. |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | 열을 `rules/render/schema.json`에 맞춰 검사하고 누락·중복·추가 셀을 확인한다. |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 픽스처 JSON을 `schemas/source-model.v1.schema.json`에 맞춰 검사한다. |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | 실험용 macOS 창 캡처 드라이버. 빌드된 픽스처 실행 파일과 화면 기록 권한이 필요하다. |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 캡처 PNG의 픽셀 단정 실행기. 정확한 크기와 RGB 샘플·영역을 검사하고 채널 허용 오차는 기본 ≤ 2다. |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI 플랫폼 열: 렌더러 환경과 모든 셀 결과를 JSON 데이터로 담는다. |

## 명령

```sh
# 표준 셀 인벤토리에서 GPUI 열을 다시 만든다.
node adapters/render-gpui/scripts/generate-column.mjs

# 열 스키마와 정확한 셀 인벤토리를 검사한다.
node adapters/render-gpui/scripts/check-column.mjs

# 어댑터 픽스처를 소스 모델 스키마 v1에 맞춰 검사한다.
node adapters/render-gpui/scripts/check-fixtures.mjs

# 독립 픽스처 크레이트를 빌드한다. 여유 디스크가 적을 때는 실행하지 않는다.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml

# 빌드에 성공한 뒤 스모크 픽스처를 캡처한다.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

## 알려진 구현 공백

- GPUI 크레이트에는 Taffy 기반 flexbox와 grid 레이아웃 부분 집합이 있지만 브라우저 CSS 엔진은 아니다. 소스 모델의 많은 CSS식 값은 GPUI 직접 API가 없어서 검토 전에 어댑터가 의미를 정확히 구현해야 한다.
- 일반 paint-order transform, RTL 쓰기 방향, RTL의 논리 여백, 변별 테두리 스타일, dotted/dashed/double/groove/ridge/inset/outset 테두리, table display 모드, fixed/sticky position, backdrop blur, 점 무늬 배경, box-shadow 파싱, letter spacing, 독립 line spacing, 광학 글꼴 크기, isolation, interaction 조건, motion 재생은 증명되지 않았다.
- 캡처 드라이버는 고정된 macOS 화면 영역을 사용한다. 픽셀 단정을 증명으로 세기 전에 정확한 창 식별로 바꾸거나 더 엄격하게 만들어야 한다.
- 이 작업 트리에는 어댑터를 작성할 때 여유 디스크가 약 3.8GiB뿐이었다. 저장소 지침은 여유가 약 20GB 미만이면 디스크를 채우지 말고 멈추라는 것이므로, 여기서는 큰 GPUI 빌드와 실제 캡처를 실행하지 않았다.
