[English](../en/react-native-gesture.md) | [简体中文](../zh-CN/react-native-gesture.md) | 한국어

# React Native 제스처 소유권·키보드·뒤로 가기

[UI 지도](react-native-ui.md) · [입력](react-native-actions.md#fields) · [터치와 창](react-native-gesture.md) · [애니메이션](react-native-motion.md) · [시스템 UI](react-native-system.md)

[RN12](react-native-value-cases.md), [RN22](react-native-event-cases.md), [RN35](react-native-window-cases.md)를 먼저 본다. 여기서는 신호, 시간과 소유권 검사를 더한다. 이벤트와 표시 프레임의 시계를 분리한다. 네이티브 결과는 모두 `unverified`다.

<a id="rn68"></a>

## RN68 · 누름, 유지와 해제

[길게 누르는 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Pressable/PressableExample.js#L163)와 [`Pressable`](https://reactnative.dev/docs/pressable)을 사용한다. [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L287)와 [`usePressability`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/usePressability.js#L32)를 추적한다. 처음에 설정이 없으면 처리기가 없을 수 있다. 생성된 뒤 null 설정은 재구성을 건너뛴다. 마운트 해제 시 대기 작업을 초기화한다. [신호 색인](../evidence/react-native/0.89.1/actions/signals.tsv)과 [해제 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L687)을 함께 본다. 응답자 ID 없는 해제는 조기 반환한다.

| 응답권 획득 후 입력 | 소스 예측 단위는 ms | 대조할 근거 |
| --- | --- | --- |
| [지연](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L462) | `unstable_pressDelay`는 `delayPressIn`으로 들어가며 최소와 대체값은 `0`이다. [길게 누르기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L471)는 여기에 최소 `10`을 더한다. 생략하면 `500`에서 첫 지연을 뺀 뒤 최솟값을 적용한다. | 첫 지연 `100`에 생략, `0`, `800`을 비교한다. 예상 만기는 `500`, `110`, `900`이다. 각 만기 직전·당시·직후에 작업 순서도 확인한다. |
| [이른 해제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L749) | 안쪽 비활성 상태에서 떼면 즉시 활성·비활성으로 갈 수 있다. 길게 누르는 처리기가 있고 안쪽에서 길게 누른 상태가 활성일 때 해제하면 일반 누름을 억제한다. | `onPressIn`, `onLongPress`, `onPress`, `onPressOut`을 따로 센다. 길게 누르는 처리기를 제거하고 반복한다. 강제 종료는 별도 경로다. |
| [비활성화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L781) | 남은 `minPressDuration`과 정규화한 `delayPressOut` 중 긴 쪽이다. [기본 최소 시간](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L257)은 `130`이다. | 활성화 후 `40`에 추가 지연 없이 뗀다. 남은 `90`을 확인한 뒤 만기 전 새 누름을 허용해 취소를 본다. |

<a id="rn69"></a>

## RN69 · 최초 터치와 유지 영역의 경계

1. 최초 터치에서 부모 잘림과 겹치는 형제 순서를 기록한다. 응답권 획득 뒤 [측정 사각형](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L846)을 `hitSlop`과 `pressRetentionOffset`만큼 확장한다. 기본 여백은 위·왼쪽·오른쪽 `20`, 아래 `30`이다. 한쪽 생략, 명시한 `0`, 각 변의 바로 안·위·밖을 검사한다. 경계는 포함하지 않는다. 측정 영역이 없으면 이동 검사를 일찍 끝낸다.
2. 내부에서 [활성 위치로부터 이동](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L502)을 정확히 `10`, 그보다 조금 더 준다. 뒤쪽만 기본 길게 누르기 취소 거리를 넘는다. 영역을 벗어나도 타이머가 취소된다. 해제 전 재진입을 본다. [클릭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L531)은 `pointerType`과 중첩 대상에 따로 억제 규칙이 있다. 포인터 누름을 중복 집계하지 않고 접근성 실행을 확인한다.


<a id="rn70"></a>

## RN70 · 드래그 소유권 상실

1. [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PanResponder/PanResponderExample.js#L21)는 `20`과 `84`에서 시작해 이동 변환을 적용한다. 시작과 이동을 허용하고 응답권 획득 시 누름을 표시하며 해제 시 지운다. 이 설정에는 강제 종료 콜백이 없다. 해제와 스크롤러의 인수를 비교한다. 취소 후 눌림 표시를 확인한다. 그리기와 터치 위치는 배치 상자와 따로 측정한다.
2. [`PanResponder`](https://reactnative.dev/docs/panresponder)에서 [협상](https://reactnative.dev/docs/gesture-responder-system), 대상, 캡처와 버블 결정을 기록한다. [요청 처리기 생략](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L423) 시 기본은 거짓이다. 응답권 획득 시 네이티브 응답자 차단과 [종료 허용](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L524) 기본은 참이다. [`stateID`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L411)는 관측한 식별자로 남긴다. 난수를 쓰므로 이것만으로 안정적인 원본 ID를 만들지 않는다.
3. 두 번째 손가락을 더하고 첫째를 뗀다. 응답권 획득 시 중심, 활성 수, [누적 변위와 속도](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L354), [같은 시각 이동 억제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Interaction/PanResponder.js#L497)를 비교한다. 다시 렌더한 뒤 새 응답자도 대조한다. 상태 초기화 전 소유자 콜백의 마지막 표본을 남긴다. 시간 차가 없으면 속도를 비교할 수 없다.

<a id="rn71"></a>

## RN71 · 열린 키보드의 크기 변경

[이벤트 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Keyboard/KeyboardExample.js#L35)와 [`Keyboard`](https://reactnative.dev/docs/keyboard)를 대조한다. 마지막 입력란에 초점을 두고 열기, 입력 패널 높이 변경, 회전과 닫기를 준다. 초점, [가림과 보정](https://reactnative.dev/docs/keyboardavoidingview), 스크롤 오프셋, 마지막 보이는 줄과 커서를 같은 좌표계에서 비교한다. `dismiss()`는 요청이다. [JS 캐시](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/Keyboard.js#L79)는 `keyboardDidShow`와 `keyboardDidHide`에서 갱신한다. 매 이벤트 후 `isVisible()`과 `metrics()`를 실제 경계와 비교한다.

- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTKeyboardObserver.mm#L122)에는 표시, 숨김과 프레임 변경의 전후 알림이 있다. [시작·끝 프레임, 이 앱에서 왔는지, 밀리초 지속 시간과 완화 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTKeyboardObserver.mm#L165)를 남긴다. 프레임 이벤트만으로 캐시된 표시 이벤트가 갱신되지 않을 수 있다.
- [Android 루트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/ReactRootView.java#L934)는 IME 표시와 시스템 바를 뺀 아래쪽 여백을 쓴다. 높이 변경으로 표시가 다시 나갈 수 있다. 여백이 없으면 검사를 건너뛸 수 있다. [지속 시간 `0`과 완화 `keyboard`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/ReactRootView.java#L1061)는 영이 아닌 시간이 필요한 [`scheduleLayoutAnimation`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/Keyboard.js#L146)으로 갱신을 예약하지 않는다.

<a id="rn72"></a>

## RN72 · 뒤로 가기, 모달과 소유자의 거부

[RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L124)는 활성 모듈이 있으면 하드웨어 뒤로 요청을 처리하고 없으면 거절한다. 다른 처리기 두 개, 같은 처리기 두 번으로 등록한다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/BackHandler.android.js#L23)는 참으로 평가되는 응답까지 최신 순으로 돈다. 아무도 처리하지 않으면 기본 경로로 위임한다. [등록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/BackHandler.android.js#L71)은 함수 동일성으로 중복을 막는다. 제거 후 대조하고 [모달](https://reactnative.dev/docs/modal)로 반복한다. [대화상자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L297)에는 자체 닫기 요청이 있다. [`BackHandler`](https://reactnative.dev/docs/backhandler)로 모달 닫힘을 확정할 수 없다. 수락·거부 후 표시, 뒤로 스택과 초점 복귀를 본다. [iOS 대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/BackHandler.ios.js#L26)는 동작 없는 메서드를 준다. iOS 닫기 제스처를 따로 둔다.
