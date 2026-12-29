[English](../en/react-native-ios-writes.md) | [简体中文](../zh-CN/react-native-ios-writes.md) | 한국어

# iOS Fabric 뷰가 읽는 값

[UI 지도](react-native-ui.md) · [iOS 갱신](react-native-ios-writes.md) · [재사용](react-native-ios-reuse.md) · [사례](react-native-ios-cases.md)

입력 문자열이 그대로여도 [글자 크기 범주 콜백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L153)이 텍스트 속성을 다시 계산한다. 이미지 로드 이벤트 뒤에도 [흐림 처리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175)가 나중에 이미지를 바꿀 수 있다. 호스트 객체와 상태, 표시 프레임을 시점별로 기록한다.

[RN `0.89.1`](react-native-entry.md) `83347d9dad0e9049beaa0ed77826832534af0bc2`와 [dui](https://github.com/de-novo/dui/tree/b859a603d519e9bee426ab182a18c55468558feb/docs) `b859a603d519e9bee426ab182a18c55468558feb`의 소스 대조다. 용어는 [렌더링 과정](https://reactnative.dev/architecture/render-pipeline)을 따른다. 앱, iOS 빌드, 생성기, UIKit 호스트나 캡처를 실행하지 않았다. [도구 한계](react-native-host.md)와 [첫 화면 조건](react-native-screen.md)도 적용한다.

## 먼저 뷰를 찾는다

- [네이티브 이름](../evidence/react-native/0.89.1/native/bindings.tsv), [등록 위치 21건](../evidence/react-native/0.89.1/native/ios.tsv), [뷰 메서드](../evidence/react-native/0.89.1/ios/views.tsv)를 연결한다. 플러그인 15행과 팩터리 3행에서 [단락](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L99)은 양쪽에 같은 구현으로 나온다. [선택 가능 단락](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L51)은 이를 상속한다. 고유 클래스는 17개이며 공통 `UIView` 카테고리는 따로 추적한다.

- `LayoutConformance`는 디스크립터로, [`RawText`와 `Text`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L123)는 보조 등록으로 둔다. 별도 뷰 없이도 배치 변화나 인라인 구간이 생긴다. 루트, 디버깅 오버레이, 미구현 뷰, 원시 텍스트에는 모바일 래퍼를 선택하지 않았다. [대체 라벨](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/UnimplementedView/RCTUnimplementedViewComponentView.mm#L62)을 빠진 구성 요소의 재현으로 간주할 수 없다.

- 해당 구현의 [메서드 330건](../evidence/react-native/0.89.1/ios/methods.tsv)은 TV 전용을 제외한 인스턴스 메서드 307건과 클래스 메서드 23건이며 셀렉터는 고유 200개다. `core`는 셀렉터 첫 이름 23개에 해당하는 100곳이다. 가장 가까운 구현부터 찾는다. [카테고리 기본 동작](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/UIView+ComponentViewProtocol.mm#L63), 명령, 마운트, 클리핑, 환경 특성과 표시 콘텐츠 접근이 포함된다. `superCall`은 같은 첫 셀렉터 이름으로 상위 구현을 명시적으로 호출한 위치다. 본문에서 순서와 조건을 확인한다. `-`는 이 범위에서 행이나 호출을 찾지 못했다는 뜻이다.

## 갱신 순서 읽기

1. [생성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L56)은 객체를 얻는다. [삽입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L74)은 속성, 이벤트 발신기, 상태, 배치를 순서대로 전달하고 전체를 확정한 뒤 부모에 붙인다. 삽입 시 이전 입력 인수는 비어 있다. 재사용 객체는 [저장해 둔 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L352)과 비교할 수 있다.

2. [갱신](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L112)은 네 입력을 따로 비교한다. 변경 마스크가 비어 있지 않으면 확정한다. 위치 이동, 오래된 상태와 속성 변경은 원인이 다르다. [직접 갱신](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L285)은 별도로 속성을 복제하고 애니메이션 소유권을 조정해 [레이어 값을 쓴다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L317). 표시 프레임은 이후에 확인한다.

3. [분리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L94)는 부모에서 자식을 떼고 [삭제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L62)는 등록부로 돌려보낸다. 다른 항목의 상태가 남았다고 보기 전에 객체 식별자와 [재사용 조건](react-native-ios-reuse.md)을 대조한다.

## 조회 재현

[참조 위치](../evidence/react-native/0.89.1/ios/reads.tsv)는 등록된 구현 파일과 그 안의 보조 함수에서 속성 변수, 저장 포인터, 인라인 캐스트를 통해 멤버를 명시적으로 접근한 곳이다. 표현식마다 한 번씩 시작 열과 함께 남긴다. [스크롤 매핑](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L365)은 호출부에서 한 번 센다. 주석, 문자열, 매크로 정의, 포인터 자체를 얻는 호출, TV 전용 초점 참조 세 곳을 제외한다. 다른 컴파일 조건은 보존한다. 임의 별칭, 외부 보조 함수 내부, 생성 코드와 UIKit 암묵적 읽기는 범위 밖이다. `newTextInputProps`라는 변수도 [저장 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L159)을 가리킬 수 있다.

- 멤버 표현식 427개, 매크로 호출 20개, 직접 메서드 호출 19개로 466곳이다. [멤버](../evidence/react-native/0.89.1/ios/members.tsv)에서 클래스·경로 171쌍, 이름 165개로 묶인다. `horizontal`과 `centerContent`는 매크로와 명시적 참조가 모두 있다. 양쪽을 본다. 메서드 일곱 쌍에는 속성 키를 붙이지 않는다.

- [선택한 호스트 설정](../evidence/react-native/0.89.1/inputs/config.tsv) 18개마다 [배치](../evidence/react-native/0.89.1/inputs/placements.tsv), [공통·자체 키](../evidence/react-native/0.89.1/inputs/static.tsv), [템플릿 키](../evidence/react-native/0.89.1/inputs/codegen.tsv), 리스너 이름과 자체·부모 참조의 합집합을 만든다. 첫 멤버를 쓰되 `traits`는 설정을 나타내는 끝 이름을 쓴다. 별칭을 추정하지 않는다. 스타일 객체 안의 키는 최상위 선언과 일치하지 않을 수 있다.

- [경로](../evidence/react-native/0.89.1/ios/paths.tsv)에서 `host` + `key`로 찾고 `local`과 `parent`를 따라 멤버 표에서 참조 ID로 간다. 4,940행에는 중복을 포함해 선언 위치 1,832건, 속성 이름 3,778건, 리스너 이름 967건이 있다. 열린 입력 형태 두 개의 620행에는 닫힌 선언 목록이 없다. [입력 설정](react-native-view-config.md)을 직접 따른다.

| 이름 대조 | 행 | 해석 |
| --- | --- | --- |
| `local` | 182 | 자체 클래스 후보다. 대입, 조건, 수신 객체를 확인한다. |
| `parent` | 741 | 상속한 단락 동작과 공통 뷰 스타일이 포함된다. 상위 구현 호출을 확인한다. |
| `both` | 3 | `RCTText.accessible`, `InputAccessory.backgroundColor`, `VirtualView.nativeId`다. 어떤 하위 뷰나 보조 함수가 쓰는지 확인한다. |
| `no-name` | 3,265 | 효과가 없다고 판단하기 전에 이름 변경, C++ 그룹, 상태, 배치, 명령, 이벤트를 확인한다. |
| `no-class` | 749 | `LayoutConformance`, `RCTVirtualText`, `VirtualViewExperimental`이다. 앞의 둘은 디스크립터 근거가 있다. 마지막은 이 표에서 미해결이다. |

이름 불일치 하나가 바로 중요하다. 한 줄 입력의 `autoCapitalize`는 C++에서 [`traits.autocapitalizationType`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/textinput/platform/ios/react/renderer/components/iostextinput/propsConversions.h#L27)으로 이어지고 [UIKit 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L215)에 연결된다. 표에 두 이름을 보존하고 변환을 추적 기록에 붙인다. 선택한 빌드에서 확인한다.

속성 이름과 멤버가 모두 맞는 행은 632개다. 조회를 돕는 수치다. 독립 근거가 생길 때까지 `observed`는 `unverified`다. Android [설정 함수 후보](react-native-android-writes.md)는 분모가 다르다.
