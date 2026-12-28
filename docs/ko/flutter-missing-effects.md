[English](../en/flutter-missing-effects.md) | [简体中文](../zh-CN/flutter-missing-effects.md) | 한국어

# Flutter 스타일 경로 누락과 실제 효과

[선언 23개와 소스 집계](flutter-missing-paths.md) · [기존 사례](flutter-style-gaps.md) · [변환](flutter-conversion.md) · [독립 대조](flutter-evidence.md)

각 절은 기존 사례에서 효과가 처음 사라질 수 있는 지점을 추적한다. 동일한 [Flutter `3.50.4`와 dui `deaec1f8c` 입력](flutter-missing-paths.md)을 쓴다. 수치는 계산값이나 검증 제안이다. 실제 프레임, 콜백, 네이티브 전달과 제품 지원은 미검증이다. 최종값이 같아도 입력과 소비자를 보존한다.


<a id="effect-h01"></a>

## [H01](flutter-style-gaps.md#case-h01) · 그리기 연산이 마스크를 사용하는가?

[`Paint.maskFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1575)는 `null`에서 지워지고 블러 시그마를 binary32로 저장한다. [엔진](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/paint.cc#L194)은 그리기 연산이 마스크를 받는지 확인한다. [블러 팩터리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/display_list/effects/dl_mask_filter.h#L53)는 유한한 양수만 허용한다. `3`에서 `normal`, `solid`, `outer`와 `inner`를 비교한다. 이어서 `0`, `−1`과 `1e-50`을 본다. 마지막 값은 binary32에서 `0`이 된다. 블러 설정이 읽혀도 엔진 마스크가 없을 수 있다.

[그리기 검증 경로](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/scripts/platforms/drawing.mjs#L153)는 [레이어 처리](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/scripts/platforms/layer-filters.mjs#L114)에 위임한다. 여기서 시그마 누락은 `0`이 되며 알 수 없는 스타일은 보고된다. [바깥 마스크 명령](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/scripts/platforms/layer-filters.test.mjs#L129)을 원본 도형 경계와 반투명 그리기에 대조한다. 도형 마스크, 이미지 필터와 그림자를 구분한다. 속성만 관측한 대조는 거부한다.

<a id="effect-h02"></a>

## [H02](flutter-style-gaps.md#case-h02) · 시스템 색상을 실제로 얻을 수 있는가?

[`SystemColor.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1703)의 기본값은 `null`이다. 값을 명시하면 그 인스턴스가 지원 상태가 된다. 고정한 모바일 라이브러리는 `platformProvidesSystemColors = false`다. [팔레트 항목](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1768)을 직접 읽으면 예외가 날 수 있다. [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L687)의 [요청 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L414)은 거짓이며 이 조건에서는 요청해도 [바뀌지 않는다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1829).

