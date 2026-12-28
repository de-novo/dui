[English](../en/react-native-switch.md) | [简体中文](../zh-CN/react-native-switch.md) | 한국어

# React Native 스위치의 상태 소유자부터 네이티브 뷰까지

[UI 지도](react-native-ui.md) · [프로젝트와 CLI](react-native-screen.md) · [스위치 경로](react-native-switch.md) · [화면 시나리오](react-native-screen-cases.md)

[`Switch`](https://reactnative.dev/docs/switch)는 부모가 값을 제어한다. 캡처할 때는 소유자의 값 확정과 그에 따른 네이티브 뷰의 안정화를 확인한다. 요청값, 이벤트 데이터, 소유자 상태, 최종 네이티브 값, 접근성 상태와 픽셀은 독립적으로 관측한다. 아래는 [고정 판본](react-native-screen.md#pins)의 소스로부터 예상한 경로다.

<a id="ownership"></a>

## 두 조작부의 식별 기준

| 인스턴스 | 값 소유자 | 이웃 문구 | 트랙 입력 |
| --- | --- | --- | --- |
| [`on-off-initial-off`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L55) | `falseSwitchIsOn` | `on-off-initial-off-indicator` | `false` → `purple`, `true` → `yellow` |
| [`on-off-initial-on`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L70) | `trueSwitchIsOn` | `on-off-initial-on-indicator` | 생략, 기기에서 확인 |

[초기 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L44)는 행 순서로 `(false,true)`다. 각 콜백이 자기 필드를 바꾼다. [옆 문구](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L19)는 같은 필드에서 `Off` 또는 `On`을 읽는 별도 텍스트 노드다. 화면 문구, 자동화 ID, 접근성 이름과 읽어 주는 값은 다를 수 있다. 이름 부재를 포함해 각각 기록한다.

[행 배치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L25)는 `row`, `space-between`, `center`와 `marginBottom` `10`을 요청한다. 행 바깥 경계, 조작부 배치 상자, 그려진 손잡이, 터치 영역, 문구 기준선, 간격과 마지막 여백을 측정한다. 방향·잘림·밀도·픽셀 반올림과 상위 여백을 남긴다. 글이 길어지면 줄 수가 늘기 전에 간격이 줄어들 수 있다.

<a id="control"></a>

## 탭이 반영되거나 거절되는 경로

1. [JS가 변경을 받는다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L203). 지정된 경우 `onChange`에 이벤트가 먼저 전달되고 `onValueChange`에 네이티브 불리언이 전달된다. 다음으로 래퍼가 네이티브 값을 기록한다. `basic`은 두 번째 콜백만 지정한다. 반복 데이터와 발생 호스트 식별자를 남긴다.
2. [배치 효과](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L211)에서 `value === true`와 마지막으로 보고된 비어 있지 않은 네이티브 값을 비교한다. 다르고 `setNativeProps`가 있는 참조가 살아 있으면 Android에서는 `setNativeValue`, iOS에서는 `setValue`를 요청한다. 재이벤트 발생과 애니메이션 완료는 따로 확인한다.
3. [비활성 우선순위](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L231)는 `false`도 포함한 명시 `disabled`가 `accessibilityState.disabled`보다 앞선다. 후자만 있으면 Android는 계산한 `enabled`를 받고 iOS는 조정한 접근성 상태와 원래 `disabled`를 받는다. 네이티브 활성 여부·실제 동작·보조 기능 결과를 분리해 본다. 두 분기의 기본 역할은 `switch`이며 처음 응답자가 되기를 요청하고 종료에는 반대한다.

<a id="platform"></a>

## 네이티브 측정과 효과 대조

| 근거 | iOS | Android |
| --- | --- | --- |
| 크기 | [메인 스레드에서 고유 크기 캐시](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Base/RCTUtils.mm#L422) 후 [섀도 측정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/switch/iosswitch/react/renderer/components/switch/IOSSwitchShadowNode.mm#L22)에서 너비에만 `2`를 더한다. | [측정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L108) 때 새 조작부, `showText=false`, 두 축 `UNSPECIFIED`, 픽셀에서 DIP 변환을 쓴다. |
| 스타일 | [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L264)가 호출자 스타일 앞에 `alignSelf: flex-start`를 둔다. 선택 입력 `ios_backgroundColor`는 반경 `16`과 함께 뒤에 온다. [트랙별 색과 손잡이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L86)는 따로 본다. | [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L238)가 `on`, 각 트랙 색, 현재 색과 손잡이 색을 전달한다. [상태별 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitch.kt#L93)은 체크 여부에 의존한다. |
| 확정 | [첫 값은 애니메이션 없이, 이후 변경은 애니메이션으로 반영](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L76)한다. [복귀 명령](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L140)도 애니메이션을 요청한다. | [로컬 변경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitch.kt#L32) 후 [JS 동기화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitch.kt#L84)까지 다음 변경을 제한한다. [프로그램에 의한 갱신](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L128)은 리스너를 잠시 뗀다. |
| 동작 | [값이 같거나 발신기가 없으면](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L109) 이벤트가 중단된다. [안쪽 `UISwitch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L123)가 접근성 요소다. | [활성 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L49), [리스너 전달](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/switchview/ReactSwitchManager.kt#L138), 표면·태그와 네이티브 체크 상태를 확인한다. |

dui에는 [소유자와 동작](react-native-events.md), 플랫폼별 단위가 있는 고유 크기, 배치 상자, 트랙, 손잡이, 배경, 전환 단계와 의미를 보존한다. 미확정 플랫폼 색은 미해결로 둔다. 목적지가 없는 확정 스타일은 `unmodeledStyle`로 남기고 누락된 역할·동작·측정값은 별도 기록한다. 색이 맞는 사각형만으로 네이티브 조작부를 검증할 수 없다.
