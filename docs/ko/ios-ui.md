[English](../en/ios-ui.md) | [简体中文](../zh-CN/ios-ui.md) | 한국어

# iOS 화면 분석

[인벤토리](platform-inventory.md) · [빌드와 호스트](ios-host.md) · [모델 입력](ios-inputs.md) · [컨트롤 공백](ios-controls.md) · [Apple API 대조](ios-apple.md) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [실화면 검증 사례](ios-projects.md) · [시연 후보](ios-demos.md) · [멤버 근거](ios-screen-members.md)

[#2242](https://github.com/de-novo/dui/issues/2242)는 **실제로 보이는 컨트롤러나 장면 인스턴스**부터 확인한다. 색인에 있는 화면이 열리지 않을 수 있다. 같은 선언도 창, 탐색 경로, 저장된 값에 따라 여러 번 나타난다. [두 뷰어](roadmap.md#visual-priority)를 대조할 때까지 SwiftUI와 UIKit 결과를 구분한다. 제안한 앱 비교는 모두 미검증이다.

## 명령이 발견한 화면은 무엇인가?

2026-12-29 기준 [`e459c3639101df18b54a97f4bad30e7fda2a26e2`](https://github.com/de-novo/dui/commit/e459c3639101df18b54a97f4bad30e7fda2a26e2)를 조사했다. 아래 파일의 [원본 해시](../evidence/ios/entry/dui.tsv)를 고정했다. 소스와 테스트 기대값을 확인했다. 이 조사에서는 Apple 빌드나 캡처를 실행하지 않았다.

| 단계 | 확인 대상 | 화면이 빠졌을 때 |
| --- | --- | --- |
| [`dui map PATH`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map.rs#L26-L74) | 문자열 `host`, `path`, `surface` 중 하나가 있으면 이 네이티브 선택기를 건너뛴다. `appRoot`에서는 JavaScript 패키지 일치와 `pubspec.yaml`을 Swift보다 먼저 확인한다. | 혼합 프로젝트는 Swift 경로를 찾기 전에 선택된 루트와 어댑터를 기록한다. |
| [Xcode](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map/swift.rs#L25-L160) | 정렬한 첫 `.xcworkspace`, 없으면 첫 `.xcodeproj`, 그다음 `Package.swift` 순이다. `dui.json`의 `scheme` 또는 유일한 스킴을 사용한다. | macOS·Xcode 부재, 모호한 스킴, 색인 누락으로 제약 사유와 함께 선언이 비어 있을 수 있다. 빌드 오류를 보존한다. |
| [SwiftUI](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L86-L117) | 색인 심볼과 Swift 인자 레이블을 맞춘다. [규칙 10개](../evidence/ios/entry/rules.tsv)는 루트·탭·목적지·표시·호스팅 콘텐츠를 다룬다. `NavigationSplitView`는 여기서 투명한 래퍼다. | [조건부 목적지](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L180-L355)는 분기식을 남긴다. 프로젝트 선언을 따라갈 수 있다. 스택 루트는 진단을 생략하기도 한다. 경고가 없어도 누락 여부를 확인한다. |
| [UIKit](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L368-L420) | 별도 색인 단계가 `UIViewController` 관련 프로젝트 정의를 추가한다. 양 끝이 있어야 연결이 확정된다. `UIHostingController(rootView:)`에서 호스팅 화면을 찾을 수 있다. | 선택한 장면, 스토리보드 ID, 포함 관계와 현재 표시 컨트롤러를 따로 확인한다. 도달 가능성·닫힘·포커스는 소스 연결만으로 확정할 수 없다. |

## 작은 회귀 검사

[픽스처의 기대값](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/check-swift-map.mts#L53-L132)은 [선언 14개](../evidence/ios/entry/declarations.tsv), [해결 10개와 미해결 2개](../evidence/ios/entry/relations.tsv), 제약 2개와 캡처 0개다. `assertionLine`은 테스트 위치이고 `file`과 `line`은 [SwiftUIMapFixture](../../fixtures/swiftui-map/Sources/SwiftUIMapFixture) 내 위치다. `-`는 필드가 없음을 뜻한다.

| 사례 | 후보 | 필요한 관측 |
| --- | --- | --- |
| `IS01` | `HomeView` → `WelcomeView` / `LoginView`, `signedIn` / `!(signedIn)` | 동작으로 열린 분기와 닫은 뒤 보이는 화면을 기록한다. |
| `IS02` | `HomeView.swift:23` → `AnyView`, `:51` → `FactoryView.make` | `type-erased-destination`과 `opaque-destination`을 구분한다. 둘 다 목적지는 미해결이다. |
| `IU01` | `LegacyViewController` → `HostedView` | 실제 상호작용에서 `showHosted()` 호출을 찾는다. 예제의 메서드 선언만으로 호출은 입증되지 않는다. |

실제 프로젝트 [기존 워크플로](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/.github/workflows/swift-map.yml#L44-L89)는 `home-assistant/iOS`의 `5c5ad97555a58f818bbd557021b8d18d8225950e`와 `App-Debug`를 고정한다. 별도 [시뮬레이터 테스트](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L29) 전에는 `OnboardingWelcomeView`를 포함해 선언 200개 이상, 캡처 시도 0개가 조건이다. 기존 Xcode 26 기대값을 새 SDK 조사와 구분한다.
