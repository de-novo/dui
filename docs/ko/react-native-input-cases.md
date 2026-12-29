[English](../en/react-native-input-cases.md) | [简体中文](../zh-CN/react-native-input-cases.md) | 한국어

# React Native 선언 입력부터 화면 결과까지 확인하는 사례

[UI 지도](react-native-ui.md) · [호스트 입력](react-native-host-inputs.md) · [뷰 설정](react-native-view-config.md) · [화면 검사](react-native-input-cases.md)

각 쌍에서 프로젝트, 플랫폼 빌드, 화면, 로컬 데이터를 고정한다. 변경마다 래퍼 출력, [선택한 호스트](react-native-views.md), [속성과 이벤트 경로](react-native-view-config.md), 네이티브 쓰기, 모델 필드, 독립 프레임을 따로 기록한다. 검증 제안이며 실제 결과는 `unverified`다.

<a id="rn140"></a>

## RN140 · 한 번의 편집과 공개 콜백 두 개

Android [`TextInput`](https://reactnative.dev/docs/textinput#onchangetext)에서 한 글자를 바꾸고 선택한 뒤 다음 편집을 거부한다. [호스트 타입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L392)에는 `onChangeText`가 있다. [기본 리스너](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L27)는 `onChange`를 받는다. [JS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L393)는 한 이벤트로 둘 다 부를 수 있다. 원본 이벤트와 대상으로 편집을 센다. 이전 문구, 선택, [명령에 넘긴 이벤트 수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L224), 최종 커서를 추적한다. 콜백에서 입력창을 제거했다면 후속 쓰기를 기대하기 전에 중단 조건을 확인한다.

<a id="rn141"></a>

## RN141 · iOS 입력창 안의 링크

[한 줄·여러 줄](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L560)에 편집 가능·읽기 전용을 교차한다. [공개 규칙](https://reactnative.dev/docs/textinput#datadetectortypes)은 여러 줄 읽기 전용에 적용한다. 고정 로컬 문구에 `none`, `link`, 두 값을 담은 배열, `all`을 비교한다. 외부 이동 없이 표시 범위, 접근성 동작, 선택을 기록한다. 개별 정적 속성 수는 [`dataDetectorTypes`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTMultilineTextInputNativeComponent.js#L30)가 더해져 `64`개에서 `65`개가 된다.

[주석](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L279)의 선택지는 `6`개다. [타입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L142)에는 `trackingNumber`, `flightNumber`, `lookupSuggestion`까지 `9`개다. [쓰기 단계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L234)는 여러 줄인지와 벡터가 바뀌었는지 본다. [변환](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputUtils.mm#L283)은 빈 마스크에서 시작해 이름 `8`개를 조합한다. 이 단계에서 `none`은 비트를 더하지 않아 같은 벡터의 `link`를 지우지 못한다. 감지 종류는 유지한 채 줄 모드만 바뀐 경우까지 실제 전달 벡터를 확인한다.
<a id="rn142"></a>

## RN142 · 이미지 자식과 로딩 표시

[공개 제외](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L324)와 [이후 뷰 펼치기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageViewNativeComponent.js#L30)를 따라 `children`을 추적한다. `RCTImageView`의 변경 `128`건에는 제외와 재도입이 모두 있다. 유효한 로컬 소스를 쓸 때 일반 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L183)·[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L185) 래퍼는 널이 아닌 자식을 거부한다. 같은 경계의 [배경 이미지와 형제 콘텐츠](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L112)에서 잘림, 겹침 순서와 읽는 이름을 비교한다.

진행률 레이블은 `onProgress`만 쓸 때와 `onLoad`도 쓸 때를 비교한다. [Android 등록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageViewNativeComponent.js#L68)은 있다. [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L238)는 시작·로딩·종료·오류 리스너에 `shouldNotifyLoadEvents`를 설정한다. [관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L262)에서 [리스너 생성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L131)까지 확인한다. 특히 캐시된 파일에서 진행 이벤트가 실제로 왔는지 기록한다. [iOS 부분 로딩](https://reactnative.dev/docs/image#onpartialload)은 분리한다.

<a id="rn143"></a>

## RN143 · 개별 이벤트 목록이 빈 가로 스크롤

[축과 콘텐츠 호스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1786)를 바꾼다. [Android 가로 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/AndroidHorizontalScrollViewNativeComponent.js#L18)은 개별 이벤트 목록이 비어 있다. [기본 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L174)에 드래그, 관성, 스크롤이 있다. 바로 멈추는 드래그와 빠르게 미는 동작을 비교한다. [관성 리스너](https://reactnative.dev/docs/scrollview#onmomentumscrollbegin)만 켰다가 뺀다. [`sendMomentumEvents`와 고정 헤더의 이벤트 간격](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1937), 실제 이동량, 헤더 위치와 마지막 표시 항목을 확인한다. 모든 드래그에서 관성 이벤트를 요구하지 않는다.

<a id="rn144"></a>

## RN144 · 문단과 중첩 글자

부모 문단, 안쪽의 누를 수 있는 글자 구간, 선택 가능한 문단을 비교한다. [기본 문단 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L32)에는 속성 `19`개와 [`onTextLayout`](https://reactnative.dev/docs/text#ontextlayout)이 있다. [가상 글자 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L62)은 속성 `3`개이며 별도 배치 이벤트가 없다. [대체 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L88)를 확인하고 글자를 키워 줄을 바꾼 뒤 복원한다. 보고 대상, 줄 치수, 누를 영역, 선택 범위를 남긴다. 스타일 구간이 여럿이어도 문단은 한 번 센다.
<a id="rn145"></a>

## RN145 · `on`이라는 상태

[Android `Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L241)는 최종 비활성 상태에서 `enabled`를, 값이 참과 정확히 일치하는지에서 `on`을 정한다. [명세](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/switch/specs/AndroidSwitchNativeComponent.js#L33)에는 `value`와 `onChange`도 있다. 이 둘 중 뒤의 것만 리스너다. 접근성 비활성 상태, 명시적 덮어쓰기, 변경 거부, 트랙 색상 변경을 넣어 [제어 스위치 절차](react-native-screen-cases.md)를 반복한다. 실제로 선택된 조작부와 교정 명령을 확인하고 화면 전환을 기록한다.

<a id="rn146"></a>

## RN146 · 진행률과 무시되는 입력

확정형 가로 진행 표시기에 `0`, `0.5009`, `1`을 넣는다. [Android는 배율을 적용하고 소수부를 버려](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L42) [`1000`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L82) 기준 `0,500,1000`을 요청한다. `animating`을 껐다 켜며 실제 트랙 길이, 접근성 값, 배치를 확인한다. [`styleAttr`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ReactProgressBarViewManager.kt#L54)는 스타일을 선택한다. [`typeAttr`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ReactProgressBarViewManager.kt#L83)의 설정 함수는 여기서 아무 일도 하지 않는다. 생성 속성만으로 새 스타일을 인정할 수 없다. 초기 속성으로 복원하고 새로 마운트한 결과와 대조해 예상 밖 차이를 남긴다.
