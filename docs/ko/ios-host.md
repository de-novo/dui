[English](../en/ios-host.md) | [简体中文](../zh-CN/ios-host.md) | 한국어

# iOS 빌드와 관측 한계

[화면 탐색](ios-ui.md) · [Apple 근거](../evidence/ios/entry/apple.tsv) · [저장소 근거](../evidence/ios/entry/dui.tsv)

**기본 결과는 정적으로 유지한다.** 후보의 출처를 기록한다. 실제 인스턴스에는 최신 빌드 식별자, 창, 환경, 입력, 동작 순서와 프레임이 필요하다. 앱 패키지나 분리된 그림만으로 실제로 누를 수 있는 대상을 알 수 없다.

## 올바른 판본 찾기

2026-12-29에 [Xcode 27.3 빌드 27C47](https://developer.apple.com/news/releases/release-20261214h)의 [Swift 6.4 및 iOS SDK 27.3](https://developer.apple.com/documentation/xcode-release-notes/xcode-27_3-release-notes)을 확인했다. 저장소 [기준](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/reference/pins.json)은 합성 멤버를 뺀 `arm64-apple-ios26.5-simulator`용 iOS SDK 26.5 공개 그래프 8개다. [탐색 도구](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Package.swift)는 `swift-syntax` 603.0.2와 Swift 6.3.3의 `indexstore-db`를 사용한다. 프로젝트 컴파일러에서 도구와 심볼 ID를 다시 확인한다. 이 장비에는 26.5 그래프가 없었다. 수치와 가용성을 27.3에 그대로 적용하지 않는다.

Apple 입력 33개에는 2026-12-29 응답의 SHA-256을 기록했다. `iOSIntro`와 `iOSDeprecated`는 DocC에 있는 메타데이터다. `-`는 응답에 해당 필드가 없음을 뜻한다. SDK가 그대로여도 문서 변경으로 해시가 달라진다.

| 입력 | 보존할 정보 | 실패 검사 |
| --- | --- | --- |
| [`xcodebuild`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map/swift.rs#L25-L160) | 스킴·구성·대상·SDK·컴파일러·플래그·의존성 잠금·소스 판본과 [빌드 설정](https://developer.apple.com/documentation/xcode/build-settings-reference)을 보존한다. 매퍼는 서명을 끄고 색인을 켠 채 `generic/platform=iOS Simulator`를 요청한다. 이 빌드가 시뮬레이터를 부팅하지는 않는다. | 빌드 실패 시 부분 색인이 남을 수 있다. 파생 디렉터리 키는 앱 경로를 사용한다. 스킴 변경이나 경로 삭제 뒤 새 색인과 대조하고 저장 결과를 수락한다. |
| [`.app`](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/BundleTypes/BundleTypes.html) | 번들 ID, 실행 파일 슬라이스와 UUID, 처리한 `Info.plist`, 내장 프레임워크, [에셋 카탈로그](https://developer.apple.com/documentation/xcode/managing-assets-with-asset-catalogs), 현지화, 컴파일한 스토리보드와 nib을 맞춘다. 있으면 아카이브와 대응 `dSYM` 식별자도 보존한다. | 기기·시뮬레이터·Catalyst 산출물은 리소스와 분기가 다를 수 있다. 내보낸 `.ipa`에 프로젝트 색인이 없을 수 있다. 미확인 소스 연결은 보류한다. |
| [SwiftUI](https://developer.apple.com/documentation/swiftui/windowgroup) | `App.body`에서 시작해 선택된 장면·창·문서·복원 경로를 찾는다. 인스턴스 식별자, 의존성, 바인딩 값, 활성 탭, 모달과 갱신 후 콘텐츠를 추적한다. | 다른 항목을 선택한 두 번째 창을 연다. 상태를 공유하지 않을 때 동작이 해당 인스턴스만 바꾸는지 확인한다. |
| [UIKit](https://developer.apple.com/documentation/uikit/specifying-the-scenes-your-app-supports) | 실제 세션 구성, 연결된 창, [스토리보드 시작점](https://developer.apple.com/documentation/uikit/uistoryboard/instantiateinitialviewcontroller%28%29) 또는 코드 [루트](https://developer.apple.com/documentation/uikit/uiwindow/rootviewcontroller), 보이는 자식, 오버레이와 키 윈도를 확인한다. 해당하면 기존 창 설정도 포함한다. | 탭 위에 표시된 컨트롤러를 복원한다. 가려진 탭이 포커스나 탭 동작을 받지 않는지 확인한다. |

## 시뮬레이터 없이 무엇을 관측할 수 있는가?

| 경로 | 근거의 한계 |
| --- | --- |
| [`sourcePreviews`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/source-preview/swift/SwiftUI.swift) | 선택한 컴포넌트를 대체 기본 요소로 실행할 수 있다. 스위치는 그 미리보기 상태만 나타낸다. 원본 앱 창·SDK 컨트롤·수명주기는 별도 관측이 필요하다. |
| [`ImageRenderer`](https://developer.apple.com/documentation/swiftui/imagerenderer) | 호환 SwiftUI 타깃의 제안 크기·배율·환경·글꼴을 고정한다. SwiftUI 그리기 일부를 확인할 수 있다. 레이어 합성 컨트롤·미디어·내장 뷰는 자리표시자가 될 수 있다. [호스팅한 뷰](https://developer.apple.com/documentation/swiftui/uihostingcontroller)를 따로 대조한다. |
| [Mac Catalyst](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/main.swift#L1-L25) | iPad 방식의 참조 앱은 선택한 사례를 밝음·어두움과 활성·비활성 조건에서 오프스크린으로 그린다. [캡처](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/Capture.swift#L38-L86)는 장면에 연결되지 않은 창을 쓴다. 호환 타깃에서 배치 후 공개 기하와 실제 특성·스타일을 확인한다. 장면이 없는 창은 휴대폰 포커스·키보드·상태 막대 동작을 입증하지 못한다. |
| `targetEnvironment(simulator)` | [다른 빌드](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/main.swift#L1-L25)는 기기를 부팅하지 않아도 시뮬레이터 런타임을 쓴다. 휴대폰 특성 재정의·배율·레이어 그리기를 Catalyst와 분리한다. [스위치 색상 비교](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/.github/pr-evidence/uikit-switch-tint/README.md)의 범위는 특정 외형 한 건이다. |
| [`dui map attach`](supported-frameworks.md) | 가져온 이미지는 미검증으로 둔다. [XCUI 정규화](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui-core/src/ios.rs#L69-L226)에는 접근성 데이터 입력이 필요하다. [스냅샷](https://developer.apple.com/documentation/xcuiautomation/xcuielementsnapshot)을 스크린샷과 실제 동작 기록에 연결한다. 어느 쪽도 전체 배치나 상태 그래프를 담지 않는다. |
| [`render-ios`](render-ios.md) | 선택적 시뮬레이터 검증은 모델에서 시작한다. `rules/render/ios.json` 집계는 1,614개 중 지원 24개와 미지원 1,590개다. 앱에서 화면을 읽는 방향과 구분한다. |

## 미리보기를 교체하기 전 조건

전체 프로세스에 [#1495](https://github.com/de-novo/dui/issues/1495)를 적용한다. 시각과 시드를 고정해 두 번 재생한 뒤 입력 하나만 바꾼다. 네트워크가 모두 차단되는지 확인한다. 메모리 소진·제한 시간·취소·직전 편집의 늦은 프레임·재빌드 실패를 시험한다. 사유가 표시된 대체 결과를 유지한다. 각 조건과 실행 뷰의 소스 대응은 미검증이다.

[Flutter 테스터](flutter-host.md)는 선택한 테스트 진입점의 프레임을 진행한다. [React Native](react-native-host.md)에는 내부 테스트 환경이 있다. 두 사례로 Apple의 동등한 호스트를 입증할 수 없다. SDK 구성 요소를 패키징하기 전 로컬 사용과 재배포 조건을 따로 확인한다.
