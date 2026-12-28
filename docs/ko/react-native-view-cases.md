[English](../en/react-native-view-cases.md) | [简体中文](../zh-CN/react-native-view-cases.md) | 한국어

# React Native 뷰 식별과 터치 대상

[컴포넌트 경로](react-native-views.md#cases) · [뷰](#view) · [텍스트](#text) · [터치](#touch) · [서랍](#drawer)

iOS와 Android에 [같은 입력](react-native-views.md#ledger)을 쓴다. `0.89.1` 소스에서 제안하는 검사다. 각 단계에서 바꾸는 값 외에는 경로, 방향, 데이터, 시계, 글꼴, 픽셀 비율을 고정한다. 원래 값으로 복원하고 다시 비교한다. 관측은 모두 `unverified`다.

<a id="view"></a>

## RN31 · 라벨을 감싼 상자 수

다른 꾸밈 없는 [`View`](https://reactnative.dev/docs/view)로 라벨을 감싸고 안쪽 여백을 `8`로 둔다. 소스 노드, 섀도 트리 경계, 실제 부모와 라벨 시작점을 기록한다. 행마다 한 가지 입력만 바꾼다. 평탄화 후에도 여백이 만든 위치 변화가 남을 수 있다. 대응 네이티브 뷰가 없는 래퍼도 라벨 위치를 유지한다.

| 변경 | 소스 예측 | 별도 관측 |
| --- | --- | --- |
| [`collapsable=false`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L44) | 래퍼가 쌓임 맥락을 만든다. | 네이티브 식별자와 라벨 위치 유지 여부를 비교한다. |
| [`testID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L65) | 빈 문자열이 아닌 값은 `FormsView` 조건이다. | 검사 식별자를 넣기 전 원본부터 본다. 검사 자체가 측정할 계층을 바꿀 수 있다. |
| [`id`와 `nativeID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L91) | 정의된 `id`가 `nativeID`를 덮는다. 비어 있지 않은 네이티브 식별자는 쌓임 맥락 조건이다. | 빈 문자열로 반복한 뒤 재정의를 뺀다. 매번 접근성 대상이 어디인지 확인한다. |
| [`collapsableChildren=false`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ViewShadowNode.cpp#L84) | 부모가 직계 자식에 적용하는 특성이 바뀐다. | 래퍼를 하나 더 넣어 직계 자식과 그 아래 노드를 구분한다. |

지원하는 속성만 사용해 [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewNativeComponent.js#L19)로 반복한다. 공개 래퍼를 생략하면 빠지는 [접근성 상태와 텍스트 조상 처리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L107)를 추적한다. 어떤 네이티브 필드를 호출자가 직접 제공했는지 확인한다. 시험 경로는 분리한다.

<a id="text"></a>

## RN32 · 문장 안의 링크 단어

1. 문단 안의 한 단어를 두 번째 [`Text`](https://reactnative.dev/docs/text)로 감싼다. [텍스트 조상](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L269)이 있으면 `NativeVirtualText`를 선택하고 필요하면 누름 래퍼를 둔다. [이전 구성 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L88)에서는 `NativeText`로 대체될 수 있다. `onPress`를 넣기 전후에 텍스트 구간, 줄바꿈, 기준선, 접근성 순서, 누른 범위를 남긴다.
2. 바깥 텍스트의 `selectable`을 바꾼다. [선택 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L304)는 `enablePreparedTextLayout`이 켜지면 [`RCTSelectableText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L98)를 쓴다. 이 판본의 [기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L228)은 `true`다. 빌드 변형이 있으면 두 설정을 비교한다. [`userSelect`](react-native-style-cases.md)와 [누름 가능 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L545)도 따로 확인한다.
3. [`unstable_NativeText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L81) 직접 사용 결과를 최상위 결과와 비교한다. [추가 디스크립터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L120)와 인라인 내용을 본다. 한 문단 안의 속성 구간으로 관측되면 그대로 보존한다. 링크가 두 줄에 걸칠 때까지 글자를 키워 두 영역의 터치를 검증한다.


<a id="touch"></a>

## RN33 · 같은 자식을 네 방식으로 누르기

불투명 배경과 라벨이 있는 `View` 자식 하나를 둔다. 각 컨트롤에 횟수를 세는 동일한 `onPress`를 연결한다. [같은 지연 순서](react-native-value-cases.md#press)로 대기, 누름, 놓기, 바깥으로 끌기, 취소를 비교한다. 대상과 변한 레이어, 최종 횟수를 기록한다.

| 컨트롤 | 누름 확인 | 변경 확인 |
| --- | --- | --- |
| [`TouchableHighlight`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L163) | 색을 생략하면 밑색은 검정이고 활성 자식 불투명도 기본값은 `0.85`다. | 바깥 배경과 [복제 자식](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L290)을 비교한다. `Fragment`는 이 스타일 복제를 건너뛴다. 래퍼 크기도 본다. |
| [`TouchableOpacity`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L137) | 응답 권한을 받을 때 누르면 `0` ms, 다른 경로는 `150` ms를 요청한다. 놓을 때는 `250` ms다. | [애니메이션 래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L159)의 기본 목표는 `0.2`다. 스타일 불투명도를 `0.6`으로 두고 복귀 목표를 확인한다. 요청한 시간과 관측한 프레임은 따로 기록한다. |
| [`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L312) | 자식을 하나 복제한다. Android에서 접촉 위치와 눌림 상태를 갱신할 수 있다. | `useForeground`로 [배경과 전경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L374)을 바꿔 효과가 가려지는지 비교한다. iOS에서 이 도우미는 `null`을 반환한다. 핸들러는 별도로 검사한다. |
| [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L228) | 복제로 자식에게 [속성을 전달](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L278)한다. | 응답 속성을 전달하지 않는 중간 자식을 넣어 누름과 접근성 이름의 소실을 살핀다. 단일 요소 검사에 형제 자식 두 개도 넣어 본다. |

<a id="drawer"></a>

## RN34 · 탐색 서랍 열기

본문과 탐색에 서로 다른 라벨을 쓴다. Android의 [래퍼 둘](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L67)은 본문 다음에 서랍을 둔다. [관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L200)는 인덱스 `0`과 `1`을 받고 세 번째 직계 자식을 거부한다. 밀도 `2`에서 너비 `100.25`는 [반올림](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L114) 전 `200.5`이고 이 변환 결과는 `201` px다. 제약이 반영된 최종 너비는 따로 비교한다.

연결된 참조에 [`openDrawer`와 `closeDrawer`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L167)를 보낸다. 명령 시점, 이동 위치, [열림 또는 닫힘 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L136)를 비교한다. 서랍 `pointerEvents`가 `none`과 `auto` 사이에서 언제 바뀌는지 본다. 키보드를 띄운 채 반만 끌고 취소한다. `keyboardDismissMode`를 `on-drag`로 바꿔 반복하고 포커스와 키보드 닫힘을 따로 남긴다.

iOS의 [대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidFallback.js#L31)는 [일반 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/UnimplementedViews/UnimplementedView.js#L27)에 자식을 전달한다. 탐색 렌더 함수는 이 분기에 없고 열기와 닫기는 예외를 던진다. 개발판 테두리를 릴리스 빌드 및 [진행 표시 대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.js#L42)와 비교한다. 이 결과와 관측 자료 부재를 구분한다.
