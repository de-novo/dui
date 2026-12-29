[English](../en/react-native-accessibility.md) | [简体中文](../zh-CN/react-native-accessibility.md) | 한국어

# React Native 접근성 설정과 화면 상태

[환경](react-native-environment.md) · [제어 의미](react-native-event-cases.md) · [조회와 이벤트](../evidence/react-native/0.89.1/environment/accessibility.tsv) · [텍스트와 방향](react-native-metrics.md)

[공개 API](https://reactnative.dev/docs/accessibilityinfo)는 내용, 애니메이션, 대비, 초점과 동작 가능 시간에 영향을 줄 수 있다. 조회한 설정, 이벤트 값, 표시된 토글, 실제 네이티브 설정, [접근성 트리](https://reactnative.dev/docs/accessibility)를 분리한다. 아래 사례는 `unverified`다. 보조 기술을 실행하지 않았다.

<a id="rn64"></a>

## RN64 · 조회, 구독과 변경

표는 불리언 조회 `11`개, [이벤트 이름 `12`개](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L21), [iOS `10`개와 Android `7`개 연결](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L50)을 다룬다. `queryBranch`는 네이티브 조회 이름이나 JS 결과다. 연결이 없으면 [제거할 수 있지만 동작 없는 구독](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L457)을 준다. 모듈이 없으면 조회가 거부될 수 있다. 부재, 거부, 대기, 참과 거짓을 나눈다.

| 입력 | 구분할 것 | 화면·동작 검사 |
| --- | --- | --- |
| [화면 읽기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L353) | iOS VoiceOver와 Android 터치 탐색. `change`는 `screenReaderChanged`의 별칭이다. [접근성 서비스 전체](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L382)는 Android 별도 조회로 iOS에서는 거부한다. | 초점 순서, 그룹, 레이블, 역할, 상태와 동작을 확인한다. 별칭을 다른 상태로 세지 않는다. |
| [동작 줄이기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L101) | Android는 전환 배율의 쉼표를 소수점으로 바꿔 해석한다. `0`과 `0.0`이면 참이다. 누락과 잘못된 값은 거짓이다. [iOS 교차 페이드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L451)는 `14.0`부터 별도로 조회한다. | 실제 분기와 마지막 프레임을 추적한다. 교차 페이드 전용 변경 이름이 없으므로 복귀 후 다시 조회한다. |
| [회색조와 반전](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L123) | Android 회색조는 색상 교정 사용과 모드 `0`이 필요하다. 반전은 독립이다. [텍스트 고대비](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L210)는 iOS에서 거짓을 반환한다. | 컴포넌트 색, 합성 프레임과 외부에서 관측한 화면을 분리한다. 스크린샷에 표시 필터가 빠질 수 있다. |
| [iOS 특성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L425) | 굵은 글자, 더 어두운 시스템 색, 투명도 줄이기, 테두리와 교차 페이드 조회는 Android의 JS 경계에서 거짓을 반환한다. | 한 번에 설정 하나만 바꾼다. 글자 굵기, 줄바꿈, 초점 테두리, 반투명도와 실제 앱 반응을 비교한다. |

<a id="rn65"></a>

## RN65 · 두 레이블이 달라지는 경우

[첫 RNTester 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1508)는 거짓으로 시작해 마운트 때 일부 설정만 조회한다. [처리기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1536)는 전달된 불리언을 읽지 않고 로컬 상태를 뒤집는다. 버튼도 같은 처리기를 호출한다. [둘째 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1623)는 받은 값과 별도 비동기 조회를 쓴다. 처음부터 켜진 설정, 로컬 버튼 누름, 같은 이벤트 두 번과 늦은 조회 응답을 비교한다. 반영된 갱신마다 표시된 레이블을 기록한다. 로컬 레이블로 시스템 설정 변경을 추정하지 않는다. 중복 이벤트는 제안 입력이며 OS에서 관측하지 않았다.


**구체적인 불일치.** 둘째 예제가 [`prefersCrossFadeTransitionsChanged`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1573)를 전달한다. 고정한 두 플랫폼의 연결 표에 모두 없다. 최초 조회로 레이블이 채워져도 구독은 갱신을 전달하지 않는다. 설정 변경 후 재조회하고 다시 마운트한 경우와 비교한다. 첫 레이블이 일치해도 불일치를 남긴다.

<a id="rn66"></a>

## RN66 · 초점과 알림 읽기

1. 마운트된 때와 대상이 사라진 뒤 [초점을 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Accessibility/AccessibilityExample.js#L1375)한다. [JS 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L477)는 iOS의 `click`을 건너뛴다. [iOS 마운트 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L342)는 `focus`에 배치 알림을 보낸다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/fabric/FabricUIManager.java#L1404)는 `focus`, `windowStateChange`, `click`, `viewHoverEnter`를 연결한다. 수신자와 결과 초점을 따로 본다. 동작 처리기 실행을 추정하지 않는다.
2. [알림 옵션](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L512)의 생략, 대기와 중단을 비교한다. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAccessibilityManager.mm#L388)는 `queue`를 처리하고 `17.0`부터 `priority`에 `low`, `default`, `high`를 설정할 수 있다. `announcementFinished`와 성공 여부를 구분한다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L282)는 일반 메시지를 받고 관리자가 활성인지 확인한다. 실제 읽기는 보조 기술로 별도 관측한다.

<a id="rn67"></a>

## RN67 · 사라지는 동작

잠시 보이는 동작에서 입력 `2500.5` ms, 권장값, 소유자가 실제 예약한 시간, 마지막 사용 가능 프레임을 비교한다. [JS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/AccessibilityInfo/AccessibilityInfo.js#L536)는 iOS나 Android 메서드가 없을 때 원래 시간을 유지한다. [Android 네이티브](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/accessibilityinfo/AccessibilityInfoModule.kt#L298)는 정수로 잘라 API `29` 전에는 `2500`을 반환한다. 해당 버전부터 제어용 제한 시간을 요청하고 관리자가 없으면 `0`을 반환할 수 있다. 탐색 후 취소와 초점 유효성을 검사한다. API 응답만으로 동작 가능 시간은 확정할 수 없다.
