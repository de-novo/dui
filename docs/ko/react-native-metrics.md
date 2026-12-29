[English](../en/react-native-metrics.md) | [简体中文](../zh-CN/react-native-metrics.md) | 한국어

# React Native 뷰포트·글자 배율·방향

[환경](react-native-environment.md) · [창](#window) · [글자 배율](#scale) · [방향](#direction) · [기하 근거](react-native-layout-evidence.md)

[플랫폼](https://reactnative.dev/docs/platform), OS 버전과 SDK를 분리한다. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Platform.ios.js#L80)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Platform.android.js#L73)는 플랫폼 키, `native`, `default` 순으로 고른다. 키가 있고 값이 `undefined`이면 다음 대체값보다 우선한다. 분석 호스트로 대상을 추정하지 않는다. 아래 사례는 소스 예측이고 모두 `unverified`다.

<a id="window"></a>

## RN59 · 어느 창이 변했는가

| 경계 | 읽을 값 | 기하 재사용 전 확인 |
| --- | --- | --- |
| [`Dimensions`](https://reactnative.dev/docs/dimensions) | [물리 필드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Dimensions.js#L68) 우선이다. 너비·높이는 각각 해당 배율로 나눈다. `fontScale`은 별도다. 화면 수치가 없으면 창으로 대체한다. | `window`와 `screen`을 구분한다. 초기화 후 `change`를 본다. 캐시된 상수는 오래될 수 있다. 모르는 키는 거부한다. |
| [`useWindowDimensions`](https://reactnative.dev/docs/usewindowdimensions) | [처음 읽은 뒤 구독 후 재확인](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/useWindowDimensions.js#L24)한다. 너비, 높이, 배율, 글자 배율의 변화를 본다. | 화면 수치만 달라지는 경우로 반복한다. [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Dimensions/DimensionsExample.js#L21)의 직접 읽기와 실시간 구독을 비교한다. |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTDeviceInfo.mm#L180) | 키 윈도 경계와 그 화면 또는 첫 화면을 본다. 키 윈도가 없으면 화면이 창 크기를 제공한다. | 분할 보기와 회전을 확인한다. 접근성 관리자가 없으면 [`1.0`에서 시작](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTDeviceInfo.mm#L228)한다. 초기화 뒤 다시 본다. |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/deviceinfo/DeviceInfoModule.kt#L41) | 가장자리까지 그리면 현재 경계를 쓴다. 그 외에는 사용 가능한 시스템 바와 컷아웃 여백을 뺀다. 액티비티가 없거나 해당 분기에서 여백을 못 얻거나 창 API가 없으면 리소스 수치가 남는다. | 키보드 가림을 분리한다. [복귀 시 글자 변경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/deviceinfo/DeviceInfoModule.kt#L119)을 본다. 시스템 여백을 두 번 빼지 않는다. |

<a id="rn60"></a>

## RN60 · 실제 화면의 높이 경계

같은 RNTester 모듈을 논리 창 높이 `599`, `600`, `601`로 둔다. 각 [높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111)를 [`hadDeepLink`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302)의 거짓·참과 조합한다. `599`이면서 참인 경우에만 앱 탐색 UI 숨김을 요청한다. 제목과 [iOS 탭 숨김·콘텐츠 여백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L335) 또는 [Android 하단 탐색](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L373)을 본다. 시스템 바 표시 여부는 별도로 기록한다. 크기를 복원하고 초점, 선택과 저장 상태를 확인한다.

<a id="scale"></a>

## RN61 · 소수 크기와 밀도

[`PixelRatio`](https://reactnative.dev/docs/pixelratio)를 [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PixelRatio/PixelRatioExample.js#L24)와 대조한다. [창 배율](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/PixelRatio.js#L87)로 물리 픽셀을 정한다. `getFontScale()`은 글자 배율이 거짓으로 평가되면 창 배율을 쓴다. 배율 `3`에서 논리 `8.5`는 반올림 전 `25.5`, 리소스 픽셀 `26`, 가장 가까운 논리 크기 `26 / 3`이다. 이웃 자식, 음수 오프셋과 정확히 반 픽셀인 경우를 확인한다. 각 부모 오프셋을 따로 반올림하거나 배치 상자에 글자 배율을 곱하지 않는다. 원본 실수, 루트 기준 가장자리와 기기 픽셀을 보존한다.


<a id="rn62"></a>

## RN62 · 글자 배율, 상속과 상한

[텍스트 옵션](https://reactnative.dev/docs/text)과 [선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L190)은 `maxFontSizeMultiplier` 상속, 상한 없음 `0`, 상한 `>= 1`을 구분한다. 같은 중첩 레이블을 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextExample.ios.js#L1253)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextExample.android.js#L516)에서 대조한다. 기본 배율 허용으로 시작해 부모에서 끈다. 허용 상태에서 생략, `0`, `1`, `1.5`와 계약 밖 `0.5`를 비교한다. 부모, 명시한 자식 값, 유효 배율, 최종 글꼴, 기준선, 줄 범위, 잘림, 터치 영역을 기록한다. 계약 밖 값이 받아들여져도 명세로 승격하지 않는다.

- 이 iOS 관리자의 [기본 범주 배율 `12`개](../evidence/react-native/0.89.1/environment/type-scale.tsv)는 `0.823`부터 `3.571`까지다. [누락 또는 양수가 아닌 값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L296)이면 `1.0`으로 돌아간다. 앱 재정의를 본다. [Fabric 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTAttributedTextUtils.mm#L120)는 상한 적용 전에 `UIFontMetrics`와 `dynamicTypeRamp`로 다시 계산할 수 있다. 배율을 끄면 `1.0`을 쓴다. 표만으로 줄바꿈을 예측할 수 없다.
- Android [텍스트 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextAttributeProps.kt#L193)은 변환 후 글자 크기를 올림한다. [배율 적용 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/PixelUtil.kt#L38)는 SP 변환을 `TypedValue.applyDimension`에 맡긴다. 상한이 `1` 이상이면 요청 크기와 밀도와 상한을 곱한 값으로 변환 결과를 제한한다. 끄면 DIP를 쓴다. 자간과 줄 높이는 독립 확인한다.

<a id="direction"></a>

## RN63 · 쓰기 방향과 시스템 가장자리

[`I18nManager`](https://reactnative.dev/docs/i18nmanager)와 [RTL 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RTL/RTLExample.js#L241)를 쓴다. 언어, 지원 지역화, 강제, 허용, 좌우 교환, 하위 트리 방향과 텍스트 방향을 분리한다. [관리자가 없을 때 JS 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/I18nManager.js#L24)은 `isRTL=false`와 `doLeftAndRightSwapInRTL=true`다. 저장한 요청과 다음 시작을 따로 기록한다. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Modules/RCTI18nUtil.m#L32)는 강제 또는 허용된 앱 언어 방향을 본다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/i18nmanager/I18nUtil.kt#L23)는 강제해도 앱 RTL 지원을 요구한다. 시작·왼쪽 여백을 다르게 주고 숫자 혼합과 방향 아이콘을 검사한다. 이중 반전을 본다.

[`useVerticalBarEdgeIOS`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/useVerticalBarEdgeIOS.js#L21)는 캐시된 값을 읽고 iOS에서 구독한다. [네이티브 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTStatusBarManager.mm#L23)은 빌드 SDK와 런타임 모두 `27.1`을 사용할 수 있어야 한다. [`leading`, `trailing`, `null`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L475)을 [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/StatusBar/StatusBarExample.js#L287)에서 본다. 다른 플랫폼은 `null`이다. 가장자리 값만으로 여백 너비를 정할 수 없다. 측정한 경계가 필요하다.
