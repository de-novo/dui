[English](../en/react-native-props.md) | [简体中文](../zh-CN/react-native-props.md) | 한국어

# React Native 컴포넌트별 화면 속성

[UI 분석](react-native-ui.md) · [진입점 경계](react-native-entry.md#counts) · [컴포넌트별 조회](#inputs) · [분류](#roles) · [예외와 검증](react-native-prop-cases.md)

`Pressable.style`을 확인하려면 [입력 위치](../evidence/react-native/0.89.1/props/positions.tsv)에서 `Pressable`과 `style`을 찾는다. `owners`를 따라 [선언](../evidence/react-native/0.89.1/props/owners.tsv)에서 찾고, 콜백 형태를 쓰기 전에 `earlier`와 [조합 내역](../evidence/react-native/0.89.1/props/edits.tsv)을 대조한다. 이전 `View` 필드만 보면 [누른 상태 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L363)가 빠진다.

<a id="inputs"></a>

## 필드와 필수 이름

[`0.89.1`](react-native-entry.md#inputs)의 기본 항목 26개와 실험 항목 6개에서 컴포넌트와 필드 조합은 3,275개다. `ProgressBarAndroid`의 선언 2개를 분리했다. 아래 33행의 입력 위치 3,393개에는 중복 조합 118개가 포함된다. 필수 조합 21개는 23자리를 차지한다. 필수 이름이어도 값은 비어 있을 수 있다. 필수 이름이 없다는 판단은 선택한 속성 레코드에만 적용한다. 실제 조작에는 추가 조건이 필요할 수 있다.

| 선언 출처와 분기 | 이름 수 | 필수 이름 | 조합 변경 수 |
| --- | --- | --- | --- |
| [`ActivityIndicator`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L67) | 118 | — | 1 |
| [`Button`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L160) | 25 | `title` | 0 |
| [`DrawerLayoutAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidTypes.js#L36) | 125 | `drawerPosition`, `renderNavigationView` | 1 |
| [`FlatList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L187) | 214 | `data` | 21 |
| [`Image`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L351) | 139 | — | 9 |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L386) | 141 | — | 11 |
| [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L36) | 4 | `children` | 0 |
| [`KeyboardAvoidingView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L57) | 118 | — | 1 |
| [`experimental_LayoutConformance`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/LayoutConformance/LayoutConformance.js#L15) | 2 | `children`, `mode` | 0 |
| [`Modal`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L187) | 129 | — | 1 |
| [`unstable_NativeText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L21) | 77 | — | 3 |
| [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L183) | 130 | — | 8 |
| [`ProgressBarAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L70) · 1 | 119 | `indeterminate`, `progress`, `styleAttr` | 2 |
| [`ProgressBarAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L70) · 2 | 118 | `indeterminate`, `styleAttr` | 2 |
| [`RefreshControl`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/RefreshControl/RefreshControl.js#L97) | 124 | `refreshing` | 1 |
| [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`ScrollView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L832) | 178 | — | 4 |
| [`SectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L110) | 215 | `sections` | 21 |
| [`StatusBar`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L104) | 4 | — | 0 |
| [`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L115) | 124 | — | 1 |
| [`Text`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L260) | 74 | — | 2 |
| [`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L1025) | 181 | — | 5 |
| [`TouchableHighlight`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L68) | 66 | — | 2 |
| [`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L65) | 62 | — | 1 |
| [`TouchableOpacity`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L77) | 62 | — | 2 |
| [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L123) | 55 | — | 1 |
| [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`VirtualizedList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L287) | 213 | `getItem`, `getItemCount` | 8 |
| [`VirtualizedSectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L109) | 217 | `getItem`, `getItemCount`, `sections` | 11 |
| [`unstable_VirtualView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L62) | 7 | — | 0 |
| [`unstable_VirtualColumn`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/column/VirtualColumn.js#L32) | 5 | `children`, `items` | 0 |
| [`unstable_VirtualRow`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRow.js#L32) | 5 | `children`, `items` | 0 |

[분기표](../evidence/react-native/0.89.1/props/branches.tsv)의 `0`은 단일 레코드이고 `1`과 `2`는 유니온 순서다. 상속 이름과 운영체제 조건부 입력, 콘텐츠가 차단된 `Image.children`도 포함했다. `ref`는 [호출 형태](../evidence/react-native/0.89.1/props/facades.tsv)에서 확인한다. React 공통 속성, 필드 내부 객체의 멤버, 메서드 인자와 동적으로 생성되는 속성은 이 집계에서 제외한다.

<a id="roles"></a>

## 필드별 첫 검토 항목

고유 이름 408개에 소유자별 선언은 592개다. 찾기 쉽도록 이름마다 주 분류를 하나 두었다. 파생 효과는 따로 추적한다. `disabled`는 상태와 접근성, 동작에 영향을 준다. `alt`는 접근성 이름과 노출에 영향을 줄 수 있다. `hitSlop`은 터치 영역을 바꾼다. `onTintColor`는 색이고 `onEndReachedThreshold`는 임계값이다. 접두어만으로 이벤트를 식별할 수 없다.

| 주 분류 | 이름 수 | 소유자별 선언 | 분기별 자리 |
| --- | --- | --- | --- |
| `action` | 38 | 48 | 194 |
| `asset` | 11 | 11 | 21 |
| `content` | 13 | 33 | 56 |
| `edit` | 29 | 29 | 31 |
| `event` | 102 | 140 | 1259 |
| `identity` | 10 | 25 | 99 |
| `layout` | 42 | 50 | 143 |
| `motion` | 5 | 5 | 10 |
| `mount` | 14 | 23 | 152 |
| `observe` | 4 | 4 | 12 |
| `semantics` | 46 | 89 | 1138 |
| `slot` | 14 | 18 | 49 |
| `state` | 17 | 27 | 35 |
| `style` | 48 | 69 | 162 |
| `typography` | 15 | 21 | 32 |


<a id="review"></a>

## 근거를 읽고 대조하는 법

1. [패키지 입력](react-native-entry.md#inputs)과 [dui `ee366263c`](https://github.com/de-novo/dui/blob/ee366263c40a5720e2959ef32c39a2ac33ba840f/docs/en/react-native-ui.md)에서 출발한다. 명시된 가져오기와 내보내기를 따라 속성 선언까지 간다. [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L27)와 [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewNativeComponent.js#L15)에는 `ViewProps`를 쓴다. `unstable_VirtualView`, `unstable_VirtualColumn`, `unstable_VirtualRow`는 컴포넌트 매개변수를 쓴다. [목록 의존성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/index.js#L27)을 통과하는 경로도 유지한다.
2. [이름 연결](../evidence/react-native/0.89.1/props/links.tsv)에는 Flow 91건과 생성 선언 89건이 있다. 소스에 명시된 펼침, 기반 레코드, 교차, 리터럴 키와 `Omit` 묶음을 따르고 유니온 분기를 유지한다. `positions`의 `chain`은 Flow 소유자를 순서대로 적는다. 세로줄은 동시에 적용되는 소유자를 나눈다. `earlier`에는 남은 이름이 대체되거나 명시적으로 제외된 이전 위치가 있다. 사라진 이름은 `edits`에서 직접 찾는다. 대시는 해당 대조에 항목이 없다는 뜻이다.
3. 고유 Flow 조합 변경 63개 중 35개는 물려받은 이름을 대체하고 27개는 필드를 명시적으로 뺀다. 1개는 교차 양쪽을 유지한다. 재사용을 포함하면 122건이다. 생성 선언은 대체를 `Omit`으로 표현하기도 하므로 이전 소유자와 필드로 맞춘다. 선언 592곳 중 588곳이 하나 이상의 분기에 남는다. 대체된 `onClick`, `role`, `adjustsFontSizeToFit`, `onEndReached`의 출처를 읽고 플랫폼 동작을 판단한다.
4. 두 구문 경로에서 필드 이름, 소유자 이름과 선택 표시는 일치한다. `need`는 속성의 선택 표시 기준이다. `null`과 `void`는 [maybe 타입](https://flow.org/en/docs/types/maybe/)을 포함한 Flow 직접 표기다. `tsNull`과 `tsUndefined`는 생성 선언 바깥쪽 대안이다. `shape`, `refs`, `literals`와 대응하는 `ts` 열은 바깥쪽 구문을 나타낸다. `tabIndex`의 `0`과 `-1`에서는 부호를 보존한다. 참조 안의 허용값, 타입 호환성과 실행 기본값을 추정하지 않는다.
5. `label`은 선언 소유자 이름에서 `IOS`, `Android` 또는 `TV`를 찾은 단서다. 예를 들어 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L48)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L120)에 모두 `adjustsFontSizeToFit`이 선언된다. 뒤에 오는 소유자만으로 운영체제별 동작을 판정할 수 없다.
