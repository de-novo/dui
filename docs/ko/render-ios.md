# iOS 렌더 어댑터

iOS 렌더 어댑터는 source model schema v1의 플랫폼 픽셀 검증 어댑터다. 기본 `dui map` 또는 `dui open` 경로에 속하지 않는다. iOS 렌더 검사를 명시적으로 실행할 때만 작동하며, 작은 SwiftUI 호스트를 빌드하고 각 fixture를 iPhone Simulator의 UIKit/Core Graphics로 렌더링한 뒤 `xcrun simctl io screenshot`으로 공식 플랫폼 출력을 캡처하고 픽셀 단언을 검사한다.

## 구조

어댑터는 `adapters/render-ios/`에 있다.

- `app/` — SwiftUI/UIKit 호스트. 버전ed source model을 디코딩하고 조건부·상속 스타일을 계산하며 상자를 배치하고 그린다. Simulator 컨테이너 안에서 파일 기반 fixture 재생을 제공한다.
- `tools/generate_fixtures.py` — 체크인된 스키마와 validator 동작에서 전체 셀 목록을 유도하고, 셀마다 스키마 유효 source-model JSON fixture와 결정적 픽셀 단언을 만든다.
- `tools/check.py` — 플랫폼 Swift 컴파일러로 앱을 빌드하고 iPhone Simulator를 부팅하거나 재사용하며 앱을 설치하고 모든 fixture를 렌더링한다. 셀마다 PNG를 캡처하고 단언을 평가한다.
- `tools/png.py` — 단언이 사용하는 무의존성 PNG 디코더.
- `fixtures/` — 생성된 schema-v1 fixture 모델과 `manifest.json`.
- `validator/` — 의미 검증을 `dui-core`에 위임하는 작은 Rust 검증/유도 도우미.

렌더러는 버전ed model만 읽는다. extractor나 business logic을 포함하지 않는다. 지원하지 않거나 손실 있는 동작은 `rules/render/ios.json`에 기록되며 harness가 숨기지 않는다.

## 셀 범위

생성 행렬은 유도된 1,382개 셀 전부를 포함한다. schema-v1 style property 95개의 허용 값 전부, `sp`를 포함한 length unit 전부, 조건 형식, layer 노드, element role 전부, motion trigger와 motion easing 값이 포함된다. 픽셀 증명이 없는 셀은 supported로 계산하지 않는다. 플랫폼 진실표는 실제 단언 결과로 `rules/render/ios.json`에 생성된다.

## 로컬 실행

Xcode와 iOS Simulator runtime이 설치된 macOS의 저장소 루트에서:

```sh
python3 adapters/render-ios/tools/generate_fixtures.py
python3 adapters/render-ios/tools/check.py --output adapters/render-ios/build/captures
```

`DUI_RENDER_IOS_UDID`로 기존 부팅 가능 Simulator를 지정할 수 있다. 지정하지 않으면 저장소 reference device를 재사용하거나 임시 iPhone 17 Pro device를 만든다. 빌드와 캡처 출력은 `adapters/render-ios/build/` 또는 지정한 출력 디렉터리에 남는다.

## 증거와 규칙 데이터

모든 셀에는 생성된 schema-v1 fixture가 있다. 실행된 모든 셀에는 실제 Simulator screenshot과 기계 평가 assertion 출력도 있다. `rules/render/ios.json`은 `rules/render/schema.json`을 따르며 각 레코드를 schema-v1 field path, read/draw/loss 동작, capability 요구와 정적 fallback, evidence 상태에 연결한다.

알려진 렌더러 한계는 그 데이터에 계속 보여야 한다. 특히 native iOS에는 DOM, CSS grid, CSS table, CSS box-shadow primitive가 직접 없다. 정확한 지원이 픽셀 증거로 입증되지 않는 한 그 행은 `approximate`, `lossy`, `not-implemented`, 또는 `unrenderable`이다. v1 추가 결정은 바뀌지 않는다. 없는 `boxSizing`과 `writingDirection`에 기본값을 만들지 않고, `direction`을 중복 사용하지 않으며, `fontFamily`는 텍스트로 유지하고, `lineSpacing`은 `lineHeight`와 분리하며, 두 shadow 형식은 schema v1에 둘 다 남기고 우선순위를 문서화한다.

## CI

`.github/workflows/render-ios.yml`은 `adapters/render-ios/`, `rules/render/`, 또는 workflow 변경에 대해 `macos-26`에서 같은 검사를 실행한다. 캡처 디렉터리와 `results.json`을 증거로 업로드한다. 이 workflow는 검증 전용이며 merge나 publish를 하지 않는다.
