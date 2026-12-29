[English](../en/ios-input-relationships.md) | [简体中文](../zh-CN/ios-input-relationships.md) | 한국어

# iOS · 멤버 이름이 직접 보이지 않을 때

[Apple 목록](ios-apple.md) · [입력 52개](../evidence/ios/relationships/inputs.tsv) · [Apple 응답 82개](../evidence/ios/relationships/topics.tsv) · [SwiftUI](ios-swiftui.md#is22) · [UIKit](ios-uikit.md#iu21)

**정확한 인수 레이블을 조회한다.** [UIKit 색인](https://developer.apple.com/tutorials/data/index/uikit)에 색상 초기화 페이지가 하나 더 있다. [`init(ciColor:)`](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-2z057)가 등록된 표기와 일치하며 iOS 5.0이 명시돼 있다. [두](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-2b5ik) [합성 형태](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-5fqhu)는 인수의 대소문자가 다르고 외부 식별자가 서로 다르다. 컴파일러가 선택한 선언을 제공할 때까지 세 항목을 유지한다.

[dui `8a3bdee22`](https://github.com/de-novo/dui/tree/8a3bdee22ba95582162ea2996ecea05131c6ad55) · [Apple inputs](https://github.com/de-novo/dui/blob/8a3bdee22ba95582162ea2996ecea05131c6ad55/rules/input/native-inputs/apple.v1.json) · [#2033](https://github.com/de-novo/dui/issues/2033) · [#2242](https://github.com/de-novo/dui/issues/2242)

## 조회 재현

[위치 2,530개](../evidence/ios/apple/availability.tsv)에서 `iOSTopics=0`을 선택한다. [기존 결과](../evidence/ios/apple/review.tsv)를 유지하고 전체 입력 키로 새 근거를 연결한다. `rulePointer`는 기록한 Apple 입력 파일 기준이다. 키 52개 중 [모델 목록](../evidence/ios/catalog/paths.tsv)에는 별칭 17개, 묶음 2개, 사유 기록 33개가 있다. 별칭은 도형 경로 16개와 상태 막대다. 이 표시는 등록 상태다. 기본값, 유효값과 그리기 결과는 각각 근거가 필요하다.

| `proof` | 키 | 관계와 한계 |
| --- | --- | --- |
| `conforms` | 44 | 소유자가 프로토콜을, 프로토콜이 요구사항을 명시한다. 키 38개는 역방향 목록에도 소유자가 있다. 역방향만 보면 `CGFloat`, `Double`, `Float`와 표 연산 3개가 빠진다. |
| `associated` | 3 | [`AnimatableData`](https://developer.apple.com/documentation/swiftui/animatable/animatabledata-swift.associatedtype)는 `VectorArithmetic`을 준수해야 한다. `ConcentricRectangle`, [`Edge.Corner.Style`](https://developer.apple.com/documentation/swiftui/edge/corner/style), `RoundedRectangularShapeCorners`에서 [값 속성](https://developer.apple.com/documentation/swiftui/animatable/animatabledata-6nydg)을 따라간다. 상위 타입과 값의 식별자는 별개다. |
| `exact` · `alternate` | 1 + 1 | 색상은 제목이 정확히 일치한다. [앱 속성](https://developer.apple.com/documentation/uikit/uiapplication/isstatusbarhidden)에는 Swift 선언 `isStatusBarHidden`과 `statusBarHidden`이 모두 있다. 13.0의 사용 중단을 기록하고 언어 모드와 배포 대상을 확인한다. |
| `sample` · `unlocated` | 1 + 2 | [확대 예제](https://developer.apple.com/documentation/swiftui/magnifygesture)는 `value.magnification`을, [회전 예제](https://developer.apple.com/documentation/swiftui/rotategesture)는 `value.rotation`을 읽는다. 두 예제 모두 `velocity` 선언을 입증하지 않는다. [제스처 값](https://developer.apple.com/documentation/swiftui/gesture/value) 페이지는 연관 타입만 설명한다. 속도 필드 둘은 미해결로 둔다. [Apple 제스처 기록](ios-owner-evidence.md)으로 속도 제공은 확인했다. 타입, 단위와 표본 시점은 미검증이다. |

`ownerIntro`와 `memberIntro`를 함께 읽는다. 후자는 `topic` 기준이므로 제스처 값의 13.0은 프로토콜에 속한다. 내부 속도 필드의 도입일이 아니다. 연결 페이지에 iOS 항목이 없으면 `defaultIntro`는 비워 둔다. 특정 준수 관계보다 소유자와 요구사항이 먼저 제공될 수 있다. 이 열만으로 최소 배포 버전을 계산하지 않는다.

## 상태별 비교

| 사례 | 초기 상태, 변경과 관측 |
| --- | --- |
| [`IS22`](ios-swiftui.md#is22) | iOS 17.0에서 [배율 임계값](https://developer.apple.com/documentation/swiftui/magnifygesture/init%28minimumscaledelta:%29) 기본은 0.01, [각도 임계값](https://developer.apple.com/documentation/swiftui/rotategesture/init%28minimumangledelta:%29) 기본은 1도다. 각각 바로 아래, 동일, 바로 위의 변화량을 확인한다. 27.0의 [배율](https://developer.apple.com/documentation/swiftui/magnifygesture/init%28minimumscaledelta:inputkinds:%29)과 [회전](https://developer.apple.com/documentation/swiftui/rotategesture/init%28minimumangledelta:inputkinds:%29) 변형에는 기본이 `.all`인 `inputKinds`가 추가된다. 제외한 입력, 취소와 [정상 종료](https://developer.apple.com/documentation/swiftui/gesture/onended%28_:%29)를 비교한다. 실제 인식기와 변환 결과를 기록한다. 임계값 통과로 속도를 추정하지 않는다. |
| [`IS23`](ios-swiftui.md#is23) | [경로](https://developer.apple.com/documentation/swiftui/shape/path%28in:%29)를 80 × 40과 40 × 80 사각형에서 비교한다. 비대칭 도형과 원 대조군을 쓴다. [방향 기본값](https://developer.apple.com/documentation/swiftui/shape/layoutdirectionbehavior-5wfat)은 배포 대상 기준으로 iOS 17.0부터 반전, 이전은 고정이다. 같은 런타임에서 양방향을 비교한다. 26.0부터의 [모서리](https://developer.apple.com/documentation/swiftui/roundedrectangularshape/corners%28in:%29)는 크기 미정과 최종 크기를 비교하고 nil 결과도 구분한다. |
| [`IS24`](ios-swiftui.md#is24) | 같은 입력 데이터를 0, 0.5, 1로 [조절](https://developer.apple.com/documentation/swiftui/vectorarithmetic/scale%28by:%29)한다. 고정 시각과 중단 시점의 투영 경로를 비교한다. 연결된 [기본 구현](https://developer.apple.com/documentation/swiftui/vectorarithmetic/scale%28by:%29-1ojq4)은 visionOS만 명시하고 `Scalable3D`를 요구한다. 이 9개 사례의 iOS 구현을 입증하지 않는다. |
| [`IS25`](ios-swiftui.md#is25) | 자식 하나를 교체한 뒤 글자 배율만 바꾼다. [배치 기본값](https://developer.apple.com/documentation/swiftui/layout/spacing%28subviews:cache:%29-1z0gt)은 자식의 간격 선호를 합집합으로 결합한다. 합성된 선호와 실제 항목 간 거리를 구분한다. 같은 배치에서 타입 소거와 캐시 교체 전후를 비교한다. |
| [`IS26`](ios-swiftui.md#is26) | [순서 변경](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior/reorder)과 [크기 변경](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior/resize) 집합에 크기 변경과 [표시](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior/visibility) 집합을 적용한다. 교집합은 크기 변경, 대칭차는 순서 변경과 표시, 합집합은 셋 다 유지한다. 표의 정책 적용 후 가능한 동작을 확인한다. [집합 준수](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior)만으로 [옵션 집합 구현](https://developer.apple.com/documentation/swift/setalgebra/union%28_:%29-7mfo6)을 선택할 수 없다. |
| [`IU21`](ios-uikit.md#iu21) | 표시된 장면 하나에서 시작한다. [컨트롤러 선호](https://developer.apple.com/documentation/uikit/uiviewcontroller/prefersstatusbarhidden)를 바꾸고 [갱신 요청](https://developer.apple.com/documentation/uikit/uiviewcontroller/setneedsstatusbarappearanceupdate%28%29) 후 [해당 장면 관리자](https://developer.apple.com/documentation/uikit/uiwindowscene/statusbarmanager), [표시 여부](https://developer.apple.com/documentation/uikit/uistatusbarmanager/isstatusbarhidden), 안전 영역과 첫 행을 관측한다. 관리자가 없으면 미해결로 둔다. 레이어 표시 별칭으로 장면이나 안전 영역을 나타낼 수 없다. |
| [`IU22`](ios-uikit.md#iu22) | 색 공간을 고정하고 알파를 0과 1 사이에서 바꾼 뒤 원본 색 공간만 바꾼다. 두 배경에서 생성, 결정된 채널과 합성 픽셀을 비교한다. 변환 누락은 자원 공백으로 유지한다. |
| [`IU23`](ios-uikit.md#iu23) | [구성 요구사항](https://developer.apple.com/documentation/uikit/uicontentview-5fh3z/configuration)은 14.0, 콘텐츠 없음 뷰는 17.0이다. 16.0 이상에서 소유자가 있을 때 [호환성](https://developer.apple.com/documentation/uikit/uicontentview-5fh3z/supports%28_:%29)을 확인한다. 기본 호환성은 구성 타입을 비교한다. 내용을 바꾸고 행을 재사용한 뒤 호환되지 않는 타입을 제시한다. 교체, 텍스트, 아이콘, 포커스와 잔여 콘텐츠를 추적한다. |

기존 26.5 심볼 그래프는 이 환경에 없다. 시나리오 실행 전에 프로젝트 도구 체인으로 소유자, 타입 제약, 배포 대상과 선택된 구현을 확인한다. 독립적인 원본 앱, 모델 변환과 각 렌더러를 따로 기록한다. 빌드나 기기 관측은 수행하지 않았다.
