[English](../en/react-native-appearance.md) | [简体中文](../zh-CN/react-native-appearance.md) | 한국어

# React Native 화면에서 테마가 변할 때

[환경](react-native-environment.md) · [값 처리](react-native-processing.md) · [테마](#scheme) · [색](#color) · [전경 복귀](#resume)

[`0.89.1`](react-native-entry.md#inputs)에서 제안하는 비교다. 화면, 데이터, 기하, 글꼴과 제어 상태를 고정한다. 앱 재정의, 실제 OS 특성, JS 스냅샷, 반영된 트리, 해석한 색과 표본 픽셀을 나누어 기록한다. 각 관측은 `unverified`다.

<a id="scheme"></a>

## RN55 · 테마 재정의와 초기화

1. 시스템을 밝은 테마로 고정한다. [`Appearance`](https://reactnative.dev/docs/appearance)와 [`useColorScheme`](https://reactnative.dev/docs/usecolorscheme)을 [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Appearance/AppearanceExample.js#L139)에서 비교한다. 앱을 `dark`로 고정하고 시스템 값을 바꾼 뒤 `auto`로 되돌린다. 재정의를 해제하는 폐기 예정 값 `unspecified`로도 반복한다. 네이티브 이벤트 후 새 스냅샷을 비교한다.
2. [JS 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Appearance.js#L46)는 지연 초기화하고 값을 캐시한다. 네이티브 모듈이 없으면 `getColorScheme()`은 `null`이고 [설정 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Appearance.js#L113)는 효과가 없다. 설정 함수는 스냅샷을 쓰고 [`appearanceChanged`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Appearance.js#L68)가 구독자에게 알린다. [훅](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/useColorScheme.js#L33)은 외부 저장소를 읽는다. 오래된 읽기, 중복 갱신, 마운트 해제 시 구독 제거를 확인한다.
3. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAppearance.mm#L44)는 재정의, 설정 허용과 특성 출처를 본다. 모르는 스타일은 밝은 테마로 돌아간다. 장면별 [창 재정의](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAppearance.mm#L112)를 추적한다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/appearance/AppearanceModule.kt#L69)는 제공자 재정의 또는 액티비티와 앱 문맥을 쓸 수 있다. [야간 모드 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/appearance/AppearanceModule.kt#L85)과 구성 변경 이벤트 사이에 시차가 생길 수 있다.
4. [앱](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L270)에서 `dark`만 어두운 테마를 고른다. `null`은 밝은 분기로 간다. [그룹 배경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L317)과 레이블을 따로 대조한다. 이 대체 규칙은 이 앱에 속한다. 미해결 플랫폼 색으로 일반화하지 않는다.

<a id="color"></a>

## RN56 · 이름 있는 색, 조회 실패와 투명

[`PlatformColor`](https://reactnative.dev/docs/platformcolor)는 순서 있는 이름 목록을 전달한다. [인수 분석기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/parsePlatformColorArgs.js#L17)는 마지막 옵션 객체의 문자열 `fallback`을 받는다. 앞에 놓은 객체나 잘못된 옵션은 개발 진단을 남기고 무시한다. 이름으로 문자열만 모은다. 같은 상태에서 [실제 테두리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PlatformColor/PlatformColorExample.js#L323)와 [알파 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PlatformColor/PlatformColorExample.js#L376)를 본다.

| Fabric 분기 | 순서와 경계 | 반례 |
| --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/ios/react/renderer/graphics/RCTPlatformColorUtils.mm#L195) | 각 이름으로 등록 색과 의미 색을 차례로 찾는다. 모두 실패해야 [CSS 색 대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/ios/react/renderer/graphics/PlatformColorParser.mm#L74)로 간다. | 투명한 일치도 이긴다. 유효한 투명 대체값도 유지한다. 쓸 값이 없으면 `clearColor()`로 가므로 투명해진 이유를 보존한다. |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/FabricUIManager.java#L589) | 표면 문맥, [`@` 리소스 또는 `?` 테마 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/bridge/ColorPropConverter.kt#L166), [표면과 경로 순서별 캐시](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/android/react/renderer/graphics/PlatformColorParser.cpp#L65)를 본다. 값이 있는 `0`도 성공이다. | 조회 실패 시 대체값만 바꾼 뒤 테마를 바꾸고 [무효화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/appearance/AppearanceModule.kt#L115)를 확인한다. [분석기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/android/react/renderer/graphics/PlatformColorParser.cpp#L125)는 해석 실패 시 초기 색을 유지한다. |


<a id="rn57"></a>

## RN57 · 같은 테마에서 고대비 변경

[`DynamicColorIOS`](https://reactnative.dev/docs/dynamiccolorios)는 `light`와 `dark`가 필수이고 `highContrastLight`와 `highContrastDark`는 선택이다. [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PlatformColor/PlatformColorExample.js#L399)에서 테마를 고정하고 대비만 바꾼다. 생략, 불투명, 정수 `0` 재정의를 비교한다. [이 iOS 제공자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/platform/ios/react/renderer/graphics/HostPlatformColor.mm#L63)는 고대비이고 정수 값이 영이 아닐 때만 해당 고대비 재정의를 고른다. 그 외에는 보통 색을 쓴다. RN56과 접근성 색상 필터와 분리한다. [공통 JS 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/PlatformColorValueTypesIOS.js#L26)는 호출 시 예외를 낸다. [`Platform.select`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/Platform.android.js#L73) 안에서 즉시 호출한 경우를 포함해 인수 생성 전 플랫폼 조건을 본다.

<a id="resume"></a>

## RN58 · 전경, 초점과 오래된 상태

[`AppState` 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AppState/AppStateExample.js#L28)와 [생명주기 계약](https://reactnative.dev/docs/appstate)을 사용한다. 첫 실행, 배경 이동, 중단 중 테마 변경, 전경 복귀와 마지막 그리기를 비교한다. Android는 활동 상태 변화 없는 초점 상실과 복귀도 본다. 키보드와 접근성 초점은 분리한다. [초기 콜백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppState/AppState.js#L91)은 앞선 이벤트를 확인한다. [`useAppState`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppState/useAppState.js#L23)는 `active`, `background`, `inactive`, `extension`을 유지하고 나머지 스냅샷은 `unknown`으로 둔다. 네이티브 지원이 없으면 [구독을 거부](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppState/AppState.js#L129)할 수 있다. 마지막 확인 프레임은 시각과 함께 표시하고 갱신된 관측이 있어야 저장한 카드를 바꾼다.
