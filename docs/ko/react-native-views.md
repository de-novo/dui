[English](../en/react-native-views.md) | [简体中文](../zh-CN/react-native-views.md) | 한국어

# React Native 컴포넌트와 모바일 뷰

[UI 지도](react-native-ui.md) · [컴포넌트 찾기](#cases) · [근거](#ledger) · [명칭](#names) · [한계](#limits)

[`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L30)부터 보자. Android는 [관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/shell/MainReactPackage.kt#L151)와 [디스크립터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/jni/react/newarchdefaults/CoreComponentsRegistry.cpp#L66)를 등록한다. 공개 래퍼가 Android에서 선택하는 대상은 `View`다. 등록 목록만 보고 안전 영역 여백을 넣으면 화면을 잘못 그린다. 선택된 분기를 따라간 뒤 실제 마운트 결과를 독립적으로 비교한다.

<a id="cases"></a>

## 진입점별 화면 변화 찾기

[진입점](react-native-props.md#inputs) 32개에 iOS와 Android 행이 각각 있다. 반환값이 비거나 시스템에 효과를 내거나 호출자가 자식을 정하는 경우도 포함한다. 사례에서 출발해 [두 분기](../evidence/react-native/0.89.1/native/branches.tsv)를 확인한다. 사례 수로 지원율을 계산할 수 없다.

| 사례 | 진입점 |
| --- | --- |
| [RN01](react-native-entry.md#button) | `Button` |
| [RN03](react-native-prop-cases.md#progress) | `ProgressBarAndroid` |
| [RN04](react-native-prop-cases.md#presence) | `FlatList` |
| [RN11](react-native-value-cases.md#modal) | `Modal` |
| [RN12](react-native-value-cases.md#press) | `Pressable` |
| [RN16](react-native-value-cases.md#spin) | `ActivityIndicator` |
| [RN17](react-native-event-cases.md#switch) | `Switch` |
| [RN18](react-native-event-cases.md#edit) | `TextInput` |
| [RN21](react-native-event-cases.md#window) | `VirtualizedList` |
| [RN31](react-native-view-cases.md#view) | `unstable_NativeView`, `View` |
| [RN32](react-native-view-cases.md#text) | `unstable_NativeText`, `Text` |
| [RN33](react-native-view-cases.md#touch) | `TouchableHighlight`, `TouchableNativeFeedback`, `TouchableOpacity`, `TouchableWithoutFeedback` |
| [RN34](react-native-view-cases.md#drawer) | `DrawerLayoutAndroid` |
| [RN35](react-native-window-cases.md#keyboard) | `KeyboardAvoidingView` |
| [RN36](react-native-window-cases.md#inset) | `InputAccessoryView`, `SafeAreaView` |
| [RN37](react-native-window-cases.md#bar) | `StatusBar` |
| [RN38](react-native-window-cases.md#scroll) | `RefreshControl`, `ScrollView` |
| [RN39](react-native-collection-cases.md#section) | `SectionList`, `VirtualizedSectionList` |
| [RN40](react-native-collection-cases.md#rules) | `experimental_LayoutConformance` |
| [RN41](react-native-collection-cases.md#virtual) | `unstable_VirtualView` |
| [RN42](react-native-collection-cases.md#collection) | `unstable_VirtualColumn`, `unstable_VirtualRow` |
| [RN43](react-native-collection-cases.md#image) | `Image`, `ImageBackground` |

<a id="ledger"></a>

## 근거를 읽는 순서

`0.89.1`의 [고정 패키지와 판본](react-native-entry.md#inputs)을 사용한다. 위치는 같은 `rn/`, `lists/` 루트를 쓴다. TSV 셀 안에서 `|`는 후보나 위치를 구분한다. `-`는 해당 열의 검색 범위에서 찾지 못했다는 뜻이다.

| 근거 | 단위 | 읽는 법 |
| --- | --- | --- |
| [분기](../evidence/react-native/0.89.1/native/branches.tsv) | 64 | `entry`와 `platform`으로 첫 파일을 찾는다. `bindings`는 조건별 주요 호스트 후보다. 선택 장식, 진단용 오버레이, 항목 내용과 임의 자식은 제외한다. `descriptors`는 같은 위치끼리 대응한다. |
| [구성](../evidence/react-native/0.89.1/native/positions.tsv) | 123 | 진입 파일 35개와 관련 파일 11개를 읽었다. 여는 태그 113개, 복제 7개, 컬렉션 팩토리 2개, 애니메이션 팩토리 1개다. 명시한 속성과 펼침 위치 68개를 순서대로 본다. 각 `...`는 호출 지점에서 풀어야 한다. |
| [이름이 있는 연결](../evidence/react-native/0.89.1/native/bindings.tsv) | 28 | 코드 생성 선언 15개, 레지스트리 호출 10개, 직접 클래스 선언 3개다. 양쪽 분기에 이름 10개, iOS에만 8개, Android에만 7개가 보이며 3개는 주요 경로 밖이다. |
| [iOS](../evidence/react-native/0.89.1/native/ios.tsv) | 21 | 오픈 소스 플러그인 15개, 팩토리 등록 3개, 레이아웃 디스크립터 1개와 추가 텍스트 디스크립터 2개다. `Paragraph`는 두 단계에 나온다. |
| [Android 디스크립터](../evidence/react-native/0.89.1/native/core.tsv) · [관리자](../evidence/react-native/0.89.1/native/android.tsv) | 20 · 18 | 기본 JNI 공급자와 기본 패키지의 관리자 선택은 키가 다르다. 즉시 등록과 지연 등록의 관리자 이름 16개를 대조한다. 스크롤과 텍스트의 플래그 분기를 각각 보존한다. |
| [명령](../evidence/react-native/0.89.1/native/commands.tsv) | 27 | 목록 12개에 이름 18개, 수신 참조를 포함한 매개변수 위치 56개가 있다. 파일과 시그니처로 연결한다. 명령 이름이 같아도 입력 또는 새로고침 대상이 다를 수 있다. |


<a id="names"></a>

## 이름이 바뀌는 지점

1. [구문 입력](react-native-entry.md#inputs) 두 개의 `.js` 파일 653개에서 `codegenNativeComponent`, `NativeComponentRegistry.get`, `createReactNativeComponentClass`, `requireNativeComponent`, `codegenNativeCommands`로 쓴 직접 호출을 찾는다. 호출 42개 중 12개가 명령 목록이며 2개는 [컴포넌트 생성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/codegenNativeComponent.js#L73)과 [클래스 생성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/requireNativeComponent.js#L32)에서 동적 이름을 전달한다. 나머지 리터럴 이름을 기록한다. 별칭, 프로젝트 의존성, 주입 등록은 별도로 찾아야 한다.
2. `declared`와 `viewConfigName`을 비교한다. [`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/switch/specs/SwitchNativeComponent.js#L61)는 `RCTSwitch`를, [`InputAccessory`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/inputaccessoryview/specs/RCTInputAccessoryViewNativeComponent.js#L22)는 `RCTInputAccessoryView`를 지정한다. [생성 과정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L442)과 실제 [구성 공급자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/NativeComponentRegistry.js#L51)를 살핀다. 정적 구성, 네이티브 조회, 구성 검증은 각각 별도로 선택된다. 빌드된 경로와 플래그를 남긴다.
3. `RCT` 접두사를 제거한 후 [이름을 대응](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/componentregistry/componentNameByReactViewName.cpp#L18)한다. iOS 텍스트 입력의 두 이름은 `TextInput`으로 모인다. `RCTText`는 `Paragraph`, `RCTVirtualText`는 `Text`로 바뀐다. [iOS 플러그인 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/RCTFabricComponentsPlugins.mm#L19)과 [직접 등록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L97)을 함께 본다. 별도 네이티브 뷰 없이 레이아웃이나 인라인 구간만 제공하는 디스크립터도 있다.
4. Android에서는 [조회표](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/mounting/mountitems/FabricNameComponentMapping.kt#L15)와 [마운트 결정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/jni/react/fabric/FabricMountingManager.cpp#L294)을 비교한다. 가로 스크롤의 후보 열은 일반적인 행 배치를 따른다. 세로로 선언해도 최종 [배치 방향](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/platform/android/react/renderer/components/view/HostPlatformViewProps.cpp#L128)을 다시 확인한다. [관리자 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/shell/MainReactPackage.kt#L144)과 실제 로드한 패키지 목록도 남긴다.

<a id="limits"></a>

## 판정의 한계

`RCTTextEffect`, `DebuggingOverlay`, `UnimplementedNativeView`는 주요 경로에서 선택하지 않아도 검색 결과에 남긴다. [RN34](react-native-view-cases.md#drawer)의 대체 경로는 JS 래퍼다. 주요 후보 중 두 등록 집합 모두에서 찾지 못한 디스크립터는 `VirtualViewExperimental` 하나다. [RN41](react-native-collection-cases.md#virtual)에서 런타임 구성을 확인한다. 이름 일치만으로 빌드한 앱의 등록 여부와 실제 표시 여부를 확정할 수 없다.

[렌더·커밋·마운트](https://reactnative.dev/architecture/render-pipeline)와 [뷰 평탄화](https://reactnative.dev/architecture/view-flattening)를 따라간다. 변환 과정에서 원본 노드 식별자와 선택된 속성, 소스 범위를 유지한다. 관측한 뷰 식별자, 부모, 프레임, 클립, 접근성 대상과 이벤트는 별도로 기록한다. 같은 상태에서만 [두 뷰어](react-native-ui.md#layers)를 대조한다. 앱이나 뷰어를 실행하지 않아 네이티브 결과와 뷰어 비교는 모두 `unverified`다.