테스트의 직접 읽기 58건은 한 파일에 있다. [밝은 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/theme_data_test.dart#L586)와 [어두운 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/theme_data_test.dart#L792)의 건너뛰기 조건을 확인한다. [등록 목록](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/input/native-inputs/flutter.v1.json#L7418)에 팔레트 게터가 있다. 기능 제공 여부, 대소문자를 구분한 색 이름, 제공한 값과 선택한 대체값을 나눈다. 값 없음, 명시한 투명과 불투명, 미지원 팔레트 읽기를 시험한다.

<a id="effect-h03"></a>

## [H03](flutter-style-gaps.md#case-h03) · 커서를 드러낼 때 무엇이 움직이는가?

`scrollPadding` 생략, `0`과 비대칭을 비교한다. 기본값은 각 변 `20`이다. [Cupertino 폼 행](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L232) → [필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1621) 경로와 [드롭다운](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L1317), [검색 앵커](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1310) → [검색 바](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1826) 또는 [폼 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L284) → [Material 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1737) 경로를 추적한다. 모두 [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4613)로 이어진다. 이 예약 경로에는 렌더 객체, 유효한 선택과 연결된 스크롤 컨트롤러가 필요하다.

컨트롤이 있으면 [핸들 간격](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4633)이 아래 여백을 키울 수 있다. 핸들 높이 `24`, 앵커 Y `8`, [최솟값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/constants.dart#L19) `48`이면 핸들 기여분은 `24/2 − 8 + 48/2 = 28`이다. 요청한 `20`이 `28`이 된다. 선택을 접거나 반대로 하고 [선택 상자가 빈 경우](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4652)도 본다. 요청 사각형, 내부 스크롤과 상위 요소 이동을 레이아웃 여백과 구분한다.

<a id="effect-h04"></a>

## [H04](flutter-style-gaps.md#case-h04) · 어떤 전경색이 선택되는가?

[Flutter 컨트롤 파일](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/controls/flutter.v1.json#L69)에서 `/` 앞 첫 부분이 `$`와 정확한 역할 이름으로 구성된 문자열 값을 센다. 상속 파일은 제외한다. 네 이름 모두 [Android 테마 표본](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/controls/measured/flutter-theme.v1.json#L5)에도 있다. 토큰 참조는 소비 후보이다. 스킴 색 하나만 바꿔 원본과 비교한 뒤 컴포넌트를 재정의하고 우선순위를 확인한다.

| 역할 | 참조 | 첫 대조 |
| --- | --- | --- |
| [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L562) | 61 | 활성 채움 버튼 전경과 누름 오버레이에 로컬 스타일이 있는 경우와 없는 경우. |
| [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L746) | 0 | [Material 2](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L494)의 플로팅 작업 버튼. 여기서 [Material 3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L809)은 `onPrimaryContainer`를 선택한다. 기본색 일치가 차이를 숨길 수 있다. |
| [`onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L504) | 2 | 라벨이 있는 배지와 없는 배지. 텍스트 색과 오류 배경을 나눈다. |
| [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L551) | 212 | 비활성 채움 버튼 배경 불투명도 `0.12`와 전경 `0.38`. 원본 알파와 합성 순서를 보존한다. |

<a id="effect-h05"></a>

## [H05](flutter-style-gaps.md#case-h05) · 대체 전환을 선택했는가?

`popGestureInProgress`가 참이면 [공유](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L83)와 [전체 화면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L161) 분기가 예측 전환을 쓴다. 그 밖에는 `fallbackColor`가 각각 전방 페이드나 확대 전환으로 전달된다. 색이 없으면 테마 표면을 확인한다. [페이드 배경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L547)은 보조 애니메이션이 진행되지 않을 때 투명하다. [확대 전환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L673)에는 별도 진입 배경이 있다.

고정 표면에 구별되는 대체색을 준다. 코드로 닫기, 제스처 시작, 취소와 완료를 같은 시점에서 대조한다. 색은 전환 레이어와 단계에 묶는다. 운영체제의 제스처 전달은 [프레임워크 콜백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L253)과 독립적으로 확인한다.

<a id="effect-h06"></a>

## [H06](flutter-style-gaps.md#case-h06) · 키보드가 위치를 어떻게 바꾸는가?

[`MediaQueryData.viewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L312)는 물리 단위를 논리 단위로 바꾼다. [Scaffold](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3217)는 두 종류의 가장자리를 계산한다. 뷰 아래 여백이 `24`이고 크기 조정이 켜져 있으면 하단 인셋이 `0`에서 `300`으로 바뀔 때 `(minInsets.bottom, minViewPadding.bottom)`은 `(0, 24)`에서 `(300, 0)`이 된다. 조정이 꺼져 있으면 `(0, 24)`가 유지된다. 좌우와 위쪽 값은 따로 본다.

높이 `844`인 스캐폴드에 높이 `56`인 [도킹 버튼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button_location.dart#L590)을 둔다. 보정은 영이고 하단 바, 스낵바와 시트는 없다고 가정한다. 조정을 켜면 [콘텐츠 아래 경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L1087)는 `844 → 544`, 안전 여백은 `24 → 44`가 된다. 중간 계산값 `844 − 28 − 24 = 792`와 `544 − 28 − 44 = 472`를 대조한다. [최종 상한](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button_location.dart#L627)은 각각 `764`와 `744`이다. 상태별로 작은 값을 택하면 `Y = 764 → 472`이다.

[문맥 표](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/input/native-surroundings.v1.json#L6)는 `viewInsets`를 사실로 쓴다. [조회](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/adapters/native-map/surroundings.mjs#L91) 시 화면 정보에서 파생할 수 있다. [키보드 규칙](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/adapters/native-map/screen-insets.mjs#L34)은 [아래 여백](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/crates/dui-native-map/src/placement/viewport/insets.rs#L37)을 내고 [도구 모음 규칙](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/adapters/native-map/toolbar-places.mjs#L21)은 아래쪽 값을 읽는다. 버튼 위치는 별도로 확인한다. 키보드 오프셋을 두 번 적용하면 거부한다.

<a id="effect-h07"></a>

## [H07](flutter-style-gaps.md#case-h07) · 플로팅 커서는 어디까지 움직이는가?

[`floatingCursorAddedMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L326)은 왼쪽, 위, 오른쪽, 아래 순서다. 기본값은 `(4, 4, 4, 5)`다. 상자 `120 × 48`, 텍스트 `90 × 40`, 줄 높이 `20`일 때 [경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2456)는 `(−4, −4, 94, 25)`다. 여백이 영이면 `(0, 0, 90, 20)`이다. 너비와 높이는 작은 쪽을 쓰고 아래 경계에서는 선호 줄 높이를 뺀다.

[시작과 갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3881)을 따라간다. 원점 재설정을 끄면 기본 여백에서 `(120, 50)`은 `(94, 25)`로 [제한된다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2444). 원점 재설정을 켠 뒤 경계를 넘고 방향을 바꾼다. 원래 오프셋, 조정 원점, 제한된 오프셋, 선택한 텍스트 위치와 복귀 애니메이션을 커서의 그리기 폭과 나눠 보존한다.

<a id="effect-h08"></a>

## [H08](flutter-style-gaps.md#case-h08) · 루트에 적용하는 좌표 공간은 무엇인가?

빈 [`ViewConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L33)은 DPR `1`에서 크기를 영으로 고정한다. [`fromView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L40)는 물리 제약을 기기 배율로 나눠 논리 제약을 구한다. [레이아웃](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L201)은 논리 경계를 읽는다. [제출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L360) 시 논리 크기에 [배율을 곱하고 물리 제약을 적용한다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L97).

DPR `3`에서 고정 `1080 × 2400`은 `360 × 800`이 된다. 별도로 변환 메서드에 논리 `360 × 800`과 물리 너비 상한 `1000`을 준다. 높이 제한이 없으면 `1000 × 2400`이다. 두 공간의 제약, 배율과 루트 결과 크기를 남긴다. 두 번째 단독 검사만으로 실제 유효 구성을 추정하지 않는다.

<a id="effect-h09"></a>

## [H09](flutter-style-gaps.md#case-h09) · 일부 여백만 무한하면 언제 실패하는가?

[`InteractiveViewer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L73)와 [빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L118)의 기본값은 영이다. 자식 `200 × 100`, 여백 `(10, 20, 30, 40)`이면 [이동 경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L526)는 `(−10, −20, 230, 140)`이다. 변환한 뷰포트와 행렬을 기록한다. 경계 확장은 자식 레이아웃과 입력 영역과 구분한다.

단언을 켜면 한 변만 무한일 때 [생성 시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L99) 실패한다. 왼쪽과 위만 양의 무한이면 두 축의 합이 모두 무한이어서 그 검사를 통과할 수 있다. 영이 아닌 이동을 준다. [이후 사각형 단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L530)은 일부만 무한인 사각형을 거부한다. 네 변 모두 무한이면 [제한 없는 이동](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L577)이 가능하다. 릴리스 동작은 별도로 검증한다.

<a id="effect-h10"></a>

## [H10](flutter-style-gaps.md#case-h10) · 엔진이 받은 가장자리 값은 무엇인가?

Android에서 [API 29](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java#L739)와 [API 30 이상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java#L764)을 비교한다. DPR `3`에서 물리 오른쪽 인셋 `12`, 아래쪽 `36`을 준다. 고정한 [진단 문자열](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/renderer/FlutterRenderer.java#L1267)은 아래쪽 라벨에 오른쪽 값을 반복한다. [JNI 호출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/renderer/FlutterRenderer.java#L1324)과 [네이티브 전달](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/platform_view_android_jni_impl.cc#L410)은 두 값을 따로 넘긴다. 진단 한 줄만 근거로 삼으면 거부한다.

[디코딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L241)은 음수를 영으로 제한한다. 여기서 [MediaQuery](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L313)의 논리값은 오른쪽 `4`, 아래쪽 `12`로 예상된다. [구독자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1887)와 [변경 알림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2333)을 기록한다. 이 필드는 환경 정보다. 시스템 제스처 영역만으로 포인터가 가로채졌거나 앱에 여백이 생겼다고 볼 수 없다.

<a id="effect-h11"></a>

## [H11](flutter-style-gaps.md#case-h11) · 모서리 정보가 없는가, 직각인가?

[Android 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/renderer/FlutterRenderer.java#L1427)은 [미설정 표시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L85) `−1`이다. [API 31 이상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java#L848)은 모서리별 반경을 줄 수 있고 해당 모서리가 없으면 `0`을 쓴다. 단언이 켜지면 [디코딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L155)에서 일관성을 검사한다. 설정과 미설정이 섞이면 여기서 `ArgumentError`가 날 수 있다. [미설정 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L175)는 `null`을 반환한다. 네 값이 모두 영이면 객체가 존재한다.

왼쪽 위, 오른쪽 위, 오른쪽 아래, 왼쪽 아래 순으로 물리값 `(8, 0, 12, 4)`와 DPR `2`를 주면 논리값은 `(4, 0, 6, 2)`다. [MediaQuery](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L360)와 [dui 뷰 규칙](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/input/native-surroundings.v1.json#L383)의 [Rust 변환](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/crates/dui-native-map/src/flutter/defaults.rs#L279)은 각각 물리 반경에서 시작한다. 한쪽 결과를 다시 다른 쪽에 넣지 않는다. 실제 페이지 클립을 비교한다. 값이 없으면 [공유 전환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L531)은 [보간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L375)을 쓰고 [전체 화면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L712)은 `32`를 쓴다. 영을 명시하면 두 대체 분기를 모두 건너뛴다.

<a id="effect-h12"></a>

## [H12](flutter-style-gaps.md#case-h12) · 진단 라벨이 다시 그려졌는가?

[`SemanticsDebugger.labelStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L29)의 기본값은 검정, 글자 크기 `10`과 높이 `0.8`이다. [테스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/semantics_debugger_test.dart#L515)는 페인터 값을 확인한다. [그리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L311)는 시맨틱 노드로 자르고 왼쪽에서 오른쪽으로 읽는 라벨을 가운데 놓는다. 이 진단 오버레이를 앱 타이포그래피와 접근성 음성에서 분리한다.

소유자, 세대와 포인터를 고정하고 스타일만 바꾼다. [다시 그리기 조건](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L217)은 이 세 입력만 비교하고 스타일은 비교하지 않는다. [렌더 객체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L447)와 실제 픽셀을 확인한 뒤 포인터나 세대를 따로 바꾼다. 다른 원인으로 다시 그려질 수도 있다. 디버거를 끈 상태에서 공개 라벨과 동작을 검증한다.
