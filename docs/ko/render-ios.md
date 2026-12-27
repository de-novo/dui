> 선택적 비교 검증용 문서다. 기본 뷰어는 GPUI를 사용한다. [실행 계약](roadmap.md)을 따른다.

# iOS 렌더 어댑터

iOS 렌더 어댑터는 source model schema v1의 명시적 픽셀 검증 어댑터다. 기본 `dui map` 또는 `dui open` 경로에 포함되지 않는다. 작은 SwiftUI 호스트를 빌드하고, iPhone Simulator에서 UIKit/Core Graphics로 fixture를 렌더링하며, `xcrun simctl io screenshot`으로 공식 플랫폼 출력을 캡처하고 픽셀 assertion을 평가한다.

## 구조

어댑터는 `adapters/render-ios/`에 있다.

- `app/` — SwiftUI/UIKit 호스트. 버전ed source model을 디코드하고, 조건부·상속 스타일을 계산하고, 상자를 배치하고 그리며, Simulator 컨테이너 안에서 파일 기반 fixture 재생을 제공한다.
- `tools/generate_fixtures.py` — 셀 목록을 도출하고 schema-valid source-model fixture와 결정적 assertion을 작성한다.
- `tools/check.py` — 모든 fixture의 넓은 탐색 캡처 harness.
- `tools/prove.py` — `supported`로 표시된 셀의 strict repeatable proof.
- `tools/test_secondary_alignment.py` — shared `dui-layout`과 네이티브 SwiftUI 두 경로 모두에서 지원되는 보조 정렬 값 21개와 `baseline`, 알 수 없는 키워드, `unresolved` 마커에 대한 음성 테스트를 실행하는 simulator integration test.
- `tools/generate_rules.py`와 `tools/validate_rules.py` — 플랫폼 column을 생성하고 검사한다.
- `proof-report.json` — pass/fail 결과와 PNG SHA-256 digest를 담은 작은 커밋된 proof report. 큰 PNG는 무시되는 build output에 둔다.
- `validator/` — 의미 검증을 `dui-core`에 위임하는 Rust validation/derivation helper.

렌더러는 버전ed model만 읽는다. extractor나 business logic을 포함하지 않는다.

## coverage와 현재 상태

`rules/render/ios.json`의 행렬은 현재 **1,614개**의 schema-v1 셀을 포함한다. 현재 truth table은 의도적으로 보수적이다.

- **24셀**은 locked strict proof를 통과했으므로 `supported`다(`style.width=length:px`, `style.height=length:px`, `style.background=color`, 그리고 보조 정렬 21셀: `justifyItems` `start`/`center`/`end`/`stretch`, `justifySelf` `auto`/`start`/`center`/`end`/`stretch`, `alignSelf` `auto`/`start`/`center`/`end`/`stretch`, `alignContent` `start`/`center`/`end`/`stretch`/`spaceBetween`/`spaceAround`/`spaceEvenly`).
- **1,590셀**은 `unsupported`다.
- unsupported reason은 1,153개 `not-implemented`, 248개 `partial`, 94개 `placeholder-only`, 91개 `assertion-failed`, 4개 `platform-lacks`(`justifyItems`, `justifySelf`, `alignSelf`, `alignContent`의 인라인/교차/줄 `baseline` 정렬)로 명시된다.

부분 지원은 지원이 아니다. 따라서 approximate, lossy, 실패한 exploratory 셀은 `rules/render/ios.json`에서 `unsupported`다.

## Layout path

명시적 expanded-model capture harness에는 두 mode가 있다. `layoutTree`가 없는 job은 legacy native-layout path를 유지한다. 어댑터는 schema 단위를 숫자로 해석한 뒤 그 숫자를 SwiftUI `.frame`, `.padding`, `HStack`/`VStack` spacing과 alignment, `Grid`, `.offset`, `.zIndex`(그리고 줄 바꿈·비율 flex·`alignSelf`·`alignContent`를 위한 `DuiFlexLayout`)에 전달한다. 네이티브 지오메트리/색상 proof 3셀은 `.frame(width:)`, `.frame(height:)`, `.background(Color)`, 그리고 absolute fixture 배치를 위한 `.offset`을 사용한다. 넓은 exploratory 렌더링도 같은 네이티브 primitive를 사용하며, 지원되지 않는 정렬 키워드(`baseline` 및 알 수 없는 키워드), 적용 불가한 네이티브 컨테이너, `unresolved` 선언은 조용히 근사하지 않고 명시적 `RenderIssue` 진단과 주황색 폴백 윤곽선을 출력한다.

