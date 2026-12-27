> 선택적 비교 검증용 문서다. 기본 뷰어는 GPUI를 사용한다. [실행 계약](roadmap.md)을 따른다.

# Linux GTK 렌더러 (dui 0.4)

[English](../en/render-linux-gtk.md) | [简体中文](../zh-CN/render-linux-gtk.md) | 한국어


> **오래된 번역 안내**: 영어 원문에 공유 레이아웃 모드 설명과 폼 컨트롤 `appearance` 규칙이 추가되었다. [영어 원문](../en/render-linux-gtk.md)이 기준이다.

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
- `tools/gtk_native.py`는 실제 GTK 위젯 트리를 만든다. `Gtk.Widget` 크기 요청, margin, 정렬, visibility, expansion, opacity와 `Gtk.Box`, `Gtk.Grid`, `Gtk.Overlay`, `Gtk.CssProvider`를 통한 GTK CSS가 레이아웃과 페인팅을 만든다. GTK/GSK는 공식 Linux 환경에서 realize된 창을 래스터화한다.
- `tools/generate_fixtures.py`는 스키마에 맞는 모델 JSON과 별도 `.assert.json` 픽셀 단언을 쓴다.
- `tools/gtk_batch.py`는 컨테이너 안에서 픽스처를 렌더링하고 단언을 평가한다.
- `tools/generate_column.py`는 플랫폼 열을 쓴다.

## 현재 커버리지

현재 열은 1382개 중 427개를 지원으로 보고한다. 나머지 955개는 `not-implemented` 이유로 명시적으로 미지원이다. `unresolved` placeholder 셀은 설계상 지원 수에 넣지 않는다. 현재 지원 집합은 자동 GTK 픽셀 검사를 통과한 length, clamp, spacing, sizing constraint, background, border-width, border-radius, border-color, display, flex direction, flex alignment, nowrap 동작, order, growth, flex basis, opacity, foreground color 픽스처를 포함한다.

## 레이아웃 경로

기하학은 어댑터가 계산한 프레임이 아니라 GTK 위젯 레이아웃이 만든다. 어댑터는 `rem`, `em`, viewport 단위, `sp`, 백분율, `clamp`를 GTK logical pixel 수치로만 변환하고, 그 수치를 `Gtk.Widget.width-request`/`height-request`, 위젯 margin, `halign`/`valign`, `hexpand`/`vexpand`, visibility, `Gtk.Box` orientation/spacing, `Gtk.Grid.attach`, `Gtk.Overlay`, 그리고 `Gtk.CssProvider`를 통한 GTK CSS `min-width`/`min-height`, padding, border, radius, background, color, font 속성에 전달한다.

현재 지원 집합에서 유일한 custom-layout 예외는 `max-width`와 `max-height`다. GTK 4에는 이들에 대한 native API가 없으므로, 해당 셀은 mapping에 그 사실을 정확히 적은 문서화된 custom `Gtk.LayoutManager`를 사용한다. positive `wrap`과 weighted flex `shrink`는 `Gtk.FlowBox`/`Gtk.Box`가 증명 캡처에서 요구되는 CSS-flex 기하학을 재현하지 못했으므로 미지원이며, 지원이라고 주장하지 않는다.

이것은 아직 완전한 dui 0.4 완벽 지원이 아니다. foreground color 이외의 텍스트 레이아웃, 일반 grid track sizing, transform, motion, role, `when`, 그림자, overflow, 표 레이아웃, 쓰기 방향, isolation, positive wrapping, weighted shrink 및 대부분의 키워드·값 종류 셀은 구현과 공식 렌더러 증명이 더 필요하다.
