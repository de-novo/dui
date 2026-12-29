[English](../en/react-native-app-roots.md) | [简体中文](../zh-CN/react-native-app-roots.md) | 한국어

# iOS의 React Native 자식과 중첩 앱 루트

[UI 지도](react-native-ui.md) · [앱 뷰와 탭](react-native-app-views.md) · [조작과 명령](react-native-app-controls.md) · [자식과 중첩 루트](react-native-app-roots.md)

[예제 목록](../evidence/react-native/0.89.1/catalog/examples.tsv)의 해당 iOS 모듈에는 이름이 있는 자식 삽입 예제 하나와 이름 없는 중첩 루트 예제 두 개가 있다. 첫 예제에 [기능 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/fabric-interop-add-children.yml#L7)가 있다. 세 예제 모두 색인에 캡처 ID가 없다. 앱, 표면, 부모, 지역 프레임, 창 좌표 변환, 배율, 이벤트 순서를 함께 남긴다. 아래는 예상과 확인 절차다. 앱을 실행하지 않았다.

<a id="rn137"></a>

## RN137 · 자식 삽입 결과를 일반 뷰와 대조

1. [`FabricInteropLayer/add-children`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/fabric-interop-add-children.yml#L9)에서 [네이티브 관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/NativeComponentExample/ios/RCTInteropTestViewManager.m#L13)까지 추적한다. 같은 프레임의 [전용·일반 컨테이너](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/FabricInteropLayer/FabricInteropLayer.js#L93)를 비교한다. 초기 사각형 `5`개에 붙는 `marker_0`부터 `marker_4`까지의 ID는 전용 뷰에만 있다. [하나 추가](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/FabricInteropLayer/FabricInteropLayer.js#L70)하면 값은 `6`이지만 인덱스는 `5`다. [예상 ID](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/fabric-interop-add-children.yml#L25)는 `marker_5`다. 개수와 함께 자식 순서와 실제 부모도 확인한다.
2. [`300×200` 경계와 `50×50` 자식, 간격 `10`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/FabricInteropLayer/FabricInteropLayer.js#L134)에서 세로로 채우고 다음 열로 넘어가는지 본다. 내부 치수가 유지되면 `3`개에 높이 `170`, `4`개에 `230`이 필요하다. 가로 한계에서 `15`개와 `16`개를 검사한다. 잘리거나 넘치는 픽셀, 접근성 탐색, 누를 영역을 측정한다. 테마와 RTL을 바꾸고 구역 글자를 키운다. 노랑·파랑 선언은 고정이다. 바뀐 제목과 두 부모의 고유 원점을 확인한다.

<a id="factory"></a>

## 삽입된 표면별 식별

[두 JS 진입점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterApp.ios.js#L21), [대상의 네이티브 소스](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTesterPods.xcodeproj/project.pbxproj#L603), [팩터리 주입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/SceneDelegate.mm#L107)을 확인한다. 예제는 `RCTRootView`로 형변환하지만 [이 팩터리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppDelegate/RCTRootViewFactory.mm#L157)는 `RCTFabricSurface`를 만들고 `RCTSurfaceHostingProxyRootView`를 반환한다. 실제로 이 팩터리가 실행됐는지 검증한다. [두 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RCTRootView/RCTRootViewIOSExample.js#L26)은 렌더 중 컴포넌트를 요청하며 자식으로 오류 문구를 넣는다. 이 소스만으로 화면에 표시할 대체 문구를 확정할 수 없다.
<a id="rn138"></a>

## RN138 · 네이티브 버튼으로 내부 배경 변경

[바깥 경계 `280×140`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RCTRootView/RCTRootViewIOSExample.js#L77)에서 [배치 계산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/UpdatePropertiesExampleView.mm#L76)은 루트 높이 `80`, 간격 `20`, `y=100` 위치의 네이티브 버튼 높이 `40`이다. [초기 `beige`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/UpdatePropertiesExampleView.mm#L58), [안에서 손을 뗀 뒤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/UpdatePropertiesExampleView.mm#L87) `purple`, 취소, 다음 정상 누름에 `beige` 복귀를 담는다. [`appProperties`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/Surface/SurfaceHostingView/RCTSurfaceHostingProxyRootView.mm#L97)에서 [표면](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Surface/RCTFabricSurface.mm#L211)과 [가운데 정렬한 JS 자식](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/SetPropertiesExample/SetPropertiesExampleApp.js#L19)까지 본다. 같은 루트에서 자식 픽셀만 바뀌고 옆 버튼은 유지되는지 확인하고 포커스와 대비를 따로 검사한다.

<a id="rn139"></a>

## RN139 · 내부 콘텐츠 크기가 바깥으로 돌아오는 경로

[가변 높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/FlexibleSizeExampleView.mm#L62)는 [너비 고정·높이 미지정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/Surface/SurfaceHostingView/RCTSurfaceHostingProxyRootView.mm#L27)으로 대응된다. [네이티브 배치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/FlexibleSizeExampleView.mm#L83)는 상태 뷰에 `60`, 간격에 `10`을 둔다. [초기 전환값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RootViewSizeFlexibilityExample/RootViewSizeFlexibilityExampleApp.js#L22)은 거짓이다. 두 번 눌러 [선언 높이 `40 → 60 → 40`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/RootViewSizeFlexibilityExample/RootViewSizeFlexibilityExampleApp.js#L49)를 실제 가변 배치, 글자 측정, [델리게이트 콜백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/Surface/SurfaceHostingView/RCTSurfaceHostingProxyRootView.mm#L138)과 따로 확인한다. [첫 콜백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/RNTester/NativeExampleViews/FlexibleSizeExampleView.mm#L102)은 등장 사실을 알리며 이후에는 치수를 정수로 표시한다. 원본 프레임을 보존한다. 큰 글자의 잘림, 포커스 순서, 모듈을 벗어난 뒤 늦은 콜백을 확인한다.

향후 독립 검사에서 각 루트의 관리자, 팩터리, JS 등록을 하나씩 제외해 본다. [소스 대체 결과](react-native-screen-cases.md)를 보존하고 누락된 서비스를 식별하며 자식 표면은 `unverified`로 둔다. 그리기 실패가 확인될 때만 이유와 함께 `unrenderable`을 기록한다. 기본 배경이나 보고 이벤트만으로 자식을 검증할 수 없다.
