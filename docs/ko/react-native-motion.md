[English](../en/react-native-motion.md) | [简体中文](../zh-CN/react-native-motion.md) | 한국어

# React Native 입력에서 표시 프레임까지의 움직임

[UI 지도](react-native-ui.md) · [입력](react-native-actions.md#fields) · [터치와 창](react-native-gesture.md) · [애니메이션](react-native-motion.md) · [시스템 UI](react-native-system.md)

각 [애니메이션](https://reactnative.dev/docs/animations)의 대상 노드, 속성, 시작값, 구동 방식, 기능 플래그, 시간 원점, 요청 지연, 표본 값, 네이티브 갱신과 표시 프레임을 기록한다. 배치, 그리기, 잘림과 터치 판정은 나눈다. 전·중·후와 중단 시점에 표본을 얻는다. 제안 검사이며 프레임 시점과 네이티브 시각 일치는 `unverified`다.

<a id="rn73"></a>

## RN73 · 실제 구동 경로 결정

1. [`Animated`](https://reactnative.dev/docs/animated)는 [래핑한 목록과 뷰 `6`개](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedExports.js#L24)와 구현 멤버 `25`개를 내보낸다. `Platform.isDisableAnimations`가 대역을 선택한다. [대역의 시간·스프링 애니메이션](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedMock.js#L93)은 끝 값을 설정하고 즉시 완료할 수 있다. 끝 값 일치로 움직임은 확인할 수 없다.
2. [구동 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/animated/NativeAnimatedHelper.js#L419)을 확인한다. 네이티브 강제에는 `animatedForceNativeDriver`, `cxxNativeAnimatedEnabled`, `useSharedAnimatedBackend`가 모두 필요하다. 그 외에는 명시한 `useNativeDriver`를 쓴다. 생략은 경고를 낼 수 있다. 네이티브 애니메이션 모듈이 없으면 JS로 돌아간다. [JS 시작 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/Animation.js#L74)은 이미 네이티브로 바꾼 노드를 JS 구동으로 재사용하면 거부한다.
3. [공유 백엔드 대체값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L589)은 `false`다. [iOS 안정판 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppDelegate/RCTReactNativeFactory.mm#L330)은 [`true`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsOverridesOSSStable.h#L33)를 적용한다. [Android 안정판 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/defaults/DefaultNewArchitectureEntryPoint.kt#L49)에도 [같은 재정의](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/internal/featureflags/ReactNativeFeatureFlagsOverrides_RNOSS_Stable_Android.kt#L16)가 있다. [예제 그룹](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AnimationBackendIndex.js#L19)은 두 네이티브 플래그를 본다. 어떤 행이 있는지 예측하기 전에 릴리스 수준과 실제 재정의를 남긴다.

<a id="rn74"></a>

## RN74 · 직접 예제가 있는 속성

- [네이티브 키 표](../evidence/react-native/0.89.1/actions/native.tsv)는 색 `10`개를 포함한 무조건 스타일 키 `34`개와 공유 백엔드에 달린 [배치 키 `45`개](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/NativeAnimatedAllowlist.js#L63)를 나눈다. 변환은 무조건 키 `12`개와 `shouldUseAnimatedObjectForTransform` 조건의 [`matrix`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/NativeAnimatedAllowlist.js#L134)다. 최상위 `scaleX`, `scaleY`, `translateX`, `translateY`를 변환 연산과 구분한다. [고정 인벤토리](../evidence/react-native/0.89.1/style/inventory.tsv)에 같은 이름의 직접 스타일 선언이 없다.
- [`AllAnimatedPropsExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AllAnimatedPropsExample.js#L129)의 숫자·색·반경·변환 배열과 [텍스트·이미지 스타일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AllAnimatedPropsExample.js#L256)을 센다. 예제 `41`행에서 구문 위치 `43`개, `transform` 컨테이너를 포함한 스타일 이름 `29`개와 변환 연산 `12`개다. 회전의 두 단위와 복합 행이 포함된다. 이 비교에서 보간 매개변수 `6`개는 제외한다. 조건부 배치 그룹, `filter`, 최상위 별칭 네 개와 조건부 행렬은 여기서 직접 일치하는 키가 없다.
- [요청한 반복](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AllAnimatedPropsExample.js#L34)의 실제 시작 기준 `0`, `750`, `1500`, `2250`, `3000` ms에서 표본을 얻는다. 불투명도, 텍스트 색, 이미지 색조, 회전 순서, 가림과 테두리 잘림을 본다. 너비로 이웃이 움직이는 사례를 따로 비교한다. 변환만으로는 픽셀이 이동해도 형제 배치가 유지될 수 있다.


<a id="rn75"></a>

## RN75 · 값 변경과 교체

[스칼라 훅](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/useAnimatedValue.js#L14), [좌표 쌍](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/useAnimatedValueXY.js#L14), [색](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/useAnimatedColor.js#L16)을 비교한다. 각각 참조에 인스턴스를 유지한다. 렌더 중 초기 입력 변경, 명시적 값 변경, 재마운트를 준다. [`setValue`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedValue.js#L142)는 활성 애니메이션을 멈춘다. [기본값과 오프셋](https://reactnative.dev/docs/animatedvalue)을 구분한다. 기본 `20`과 오프셋 `5`를 `flattenOffset`과 `extractOffset` 전후로 본다. 표시 합계는 `25`다. 오프셋이 남은 상태에서 초기화하고 중단 콜백의 반환값을 관측한다.

[`ValueXY`](https://reactnative.dev/docs/animatedvaluexy)는 [`left`와 `top`을 이동 변환과 비교](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedValueXY.js#L210)한다. [제스처 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/PanGestureExample.js#L42)를 사용해 두 축과 터치 원점을 보존한다. [색](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedColor.js#L145)은 테마 변경 시 채널 입력과 네이티브 색을 비교한다. 토큰 이름으로 채널을 추정하지 않고 해석된 프레임을 기록한다.

<a id="rn76"></a>

## RN76 · 시간, 속도와 안정화

| 구동 입력 | 고정판 기본값과 경계 | 독립 검사 |
| --- | --- | --- |
| [공통](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/Animation.js#L54) | `iterations=1`, `isInteraction`의 기본은 네이티브 사용 여부의 반대다. | 예약, 실행, 완료, 중단 `finished=false`, 마지막 표시 프레임을 나눈다. |
| [시간](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/TimingAnimation.js#L79) | `500` ms, 지연 `0`, `Easing.inOut(Easing.ease)`. 네이티브 프레임 생성은 지속 시간을 `1000 / 60`으로 나눠 반올림하고 끝점을 더한다. | `0`과 한 프레임 미만, 시작 보류와 지연 중 중단을 본다. 요청한 표본으로 주사율은 확정할 수 없다. |
| [스프링](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/SpringAnimation.js#L113) | 초과 억제 꺼짐, 속도와 지연 `0`, 변위와 속도 임계 각각 `0.001`이다. | 해석된 강성·감쇠·질량이 양수여야 한다. 다른 스프링에 의한 중단, 초과와 [두 정지 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/SpringAnimation.js#L345)를 본다. |
| [감속](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/DecayAnimation.js#L51) | 속도를 준다. 감속 기본은 `0.998`이다. [JS 정지 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/DecayAnimation.js#L105)는 이웃 값 차이가 `0.1` 미만일 때다. | 표본 간격과 부호를 바꾼다. 감속 `1`을 미해결 수치 경계로 검사하고 유한하지 않은 기하는 거부한다. |

[스프링 매개변수 그룹](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/SpringAnimation.js#L122)은 섞지 않는다. 물리 매개변수를 하나라도 주면 나머지 기본값은 강성 `100`, 감쇠 `10`, 질량 `1`이다. 탄성과 속도 계열은 `8`과 `12`다. 다른 경우 변환 전 장력과 마찰 기본값은 `40`과 `7`이다. 전부 생략한 경우와 물리 기본값 하나만 명시한 경우를 비교한다. 다른 분기를 선택한다.


<a id="rn77"></a>

## RN77 · 범위와 완화 함수 경계

1. [개발 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L463)가 [범위 검증](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L314)을 호출한다. `2`개 미만 입력, 길이 불일치, 감소 입력, 이웃 값이 같은 쌍과 무한 쌍 `[-Infinity, Infinity]`를 본다. 같은 입력은 순서 검사를 통과할 수 있다. 반복 지점 아래·당시·위의 값을 비교한다. 릴리스와 네이티브 동작은 따로 확인한다.
2. [보간](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L55)은 선형과 `extend`가 기본이다. 양쪽의 개별 선택이 공통 `extrapolate`보다 앞선다. 입력 `[0, 1]`, 출력 `[10, 20]`에서 `1.5`를 주면 연장은 `25`, `clamp`는 `20`, `identity`는 `1.5`가 예상된다. 단위, 색과 [네이티브 완화 표본](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L523)으로 반복한다.
3. [`Easing`](https://reactnative.dev/docs/easing)을 `0`, `0` 바로 위, `1` 바로 아래와 `1`에서 비교한다. [`step0`과 `step1`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/Easing.js#L67)은 각각 양수와 일 이상에서 바뀐다. [베지어](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/bezier.js#L51)는 두 x 제어점을 `[0, 1]`로 제한한다. 속성별 제한 전 초과를 보존한다. [영으로 나누기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedDivision.js#L48)를 나머지 연산의 영과 나눠 검사한다. JS 나눗셈 노드는 진단 후 `0`을 반환한다. [`diffClamp`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedDiffClamp.js#L55)는 직전 표본에 의존한다. 마지막 입력만으로 재현할 수 없다.

<a id="rn78"></a>

## RN78 · 이벤트와 조합

- [스크롤에 따른 이동](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/PressabilityWithNativeDrivers.js#L53)과 직접 제스처를 비교한다. [네이티브 이벤트 연결](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedEvent.js#L61)은 첫 인수의 `nativeEvent` 안에 연결이 필요하다. 리스너 시각은 별도다. 해제, 재마운트와 참조 교체 뒤 다시 본다. 응답자 둘째 인수로 그 네이티브 경로를 대신할 수 없다.
- [조합 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/ComposingExample.js#L47)를 중단한다. [순차 실행](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedImplementation.js#L347)은 미완료 결과에서 멈춘다. 병렬은 `stopTogether=false`가 아니면 형제도 멈춘다. 시차 실행은 인덱스로 시작을 늦춘다. [반복](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedImplementation.js#L505)의 기본은 `-1`과 `resetBeforeIteration=true`다. 제한된 시계에서 `0`, `1`과 두 번을 비교한다. 취소 때 부분 결과를 남긴다.


<a id="rn79"></a>

## RN79 · 마지막 프레임보다 빠른 배치 완료 알림

[`LayoutAnimation`](https://reactnative.dev/docs/layoutanimation)은 다음 배치에 적용한다. [비활성 경로와 콜백 시간](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/LayoutAnimation/LayoutAnimation.js#L60)을 본 뒤 [사전 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/LayoutAnimation/LayoutAnimation.js#L133)을 확인한다. 가속·감속은 `300` ms, 선형은 `500`, 스프링은 `700`에 갱신 감쇠 `0.4`를 요청한다. [Fabric 해석](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/animations/conversions.h#L167)에서 전체 시간과 단계를 나눠 기록한다. [비어 있지 않은 단계 객체](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/animations/conversions.h#L64)는 종류가 필요하며 생성·삭제는 속성도 필요하다. 갱신은 속성 해석을 건너뛴다. 생략, 빈 객체, 종류 누락과 잘못된 속성을 비교한다. JS 타이머가 나중에 울려도 [해석 실패](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/animations/LayoutAnimationKeyFrameManager.cpp#L118)를 보존한다.

[부모 변경 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Layout/LayoutAnimationExample.js#L166)는 전체 `300` ms, 생성·삭제 `1000`을 요청한다. [대체 타이머](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/LayoutAnimation/LayoutAnimation.js#L83)는 설정부터 `317` ms를 요청한다. 부모 변경이 실제 호스트 노드를 만들거나 지우는지 먼저 관측한다. 설정 시각, 마운트 변동, 실패, 첫 완료 출처, 시작 후 `300`과 `317`의 진행도와 `1000` ms까지 남은 변화를 기록한다. 타이머 실행만으로 네이티브 완료를 확정할 수 없다.
