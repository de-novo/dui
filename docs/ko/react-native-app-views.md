[English](../en/react-native-app-views.md) | [简体中文](../zh-CN/react-native-app-views.md) | 한국어

# React Native 앱 전용 뷰와 탭의 배치

[UI 지도](react-native-ui.md) · [앱 뷰와 탭](react-native-app-views.md) · [조작과 명령](react-native-app-controls.md) · [자식과 중첩 루트](react-native-app-roots.md)

[스위치 화면](react-native-screen.md)에서 스위치 자체가 맞아도 누를 위치가 어긋날 수 있다. 창, 앱 외곽, 콘텐츠의 상자를 분리해 추적한다. [RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L39) `83347d9dad0e9049beaa0ed77826832534af0bc2`와 [분석 기준의 dui](https://github.com/de-novo/dui/tree/51982299e8c7c24a7c6e312c977dda1eee606258/docs)를 대조한다. 아래 사례는 검증 제안이다. 마운트, 이벤트, 화면 캡처, 접근성 결과는 모두 `unverified`다.

<a id="app-inventory"></a>

## 앱에서만 정의한 호스트 구분

[호스트 목록](../evidence/react-native/0.89.1/app/hosts.tsv)은 앱 JS `288`개와 Flow 보조 파일 `4`개에서 `codegenNativeComponent`, `requireNativeComponent`, `NativeComponentRegistry.get` 직접 호출을 각각 `3`건, `4`건, `0`건 확인했다. 이 `7`개 이름은 [공개 컴포넌트 `32`개](react-native-entry.md)와 [별도 패키지](react-native-companions.md)에서 분리한다. 펼치기 구문을 제외한 명시 필드만 적었다. 대시는 이 범위에서 대응 경로를 찾지 못한 경우다. 동적 별칭과 연결된 외부 라이브러리에는 별도 근거가 필요하다.

| 화면 | iOS | Android |
| --- | --- | --- |
| [탐색](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L335) | [`RNTesterTabsIOS`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTabsIOSNativeComponent.js#L52), Android 제외 | [글자와 이미지가 있는 `Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L33) |
| 레이아웃 신호 | [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/ReportFullyDrawnView/ReportFullyDrawnView.js#L15) | [`RNTReportFullyDrawnView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/ReportFullyDrawnView/ReportFullyDrawnView.android.js#L11) |
| [`NewArchitectureExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewArchitecture/NewArchitectureExample.js#L28) | [Fabric과 기존 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L151) | [두 관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L153) |
| [`FabricInteropLayer`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L156), [`RCTRootViewIOSExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L295) | 전용 컨테이너 `1`개와 삽입 앱 `2`개 | 대응 목록 등록 없음 |

[Fabric 이름](https://reactnative.dev/docs/fabric-native-components-introduction)을 [`AppSpecs`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L41), [iOS 포드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/Podfile#L56), [조건부 컴포넌트 맵](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/SceneDelegate.mm#L115), [Android 관리자 조회](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterApplication.kt#L81)와 대조한다. 다른 [iOS 관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/NativeComponentExample/ios/RNTMyNativeViewManager.mm#L18)도 같은 `RNTMyNativeView` 이름을 내보내지만 명령이 더 적다. 마운트별 실제 클래스와 아키텍처를 남긴다. 둘을 보이는 뷰로 세면 한 위치가 중복된다.

<a id="rn129"></a>

## RN129 · 탭 선택과 재선택

1. `components-tab`, `apis-tab`, `playground-tab`의 [키·제목·기호·ID](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L60)를 기록한다. [iOS는 컨트롤러를 한 번 만든다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L124). 키 목록이 바뀌면 오류를 기록한다. 같은 키로 제목만 바꿔도 항목을 다시 만들지 않는다. [접근성 식별자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L165), 읽는 이름과 선택 상태를 따로 검증한다.
2. 예제에서 현재 탭을 다시 누른 뒤 다른 탭을 누른다. [델리게이트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L191)는 키를 보낼 수 있고 즉시 선택은 거부한다. [JS가 키를 확인](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L343)하고 [동작을 보낸다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L161). [리듀서](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L71)는 예제와 딥 링크를 지우고 실험 탭 동작에만 `PlaygroundExample`을 연다. 같은 탭을 다시 눌러도 선택을 유지한 채 내용이 바뀔 수 있다.
3. `selectedTab`이 [공유 자식 컨테이너](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L176)로 돌아오는지 본다. 모르는 키면 그대로다. [창 분리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L87)를 포함해 이동 전후 부모와 프레임을 확인한다. 이벤트 발신자나 JS 응답이 없으면 전환을 확정하지 않는다.

<a id="rn130"></a>

## RN130 · iOS 창과 탭 바의 경계

[높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111) `599`와 `600`을 딥 링크 유무별로 비교한다. 작은 쪽에서 [`hadDeepLink`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302)까지 성립할 때만 바를 숨기도록 요청한다. [iOS `18` 이상](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L134)은 애니메이션 없이 컨트롤러를 호출한다. 이전 버전은 바의 숨김 속성을 바꾼다. 실제 프레임을 관측한다.

[아래 탭 바 판정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L216)은 바가 보이고 너비와 최대 Y가 각각 컨트롤러 경계의 너비와 최대 Y 이상이어야 한다. 다음은 `top, left, bottom, right` 순서의 계산 예다. 양쪽 여백은 보존한다.

| 조건 | 입력 | 이벤트 후보 |
| --- | --- | --- |
| 아래 탭 바, [하한](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L26) 미만 | `49,3,64,7` | `50,3,65,7` |
| 아래 탭 바, 하한 초과 | `51,3,84,7` | `51,3,84,7` |
| 숨김 또는 치수 조건 미달 | `0,3,84,7` | `16,3,0,7` |
| 같은 조건에서 위쪽이 양수 | `1,3,84,7` | `1,3,0,7` |

[초깃값은 모두 `0`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L81)이다. 선택한 뷰가 창에 붙은 뒤 [이벤트 발신자가 늦게 연결될 때](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L205)와 [같은 여백이 반복될 때](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterTabsIOS/ios/RNTesterTabsIOSComponentView.mm#L234)를 다시 본다. [바깥 뷰의 양옆·아래 패딩과 제목을 감싼 뷰의 위 패딩](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L349)을 추적한다. 제목이 없어도 감싼 뷰가 남는다. 회전 후 첫 행과 마지막으로 누를 수 있는 조작부를 확인한다.

<a id="rn131"></a>

## RN131 · Android 선택 상태와 첫 레이아웃

같은 경계에서 [바 유무](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L374)를 본다. 바가 있을 때 [컴포넌트와 API](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L132)는 모듈 안에서 활성 표시를 잃는다. 실험 탭은 유지한다. 두 테마·큰 글자·RTL에서 [높이 `65`, 아이콘 `20×20` 또는 `30×20`, 활성 표시 위 선 `2`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterNavbar.js#L159)를 확인한다. 레이블 경계, 터치 영역, 포커스 순서, 실제 선택 의미를 따로 비교한다.

[액티비티 등록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/RNTesterActivity.kt#L66)과 [신호용 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/java/com/facebook/react/uiapp/component/ReportFullyDrawnView.kt#L18)는 보고 경로다. 첫 레이아웃에서 보고자 제거를 시도하기 전에 플래그를 설정한다. 맞는 액티비티가 없으면 같은 인스턴스는 이후 레이아웃에서도 재시도하지 않는다. 콘텐츠, 자원, 완성 프레임은 독립 근거로 확인한다.
