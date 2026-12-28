[English](../en/react-native-event-cases.md) | [简体中文](../zh-CN/react-native-event-cases.md) | 한국어

# React Native 이벤트와 상태 시나리오

[필드 경로](react-native-events.md#join) · [조건](react-native-value-cases.md) · [근거 규칙](react-native-ui.md#layers)

각 제안 사례에서 플랫폼, 빌드, 인스턴스와 마운트 세대, 입력 순서, 콜백 데이터, 부모 결정, 뒤따른 호스트 값, 의미, 영역과 이미지를 남긴다. 콜백 요청만으로 변경 반영을 확정할 수 없다. 빠진 단계는 `unverified`다. 아래는 모두 `0.89.1` 소스에 근거한 예상이다.

<a id="switch"></a>

## RN17 · 스위치 전환, 수락, 거부와 복원

1. `value=false`에서 한 번 전환한다. [변경 처리기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L203)는 `onChange`에 이벤트(`NP0377`, `NE091`), 이어서 `onValueChange`에 불리언(`NP0378`)을 넘긴 후 네이티브가 보고한 값을 저장한다. 처리기의 프라미스를 기다리지 않는다. 호출 순서와 완료 순서를 별도로 적는다.
2. 부모가 `true`를 수락하거나 `false`를 유지한다. 어긋난 경우 [레이아웃 효과](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L211)는 쓸 수 있는 참조가 있어야 보정을 요청한다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L128)는 보정하는 동안 리스너를 뗀다. [iOS 처리기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L106)는 발신 값과 속성이 같거나 발신기가 없으면 반환한다. 손잡이의 중간 위치, 최종 트랙 색, 읽기 안내와 반복 콜백을 확인한다. 부모 응답 전에 다시 마운트하는 경우를 따로 시험한다.
3. `disabled`를 생략하고 `accessibilityState.disabled=true`로 둔다. [Android 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L231)는 결합한 값으로 `enabled`를 계산한다. [iOS 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L264)는 결합한 의미 정보와 함께 원래 `disabled`를 넘긴다. 각 OS에서 접근성 활성화와 실제 터치 활성화를 비교한다. `disabled=false`를 명시해 반복한다.

<a id="edit"></a>

## RN18 · 편집, 선택과 늦은 응답

- `ABCD`에서 `start=1`만 지정한다. [정규화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L266)는 끝에도 `1`을 쓴다. `1`부터 `3`까지의 선택과 선택 범위를 바꾸는 편집을 비교한다. [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L393)는 `onChange` 다음에 `onChangeText`를 호출한다. 네이티브 텍스트와 이벤트 번호를 저장하기 전에 참조를 다시 확인한다. 처리기 안에서 마운트를 해제해 반복한다. `onSelectionChange`는 별도로 추적한다.
- 편집을 수락한 뒤 이전 문자열을 유지해 반복한다. [동기화 단계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L201)는 네이티브 값과 공급 값을 비교한 뒤 `setTextAndSelection`을 요청한다. 명령의 이벤트 번호와 선택 양 끝은 그 뒤의 텍스트 이벤트와 구분한다.

| 네이티브 번호 `7` | [iOS 명령](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L649) | Android [텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L780)와 [선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L509) 번호 검사 |
| --- | --- | --- |
| 6 | 반환 | 거부 |
| 7 | 계속 | 통과 |
| 8 | 반환 | 통과 |

앞선 번호는 조건식 경계만 확인한다. 통과해도 화면 갱신까지 보장하지 않는다. [Android 명령 처리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L173), 범위 유효성, 포커스, 조합 중 여부, 선택과 최종 표시 문자열을 확인한다. 일반 문자열과 조합 입력을 비교하고 인덱스에서 사용자가 보는 글자 수를 추론하지 않는다.

<a id="layout"></a>

## RN19 · 레이블 너비와 글자 크기 변경

