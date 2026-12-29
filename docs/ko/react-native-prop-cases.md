[English](../en/react-native-prop-cases.md) | [简体中文](../zh-CN/react-native-prop-cases.md) | 한국어

# 화면이 달라지는 React Native 속성 검증

[컴포넌트 조회](react-native-props.md#inputs) · [원본 선언](../evidence/react-native/0.89.1/props/owners.tsv) · [재정의](../evidence/react-native/0.89.1/props/edits.tsv) · [관측 경계](react-native-ui.md#layers)

`0.89.1` 기준의 검증 제안이다. 소스 예상, 실제 호출자, 플랫폼 이벤트와 그리기 결과를 별도 기록한다. 플랫폼, 방향, 배치, 리소스, 데이터와 시계를 고정하고 입력을 하나씩 바꾼다. 기기 결과는 모두 미검증(`unverified`)이다.

<a id="press"></a>

## RN02 · 동작 하나와 선언 두 곳

[`ViewProps`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578)에는 [포인터 `onClick`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L112)과 [Android `onClick`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L395)이 합쳐진다. 이름은 같아도 이벤트 참조는 `PointerEvent`와 `GestureResponderEvent`로 다르다. [`Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L183)은 상속 집합에서 `onMouseEnter`와 `onMouseLeave`를 빼며 `onHoverIn`과 `onHoverOut`을 노출한다. 전달된 속성 뒤에 [내부 처리기를 펼친다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L356). 대상에 실제로 부착된 처리기를 남긴다.

| 검사 | 예상 분기 | 독립 관측 |
| --- | --- | --- |
| [누름 피드백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L243) | `children`과 `style`의 고정값과 함수 형태를 대조한다. 누르고 안에서 놓은 뒤 다시 눌러 취소한다. | 보이는 제목, 배경과 처리기 순서를 기록한다. `testOnly_pressed` 미리보기로 제스처를 판정할 수 없다. |
| [자체 `pointerType` 속성이 있는 클릭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L531) | 값이 비어도 클릭 경로는 일찍 끝난다. | 포인터, 놓기와 클릭을 분리해 센다. 이 클릭에 의한 추가 `onPress`는 기대하지 않는다. |
| [포인터 외 활성화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L538) | `currentTarget`과 `target`이 다르면 여기서 전파가 멈춘다. 일치하고 활성 상태인 대상은 `onPress`를 호출할 수 있다. | `disabled` 전후 안팎의 횟수를 비교한다. 화면 읽기 초점, 동작과 콜백을 나눈다. |

`importantForAccessibility`의 [터치 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L74)과 [Android 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewAccessibility.js#L271)은 [교차 타입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L124)에서 합쳐진다. 해당 4자리 모두 선언 ID 두 개를 유지한다. 초점을 받을 수 있는 레이블을 포함한 자식에서 `no`와 `no-hide-descendants`를 비교한다. [복제된 자식이 받은 값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L269)과 최종 초점 순서를 기록한다.


<a id="progress"></a>

## RN03 · 진행과 표시 여부

[Android 공개 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L20)은 `styleAttr`과 `indeterminate`를 묶는다. `false`이면 `Horizontal`이어야 하며 `progress`가 필수다. `true`이면 스타일 이름은 7개이고 해당 분기에 `progress` 필드는 없다. `0`, `0.0009`, `0.001`, `0.5`와 `1`을 비교한다. 음수, `1` 초과, 모순된 스타일은 계약 밖의 대조로 분리한다.

[래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L49)는 스타일, 불확정 여부와 애니메이션이 생략되거나 undefined이면 `Normal`, `true`, `true`를 넣는다. [네이티브 명세](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/progressbarandroid/specs/ProgressBarAndroidNativeComponent.js#L25)의 진행 기본값은 `0`이다. [Android 컨테이너](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L41)는 [`1000`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L82)을 곱하고 정수로 변환한다. 플랫폼에 전달될 예상값은 `0`, `0`, `1`, `500`, `1000`이다. 최종 채움은 따로 측정한다. `animating`을 전환하고 자식의 `INVISIBLE` 플래그, 박스 유지 여부와 주변 배치를 분리해 본다.

<a id="presence"></a>

## RN04 · 생략, 빈 값과 명시 값

소유자별 선언 592곳 중 Flow 바깥쪽에 nullable 또는 null 대안이 있는 곳은 511곳이고 생성 TypeScript에 `null`이 직접 보이는 곳은 4곳이다. 참조 내부에 다른 대안도 있을 수 있다. 프로젝트의 컴파일러와 잠금 파일로 호출부 진단을 대조한다. 필수 이름 [`FlatList.data`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L41)와 [`DrawerLayoutAndroid.drawerPosition`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidTypes.js#L58)은 먼저 생략, `undefined`, `null`을 구분한다. 두 생성 레코드에 `undefined`가 명시된다. 서랍은 `left`와 `right`에서 [전달값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L110)과 실제 열리는 쪽을 대조한다.

[목록 개수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L541)는 배열 형태의 입력 없음, 빈 배열, 항목 5개를 2열에 놓은 경우로 나눈다. 예상 행 수는 0, 0, 3이다. 빈 컴포넌트, 마지막 불완전 행, 항목 키와 실제 마운트 범위를 확인한다. 행 수가 0이어도 머리글, 바닥글과 빈 상태 콘텐츠가 보일 수 있다.


<a id="image"></a>

## RN05 · 자식과 참조

[`Image.children`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L324)은 선택 속성이며 Flow `empty`다. 생성 선언에는 `never`와 `undefined`가 있다. 정상 로컬 이미지에 자식 없음, `null`, `false`, 텍스트 요소를 비교한다. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L183)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L185)는 모두 `false`를 포함해 null이 아닌 자식을 거부한다. Android는 `defaultSource`와 `loadingIndicatorSource` 동시 지정도 거부한다. 입력 거부와 이미지 로드 실패를 구분한다. [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L386)는 자식과 스타일 필드를 대체한다. 겹쳐 보이는 콘텐츠와 이미지 레이어를 따로 검증한다.

[호출 선언](../evidence/react-native/0.89.1/props/facades.tsv) 기준으로 별도 `ref`가 있는 항목은 15개, 호스트 선언을 거치는 항목은 2개, 레코드에 이미 `ref`가 있는 항목은 1개다. 클래스 경로 9개, 간접 타입 1개, 여기서 참조를 명시하지 않은 경로 4개도 따로 둔다. [`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L899)은 호출자 참조를 [펼침 뒤 `forwardedRef`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L954)로 전달한다. 다시 마운트된 뒤 실제 초점이 있는 호스트, 플랫폼별 키보드와 선택을 확인한다. 참조 선언으로 화면 박스를 추가하지 않는다.
