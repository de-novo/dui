[English](../en/flutter-use-scenarios.md) | [简体中文](../zh-CN/flutter-use-scenarios.md) | 한국어

# Flutter 사용처 검증 시나리오

[참조 분류](flutter-consumers.md) · [필드 경로](flutter-field-review.md) · [디스패치](flutter-dispatch.md) · [공식 사례](flutter-sample-uses.md) · [불확실성](flutter-use-gaps.md)

제안 비교 사례다. 각 쌍에서 결정된 선언, 수신 인스턴스, 분기, 초기 트리, 상태 기록, 결과 프레임과 독립 대조를 보존한다. 한 번에 입력 하나를 바꾼다. 행에서 바꾸는 항목 외에 제약, 테마, 입력 순서, 지역, 글꼴, 배율과 프레임 시각을 고정한다. 원본 프레임이 없으면 미검증으로 둔다. 단언만으로 거부된 경우 릴리스 모드 관측을 분리한다.

## 식별과 디스패치

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| UC01 | [`Offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L118) · 같은 좌표를 두 번 주고 두 번째 좌표만 바꾼다. | 짧은 이름이 같아도 위치 인자, 실제 필드와 게터를 구분한다. 선언은 한 번 센다. |
| UC02 | [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) · 기준선 없음과 영을 비교한다. | 주 생성자, 표현 필드와 타입이 오프셋을 공유할 수 있다. 오프셋만으로 연결하지 않는다. 변환 후에도 없음을 보존한다. |
| UC03 | [`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907) · 같은 부모 아래 위젯을 바꾸고 글자 배율을 높인다. | 요소에 연결된 실제 위젯과 줄 수, 경계를 본다. 타입 호환 슬롯만으로 출현이 식별되지 않는다. |
| UC04 | [`Checkbox.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L410) · 선택을 전환하고 다시 구성한 뒤 키를 교체한다. | [요소 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5920), 상태 식별자와 체크 플래그를 분리한다. 생성과 빌드 횟수는 다를 수 있다. |
| UC05 | [`Tween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360) · 버튼 불투명도를 바꾸고 따로 호의 끝점을 바꾼다. | 공통 필드 식별자와 치환 타입을 보존한다. 이 `double` 수신자와 `Offset` 세터의 연결은 거부한다. |
| UC06 | [`ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386) · 명시 상위 호출과 다음 프레임을 따로 추적한다. | `super` 호출은 재정의에 대한 가상 호출 근거가 될 수 없다. 리소스 폐기를 별도 확인한다. |

## 외형과 기하

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| UC07 | [`AppBarThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) · `color`만, `backgroundColor`만, 둘 다를 차례로 준다. | 생성, [복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L496)와 [래퍼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90)를 비교한다. 디버그 충돌, 저장값과 최종 배경색을 기록한다. |
| UC08 | [`NavigationRailDestination`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1101) · 목적지 표시기의 색·모양을 레일과 테마와 다르게 준다. | 표시기를 끄고 켜며 [레일 우선순위](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L484)와 [전달](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L526)을 본다. 목적지의 같은 이름만으로 항목별 재정의를 확정하지 않는다. |
| UC09 | [`Stepper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1149) · 양 방향에서 `margin`과 `contentPadding`을 차례로 바꾼다. | [저장값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173), [수직 콘텐츠](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L797), [수평 콘텐츠](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L881)를 확인한다. 변경별 자식 경계를 비교한다. |
| UC10 | [`CupertinoTextFormFieldRow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L192) · 안쪽 여백과 접두부를 바꾸고 검증을 유발한다. | 캡처된 생성자 값을 행까지 추적한다. 필드 직접 읽기가 없어도 입력과 오류 사각형을 비교한다. |
| UC11 | [`CupertinoCheckbox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L419) · 폐기 예정 `inactiveColor`만 바꾼 뒤 상태별 `fillColor`를 구한다. | 위젯 필드, 상태별 색과 [페인터 대입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L468)을 분리한다. 활성·비활성 대비를 본다. |
| UC12 | [`RenderAnimatedSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L245) · 제약을 바꾼 뒤 같은 제약에서 배치 갱신을 요청한다. | 어느 [배치 진입점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2816)과 암묵 호출이 실제로 실행됐는지 본다. 보간 경계 비교 전 프레임별로 기록한다. |