1. 고정된 부모 안에서 너비를 `200`에서 `160`으로 바꾼 뒤 되돌린다. 글자 배율을 높여 반복한다. `NP0075`의 [`nativeEvent.layout`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L73)을 `NE253`과 `NE251`로 읽는다. 부모 기준 위치와 크기를 마운트된 영역과 비교한다. 스크롤이나 변환이 있으면 화면 캡처와 비교하기 전에 좌표 변환이 더 필요하다.
2. 같은 영역을 반복하고 전달 전에 두 번 변경한다. [발신기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L81)는 중복을 억제하고 대기 중인 작업에 최신 영역을 사용할 수 있다. [JS 전달 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/uimanager/UIManagerBinding.cpp#L124)는 널 데이터를 버리고 이벤트 대상과 정의된 인스턴스 핸들이 있으면 `target`을 더할 수 있다. [공개 예시](https://reactnative.dev/docs/layoutevent), 선언 구조와 실제 데이터를 따로 비교한다.
3. `NP0407`의 [줄 구조](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L64)(`NE256` → `NE252` → `NE251`), 줄 수, 텍스트, 기준선 위아래 높이, 잘림과 최종 글리프를 비교한다. 바깥 영역이 같아도 줄별 측정값을 보존한다. 폰트나 네이티브 관찰이 없으면 비교를 보류한다.

<a id="range"></a>

## RN20 · 범위 읽기와 접근성 동작 호출

1. 상태는 `NE132`, [범위](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewAccessibility.js#L198)는 `NE133`을 쓴다. 최솟값 `20`, 현재값 `40`, 최댓값 `100`에서 시작한다. [View](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L99)는 각 ARIA 값이 널 계열이 아니면 중첩 멤버보다 먼저 선택한다. `aria-valuenow=0`, `mixed` 위의 `aria-checked=false`와 제거를 시험한다. 뒤의 범위 검사가 실패해도 이 단계의 영과 거짓은 유지해야 한다.
2. 텍스트 없는 처음 범위에서 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L569)는 백분율 포매터에 `40 / (100 − 20) = 0.5`를 넘긴다. 상대 위치 `(40 − 20) / (100 − 20) = 0.25`는 별도 비교값이다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ReactAccessibilityDelegate.kt#L144)는 정수로 읽고 폭이 양수이며 현재값이 양 끝을 포함하는 범위 안에 있어야 범위 정보를 설정한다. 양 끝, 한 칸 밖, 한쪽 누락, 폭 영, 소수, 명시한 설명문을 시험한다. 네이티브 접근성 객체와 실제 낭독을 따로 기록한다. iOS에서 폭이 영인 경우는 미해결로 둔다.
3. 동작 이름과 현지화된 레이블(`NE130`)을 제공한다. [발신한 이름](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L14)을 `NE131`과 비교한다. 선택 필드 `value`를 모든 발신자에게 요구할 수 없다. [`aria-hidden`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L84)으로 그룹을 숨겼다가 복원하고 화면 불투명도와 별도로 하위 탐색, 포커스, 활성화를 확인한다.

<a id="window"></a>

## RN21 · 스크롤해서 행 하나 보이기

뷰포트 높이 `400`, 행 길이 `100`, 보이는 길이 `50`으로 고정한다. 임계값 `50`에서 [항목 기준 비율](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L342)은 `50%`에 도달하고 뷰포트 기준 비율은 `12.5%`다. 보이는 길이 `49`, `50`, `51`을 비교한다. 완전히 보이는 분기를 먼저 검사한다. [내림한 경계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L145), 겹침 없음, 셀 측정값 누락을 별도로 확인한다.

[기본 객체](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L92)와 전달한 빈 객체를 비교한다. [임계값 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L120)는 정확히 한 방식을 요구한다. `waitForInteraction`과 `minimumViewTime`(`NE005`)을 설정한다. 상호작용 전후를 시험하고 [타이머](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L247)가 끝나기 전에 밖으로 스크롤한다. `NE028`의 [현재 키와 변경된 키](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/ViewabilityHelper.js#L304)를 `NE001`과 대조한다. 창을 떠난 이전 키, 중복 키와 잘린 행은 픽셀의 실제 가시성과 분리한다.

<a id="pointer"></a>

## RN22 · 스크롤한 자식 위에서 두 접점 이동

`NP0248`을 `NE259`, `NE258`, `NE257`로 따라간다. [포인터 데이터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/PointerEvent.cpp#L14)는 페이지 좌표에 클라이언트 좌표를 쓰고 오프셋과 화면 위치는 따로 공급한다. 한 접점을 유지하고 다른 접점을 움직인 뒤 부모를 스크롤하고 취소한다. 포인터 식별자, 주 접점 여부, 압력, 맞은 대상, 좌표 원점과 취소를 순서대로 기록한다.

`NP0276`은 응답 이벤트 외곽(`NE248`, `NE241`)과 `NE260`을 나눈다. [터치 발신기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/TouchEventEmitter.cpp#L27)는 [선언 구조](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L242)에 없는 `targetTouches`도 채우고 변경 접점이 있으면 하나의 값을 바깥에 옮긴다. 모든 접점 집합을 식별자로 비교한다. 첫 변경 접점이 주 포인터라거나 터치가 [누름 완료](react-native-value-cases.md#press)를 보장한다고 가정하지 않는다.
