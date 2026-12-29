[English](../en/ios-controls.md) | [简体中文](../zh-CN/ios-controls.md) | 한국어

# iOS 컨트롤과 외형 공백

[iOS UI](ios-ui.md) · [스타일 입력](ios-inputs.md) · [호스트 한계](ios-host.md) · [컨트롤 검증 122건](ios-control-inputs.md)

**스타일 기록이 없어도 스위치가 바뀔 수 있다.** [`SwiftUI.Toggle`과 `UIKit.UISwitch`](../evidence/ios/catalog/controls.tsv)는 공통 `switch` 종류에 연결된다. [인자 표](../evidence/ios/catalog/arguments.tsv)에서 `isOn`은 `checked`, 거짓인 `isEnabled`는 `disabled`, `isHighlighted`는 `pressed`를 제공한다. SwiftUI `toggleStyle`이 `button`이면 종류가 `toggle-button`으로 바뀐다. 스타일 선택·유효 상태·이벤트·화면 변화를 구분한다.

Apple에는 [`UISwitch.isOn`](https://developer.apple.com/documentation/uikit/uiswitch/ison)과 [`UIControl.isEnabled`](https://developer.apple.com/documentation/uikit/uicontrol/isenabled)가 문서화돼 있다. 이 표에는 같은 이름의 스타일 키가 없다. 첫 동작에서 사용자 탭과 직접 값 대입을 대조한다. 손잡이 위치와 별도로 콜백 횟수를 확인한다.

## 선언한 바인딩을 한 번만 집계하기

| 바인딩 | 이름 | 서로 다른 초기 종류 | 확인 사항 |
| --- | --- | --- | --- |
| SwiftUI | 54 | 38 | 5개가 `like`를 통해 `SwiftUI.Button`을 상속한다. 개별 인자와 소유자를 유지한다. [`SwiftUI.Sheet`](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/input/content.v1.json#L911)는 `sheet`에서 만든 표의 이름이다. |
| UIKit | 68 | 55 | 여러 컨트롤러가 같은 종류를 쓴다. 컨트롤러마다 동작과 선택된 내용을 대조한다. |
| 합집합 | 122 | 67 | 공통 종류는 26개다. [짧은 이름](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/names.rs#L63-L109)·스타일·상태·변형으로 선언 수를 늘리지 않는다. |

원본 인자 규칙 72개는 공통 키(`*`) 24개와 클래스 항목 48개다. [처리 코드](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/bindings.rs#L122-L189)는 종류를 먼저 결정하고 일반 값과 재정의를 차례로 적용한다. 클래스 규칙을 공통 규칙보다 먼저 확인한다. `SwiftUI.Slider.label`처럼 명시한 null 규칙은 여기서 값을 읽고 기록하지 않는다. 생략·알 수 없는 값·명시한 값을 나눠 접근성 출력까지 검사한다.

<a id="panels"></a>

## 측정값이 있는 패널은 무엇인가?

[기존 인벤토리](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/docs/en/platform-inventory.md#L1425-L1436)는 12종을 한데 묶었다. [재대조](../evidence/ios/catalog/panels.tsv)하면 7종이 [`uikit`](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/controls/uikit.v1.json)에 있고 [iPhone 17 시뮬레이터, iOS 26.5, 영어](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/controls/measured/ios-panels.v1.json)의 사례 키 15개와 연결된다. 해당 외형의 한계는 `open` 항목 22개로 남아 있다. 나머지 5종은 초기 규칙이 없다.

| 초기 외형 규칙 | 바인딩 | 독립 검증 항목 |
| --- | --- | --- |
| `uikit` | 113 | `color-picker`, `font-picker`, `dictionary-panel`은 저장 색·설치 글꼴·사전을 분리한다. `file-picker`, `share-sheet`, `document-launch-screen`은 파일 및 앱 목록을 통제한다. `text-format-panel`은 소재와 그림자를 따로 비교한다. |
| `cupertino` | 3 | 상속한 `menu-button`, `swipe-actions`, `text-magnifier`는 iOS 원본이 필요하다. 공통 표만으로 SDK 동작 일치를 입증할 수 없다. |
| 없음 | 6 | `image-placeholder`는 실제 로드 단계가 필요하다. `photo-picker`와 `video-editor`에는 안전한 미디어 예제를 쓴다. `print-dialog`는 두 컨트롤러의 취소까지 비교한다. `tooltip`은 포인터 체류·이탈을 기록한다. [호스트 한계](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/input/content.v1.json#L1406-L1414)를 명시한다. |

## 두 규칙이 같은 입력을 가리킬 때

[콘텐츠 섹션](../evidence/ios/catalog/owners.tsv)의 형식 항목 287개에는 서로 다른 이름이 238개다. 이 중 컨트롤 바인딩에도 있는 이름은 92개다. 컨트롤 누락 여부를 판단하기 전에 원래 소유자·클래스 인자·자식을 확인한다.

[입력 패턴 834개](../evidence/ios/catalog/content.tsv)를 우선순위대로 읽는다. [파일명 순서](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/adapters/native-map/content.mts#L6-L14)로 각 파일의 [규칙을 앞에 추가한다](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/mod.rs#L99-L117). 만들어진 목록에서 [첫 일치](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/scripts/platforms/content-verdicts.mjs#L130-L205)가 해당 조회 결과다. 전체 판단에는 바인딩·검증 근거·모션 정보도 영향을 준다. 서로 다른 문자열은 825개이고 반복 9쌍 중 7쌍의 분류가 다르다. 대조 대상으로 둔다.

예를 들어 `SwiftUI.View.presentationSizing(_:)`는 패턴 114와 220에 걸린다. 먼저 나오는 분류는 `not-visual`, 뒤는 `needs-control`이다. 크기를 바꾸고 표시 경계·안전 영역·스크롤 범위·접근성 닫기를 대조한다. `SwiftUI.CustomPresentationDetent.height(in:)`는 120과 219에 걸린다. 제안된 최대 높이에서 콜백 결과를 기록한 뒤 위치를 비교한다.

[중첩](../evidence/ios/catalog/overlap.tsv) 재현 시 각 키에서 `iOS/`만 뺀다. `*`가 임의의 문자열과 일치하도록 나머지 전체를 대조한다. 1,566개가 한 번 이상, 432개가 여러 번 일치한다. 경쟁하는 입력을 찾는 수치다. 앱 지원 여부는 미검증이다.
