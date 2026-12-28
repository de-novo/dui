[English](../en/react-native-window-cases.md) | [简体中文](../zh-CN/react-native-window-cases.md) | 한국어

# React Native 창·키보드·스크롤 시나리오

[컴포넌트 경로](react-native-views.md#cases) · [키보드](#keyboard) · [여백](#inset) · [상태 표시줄](#bar) · [스크롤](#scroll)

창, 뷰포트, 부모, 화면의 좌표계를 구분한다. 아래 계산은 규칙을 따로 보기 위해 정렬된 좌표계의 가상 입력을 쓴다. 적용 전 실제 변환, 단위, 키보드 모드, 방향, 창 식별자를 기록한다. 실기기 결과와 뷰어 간 일치는 `unverified`다.

<a id="keyboard"></a>

## RN35 · 마지막 입력란이 보이도록 하기

[`KeyboardAvoidingView`](https://reactnative.dev/docs/keyboardavoidingview)의 마지막 입력란에 포커스를 둔다. `y=80`, 높이 `520`, 하단 보정 `0`에서 시작한다. `screenY=470`, `keyboardVerticalOffset=20`이면 [계산에 쓰는 키보드 경계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L107)는 `450`이다. 겹침은 `150`이다. 나머지를 고정하고 [`behavior`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L244)만 바꾼다.

| 분기 | 예상 스타일 변화 | 독립 검사 |
| --- | --- | --- |
| `height` | 초기 높이에서 겹침을 빼면 `370`이고 `flex=0`이다. | 새 높이가 `370`이면 이전 하단 값이 계산에 들어간다. `150 + 80 + 370 − 450 = 150`이다. 반복 시 밀리는지 본다. |
| `position` | 안쪽 뷰에 `bottom=150`이 들어간다. | 바깥 프레임, 안쪽 시작점, `contentContainerStyle`을 비교한다. |
| `padding` | 컨테이너에 `paddingBottom=150`을 준다. | 마지막 자식, 스크롤 범위, 닫은 뒤 기존 여백을 확인한다. |
| 생략 | 기본 뷰 분기는 받은 스타일을 유지한다. | 시스템이 창 크기를 바꾸는지 별도로 비교한다. |

경계와 양옆 한 단위를 확인한다. 프레임 정보가 없거나 `screenY=0`이고 [iOS 교차 페이드 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L92)을 만족하면 보정은 영이다. 열린 상태에서 `enabled`를 바꾸고 저장된 하단 값과 실제 적용값을 함께 기록한다. 닫았다가 다시 포커스한다. [iOS의 사전 이벤트와 Android의 사후 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L207), 선택 범위, 첫 안정 프레임을 비교한다.

<a id="inset"></a>

## RN36 · 입력 보조 뷰 연결과 회전

- 자식이 없으면 iOS의 [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L55)는 `null`을 반환한다. 버튼을 넣고 `nativeID`와 같은 `inputAccessoryViewID`를 한 입력란에 지정한다. 일치하는 대상이 없거나 중복될 때를 비교한다. [창에 연결될 때](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/InputAccessory/RCTInputAccessoryComponentView.mm#L66) 일치하는 입력란을 찾는다. ID가 없으면 보조 뷰 내부를 검색하고 최초 응답자 지위를 요청한다. 분리 후 다시 확인한다. Android는 경고 후 `null`을 반환한다.
- 입력란에 포커스를 둔 채 회전한다. 절대 위치 컨테이너와 창 너비를 받는 내부 [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L61)를 본다. [iOS 갱신](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/SafeAreaView/RCTSafeAreaViewComponentView.mm#L44)은 네 변의 변화량 절댓값이 모두 `1 / scale + 0.01` 미만이면 생략한다. 배율 `2`에서 나머지를 고정하고 한쪽만 `0.50`과 `0.52`만큼 바꿔 본다. 갱신한 [안쪽 여백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/safeareaview/SafeAreaViewComponentDescriptor.h#L25)을 레이아웃까지 추적한다. Android에서는 단독 `SafeAreaView`로 반복해 [일반 뷰 분기](react-native-views.md)를 확인한다.


<a id="bar"></a>

## RN37 · 두 화면이 공유하는 상태 표시줄

[`StatusBar`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L469)의 반환값은 `null`이다. 창에 미치는 효과의 소유자, 수명, 우선순위와 환경을 추적한다. 컴포넌트 자리에 빈 레이아웃 상자를 추가하지 않는다.

| 단계 | [스택 병합](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L147) 뒤 요청 예측 | 독립 확인 |
| --- | --- | --- |
| 밝은 모드에서 A를 `barStyle=auto`로 연다. | `dark-content`, 기본 `hidden=false`다. | 대비와 여백을 따로 남긴다. |
| B는 `hidden=true`만 지정해 연다. | A가 스타일을 제공하고 B가 숨김을 요청한다. | 네이티브 창 선택과 표시 여부를 확인한다. |
| 어두운 모드로 바꾼다. | 숨김 상태에서 [외관 변경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L383)이 `light-content`를 선택할 수 있다. | 픽셀을 판정하기 전에 병합 요청과 네이티브 호출을 비교한다. |
| B의 스타일 변경, B 제거, A 제거를 각각 다른 차례에 한다. | A의 자동 값이 복원된다. 마지막으로 [기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L249)과 이전 명령형 변경을 대조한다. | 한 차례에 반복해 [요청 합침](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L426)을 확인한다. |

iOS에서는 [컨트롤러 기반 설정과 SDK 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L95)을 [스타일 호출](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L235)과 함께 본다. Android에서는 액티비티, 추가 창과 [무시되는 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/statusbar/StatusBarModule.kt#L84)을 비교한다. OS 판본, 창 소유자, 모달 상태와 시스템 제약을 기록한다.

<a id="scroll"></a>

## RN38 · 새로고침, 이동, 확대

1. 높이가 제한된 [`ScrollView`](https://reactnative.dev/docs/scrollview)에 긴 내용을 넣는다. 새로고침을 연결하기 전에 [세로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/scrollview/VScrollViewNativeComponents.js#L20)와 [가로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/scrollview/HScrollViewNativeComponents.js#L22)의 콘텐츠 호스트, 여백, 잘림, 이동량을 비교한다. Android에서는 [기본 행 스타일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L2022)과 열로 재정의한 경우의 [마운트 선택](react-native-views.md#names)을 확인한다.
2. `refreshing=false`에서 아래로 당긴다. iOS는 [컨트롤을 안에 두고](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1973) Android는 [바깥 컨트롤을 복제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1989)하며 스타일을 나눈다. 이때 중첩 스크롤의 기본값은 `true`다. 갱신을 수락, 지연, 거절한다. 부모의 응답마다 [`setNativeRefreshing`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/RefreshControl/RefreshControl.js#L125), 회전 표시, 스크롤 위치와 안정된 내용을 비교한다.
3. [`scrollTo`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1046)에 `y=120`만 준다. JS 명령은 `x=0`에 애니메이션을 켠다. `animated=false`와 짧은 콘텐츠로 반복한다. 참조가 분리되면 전달이 중단될 수 있다. 요청한 위치와 실제 제한된 이동량을 함께 남긴다.
4. iOS에서 [`scrollResponderZoomTo`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1152)에 `animated=false`를 담은 새 가변 사각형을 준다. 함수가 이 필드를 저장하고 지운다. [명령 전달부](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1166)는 별도 인수를 검사한다. 그 인수를 생략하면 보내는 값은 `true`다. 폐기 예정 인수를 `false`로 준 경우, 명령 내용, 실제 확대 시간축을 대조한다. Android 조건은 이 경로를 거부한다.
