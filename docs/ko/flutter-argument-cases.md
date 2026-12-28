[English](../en/flutter-argument-cases.md) | [简体中文](../zh-CN/flutter-argument-cases.md) | 한국어

# Flutter 선언 시나리오

[인수 색인](flutter-arguments.md) · [읽기와 쓰기](flutter-argument-access.md) · [값 범위](flutter-enums.md) · [생성자 조회](flutter-construction.md)

Flutter 3.50.4용 제안 검사다. 다른 입력은 고정한다. 선택한 라이브러리, 타입, 멤버, 인수 순서, 소스 범위, 호출 타입, 대상 타입과 모드를 보존한다. 잘못된 호출은 호스트 실행 전에 공식 분석기로 판단한다. 유효하지 않은 호출은 렌더링 분모에서 뺀다. 유효한 입력은 값, 콜백, 시맨틱스, 출력을 독립 경로에서 관측해 비교한다. 실행과 렌더링은 미검증이다.

## 인수 식별과 생략

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| D01 | [`Offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L234) · (3, 4)에 단항 마이너스, (1, 2)를 빼는 이항 마이너스. | 무인수와 단일 인수 멤버를 분리한다. (−3, −4)와 (2, 2)를 비교한다. <a id="case-d01"></a> |
| D02 | [`CatmullRomSpline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L745) · 다른 라이브러리에서 `startHandle`을 주고 `_startHandle`도 시도한다. | 공개 레이블만 받는다. 비공개 필드는 목적지로 보존한다. <a id="case-d02"></a> |
| D03 | [`CupertinoPageRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L310) · `fullscreenDialog` 생략 후 false와 true를 준다. | 생략하면 [`PageRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L30)의 false를 따른다. 명시한 false도 구분한다. 선택된 전환과 뒤로 가기를 확인한다. <a id="case-d03"></a> |
| D04 | [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L508) · `insetPadding` 생략, 여백 0, 명시적 null을 비교한다. | 앞의 두 경우만 유효하다. 기하 결과를 인수와 연결하기 전에 플랫폼 분기를 확인한다. <a id="case-d04"></a> |
| D05 | [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L210) · `searchController`와 `textCapitalization`을 둘 다 생략한다. 각각 별도로 주고 각각 null도 시도한다. | 이 팩터리에서는 둘 다 명시적 null을 거부한다. 컨트롤러 소유권, 유효 키보드 설정, 유지한 검색어를 따로 추적한다. <a id="case-d05"></a> |
| D06 | [`NetworkImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1586) · 데이터를 가져오지 않고 [조건부 가져오기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L20)를 해석한다. | 공개 리디렉션, 선택한 대상, 대체 대상을 구분한다. 생략한 배율은 1.0인지 확인한다. 얻을 수 없는 이미지는 미해결로 둔다. <a id="case-d06"></a> |
| D07 | [`Gradient.sweep`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5226) · 선택 위치 인수 뒷부분을 생략하고 끝 각도 2π를 명시한 같은 인수열을 준다. | 변환 전에 라디안으로 비교한다. 시작 각도만 끝과 같게 바꾸고 엄격 부등식 검사를 본다. <a id="case-d07"></a> |
| D08 | [`LongPressGestureRecognizer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L283) · `postAcceptSlopTolerance`를 생략하고 null, 0도 준다. | 자체 null이 [상위 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L618)을 덮는다. 세 경우에서 수락 후 움직임을 비교한다. <a id="case-d08"></a> |

## 구현·값 범위·접근

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| D09 | [`RangeSliderThumbShape.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L102) · 기본 타입과 [`RoundRangeSliderThumbShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L822)를 통해 `thumb`과 `textDirection`을 생략한다. | 추상 계약과 null 가능 구현을 구분한다. 각각의 정적 타입을 통해 명시적 null을 시험한다. <a id="case-d09"></a> |
| D10 | [`ContentSensitivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L113) · 격리한 경계에서 서비스 응답 0, 3, 4, null을 준다. | `autoSensitive`, 명시적으로 지원하지 않는 특수값, 인덱스 오류, null 검사를 구분한다. 제공한 응답은 시험 입력으로 남긴다. <a id="case-d10"></a> |
| D11 | [`SelectionChangedCause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1266) · 소스 이름으로 `scribble`과 `stylusHandwriting`을 선택한다. | 열거형 값 하나와 이름 둘이다. 사용 중단과 선택 콜백은 따로 확인한다. <a id="case-d11"></a> |
| D12 | [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) · 생략, null, 0을 시도한다. 유효한 입력에 각각 8을 더한다. | 생략은 거부한다. 기준선 없음과 수치 결과 8을 비교해 레이아웃까지 보존한다. <a id="case-d12"></a> |
| D13 | [`TabBarScrollController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L884) · [`UniformType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5621)과 직접 생성을 비교한다. | 구체 final 클래스에는 암시적 생성자가 있다. 봉인 클래스의 직접 생성은 거부한다. 스크롤 상태 해석 전 연결 여부를 본다. <a id="case-d13"></a> |
| D14 | [`timeDilation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L45) · 격리하여 0, 현재 값, 다른 양수를 비교하고 원래 값으로 복원한다. | 활성 단언, 동일 값 종료, 스케줄러가 있을 때 기준 시점 재설정을 확인한다. 디버그 밖 [플랫폼 재정의](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106) 예외는 따로 대조한다. <a id="case-d14"></a> |
| D15 | [`RenderTransform.transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617) · 같은 행렬과 바뀐 행렬을 넣고 할당 후 호출자의 행렬을 바꾼다. | 조기 반환, 값 복사, 페인트·시맨틱스 무효화를 대조한다. 변환된 경계와 적중 검사를 각각 관측한다. <a id="case-d15"></a> |
| D16 | [`TextEditingController.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300) · 유효한 편집을 두 번 쓰고 잘못된 조합 범위를 준다. | 로컬 단언, 상속된 읽기, 동등성, 알림을 구분한다. 관측하지 않은 입력기 세션의 결과는 미검증이다. <a id="case-d16"></a> |
