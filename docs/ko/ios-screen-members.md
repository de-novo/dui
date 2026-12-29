[English](../en/ios-screen-members.md) | [简体中文](../zh-CN/ios-screen-members.md) | 한국어

# iOS · 화면에 영향을 주는 선언 찾기

[iOS 화면](ios-ui.md) · [소유 타입 검토](ios-owner-evidence.md) · [입력 차이](ios-member-inputs.md) · [시나리오 29개](ios-member-scenarios.md) · [호스트](ios-host.md)

**화면을 제외하기 전에 오버로드를 확인한다.** [`List`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29)의 그룹 페이지 `IMS1570`은 선택을 유지해야 하는 선언에 macOS를 표시한다. 선택적 단일 선택 바인딩 [`Binding<SelectionValue?>?`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29-1pisz)과 다중 선택 바인딩 [`Binding<Set<SelectionValue>>?`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29-4sffx)은 각각 iOS 13.0을 명시한다. 앱이 선택한 실제 선언을 기록한 뒤 [선택과 재사용](ios-member-scenarios.md#im08)을 대조한다.

## 대조한 경로 11,486개

[`c584e2e65`](https://github.com/de-novo/dui/commit/c584e2e65c8828d0fdf323bfd58c409648545622)의 [16,251개 경로](ios-owner-evidence.md)에서 `review=screen`만 취했다. 2026-12-29 KST 기준 선택한 모든 경로에 주제가 일치하고 선언이 있는 Apple DocC 개별 응답이 있었다. 나머지 4,765개는 이전 분류를 유지한다. [#2618](https://github.com/de-novo/dui/issues/2618)에서 특정 시점의 자료를 분석했다. 프로젝트 빌드, 실제 창 실행, 모델 변환, GPUI 그리기와 장비 대조는 수행하지 않았다.

| 주제 표 | 경로 | iOS 버전 | 버전 없는 iOS | 다른 플랫폼만 | 플랫폼 목록 없음 | 소유 타입보다 늦음 |
| --- | --- | --- | --- | --- | --- | --- |
| [`SwiftUI`](../evidence/ios/members/swiftui.tsv) | 3,377 | 3,167 | 0 | 210 | 0 | 719 |
| [`UIKit`](../evidence/ios/members/uikit.tsv) | 7,736 | 6,926 | 758 | 44 | 8 | 1,258 |
| [`QuartzCore`](../evidence/ios/members/quartzcore.tsv) | 373 | 353 | 9 | 11 | 0 | 27 |
| 합계 | 11,486 | 10,446 | 767 | 265 | 8 | 2,004 |

마지막 열은 버전 수와 겹친다. 숫자로 된 도입 버전끼리만 대조한다. 일치 7,452개, 소유 타입보다 늦음 2,004개, 빠름 0개다. 멤버에만 버전이 있는 경로는 990개, 소유 타입에만 있는 경로는 323개, 양쪽 모두 없는 경로는 717개다. 이전 조회에 기록한 소유 항목은 상위 타입이나 섹션일 수 있다. 실제 SDK, 배포 대상과 호출 위치에서 가용성을 확인한다.

[점검 항목 23개](ios-visual-index.md)는 중복될 수 있다. 항목이 1개인 경로는 10,465개, 2개는 945개, 3개는 76개다. 예를 들어 187개는 `control`과 `text`만 함께 갖는다. 태그는 다음 대조를 고르는 단서다. 간접 입력이나 장비 전용 입력은 표시 요소, 접근성, 실행 또는 다음 동작에 영향을 줄 때만 추적한다.

## 언어별 선언 읽기

| 선언 표 | Swift | Objective-C | 인수 표 | 위치 | 명시적 기본값 |
| --- | --- | --- | --- | --- | --- |
| [`swiftui-forms.tsv`](../evidence/ios/members/swiftui-forms.tsv) | 3,378 | 0 | [`swiftui-arguments.tsv`](../evidence/ios/members/swiftui-arguments.tsv) | 3,235 | 640 |
| [`uikit-forms.tsv`](../evidence/ios/members/uikit-forms.tsv) | 6,730 | 6,375 | [`uikit-arguments.tsv`](../evidence/ios/members/uikit-arguments.tsv) | 8,408 | 292 |
| [`quartzcore-forms.tsv`](../evidence/ios/members/quartzcore-forms.tsv) | 367 | 335 | [`quartzcore-arguments.tsv`](../evidence/ios/members/quartzcore-arguments.tsv) | 342 | 3 |
| 합계 | 10,475 | 6,710 | — | 11,985 | 935 |

기본 외부 식별자 11,486개가 각각 다르며 그중 292개는 오버로드 그룹이다. 한 주제에 같은 언어의 선언이 여러 개 있을 수 있다. 플랫폼별 선언을 보존하고 대체 언어는 해당 언어로 표시된 선언만 집계한다. [제외한 1,347개](../evidence/ios/members/variants.tsv)는 `occ`를 요청한 변형에도 `swift` 선언만 남았다.

| 기록 | 화면 대조에 필요한 구분 |
| --- | --- |
| `IMS0123` · [`Angle`](https://developer.apple.com/documentation/swiftui/angle/init%28_:%29) | 상위 타입에는 13.0이 표시되지만 이 `Angle2D` 생성자는 visionOS용으로 표시된다. 참조 재정의만으로 Objective-C 생성자를 더할 수 없다. |
| `IMS0927` · [`isActivityFullscreen`](https://developer.apple.com/documentation/swiftui/environmentvalues/isactivityfullscreen) | 페이지에 iOS 16.1이 있다. iOS를 포함한 Swift 선언과 Mac Catalyst·macOS용 선언을 분리한다. 실제 활동 표시 상태는 해당 선언에 맞춰서만 대조한다. |
| `IMU1531` · [`extraDark`](https://developer.apple.com/documentation/uikit/uiblureffect/style/extradark) | 플랫폼 메타데이터에는 tvOS가 있다. Objective-C 선언에는 iOS도 나온다. 이 블러 스타일을 기대하기 전에 대상 근거를 확인한다. |
| `IMU5266` · [`currentMode`](https://developer.apple.com/documentation/uikit/uiscreen/currentmode) | Swift와 Objective-C 모두 iOS가 포함된 쓰기 가능 선언과 tvOS용 읽기 전용 선언이 있다. 모드 변경을 확인할 때 선택된 선언을 보존한다. |

선언 17,185개에서 해당 언어 메타데이터와 선언 모두 iOS가 있는 경우는 16,861개, 선언에만 53개, 메타데이터에만 7개, 둘 다 없는 경우는 264개다. 차이가 나면 선택한 선언을 다시 확인한다. 한 페이지에서 플랫폼에 따라 선언을 나누기도 한다. [플랫폼 근거](../evidence/ios/members/platforms.tsv)를 참조한다.

## 오버로드와 같은 선언의 다른 주소 구분

[`declarations.tsv`](../evidence/ios/members/declarations.tsv) · [`targets.tsv`](../evidence/ios/members/targets.tsv) · [`target-forms.tsv`](../evidence/ios/members/target-forms.tsv) · [`target-arguments.tsv`](../evidence/ios/members/target-arguments.tsv)

기본 주제 301개의 `otherDeclarations` 항목을 따른다. 788회 등장한 연결은 서로 다른 경로 771개를 가리킨다. 이 중 3개는 이미 기본 집합에 있는 [진행 표시기](ios-member-inputs.md)의 `IMS1908`, `IMS1909`, `IMS1910`이다. 새 경로가 더 나오지 않을 때까지 같은 이름의 연결을 다시 따른다. 다른 연결로 도달해도 경로는 최초 단계에 둔다.

첫 번째 단계에서 768개, 두 번째에서 285개, 세 번째에서 0개가 추가됐다. 대상 표에는 이 1,053개 경로와 직접 또는 다시 도달한 기본 경로 9개가 있다. Swift 선언 1,062개, 매개변수 위치 2,940개, 제외한 언어 변형 87개, 사용 중단 버전이 적힌 항목 12개를 기록했다. 선언 연결 19,002개 중 18,214개가 추가 경로에서 출발한다. 참조 사전에 모든 연결이 있고 같은 이름으로만 연결된 추가 참조 117개는 별도 표에 있다. 형제 간 연결은 양방향일 수 있어 경로는 한 번만 센다.

| 표 | 대조 기준 |
| --- | --- |
| [`declarations.tsv`](../evidence/ios/members/declarations.tsv) | 참조하는 선언의 `table`, `formRow`, `position`에서 `toID`를 따른다. `condition`은 준수 조건 첨부 여부다. `sameDisplay`는 참조 선언의 토큰 텍스트와 표시된 대체 선언을 비교한다. 같은 레이블에도 제약이 다를 수 있다. |
| [`targets.tsv`](../evidence/ios/members/targets.tsv) | 기존 대상의 식별자를 유지한다. `IMX`는 추가 선언을 가리킨다. 대상 자체의 응답과 언어별 선언을 읽는다. `exactLabel`은 참조에 표시된 내용 중 하나라도 대상 페이지의 선언과 일치하는지 나타낸다. 다르면 대상 본문을 확인한다. |
| [`groups.tsv`](../evidence/ios/members/groups.tsv) · [`group-links.tsv`](../evidence/ios/members/group-links.tsv) | 그룹 292개마다 직접 연결과 도달 가능한 기록을 구분한다. 외부 식별자에서 `::OverloadGroup`만 제거하고 제목, 표시된 선언과 기록한 iOS 버전 필드를 대조한다. 모두 일치하는 경우에만 이 기준에서 대표 선언으로 본다. `relatedIOS`는 중복을 합치기 전 iOS 표기가 양쪽에 있는 연결 경로 수다. |
| [`reference-only.tsv`](../evidence/ios/members/reference-only.tsv) | 같은 부모와 주제 이름을 대상으로 끝의 오버로드 접미사를 떼고 참조를 대조한다. 선언 연결이 없는 참조는 따로 둔다. 기록을 합치기 전에 원 식별자를 확인한다. |

이 기준에서는 각 그룹에 일치하는 대표 선언이 1개씩 있다. 292개 중 6개는 이미 기본 표에 있고 286개는 추가 경로에 있다. 별도 연결 6개는 표시 내용이 같지만 식별자 본체가 달라 분리했다. 대표 플랫폼 목록에 iOS가 없는 그룹 11개 중 9개는 두 곳에 iOS가 표시된 선언으로 연결된다. 나머지 2개는 이번 iOS 선택에서 제외한다.

[`DragGesture`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29)의 그룹과 [`IMS0710`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29-8ffe5)는 같은 17.0 선언이다. [`CoordinateSpace`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29-3804h) 변형에는 13.0에 도입되고 27.3에 사용 중단이 표시됐다. 둘 다 최소 거리가 10이다. [IM10](ios-member-scenarios.md#im10)을 고를 때 실제 좌표계 타입을 확인한다. 배포 대상 판단은 프로젝트 컴파일러 확인 전까지 보류한다.

**재사용 셀의 출처를 확인한다.** 기본 경로에서 나온 별도 동명 참조 110개 중 5개는 `legacy`로 분류한 [이전 등록 방식](../evidence/ios/members/registrations.tsv)을 가리킨다. 예를 들어 [`IMU1955`](https://developer.apple.com/documentation/uikit/uicollectionview/register%28_:forcellwithreuseidentifier:%29-3vaho)는 클래스를 받고 [`IMR0001`](https://developer.apple.com/documentation/uikit/uicollectionview/register%28_:forcellwithreuseidentifier:%29-6z6t4)는 `UINib`을 받는다. 이 5개 응답에는 앞서 탐색에서 봤던 표시와 달리 사용 중단 버전이 명시돼 있지 않다. [IM28](ios-member-scenarios.md#im28) 대조 전에 실제 등록 방식, 재사용 식별자, 생성한 셀과 표시 내용을 확인한다. 이 참조들은 11,486개에 더하지 않는다.

## 조회 재현

[`dui.tsv`](../evidence/ios/members/dui.tsv) · [`notes.tsv`](../evidence/ios/members/notes.tsv) · [`variants.tsv`](../evidence/ios/members/variants.tsv) · [`platforms.tsv`](../evidence/ios/members/platforms.tsv)

| 단계 | 근거 찾는 법 |
| --- | --- |
| 1 · [Apple DocC](https://developer.apple.com/tutorials/data/documentation/swiftui/list/init%28selection:content:%29.json) | `https://developer.apple.com/tutorials/data/documentation/` 뒤에 `topic` 원문과 `.json`을 붙인다. 응답 바이트를 `sha256`과 대조한다. 읽기용 페이지는 `https://developer.apple.com/documentation/`에 같은 주제를 붙인다. 응답이 바뀌면 다시 비교한다. 날짜는 대조 시점이며 설치된 SDK 판본은 별도 확인한다. |
| 2 · `ownerRow` · `indexRow` | 각 표의 머리글을 1행으로 센다. [소유 타입](ios-owner-evidence.md)과 [탐색](ios-visual-index.md)의 같은 모듈을 따른다. `swiftIndex`와 `occIndex`는 탐색 종류다. `memberEntry`는 멤버의 iOS 플랫폼 행에서 읽는다. `listed`는 도입 버전 없음, `other`는 다른 플랫폼만 있음, `no-platforms`는 플랫폼 목록 없음이다. 대시는 값이 없거나 해당 참조가 없다는 뜻이다. |
| 3 · `firstForm` · `forms` | 같은 모듈의 선언 표에서 지정된 시작 행과 개수만큼 읽는다. `base`는 기본 섹션이다. `patch1`은 첫 언어 재정의를 플랫폼 정보와 기본 섹션에 적용한 뒤 읽는다. 섹션, 선언, 인수와 토큰은 1부터 센다. `selector`는 식별자 토큰, `outerKeywords`는 선택한 키워드, `names`는 중복을 뺀 타입 식별자다. 제약, 순서, 중첩과 선택성은 원 선언에서 확인한다. |
| 4 · `firstArgument` · `arguments` | 선언과 같은 모듈의 인수 표를 읽는다. `formRow`로 되돌아간다. Swift는 `externalParam`과 내부 이름만 있는 `subscript(_:)` 위치를 쓴다. Objective-C는 `internalParam`을 쓴다. 중첩 콜백과 선택자 인수를 구분한다. `inParameterList`는 표시된 이름과 매개변수 설명 제목을 대조한다. 언어나 문서 표기 때문에 다를 수 있다. |
| 5 · `notes.tsv` | 기본 응답의 영어 요약은 0번, 본문 섹션은 1번부터 검색한다. 기본값·초기값, 경계어, 부재, 조건과 단위를 찾고 각 단서의 원문을 확인한다. 집계는 겹친다. 다른 속성을 언급할 수도 있다. 검색 결과가 없어도 기본값이나 무제한 범위를 추론하지 않는다. |

텍스트 단서가 있는 주제 3,948개에서 기본값 1,448개, 경계 626개, 부재나 영 1,015개, 조건 2,305개, 단위 750개를 찾았다. 예를 들어 [`CALayer.mask`](https://developer.apple.com/documentation/quartzcore/calayer/mask)는 2번 섹션에 기본값 `nil`과 필요한 레이어 관계가 나온다. 속성 선언 자체에는 인수 대입이 없다. [알파와 소유 관계 사례](ios-member-scenarios.md#im16)를 대조한다.

[이전에 남긴 질문](ios-owner-evidence.md)을 보존한다. 특히 제스처 속도 관련 변경 기록만으로 `IS22`의 누락된 개별 응답을 대체할 수 없다. 이 조회는 [지원 표](support-matrix.md), 구현 순서와 [배포 조건](roadmap.md#release-gate)을 바꾸지 않는다.
