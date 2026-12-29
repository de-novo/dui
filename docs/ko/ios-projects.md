[English](../en/ios-projects.md) | [简体中文](../zh-CN/ios-projects.md) | 한국어

# iOS 첫 실화면 비교

[화면](ios-ui.md) · [빌드와 호스트](ios-host.md) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [별도 시연](ios-demos.md)

**두 사례 모두 미검증이다.** 공개 소스에서 확인할 분기를 찾았다. Xcode 빌드, 실행, 탭, 캡처, 뷰어 비교는 수행하지 않았다. [#2242](https://github.com/de-novo/dui/issues/2242)는 열린 상태로 둔다. [프로젝트와 판본](../evidence/ios/projects/projects.tsv) · [Git 블롭, 행 수와 SHA-256](../evidence/ios/projects/sources.tsv)

## 화면 후보 탐색부터 재현하기

링크한 커밋을 각각 별도 로컬 복제본으로 준비한다. 실행 전 프로젝트의 준비 절차를 검토한다. 고정 의존성을 오프라인으로 준비하고 서명 정보를 제외한 로컬 설정 차이를 기록한다. `dui.json`은 로컬에만 둔다. 아래는 [이 판본의 CLI](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/crates/dui/src/native_map/swift.rs#L25-L160)와 [Xcode 27.3 (27C47)](https://developer.apple.com/news/releases/release-20261214h)를 기준으로 한 명령이다. 실제 SDK, Swift, 배포 대상, 의존성 버전과 인덱스 오류를 기록한다. 배포 바이너리를 사용할 수 있게 되면 다시 확인한다.

| 사례와 루트 | 로컬 설정과 CLI | 확인할 빌드 선택 |
| --- | --- | --- |
| `IR01` [`home-assistant/iOS`](https://github.com/home-assistant/iOS/tree/5c5ad97555a58f818bbd557021b8d18d8225950e) | `{"scheme":"App-Debug"}` · `dui map ./ha-ios` | [HomeAssistant.xcodeproj](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/README.md#L11-L35) · [`App-Debug`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/HomeAssistant.xcodeproj/xcshareddata/xcschemes/App-Debug.xcscheme) → `App` → `Home Assistant.app` |
| `IR02` [`wikimedia/wikipedia-ios`](https://github.com/wikimedia/wikipedia-ios/tree/d66122b86613ad694b1f0677ce4885c323b5efef) | `{"scheme":"Wikipedia"}` · `dui map ./wiki-ios` | [Wikipedia.xcodeproj](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/README.md#L12-L24) · [`Wikipedia`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia.xcodeproj/xcshareddata/xcschemes/Wikipedia.xcscheme) → `Wikipedia` → `Wikipedia.app` |

각 명령은 상위 디렉터리에서 실행한다. 두 실행 스킴 모두 `Debug`를 지정한다. 실제 빌드 로그도 확인한다. 인덱스 생성에 일반 Simulator SDK 대상을 지정해도 시뮬레이터가 부팅되지는 않다. 매핑 JSON, `screenDiscovery.limitations`와 해당 출력의 `graph.json`을 보존한다. 불완전한 인덱스에도 선언은 남을 수 있다. [기존 워크플로](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/.github/workflows/swift-map.yml#L44-L89)의 탐색 기준은 `IR01`에만 적용된다. [XCTest](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L39)는 선택적으로 실행하는 별도 기준이며 수동 입력 화면에서 끝난다.

두 경우 모두 초기화한 로컬 프로필, 세로 방향, `en_US`, 밝은 화면, 콘텐츠 크기 `large`에서 시작한다. 기기, OS 빌드, 포인트 크기, 픽셀 배율, 안전 영역, 실제 대비, 키보드, 동작, 글꼴 파일과 시간을 기록한다. 입력, 시계, 시드를 고정하고 네트워크를 막고 메모리와 시간을 제한한다. 필요한 호스트가 이 조건을 충족하지 못하면 정적 표시와 차단 사유를 유지한다. 독립적인 앱 캡처는 명시적으로 선택한 검증 환경에서만 수행한다.

<a id="ir01"></a>

## IR01 · SwiftUI · Home Assistant

`-FASTLANE_SNAPSHOT YES`를 포함한 [실행 인자](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L39)를 사용한다. [설정](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/Shared/Environment/Environment.swift#L541-L570)이 `fastlaneSnapshot`으로 결정되는지 확인한다. 이때도 [서버 탐색](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListViewModel.swift#L40-L75)은 시작된다. 디버그 분기는 1,500 ms 간격으로 행을 추가할 수 있다. 실제 목록과 시계를 보존한다. 일정 시간 기다리거나 모의 행이 보이는 것만으로 서버 응답이 확인되지는 않다.

| 단계와 출처 | 입력과 동작 | 비교와 실패 기준 |
| --- | --- | --- |
| `A` [`OnboardingStateObservable`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Container/OnboardingStateObservable.swift#L167-L180) · [`ContainerView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Container/ContainerView.swift#L9-L22) | 서버 목록은 비우고 복원 대기, 재인증, 초대, 미리 채운 주소, 자동 연결은 제거한다. [필수 진입](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Container/OnboardingNavigationView.swift#L17-L25)에서 [환영 화면](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Container/OnboardingNavigationView.swift#L76-L91)까지 추적한다. | 로고 레이블, 제목 줄바꿈, 주·보조 버튼, 경계와 읽기 순서를 본다. 서버가 복원됐거나 `secondary`로 진입하면 이 화면을 건너뛸 수 있다. |
| `B` [`OnboardingWelcomeView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Welcome/OnboardingWelcomeView.swift#L40-L80) · [`AccessibilityIdentifier`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Accessibility/AccessibilityIdentifier.swift#L9-L11) | `onboarding.welcome.continue`를 누른다. 새 목록과 하단 [수동 입력 버튼](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListView.swift#L62-L67)을 식별한다. | 스택 깊이, 실제 행, 안전 영역 여백, 터치 가능 여부와 포커스를 본다. 초대·자동 연결 조건이 바뀌면 이전 버튼이 남아 있지 않아야 한다. |
| `C` [`OnboardingServersListView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListView.swift#L398-L413) · [`ManualURLEntryView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/ManualURLEntry/ManualURLEntryView.swift#L28-L72) | iPhone에서 `onboarding.servers.manualEntry`를 누른다. [시트](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListView.swift#L108-L138)와 `onboarding.manualEntry.connect`를 찾다. | 빈 값, 포커스 요청과 실제 획득, 키보드에 가려진 영역과 닫기 컨트롤을 비교한다. Catalyst의 화면 푸시는 분리한다. 공백 검사만으로 비활성 스타일을 추론하지 않다. |
| `D` [`URLScheme`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/ManualURLEntry/ManualURLEntryView.swift#L19-L26) · [`httpOrHttpsSection`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/ManualURLEntry/ManualURLEntryView.swift#L88-L115) | 공백, `abcdef`, `example`, `HTTPS://example.invalid`, `example.invalid`로 차례로 바꾼다. 마지막 표본에서 `https://` 제안을 선택한다. 전송하지 않다. | 소문자 변환과 앞뒤 공백 제거 뒤 6 → 7자 경계를 본다. 3번째와 5번째 입력에서만 제안 2개를 예상한다. 선택하면 원래 문자열 앞에 접두어가 붙다. `https://example.invalid`, 제안 소멸, 접근성 순서와 편집 포커스를 확인하고 닫은 뒤 목록을 본다. |

<a id="ir02"></a>

## IR02 · UIKit · Wikipedia

격리된 테스트 프로필로 시작한다. [홈 초기 조건](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/HomeFeedUITests.swift#L61-L74)에 `phase2`, `completed`, `empty`, `oneInterest`를 사용한다. 현재 사용자와 OS 테마를 확인한다. 서로 다른 원본의 단계를 연결해 제안한 사례이다. 경로 전체가 하나의 원본 테스트에서 실행됐는지는 미검증이다.

| 단계와 출처 | 입력과 동작 | 비교와 실패 기준 |
| --- | --- | --- |
| `A` [`HomeRobot`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/Robots/HomeRobot.swift#L169-L171) · [`ProfileRobot`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/Robots/ProfileRobot.swift#L52-L54) · [`SettingsRobot`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/Robots/SettingsRobot.swift#L24-L26) | 홈 → 프로필 → 설정 순서로 이동한다. 번역된 [읽기 환경설정 행](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WMFComponents/Sources/WMFComponents/Components/Settings/WMFSettingsViewModel.swift#L372-L389)과 현재 테마 레이블을 찾다. | [진입 컨트롤러](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WMFComponents/Sources/WMFComponents/Components/Settings/WMFSettingsViewController.swift#L5-L16)가 [SwiftUI 목록](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WMFComponents/Sources/WMFComponents/Components/Settings/WMFSettingsView.swift#L99-L117)을 호스팅한다. 설정 식별자만으로 다음 행이나 프레임워크를 확정할 수 없다. 실제 탭, 활성 컨트롤러와 다음 포커스를 단계별로 기록한다. |
| `B` [`SettingsCoordinator`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/SettingsCoordinator.swift#L158-L167) · [`showReadingPreferences`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/SettingsCoordinator.swift#L746-L754) · [`AppearanceSettingsViewController`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L87-L147) | 읽기 환경설정을 누른다. 내비게이션 컨트롤러와 푸시된 UIKit 표를 확인한다. 표 자동 열기를 레이블과 [스위치 아웃렛](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/WMFSettingsTableViewCell.xib#L52-L106)으로 찾다. 처음 `isOn`을 `b`로 기록한다. | 선택적 아이콘 섹션은 행 번호를 바꿀 수 있다. 헤더, 바닥글 줄바꿈, 체크 표시, 활성 스위치, 경계와 접근성 값을 확인한다. 스위치 밖을 누를 때 [행 선택 조건](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L294-L300)과 비교한다. |
| `C` [`valueChanged`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L214-L230) · [`handleAutomaticTableOpenSwitchValueChange`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L330-L344) | 스위치를 한 번 누른다. `!b`가 된 프레임과 셀렉터가 실행된 뒤의 프레임을 각각 저장한다. 설정을 다시 열어 비교한다. 초기화 후 반대 동작도 확인한다. | 저장에는 `CATransaction.animationDuration()` 지연이 사용된다. 실제 콜백, 저장값과 다시 읽은 셀을 검증한다. 빠른 재토글과 인접한 이미지 밝기 조절을 각각 시험한다. 두 핸들러는 같은 대상의 대기 요청을 취소할 수 있다. |
| `D` [`didEndDisplaying`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L249-L262) · [`didSelectRowAt`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L281-L291) | 두 스위치 행이 화면 밖으로 나갔다 돌아오게 한다. 읽기 테마를 세피아로 바꾸고 복구한다. 재사용된 행을 다시 식별한다. | 정리 분기에는 사용자 지정 뷰 항목이 필요하다. 실제 이벤트 수신자, 의도한 한 번의 변경, 행 색조, 배경, 선택 표시와 포커스를 확인한다. 소스만으로 콜백 중복을 단정하지 않다. |

## 사례별 비교 순서

`IR01`의 가장 짧은 전체 경로부터 진행한다. `IR02`는 호스팅 경계를 드러내고 반복한다. 선행 조건이 부족하면 해당 단계만 차단으로 남기고 이전 단계의 근거를 모두 보존한다.

| 순서 | 각각 기록할 내용 | 실패 신호 |
| --- | --- | --- |
| 1 | 선언마다 프로젝트, 스킴, 빌드 UUID, 판본과 소스 위치를 연결한다. 실행 창, 실제 동작 대상, 동작 전후 프레임, 포커스, 대비, 텍스트 구간, 표본 색상과 접근성 트리를 별도로 기록한다. | 예약된 동작, 합성 데이터나 상태가 연결되지 않은 이미지만으로 전환 관측을 확정할 수 없다. |
| 2 | 인스턴스별로 [모델 입력](ios-inputs.md)을 대조한다. 읽기 전용 텍스트와 선택 범위가 있는 텍스트, 요청한 키보드 포커스와 실제 포커스, 스위치 값과 저장된 설정, 접근성 특성과 표시 레이블을 비교한다. | 필드별 변환 손실을 추적한다. 표현할 수 없는 최종 스타일은 `unmodeledStyle`에 남긴다. 상태·동작·접근성 누락은 별도 공백으로 기록한다. |
| 3 | 공통 레이아웃의 상자, 줄바꿈, 기준선, 잘림, 겹침 순서와 글리프 위치를 본다. 같은 모델과 독립 앱 기준을 사용해 데스크톱 GPUI와 WebAssembly GPUI를 각각 비교한다. | 식별자, 텍스트, 동작, 값, 접근 가능한 컨트롤과 읽기 순서가 일치해야 한다. 반올림 전 포인트 및 픽셀 차이를 보존한다. 허용 오차나 기준이 없으면 해당 비교는 미검증이다. |
| 4 | 같은 스냅샷에서 어두운 화면만, [`accessibilityExtraExtraExtraLarge`](https://developer.apple.com/documentation/uikit/uicontentsizecategory/accessibilityextraextraextralarge)만, 둘 모두 순으로 바꾼다. 시트 접근, 제안 목록, 셀 재사용, 바닥글 잘림, 시스템·앱 테마와 기준 복귀를 확인한다. | 실제 크기 범주, 조정된 글꼴 측정값과 특성 재정의를 기록한다. 고정 배율만으로 줄바꿈 변화를 판정하지 않다. |
| 5 | 추후 승인된 테스트 복사본에서 표시되는 번역 문자열 하나를 바꾼다. 같은 상태에서 저장 판본, 증분 재실행과 새 실행을 비교한다. 복원해 반복한 뒤 한 차례 빌드를 실패시킨다. | 오래된 캡처, 조용한 글꼴 대체와 표시 없는 대체 결과는 거부한다. 처음 발견한 차이를 회귀 사례로 남기고 범위를 넓히기 전에 짧은 경로 전체를 재검증한다. |

먼저 제한된 호스트 중 실제 iPhone 앱 인스턴스를 보고할 수 있는 환경, 독립 캡처 기준이 될 기기와 OS 조합, 허용 오차가 필요한 차이를 결정해야 한다. 실측 전까지 Catalyst, 분리된 뷰와 iOS 관측을 구분한다.
