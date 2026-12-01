# Linux GTK 렌더러 (dui 0.4)

[English](../en/render-linux-gtk.md) | [简体中文](../zh-CN/render-linux-gtk.md) | 한국어

`adapters/render-gtk`는 Linux GTK를 위한 dui 0.4 G3 어댑터다. 스키마 v1 소스 모델을 읽어 GTK 4 렌더링 기술로 그린다. 플랫폼 지원은 [`rules/render/gtk.json`](../../rules/render/gtk.json) 데이터에만 기록하며 공유 크레이트는 바꾸지 않는다.

## 렌더러 환경

| 항목 | 값 |
|---|---|
| 공식 렌더러 | GTK 4, `GskCairoRenderer` 렌더 노드 래스터화 |
| 컨테이너 이미지 | `debian:trixie-slim` |
| GTK | 4.18.6+ds-2 |
| Cairo | 1.18.4 |
| Pango | 1.56.3 |
| 디스플레이 | 로컬 Linux/aarch64 Docker 컨테이너 안 Xvfb |
| 배율 | 1 |
| 픽스처 글자 배율 | 1.5 |

처음 구현한 호스트는 macOS arm64라 Linux가 아니므로 GTK는 위의 고정된 로컬 컨테이너에서 실행한다. Boat나 원격 VM은 쓰지 않는다.

## 검사 실행

```sh
python3 adapters/render-gtk/tools/check.py
```

열 파일에 저장된 정확한 명령으로 셀 하나를 다시 실행할 수 있다.

```sh
python3 adapters/render-gtk/tools/check.py --cell 'style.width=length:px'
```

검사는 독립 Rust 소스 모델 검증기를 필요하면 빌드하고, 모든 픽스처 모델을 `dui-core`로 검증하고, 로컬 GTK 이미지를 필요하면 빌드하고, 각 픽스처를 390×844와 1440×920에서 렌더링하고, RGB 채널 차이 2 이하로 픽셀을 표본 검사하고, 열 목록을 검증한 뒤 실패가 있으면 0이 아닌 값으로 끝난다. 캡처와 최근 기계 판독 결과는 커밋하지 않는 `adapters/render-gtk/.rendered/` 아래에 쓴다.

## 구조

- `tools/cells.py`는 병합된 스키마와 `dui-core` 검증 프로브에서 전체 1382개 셀 목록을 만든다. 현재 검증기가 `tracks`/`transforms`의 `inherit` 세 셀을 거부해도 0.4 셀 계약상 숨기지 않고 미지원으로 기록한다.
- `tools/model-validator`는 독립 workspace와 lock 파일을 가진 Rust 크레이트이며 `dui-core`를 경로로 연결한다.
- `tools/gtk_renderer.py`는 어댑터의 결정적 레이아웃·페인트 엔진을 구현하고 공식 Linux 환경에서 GTK/GSK로 래스터화한다.
- `tools/generate_fixtures.py`는 스키마에 맞는 모델 JSON과 별도 `.assert.json` 픽셀 단언을 쓴다.
- `tools/gtk_batch.py`는 컨테이너 안에서 픽스처를 렌더링하고 단언을 평가한다.
- `tools/generate_column.py`는 플랫폼 열을 쓴다.

## 현재 커버리지

현재 열은 1382개 중 429개를 지원으로 보고한다. 나머지 953개는 `not-implemented` 이유로 명시적으로 미지원이다. `unresolved` placeholder 셀은 설계상 지원 수에 넣지 않는다. 현재 지원 집합은 자동 GTK 픽셀 검사를 통과한 length, clamp, spacing, sizing constraint, background, border-width, border-radius, border-color, display, flex direction, flex alignment, wrapping, order, growth, shrinkage, flex basis, opacity, foreground color 픽스처를 포함한다.

이것은 아직 완전한 dui 0.4 완벽 지원이 아니다. 텍스트 레이아웃, 그리드 배치, transform, motion, role, `when`, 그림자, overflow, 표 레이아웃, 쓰기 방향, isolation 및 대부분의 키워드·값 종류 셀은 구현과 공식 렌더러 증명이 더 필요하다.