## 상호작용과 접근성 의미

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| UC13 | [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1055) · `onTapMove`만 설정하고 이후 탭 콜백을 추가한다. | 인식기 생성과 [연결된 핸들러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1070)를 검사한다. [인식기 메서드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L778)만으로 위젯 전달을 확정할 수 없다. |
| UC14 | [`CupertinoTextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1604) · 필드에 포커스를 주고 바깥에서 누르고 움직이고 뗀다. 포커스 없이 반복한다. | [Material 인자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1723)와 두 Cupertino 생성자를 비교한다. 누름과 뗌을 [포커스 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5721)와 기본 동작까지 분리 추적한다. |
| UC15 | [`RawScrollbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1023) · 누름 지연을 영과 양수로 주고 즉시 끈다. | [손잡이 인식기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L2183)와 끌기 시작 시각을 확인한다. [페이드 시간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1477)은 따로 잰다. |
| UC16 | [`ButtonStyleButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) · 누름 콜백을 빼고 길게 누름은 유지한 뒤 둘 다 뺀다. | 갱신마다 활성, 포커스 가능성, 상태색과 안내 동작을 본다. 활성 버튼에 탭 콜백이 없을 수도 있다. |
| UC17 | [`ControlsDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L604) · 기본 컨트롤을 [예제 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35)로 바꾼다. | 누르기 전 두 콜백의 식별자, 각각의 동작과 재구성 후 부모가 고른 단계를 확인한다. |
| UC18 | [`SemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6629) · 버튼 속성을 설정하고 지운다. 의미 병합 후 반복한다. | [플래그 복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L3847), 노드 식별자와 동작 목록을 대조한다. 기기 관측이 없으면 음성 안내는 미검증이다. |

## 생명주기와 오탐 방지 대조

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| UC19 | [`YearPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) · 폐기 예정 초기 날짜만 바꾼 뒤 선택을 바꾼다. | 새로 선택했을 때 통지된 연도와 월을 비교한다. 다른 날짜 컨트롤의 초기화는 분리한다. |
| UC20 | [`RestorationBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L516) · `debugOwner`만 바꾸고 고정된 복원 데이터로 다시 시작한다. | 디버그 메타데이터, 복원값과 보이는 상태를 구분한다. 복원에 따른 변경 판정 전 데이터 변경을 대조한다. |
| UC21 | [`TwoDimensionalViewport`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L251) · 빌드 사이 한 축을 뒤집고 클립을 바꾼다. | [테스트 하위 클래스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L148)에서 생성과 [갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L168) 근거를 확인한다. 보이는 자식과 클립 경계 적중을 검사한다. |
| UC22 | [`TextFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L223) · 검증 오류를 반환하고 빌더를 바꾼 뒤 초기화한다. | 캡처된 빌더, 오류 위젯, 포커스와 접근성을 비교한다. 저장 [필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L586)만으로는 결과를 예측할 수 없다. |
| UC23 | [`RenderParagraph.text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L423) · 같은 내용, 의미만 변경, 더 큰 글꼴을 대입한다. | 비교 결과, 무효화와 실제 배치 작업을 따로 기록한다. 세터 쓰기 횟수만으로 기하를 예측할 수 없다. |
| UC24 | [`Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2921) · 겹치는 윤곽에 다른 채움 규칙을 적용한다. | 경로 값, 적중 검사, 원본 마스크, 변환 개념과 GPUI 결과를 비교한다. 독립 마스크가 없으면 픽셀은 미검증이다. |
