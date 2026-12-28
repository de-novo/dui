[English](../en/react-native-style-cases.md) | [简体中文](../zh-CN/react-native-style-cases.md) | 한국어

# React Native 스타일 시나리오

[스타일 표](react-native-styles.md) · [진입 조건](react-native-entry.md#inputs) · [관측과 검증](react-native-ui.md#layers)

`0.89.1` 소스 기반 대조안이다. 입력, 래퍼 결과, 네이티브 값, 배치와 화면을 분리해 기록한다. [기존 규칙](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/react_native.rs#L7)은 사실을 입력으로 받는다. 실제 앱의 선택을 규칙만으로 판단할 수 없다. 관측이 없으면 미검증(`unverified`)이다.

<a id="order"></a>

## RN06 · 한 값을 추가하고 덮어쓴 뒤 제거

1. 불투명도 `0.8`에서 시작해 false 항목, null 항목과 불투명도 `0`이 있는 중첩 배열을 추가한다. [평탄화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/flattenStyle.js#L23)는 객체를 순서대로 방문한다. 예상은 `0`이고 두 객체를 뒤집으면 `0.8`이다. 다음 객체가 `shadowOffset` 전체를 대체하는지 확인하고 멤버 하나가 빠진 경우도 구분한다.
2. 항목 제거와 불투명도가 `undefined`인 객체 유지를 비교한다. [조합](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/styles/composeStyles.js#L20)에서 한 입력이 null 또는 undefined이면 다른 입력을 반환한다. [속성 갱신](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/ReactFabricPublicInstance/ReactNativeAttributePayload.js#L274)에서는 명시한 `undefined`가 지우기로 바뀔 수 있고 [앞선 배열 값을 복원](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/ReactFabricPublicInstance/ReactNativeAttributePayload.js#L360)하기도 한다. 실제 갱신 경로를 확인하고 새 마운트와 갱신을 대조한다.
3. [`enableNativeCSSParsing`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L28)을 기록한다. [JS 대체값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L417)과 [네이티브 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L220)은 모두 `false`다. 속성 이름 156개 중 32개는 플래그로 경로가 바뀌고 122개는 직접 표시된다. `fontVariationSettings`는 처리기를 쓰고 `shadowOffset`은 크기를 비교한다. 가능한 경로마다 변환, 색과 글꼴 변형을 대조한 뒤 네이티브 값을 비교한다.

<a id="touch"></a>

## RN07 · 부모와 자식 터치 대상

활성 부모와 자식, 양쪽 안에 있는 지점을 고정한다. 자식 밖의 지점도 둔다. [속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L555)만 지정한 경우부터 시작한 뒤 [스타일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L889)만 지정한다. 둘 다 있으면 실제 네이티브 최종 값을 기록한다. 선언 순서만으로 이를 결정할 수 없다.

| `pointerEvents` | 부모 후보 | 자식 후보 |
| --- | --- | --- |
| `auto` | 예 | 예 |
| `none` | 아니요 | 아니요 |
| `box-only` | 예 | 아니요 |
| `box-none` | 아니요 | 예 |

[iOS 적중 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L944)와 [Android 대상 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/PointerEvents.kt#L39)을 [이벤트 전달](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewGroup.kt#L292) 시점에 대조한다. 최종 대상, 전파, 초점과 누름 표시를 따로 본다. 화면이 같아도 [뷰 병합 판단](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L45)에 따라 호스트 식별자가 달라질 수 있다.


<a id="selection"></a>

## RN08 · 선택과 포인터 올리기

`selectable=false`에서 [`userSelect`](https://reactnative.dev/docs/text-style-props#userselect) 생략, `none`, `auto`, `text`, `contain`, `all`을 비교한다. [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L186)는 생략 시 속성값을 유지하고 나머지 다섯 값을 순서대로 거짓, 참, 참, 참, 참으로 [바꾼다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L560). `selectable=true`와 [중첩 텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L269)에서도 반복한다. [iOS 복사 가능 여부](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L429)와 [Android 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L322)을 본다. 정확한 선택 범위를 저장한다. 참거짓만으로 선택이 제한되거나 확장됐는지 알 수 없다.

[`cursor`](https://reactnative.dev/docs/view-style-props#cursor)는 둥근 컨트롤에서 포인팅 장치로 `auto`와 `pointer`를 대조한다. [iOS 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1193)는 SDK 가용성과 iOS 17 이상을 확인한다. 위치 이동 전후 포인터를 올렸을 때의 모양을 확인한다. 터치 전용 관측과 Android는 분리한다. 포인터, 대상 후보와 선택 범위를 글자 입력 커서와 구분해 기록한다.

<a id="values"></a>

## RN09 · 표기가 비슷해도 결과가 달라지는 값

| 대조 | 예상 전달 | 판단을 멈출 조건 |
| --- | --- | --- |
| [글자 굵기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L936) | `600`, `"600"`, `semibold`, `regular`를 비교한다. [텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L191)는 숫자를 문자열로 바꾼다. [Fabric 파서](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L236)는 알 수 없는 문자열에 기본 굵기를 쓴다. | 일치하지 않는 이름 9개는 표기만으로 근사 굵기를 부여할 수 없다. 실제 글꼴, 전진 폭과 줄바꿈을 확인한다. |
| `ImageStyle.resizeMode` | 작은 비대칭 타일로 `repeat`와 `cover`를 대조한다. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L166)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ImageResizeMode.kt#L69)를 확인한다. | `replacedContentFit`만으로 반복을 표현할 수 없다. 배율, 반복 시작점, 자르기와 가장자리 타일을 남긴다. |
| `direction=inherit`, `writingDirection=auto` | [명시적 건너뛰기 처리](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/resolution/bindings.rs#L160)에서 `inert`를 반환할 수 있다. | 부모 방향, 글자 구간과 최종 물리 방향을 본다. 건너뛰기로 최종 방향을 판정할 수 없다. |

<a id="rtl"></a>

## RN10 · 논리 방향과 물리 방향

`paddingLeft`만 지정하고 `paddingStart`를 추가한 뒤 선언 순서를 뒤집는다. 양방향에서 좌우 교환을 켜고 끈다. 서로 다른 값, 같은 값, 더 강한 입력 제거 순서로 비교한다. [매핑](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/declarations/winners.rs#L22)과 [우선순위 검사](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_styles.rs#L220)를 본다. RTL에서 `paddingLeft` 후보는 교환을 켜면 `paddingStart`이고 끄면 `paddingEnd`로 갈 수 있다. 방향 생략은 분리한다. 안쪽 콘텐츠 위치와 각 변의 계산된 두께를 비교한다.
