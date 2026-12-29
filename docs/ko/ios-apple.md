[English](../en/ios-apple.md) | [简体中文](../zh-CN/ios-apple.md) | 한국어

# iOS 가용성과 누락 입력

[iOS UI](ios-ui.md) · [Apple 판본](ios-host.md) · [SwiftUI 사례](ios-swiftui.md) · [UIKit 사례](ios-uikit.md) · [52개 후속 대조](ios-input-relationships.md) · [iOS 27 조건](ios-versioned-controls.md) · [모듈 색인](ios-visual-index.md)

**가용성을 판정하기 전에 오버로드를 구분한다.** Apple의 [`scaleEffect(_:anchor:)` 페이지](https://developer.apple.com/documentation/swiftui/view/scaleeffect%28_:anchor:%29)는 visionOS의 `UnitPoint3D` 시그니처를 보여준다. 연결된 [`UnitPoint` 형식](https://developer.apple.com/documentation/swiftui/view/scaleeffect%28_:anchor:%29-8licv)은 iOS 13.0으로 표시된다. 마찬가지로 [`Toggle` 초기화](https://developer.apple.com/documentation/swiftui/toggle/init%28_:ison:%29)는 16.0이지만 [다른 시그니처](https://developer.apple.com/documentation/swiftui/toggle/init%28_:ison:%29-2qurm)는 13.0이다. 실제 빌드에서 심볼·제약·선택된 오버로드를 확인한다.

## 저장소에서 출발하기

[2026-12-29 기준](https://github.com/de-novo/dui/commit/8ced1633a02a37c3b3298572e94da63bbf2642fc)에는 [입력 키 2,530개](ios-inputs.md)가 있다. [가용성 표](../evidence/ios/apple/availability.tsv)에 각 키를 남겼다. 선택한 소유자의 멤버 제목과 연결 문서의 iOS 메타데이터를 모두 확인해야 후보다. 검사 대상을 고르는 수치다. 전체 SDK 완전성이나 실행 판정을 뜻하지 않는다.

| 단계 | 결과 | 한계 |
| --- | --- | --- |
| [소유자](../evidence/ios/apple/owners.tsv) · [첫 대조](../evidence/ios/apple/reverse.tsv) | 색인 문서 574개와 합성 이름 `SwiftUI.Sheet`가 있다. 단일 일치 2,008개, 복수 일치 14개, 중첩 소유자 398개, 직접 일치 없음 110개다. | 문서 모듈 주소로 조회하되 원래 키의 `SwiftUICore`를 유지한다. 이름만으로 확장과 수신 형식을 동일시하지 않는다. |
| [중첩 형식](../evidence/ios/apple/nested.tsv) · [두 번째 대조](../evidence/ios/apple/catalog.tsv) | 중첩 소유자와 폐기 예정 수정자 색인을 대조하면 단일 2,388개, 복수 17개다. 제목 불일치 119개와 소유자 페이지 부재 6개가 남았다. | `UIButton.Configuration`은 `UIButton`과 별도로 확인한다. 나열되지 않은 멤버는 프로토콜에서 올 수 있다. |
| [보충 색인](../evidence/ios/apple/guides.tsv) · [문서](../evidence/ios/apple/symbols.tsv) | 이전 색인과 직접 제목 조회로 73개를 더 찾았다. 기본 링크 2,498개를 확장해 고유 문서 2,590개를 확인했다. 그중 2,584개가 iOS를 명시한다. | 2,478개 키에 iOS 후보가 있다. 그중 64개는 복수의 iOS 후보가 있고 105개는 모든 iOS 후보에 폐기 판본이 있다. 배포 대상과 실제 오버로드를 확인한다. |

[직접 일치하지 않은 52개](../evidence/ios/apple/review.tsv)에 [간접 단서](../evidence/ios/apple/indirect.tsv)를 붙였다. 프로토콜 관계 후보 47개, 제스처 결과 필드 3개와 표기 차이 2개를 확인한다. 모델 목적지가 있는 17개는 [도형 경로](ios-swiftui.md#is23) 16개와 [상태 막대 입력](ios-uikit.md#iu21)이다. 독립 확인 전까지 동작 경로와 소스 식별은 미확인으로 둔다.

## Apple 문서에서 출발하기

[33개 섹션](../evidence/ios/apple/sections.tsv)의 직접 심볼 문서를 표본으로 삼았다. `View` 수정자 11그룹, SwiftUI 형식 7개, UIKit 뷰·컨트롤러·컨트롤 형식 9개, 직접 항목이 있는 접근성 섹션 6개를 포함한다. `otherDeclarations`의 각 대안도 포함하고 [소속 표](../evidence/ios/apple/members.tsv)에 관계를 남겼다. `topic`으로 중복을 없애고 기본 행을 우선한다. 같은 `textContentType(_:)` 형식이 여러 링크에 나온다.

| 범위 | 기본 | 고유 | iOS 명시 | iOS 스타일명 일치 | iOS 27 도입 |
| --- | --- | --- | --- | --- | --- |
| SwiftUI `View` | 774 | 1,038 | 907 | 227 | 100 |
| SwiftUI `Button`, `Image`, `ScrollView`, `Slider`, `Text`, `TextField`, `Toggle` | 135 | 202 | 201 | 31 | 0 |
| UIKit `UIView`, `UIViewController`, `UIControl`, `UIButton`, `UISwitch`, `UILabel`, `UITextField`, `UIStackView`, `UIScrollView` | 617 | 617 | 602 | 143 | 8 |
| UIKit `UIAccessibility*` | 131 | 131 | 131 | 0 | 0 |
| 합계 | 1,657 | 1,988 | 1,841 | 401 | 108 |

대안 문서 334개 중 3개는 기본 목록에도 있다. 고유 문서 중 161개는 오버로드 그룹이다. iOS 문서 84개는 도입 버전이 없고 28개는 폐기 버전을 표시한다. 제목이 일치한 문서 401개는 서로 다른 스타일 키 373개에 대응한다. 일치하지 않는 이름은 [컨트롤 인자](ios-controls.md), 접근성·콜백 효과·리소스·미방문 분기일 수 있다. 차이를 결함 수로 세지 않는다.

## 새 입력의 우선 검증 순서

[iOS 27 항목 108개](../evidence/ios/apple/delta.tsv)는 이 범위에서 정확히 일치하는 스타일 제목이 없다. 27.0은 71개, 27.1은 17개, 27.2는 5개, 27.3은 15개다. [26.5 기준](ios-host.md)으로 확정할 수 없다. `trial`은 시작 조건을 가리킨다. 규칙 확장 전 개별 선언을 확인한다.

1. 자식 프레임 보정 전에 [예약 영역](ios-uikit.md#iu20), [분할 배치](ios-swiftui.md#is18), [막대 배치](ios-swiftui.md#is19)를 대조한다. 실제 창과 제외 영역을 기록하고 비직사각형 경계도 있으면 남긴다.

2. [스크롤·스와이프 경합](ios-swiftui.md#is20)과 선택·[시스템 표시](ios-swiftui.md#is21)를 실제 수신자와 대조한다. 관련 없는 서비스는 보류한다. 시스템 콘텐츠와 앱 응답을 분리한다.

### 근거 읽기

[사례 출처](../evidence/ios/apple/cases.tsv)와 [값 보충 자료](../evidence/ios/apple/values.tsv)를 사용한다. `topic`은 `https://developer.apple.com/tutorials/data/documentation/` 뒤에 정확한 경로와 `.json`을 붙이고 응답의 SHA-256을 구한다. `-`는 항목 부재, `iOS=0`은 해당 응답에 iOS 메타데이터가 없음을 뜻한다. `types`와 `labels`는 표시된 선언의 형식과 외부 레이블 토큰이다. 제약은 생략되므로 형식을 판정할 수 없다. 플랫폼 출시와 무관하게 메타데이터 이름이 달라질 수 있다. 모든 사례 결과는 미검증이다.
