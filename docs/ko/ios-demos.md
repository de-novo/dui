[English](../en/ios-demos.md) | [简体中文](../zh-CN/ios-demos.md) | 한국어

# iOS 시연 후보

[화면 분석](ios-ui.md) · [첫 비교](ios-projects.md) · [시연 원칙](roadmap.md#framework-demos) · [#2247](https://github.com/de-novo/dui/issues/2247)

**시연 4개 중 완료한 것은 0개다.** 시각 지원을 마친 뒤에만 후보를 검토한다. 선정, 빌드, 실행, 재사용 승인과 공개는 모두 미완료이다. 지원표, 검증 수치와 출시 판정에서 제외한다.

[프로젝트 표](../evidence/ios/projects/projects.tsv)에 커밋, 대상, 산출물을 고정하고 [출처 표](../evidence/ios/projects/sources.tsv)에 파일 해시를 기록했다. 2026-12-29 [저장소 메타데이터](https://docs.github.com/en/rest/repos/repos#get-a-repository)의 별 수는 인지도를 가늠하는 참고값이다. 수치는 전체 저장소 기준이다. 라이선스 ID도 저장소 단위의 단서이다. 해당 판본의 원문, 파일 헤더, 외부 고지, 데이터, 자산, 글꼴, 상표를 별도로 확인한다.

## 후보와 준비 조건

격리된 복제본에서 서명, 훅, 의존성 변경을 포함한 준비 절차를 검토한다. 표에 있는 프로젝트나 워크스페이스를 열고 해당 스킴, iOS, `Debug`를 선택한다. Xcode, 대상, 로컬 차이, 입력 스냅샷과 관측 결과를 기록한다. 스킴 파일만으로 빌드 성공을 보장할 수 없다.

| 사례와 프로젝트 | 별 수 | 저작자와 조건 | 확인할 원본 빌드 |
| --- | --- | --- | --- |
| `ID01` SwiftUI · [`Dimillian/IceCubesApp`](https://github.com/Dimillian/IceCubesApp/tree/98098b9c4b5928f89f338203193c2bf40ab7f38c) | 7,142 | IceCubesApp / Dimillian · [AGPL-3.0](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/LICENSE) | [`IceCubesApp.xcodeproj`](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/README.md#L148-L162) · [`IceCubesApp`](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/IceCubesApp.xcodeproj/xcshareddata/xcschemes/IceCubesApp.xcscheme) · `IceCubesApp.xcconfig.template` → `IceCubesApp.xcconfig` · `DEVELOPMENT_TEAM` · `BUNDLE_ID_PREFIX` |
| `ID02` SwiftUI · [`apple/sample-food-truck`](https://github.com/apple/sample-food-truck/tree/3954a769e99f3cc53297d94f2b960ceb2665b3d6) | 1,851 | Apple Inc. (2023) · [MIT](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/LICENSE.txt) | [`Food Truck.xcodeproj`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/README.md#L13-L27) · [`Food Truck`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/Food%20Truck.xcodeproj/xcshareddata/xcschemes/Food%20Truck.xcscheme) · iPhone · `Debug` |
| `ID03` UIKit · [`signalapp/Signal-iOS`](https://github.com/signalapp/Signal-iOS/tree/8bbac7867195482f5f91d51aa5f2d93d323adeda) | 12,390 | Signal Messenger, LLC · [AGPL-3.0](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/LICENSE) · [`AGPL-3.0-only`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal/src/ViewControllers/AppSettings/Appearance/ThemeSettingsTableViewController.swift#L1-L4) | [`Signal.xcworkspace`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/BUILDING.md#L25-L43) · [`Signal`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal.xcodeproj/xcshareddata/xcschemes/Signal.xcscheme) · `SIGNAL_BUNDLEID_PREFIX` · App Groups |
| `ID04` UIKit · [`mozilla-mobile/firefox-ios`](https://github.com/mozilla-mobile/firefox-ios/tree/430fe0db041264897e400e306b3a610509faf4fe) | 13,092 | Mozilla / Firefox for iOS · [MPL-2.0](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/LICENSE) | [`firefox-ios/Client.xcodeproj`](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/firefox-ios/README.md#L23-L36) · [`Fennec`](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/firefox-ios/Client.xcodeproj/xcshareddata/xcschemes/Fennec.xcscheme) · `sh ./bootstrap.sh` |

## 시연할 화면 변화

| 사례와 경로 | 표본과 조작 | 두 뷰어에서 확인하고 알릴 내용 |
| --- | --- | --- |
| `ID01` · [`DisplaySettingsView`](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/IceCubesApp/App/Tabs/Settings/DisplaySettingsView.swift#L103-L122) | 표본 콘텐츠를 로컬에서 불러와 표시 설정을 연다. `followSystemColorScheme`을 끈 상태에서 켰다 끈다. | 색상 선택 그룹의 활성 상태와 불투명도 1 → 0.5 → 1을 확인한다. 실시간 타임라인 없이 진입할 로컬 경로가 필요하다. |
| `ID02` · [`OrdersView`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/App/Orders/OrdersView.swift#L49-L105) · [`OrderDetailView`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/App/Orders/OrderDetailView.swift#L55-L78) · [`Order`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/FoodTruckKit/Sources/Order/Order.swift#L75-L87) | 기본 대상의 로컬 `placed` 표본 주문을 열고 한 단계 진행한다. | `preparing` 제목, 기호와 다음 동작을 확인한다. 외부 활동 표시는 제외한다. 다른 권한이나 대상이 필요하면 재검토한다. |
| `ID03` · [`AppearanceSettingsTableViewController`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal/src/ViewControllers/AppSettings/Appearance/AppearanceSettingsTableViewController.swift#L26-L42) · [`ThemeSettingsTableViewController`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal/src/ViewControllers/AppSettings/Appearance/ThemeSettingsTableViewController.swift#L22-L54) | 대화가 없는 승인된 오프라인 표본에서 모양 → 테마로 이동해 `light`에서 `dark`로 바꾼다. | 체크 표시 변경과 0.5초 창 전환을 분리한다. 계정 없이 진입할 수 있고 테스트 대상의 서명 구성이 준비될 때까지 보류한다. |
| `ID04` · [`AutoplaySettingsViewController`](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/firefox-ios/Client/Frontend/Settings/AutoplaySettingsViewController.swift#L9-L85) | 초기화한 로컬 프로필에서 자동 재생 설정을 열고 `blockAudioAndVideo` 등 현재와 다른 항목을 선택한 뒤 다시 연다. | 이동한 체크 표시, 바닥글과 저장값을 본다. 네트워크를 차단한다. 재생, 웹 탐색, 원격 측정 전송은 제외한다. |

선정 시 프로젝트와 기여자를 표기하고 정확한 판본을 연결한다. 적용되는 고지를 유지하고 배포 형태별 권리 검토를 남긴다. 개인 인증 정보, 실제 계정이나 운영 데이터를 넣지 않다. 외부 프로젝트는 제품에 포함하지 않다. 안전한 표본, 외부 서비스 없이 진입할 경로나 권리 검토가 없으면 해당 자리는 미정으로 둔다. 공개에는 별도 승인이 필요하다.
