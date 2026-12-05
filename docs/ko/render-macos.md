# macOS 렌더러 증명

> **오래된 번역**: 영어 원문이 macOS 공유 레이아웃 렌더링 경로로 업데이트되었습니다. [영어 원문](../en/render-macos.md)을 기준으로 하세요.


macOS 렌더러 증명은 버전 관리되는 소스 모델이 두 공식 네이티브 UI 프레임워크인 SwiftUI와 AppKit에서 어떻게 그려지는지 검사합니다. 이것은 검증 도구이며 dui의 기본 그리기 경로가 아닙니다.

## 범위

증명 도구는 `adapters/render-macos`에 있으며 두 열 파일을 생성합니다.

- `rules/render/macos-swiftui.json`
- `rules/render/macos-appkit.json`

두 열 모두 소스 모델 스키마와 validator에서 파생한 공통 셀 목록을 사용합니다. 모든 셀은 `supported` 또는 `unsupported`입니다. 부분 구현은 unsupported입니다. unsupported 행에는 기계 판독 가능한 이유가 있습니다.

다루는 환경 입력은 논리 뷰포트 크기, 글꼴 배율, 색상 scheme, 상호작용 상태, motion 시간입니다. 증명 뷰포트는 390×844와 1440×920 논리 포인트입니다. fixture 글꼴 배율은 1입니다.

## 캡처 방법

검사하는 각 셀은 실제 화면에 표시되는 테두리 없는 floating `NSWindow`에서 렌더링됩니다. 캡처 하니스는 정확히 그 프로세스 소유 창을 식별하고 `screencapture -l`을 통해 macOS ScreenCaptureKit으로 캡처합니다. 브라우저, 시뮬레이터, 에뮬레이터, 메모리를 많이 쓰는 기본 경로 또는 오프스크린 전용 비트맵을 증명으로 사용하지 않습니다.

픽셀을 읽기 전에 캡처를 sRGB 색공간으로 변환합니다. Retina backing scale은 명시적이며 assertion 파일의 sample 좌표는 backing pixel입니다. RGB 비교는 채널별 최대 차이 2를 허용합니다. 기하 검사는 인접한 inside/outside sample로 backing pixel의 정확한 가장자리를 확인합니다.

PNG 파일 자체는 증명이 아닙니다. fixture가 `dui-core`에 대해 검증되고, 반복 검사가 렌더링되며, 두 뷰포트의 모든 픽셀·기하 assertion이 통과해야 셀이 supported입니다.

## 네이티브 렌더링 경계

`DuiMacModel`은 schema-v1 JSON을 decode하고 결정적인 모델 레이아웃과 paint primitive를 계산합니다. `DuiSwiftUIRenderer`와 `DuiAppKitRenderer`는 그 primitive를 네이티브 SwiftUI와 AppKit drawing으로 변환합니다. 렌더러는 소스 파일을 읽지 않고 소스 추출 로직도 포함하지 않습니다.

충실하게 표현할 수 없는 값은 unresolved로 남거나 labelled placeholder로 렌더링되며 의미 지원으로 계산하지 않습니다. 플랫폼이 구현할 수 없는 셀은 숨기지 않고 열 파일에 기록합니다.

## 명령

명령은 저장소 루트에서 실행합니다.

네이티브 캡처 host 빌드:

```sh
cd adapters/render-macos
swift build
```

독립 source-model validator 빌드:

```sh
cd adapters/render-macos/validator
cargo build --locked
```

파생 셀 fixture 재생성:

```sh
node adapters/render-macos/scripts/generate-cell-fixtures.mjs
```

모든 fixture 모델 검증:

```sh
python3 - <<'PY' >/tmp/render-macos-fixtures.args
import json
manifest=json.load(open('adapters/render-macos/fixtures/cells/manifest.json'))
print('\\n'.join(row['fixture'] for row in manifest['cells']))
PY
xargs adapters/render-macos/validator/target/debug/dui-render-macos-model-validator < /tmp/render-macos-fixtures.args
```

SwiftUI에서 한 셀 검사:

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer swiftui --cell 'style.width=length:px'
```

AppKit에서 한 셀 검사:

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer appkit --cell 'style.width=length:px'
```

한 렌더러에서 생성된 모든 fixture 실행:

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer swiftui
python3 adapters/render-macos/tools/check_cells.py --renderer appkit
```

생성된 열 파일을 공통 목록과 열 계약에 대해 검증:

```sh
python3 adapters/render-macos/tools/check_columns.py
```

열 파일 재생성:

```sh
python3 adapters/render-macos/tools/generate_column.py --renderer swiftui
python3 adapters/render-macos/tools/generate_column.py --renderer appkit
```

## 저장소 배치

- `Sources/DuiMacRenderHost`: capture host 실행 파일
- `Sources/DuiMacModel`: schema-v1 decoding, layout, text measurement, paint primitive
- `Sources/DuiSwiftUIRenderer`: SwiftUI primitive drawing
- `Sources/DuiAppKitRenderer`: AppKit primitive drawing
- `fixtures/cells`: schema-v1 fixture와 뷰포트별 assertion
- `scripts`: 결정적 셀 파생과 fixture 생성
- `tools`: capture 검사, PNG 유틸리티, 열 생성
- `validator`: `dui-core`를 사용하는 독립 Rust validator crate

빌드 결과물, capture 출력, 로그, validator 빌드 출력은 커밋하지 않습니다.

## 레이아웃 경로

기하 정보는 어댑터의 이전 공유 frame engine이 아니라 프레임워크 layout API가 생성합니다. SwiftUI는 `HStack(spacing:)`, `VStack(spacing:)`, `ZStack`, `.frame(width:height:minWidth:maxWidth:minHeight:maxHeight)`, `.padding`, alignment, 그리고 relative-position offset에 `.offset`을 사용합니다. AppKit은 실제 `NSView`의 `NSLayoutConstraint`와 anchor 관계를 사용하며 spacing, padding, margin, size, relative-offset constant를 포함하고 layer-backed drawing을 사용합니다. 공유 어댑터 코드는 모델을 decode하고 `rem`, `em`, viewport unit, `sp`, percentage, `clamp` 같은 scalar unit만 숫자로 해석한 뒤 그 숫자를 네이티브 API에 전달합니다. capture host는 `DuiMacModel/Layout.swift`를 호출하지 않습니다.

현재 supported 셀에 대해 주장하는 custom adapter frame layout 예외는 없습니다. 이후 값에 네이티브 대응 API가 없다면 mapping이 그 없는 API를 명시해야 하며, 그렇지 않으면 그 셀은 unsupported로 유지합니다.
