[English](../en/react-native-model-cases.md) | [简体中文](../zh-CN/react-native-model-cases.md) | 한국어

# React Native 변환과 증빙 사례

[UI 지도](react-native-ui.md) · [스타일 입력](react-native-styles.md) · [변환](react-native-model.md) · [검증 범위](react-native-model-proof.md) · [사례](react-native-model-cases.md)

모든 사례는 제안이며 `unverified`다. 선언 입력·해석된 값·변환·버전이 있는 모델·배치·그려진 부분·OS별 독립 비교를 구분한다. 빌드, 자산, 글꼴, 상태, 배율, 방향과 이벤트 순서가 맞을 때만 관측을 연결한다. 각 비교에 [첫 화면 검사](react-native-screen-cases.md)를 적용한다.

<a id="rn115"></a>

## RN115 · 둥근 이미지 바깥쪽 채움

[`overlayColor`](https://reactnative.dev/docs/image-style-props)는 Android 입력이다. 대비되는 배경 위에 작은 불투명 로컬 이미지를 고정한다. 반경 `0`·`12`에 생략, 투명 검정, 불투명 빨강과 널 초기화를 각각 적용한다. [관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L181)가 널을 처리한다. 변화 원인을 정하기 전에 [둥글림 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L442)을 본다. 설정 부재, 기준 투명값과 유효 덮개를 분리한다.

[`cornerFillColor`](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22711)에서 [그리기 순서](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/box_paint.rs#L54), [기기 배율에 따른 안쪽 경계](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L24), [빈 영역이나 각진 모서리에서의 종료](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L46)를 따른다. `1×`·`2×`에서 모서리 마스크, 가장자리 평활화, 중앙과 외부를 비교한다. [색 셀](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L60814)은 공식 비교가 없다. iOS의 생략은 따로 둔다.

<a id="rn116"></a>

## RN116 · 착색과 이미지 맞춤·반복

투명한 구멍과 여러 색이 있는 직사각형 이미지를 쓴다. 맞춤을 고정하고 착색 후 해제한다. [Android 색 필터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L243), [모델 착색](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22728), [픽셀 조정](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/image_content.rs#L127)을 따른다. 알파와 착색되지 않은 영역을 본다. [색 예제 하나의 지원](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38348)으로 착색 해제·템플릿 처리·실제 원본 디코더를 확정할 수 없다.

착색을 유지하고 [`objectFit`과 `resizeMode` 충돌](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L303)을 비교한 뒤 우선하는 값을 뺀다. `repeat`의 [Android 타일 처리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ImageResizeMode.kt#L69)를 본다. [맞춤 규칙](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22716)에 이 키가 없다. 반복 원점·배율·잘림이 확인되면 빠진 의미로 남긴다. `cover`로 바꾸면 공백을 숨기게 된다.

<a id="rn117"></a>

## RN117 · 문단 여백과 기준선

[`includeFontPadding`](https://reactnative.dev/docs/text-style-props)의 생략, 참, 거짓, 초기화, 고정 줄 높이와 대체 글리프를 비교한다. Android의 [뷰 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L425)과 [문단 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L115)은 모두 참이다. [실제 문단 키](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1250), [배치 호출](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1047)과 [`fontExtentPadding`](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22899)을 확인한다. 두 글자 배율에서 위쪽, 첫 기준선, 마지막 하강부와 높이를 기록한다.

[공통 글꼴 지표 조건](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-layout/src/engine/text_rules.rs#L1307)은 [행렬에서 지원](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L39781)한 경우에도 확인한다. 글리프 범위가 없으면 배치가 막힐 수 있다. 사유와 선택한 글꼴을 남긴다. iOS에는 Android 여백을 강제하지 않고 글꼴 지표를 독립 확인한다.

<a id="rn118"></a>

## RN118 · 높이와 광원의 결합

Android에서 형제를 겹치고 [`elevation`](https://reactnative.dev/docs/view-style-props)을 `0`·`1`·`6`으로 비교한다. 같은 상자를 창 안에서 옮기고 상위 잘림을 바꾼다. [픽셀 변환과 양수 경계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L302), 그림자 범위, 가려짐과 터치 순서를 기록한다. 명시적인 쌓임 순서는 따로 둔다.

[규칙](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L24020)은 dp 값을 쓰고 `elevationLight`의 기본값을 `window`로 둔다. [길이 예제](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38120)는 근거가 있다. [광원 예제](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38316)는 [광원별 코드](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/light_shadow.rs#L34)가 있어도 공식 비교가 없다. 둘을 함께 적용한 플랫폼 기준이 필요하다. 광원 부재와 높이 영을 구분한다.

<a id="rn119"></a>

## RN119 · 복합 글자 장식과 굵기

[`underline line-through`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1049)부터 본다. [쓰기 규칙](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22948)은 결합 이름을 유지한다. [단일 장식 이름](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L7780)과 [두 장식의 그리기 테스트](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/decoration.rs#L1033)를 대조한다. 두 선의 위치·두께·색·스타일·글리프 교차·잘림을 확인한다. 행렬 이름 부재와 그리기 실패를 구분한다.

[굵기 표](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22880)에서 숫자 `700`, 문자열 `"700"`과 `bold`를 비교한다. 모두 [숫자 분류](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L6800)로 갈 수 있다. 실제 서체·대체·너비는 따로 확인한다. 누락 키 대조군으로 `semibold`를 쓴다. 대체 굵기를 지정하기 전 플랫폼에서 확정된 값을 요구한다.

<a id="rn120"></a>

## RN120 · 단계별 손실 보존

[첫 스위치](react-native-switch.md)에서 행의 플렉스 입력, 보이는 문구, 색, 손잡이, 소유자와 동작을 각각 추적한다. 방향 부재, 부적합한 단위, 잘못된 튜플과 네이티브 측정 누락에서 [수신 위치 조회](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/mod.rs#L224)와 [거절 처리](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/declarations/rejected.rs#L55)를 확인한다. 새 픽스처에 앞서 [기존 오류 사례](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/scripts/platforms/convert.test.mjs#L405)을 살핀다.

원천이 없으면 미확인으로 둔다. 미해결 채택값에는 사유가 필요하다. 어휘 밖의 확정 채택값은 `unmodeledStyle`에 둔다. 상태 전환, 접근성 동작이나 고유 크기 누락은 별도 기록한다. 확인된 그리기 실패는 사유와 함께 `unrenderable`로 표시한다. 뷰어가 그렸어도 독립 비교가 없으면 `unverified`다.