`layoutTree`가 있는 job은 shared-layout verification path다. `dui layout-boxes`는 simulator 밖에서 tree를 계산한다(Taffy가 지원되는 21개의 `justifyItems`, `justifySelf`, `alignSelf`, `alignContent` 값을 포함한 flex/grid 지오메트리를 계산하며, 텍스트 측정이 필요한 경우 `adapters/render-macos/.build/debug/dui-coretext-measurer`를 JSON-lines measurer로 사용한다). 보조 정렬 proof 21셀은 이 경로에서 실행되므로 `IOSSharedLayoutView`가 사전 계산된 box를 다시 layout하지 않고 직접 그리며, `baseline`, 알 수 없는 키워드, `unresolved` 값은 명시적 `unrenderable` / `unresolved` 이슈로 진단된다. iOS host는 macOS verification renderer와 같은 Apple `CoreTextMeasure.swift` 구현과 같은 shared-layout schema type을 컴파일하며, UIKit copy로 fork하지 않는다. 주어진 좌표에 각 box와 각 `textLines` fragment를 그리며, CSS box나 text fragment를 다시 layout, wrap, align하지 않는다. CSS-styled control은 CSS box로 그린다. 스타일이 없는 것으로 증명된 `appearance: auto`(또는 platform-native appearance keyword) control에만 네이티브 UIKit chrome을 사용한다. 이것은 명시적 simulator verification이며 기본 `dui map` 또는 `dui open` 경로가 아니다.

iOS와 macOS는 Core Text font resolution과 fallback을 공유하지만 정확한 font environment는 공유하지 않는다. simulator는 UIKit system font를 사용하고 macOS는 AppKit system font를 사용하며 플랫폼 font version도 다를 수 있다. 따라서 shared implementation은 cross-platform pixel equality를 주장하지 않는다. glyph probe는 그 차이를 숨기지 않고 PR evidence에 iOS measurement를 macOS measurer output 옆에 기록한다.

`python3 adapters/render-ios/tools/test_glyph_coverage.py`는 simulator glyph-coverage proof다. intentionally missing first family로 `한국어 中文 😀`를 measure하고 paint하며, 두 operation 모두 missing glyph가 0이고 보이는 non-background glyph pixel이 있어야 한다.

`python3 adapters/render-ios/tools/test_secondary_alignment.py`는 shared `dui-layout`과 네이티브 SwiftUI 두 경로에서 지원되는 보조 정렬 값 21개, `place-items: center` 그리드 카드 중앙 정렬 패턴, 그리고 12개 음성 케이스(`baseline`, 알 수 없는 키워드, `unresolved` 선언)를 검증한다.

## locked proof metric

supported 셀은 실제 iPhone Simulator에서 두 logical viewport 입력 390×844과 1440×920 모두를 통과해야 한다. proof assertion은 exact interior rectangle geometry, immediate exterior absence probe, 최대 2의 RGB channel tolerance를 사용한다. 캡처는 device scale factor 3에서 1206×2622픽셀 공식 Simulator 스크린샷이다. 각 supported 셀에는 다음 repeatable command가 있다.

```sh
python3 adapters/render-ios/tools/prove.py --cell <cell-id>
```

현재 supported proof 셀 전체는 다음으로 실행한다.

```sh
python3 adapters/render-ios/tools/prove.py
```

더 넓은 exploratory matrix는 다음으로 다시 실행할 수 있다.

```sh
python3 adapters/render-ios/tools/generate_fixtures.py
python3 adapters/render-ios/tools/check.py --output adapters/render-ios/build/captures
```

`DUI_RENDER_IOS_UDID`는 기존 bootable Simulator를 가리킬 수 있다. build output은 `adapters/render-ios/build/` 아래에 있고 무시된다.

## CI proposal

이 변경에는 workflow를 커밋하지 않는다. 향후 CI job은 macOS runner에서 fixture validation, `tools/prove.py`, broad capture matrix를 실행하고 PNG evidence를 artifact로 업로드할 수 있다. 그 proposal은 `.github/` 아래에 추가하지 않고 PR에 설명한다.
