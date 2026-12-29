[English](../en/react-native-reference-text.md) | [简体中文](../zh-CN/react-native-reference-text.md) | 한국어

# 줄이 바뀔 때 React Native 텍스트 폭

[보관 파일과 좌표](react-native-reference.md#read) · [측정 영역](../evidence/react-native/0.89.1/reference/text.tsv) · [레이아웃 근거](react-native-layout-evidence.md)

<a id="rn97"></a>

## RN97 · 보이는 변화 측정

[예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextWidthModeExample.js#L23)는 같은 문구 순서를 가로 스크롤 뷰 두 개에 배치한다. 위는 `auto`, 아래는 `longest-line`을 요청한다. [스타일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextWidthModeExample.js#L68)에는 항목 최대 폭 `120`, 간격 `16`, 축소 허용, 글자 크기 `12`와 배경 `#ff8a80`이 있다. 이는 선언 입력이다. 아래 표는 저장된 물리 픽셀이다.

| 캡처와 행 | 첫째 표시 폭 | 둘째 가로 구간 | 둘째 표시 폭 | 셋째 표시 폭 | 간격 |
| --- | --- | --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-ios.png) `auto` | 323 | [371, 731) | 360 | 181 | 48 |
| iOS `longest-line` | 323 | [371, 674) | 303 | 238 | 48 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-android.png) `auto` | 103 | [119, 238) | 119 | — | 16 |
| Android `longest-line` | 103 | [119, 213) | 94 | 9 | 16 |

- 불투명한 배경과 정확히 같은 픽셀을 고른다. 연속된 행을 구한 뒤 각 띠 안에서 연속된 열과 항목별 행을 구한다. 글자가 배경을 덮으므로 픽셀 수와 사각형 넓이를 구분한다. 이 방식으로 `11`개 영역을 나눴다. Android 윗줄의 세 번째 영역은 보이는 표본이 없다. 실제 항목 크기는 알 수 없다.
- iOS 둘째 배경의 표시 폭은 `57`픽셀 줄고 셋째 시작도 `57`픽셀 앞당겨진다. Android 둘째 표시 폭 차이는 `25`픽셀이다. 윗줄 구간이 오른쪽 끝에 닿는다. 양쪽 모두 아랫줄 두 번째 항목이 아래 끝에 닿는다. 잘린 경계로 전체 폭, 기준선 아래 길이, 글리프 치수, 밀도나 앱 자체의 잘림을 추정하지 않는다.

<a id="rn98"></a>

## RN98 · 네이티브 판정 확인

[문단 변환](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L1145)은 `experimental_textWidthMode`를 받는다. [초깃값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/ParagraphAttributes.h#L52)은 `Auto`다. [잘못된 값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L214)은 진단과 조건 확인을 거치며 실행이 계속되면 자동 폭으로 돌아간다. 잘못된 입력과 오류를 따로 유지한다.

- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L560)는 뒤에 문자가 남은 자동 줄바꿈과 명시한 개행을 구분한다. 사용 영역을 측정하고 줄이 감긴 자동 폭에서 [컨테이너 폭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L592)을 취한다. 줄 수 제한과 뒤의 빈 줄은 따로 본다.
- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1338)는 `AT_MOST`와 `longest-line`에서 더 좁게 배치해 본다. [집계 줄 수를 제한하고 개행으로 끝나는 줄을 구분](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1779)한다. 가장 긴 실측 폭을 올림하고 최소 `1`픽셀로 둔다. 후보 폭이 더 작아야 한다. [채택 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1363)은 집계한 줄 수 일치다. 줄 수가 같아도 같은 위치에서 줄이 바뀌었다는 뜻은 아니다.

생략·명시한 기본값, 고정·상한 제약, 명시·자동 개행, 줄 수 제한, 말줄임, 방향 반전, 사용자 서체 로드와 글자 배율 변경을 비교한다. 두 스크롤 뷰의 오프셋을 고정한다. 같은 OS에서 줄별 범위, 기준선, 글자 진행 폭, 콘텐츠 경계와 전체 폭 대조군을 확보한다.

<a id="rn99"></a>

## RN99 · 공통 모델 경로 추적

1. [등록된 변환](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/rules/input/native.v1.json#L22738)은 [`textWidthBasis`](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-core/src/source_model/simple.rs#L597)에 `auto`를 `available`로 바꾸고 `longest-line`은 유지한다. 소스 존재와 최종 적용값을 남긴다. 선택 상태에서 이 변환이 실제로 나오는지 확인한다.
2. [리프 자동 크기](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/tree_build/leaf.rs#L422), [줄 영역](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/hugging_text.rs#L63), [행, 늘어남과 명시 폭 조건](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/hugging_text.rs#L94), [추가 배치](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/native_sizes.rs#L231)를 본다. 폭 지정과 늘어남을 따로 반복한다. [기존 테스트](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/tests/text_rules_layout.rs#L1002)는 공통 규칙을 다룬다. Android의 줄 수 조건은 독립 비교가 필요하다.
3. [GPUI](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/adapters/render-gpui/src/shared/layout_placed.rs#L184)는 이 속성을 배치에서 처리하는 항목으로 분류한다. 같은 버전 모델을 양쪽 뷰어에서 비교한다. 텍스트와 함께 다음 항목 시작점과 스크롤 범위도 본다. [저장된 Yoga 상자](react-native-layout-evidence.md)만으로 텍스트 결과를 입증할 수 없다. 이 사례의 모델 출력, 뷰어 프레임과 네이티브 일치는 `unverified`다.
