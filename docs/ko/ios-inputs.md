[English](../en/ios-inputs.md) | [简体中文](../zh-CN/ios-inputs.md) | 한국어

# iOS 입력에서 모델 속성까지

[iOS UI](ios-ui.md) · [컨트롤과 패널](ios-controls.md) · [파일 해시](../evidence/ios/catalog/dui.tsv)

**달라진 픽셀·레이블·동작에서 시작한다.** 숨겨진 UIKit 뷰는 스타일 기록을 따라가기 전에 부모를 확인한다. `UIKit.UIView.isHidden`은 행·열에서 `display`로, 프레임에서는 `visibility`로 갈 수 있다. 형제 위치, 포커스와 터치 영역을 대조한다. 불리언 값 하나로 결과를 결정할 수 없다.

## 인벤토리 대조

[`708d5a14e574435f72e179472fb6dfd16d65799d`](https://github.com/de-novo/dui/commit/708d5a14e574435f72e179472fb6dfd16d65799d)에서 iOS [스타일 키](../evidence/ios/catalog/paths.tsv) 2,530개를 생성된 속성·입력 색인과 대조했다. 전체 키를 한 번만 세고 행마다 기본 역할 하나를 둔다. 마지막 열들은 기본 역할과 겹친다. SDK 선언과 컨트롤 인자는 고유의 식별자를 갖는다.

| 모듈 | 키 | 정의 | 별칭 | 묶음 | 사유 | 속성 연결 | 별도 규칙 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `SwiftUI` | 388 | 37 | 53 | 0 | 298 | 90 | 4 |
| `SwiftUICore` | 513 | 151 | 87 | 0 | 275 | 238 | 19 |
| `UIKit` | 1,468 | 255 | 295 | 102 | 816 | 549 | 12 |
| `QuartzCore` | 161 | 87 | 1 | 0 | 73 | 88 | 0 |
| 합계 | 2,530 | 530 | 436 | 102 | 1,462 | 965 | 35 |

등록 1,068개 중 정의 529개와 별칭 436개에 목적지가 있다. 나머지 정의 `UIKit.UIStackView.isLayoutMarginsRelativeArrangement`는 두 불리언 값 모두 기록 목록이 비어 있다. 시각 효과가 없다고 판단하기 전에 여백을 주고 정렬된 자식의 위치를 측정한다. 묶음 102개는 다른 입력을 모은다. 실제로 주어진 멤버와 상태를 따로 해석한다.

### 키에 추가 근거가 필요한 이유

| 사유 | 키 | 다음 관측 |
| --- | --- | --- |
| `not-visual` | 442 | 다음 동작·포커스·접근성 이름·결과 화면에 영향이 있으면 다시 검토한다. |
| `context` | 356 | `SwiftUICore.View.disabled(_:)` 등 호출자 상태와 상속, 선택된 분기를 확인한다. |
| `no-recipe` | 333 | 우선하는 스타일과 출처를 보존한다. 버전 모델의 개념 누락인지 변환 규칙 누락인지 확인한다. |
| `component` / `element` | 154 / 77 | 상위 값이나 선택된 자식을 따라가 순서와 식별자를 확인한다. |
| `resource` / `surroundings` | 69 / 22 | 리소스와 그 특성 또는 영향을 받는 상위를 확인한다. |
| `layout-result` / `measure-code` / `runtime-state` | 3 / 2 / 2 | 측정 결과, 앱 콜백 결과 또는 `UIKit.UILabel.isEnabled` 같은 실행 상태를 수집한다. |
| `shorthand` / `device` | 1 / 1 | 원래 조건에서 축약을 풀거나 실제 기기를 고정한다. |

별도 규칙 35개는 모두 사유가 있다. 예를 들어 `UIKit.UILabel.isEnabled`는 `disabledText`를 선택한다. 비활성 레이블과 비활성 버튼을 비교할 때 해당 분기를 유지한다.

## 연결 결과 재현

1. `paths.tsv`의 `source`와 0부터 시작하는 JSON `pointer`를 사용한다. `native`는 `rules/input/native.v1.json`이다. `apple`과 `apple-states`는 `rules/input/native-inputs/`에서 해당 파일을 찾는다. 별칭을 따라갈 때 `on`, `part`, `state`를 유지한다. `-`는 필드가 없음을 뜻한다.

2. 정의·순서·선택자에 따라 [기록 분기 909개](../evidence/ios/catalog/writes.tsv)를 확인한다. [목적지 규칙](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/tools/check/src/matrix/sources.rs#L81-L100)은 null 분기를 건너뛰고 상속 필드와 추가·대칭 기록을 포함한다. 가능한 속성 목록은 조건별 합집합이다. 실제로 적용된 분기를 관측한다.

3. `properties`를 쉼표로 나누고 입력과 속성 쌍을 중복 제거한다. 1,972쌍과 [서로 다른 속성 240개](../evidence/ios/catalog/properties.tsv)가 나온다. 연결된 입력 965개 중 351개는 여러 속성에 닿는다. `UIKit.UIView.alpha`는 `opacity`를 가리킨다. `SwiftUICore.View.opacity(_:)`는 `opacityCompositing`도 기록한다. 반투명 자식을 겹쳐 그룹 합성 차이를 확인한다.

[매트릭스](../../rules/support-matrix.v1.json)에서 기하에 영향을 주는 속성은 122개, iOS 호스트 비교 필드가 있는 속성은 67개다. 그중 `symbolRenderingMode`와 `textLetterpress` 2개에는 불일치가 있다. 속성 15개의 GPUI 지원 건수는 0이다. 공통 속성 집계라 다른 입력의 호스트 비교가 포함될 수 있다. 비교 부재·그리기 불일치·값 미지원은 후속 처리가 다르다. 앱 사례의 판정은 변경하지 않았다.
