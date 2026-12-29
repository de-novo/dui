[English](../en/flutter-screen-input.md) | [简体中文](../zh-CN/flutter-screen-input.md) | 한국어

# Flutter 터치, 내용과 다음 동작

[화면 영향](flutter-screen-effects.md) · [부위](flutter-screen-parts.md) · [값](flutter-screen-values.md) · [상태](flutter-screen-states.md) · [표](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

모든 입력 이름과 공식 출처는 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)에 있다. 아래는 그룹마다 한 입력을 예로 든다. 해당 입력을 쓰는 요소가 화면에 있거나 다음 동작을 바꿀 때만 효과를 확인한다. 새 비교는 모두 `unverified`다.

## 발생한 동작

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi55"></a> FI55 | 5 | [`SystemContextMenu.anchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L93) | 문맥 메뉴를 요청하고 닫은 후 선택을 옮겨 다시 연다. 요청 기준점, 앱 메뉴 동작, 실제 표시와 포커스 복귀를 비교한다. 운영체제 메뉴 내용은 독립 근거가 필요하다. |
| <a id="fi56"></a> FI56 | 7 | [`Dismissible.direction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L153) | 허용 축과 직각 방향으로 끈다. 취소, 거절, 수락을 한 번씩 한다. 항목 식별자, 방향, 대상 지역 위치, 피드백, 최종 목록 순서를 남긴다. 전달 데이터는 보이는 결과만 기록한다. |
| <a id="fi57"></a> FI57 | 23 | [`PointerEvent.position`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L316) | 변환한 자식을 두 손가락으로 확대하고 회전한다. 대응하는 지역 점, 배율, 회전을 처음과 마지막 프레임에서 비교한다. 위치와 속도 표본은 대상이나 최종 이동을 바꿀 때만 쓴다. |
| <a id="fi58"></a> FI58 | 9 | [`GestureDetector.behavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1007) | 겹친 영역의 빈 모서리와 불투명 자식을 누른다. 자식 위임, 불투명, 반투명 입력 판정과 제스처 승자를 따로 본다. 플랫폼 뷰는 [인식기 타입 집합](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L49)과 실제 처리 주체를 확인한다. |
| <a id="fi59"></a> FI59 | 1 | [`TooltipVisibility.visible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip_visibility.dart#L40) | 도움말을 숨긴다. [계약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip_visibility.dart#L21)은 의미 유지를 언급한다. [빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L540)는 표시 분기 안에서 도움말 문구를 준다. 의미 제외를 켜고 끄며 자식 자체 라벨과 도움말 문구를 따로 검증한다. |
| <a id="fi60"></a> FI60 | 5 | [`GlowingOverscrollIndicator.axis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overscroll_indicator.dart#L129) | 축 방향마다 양 끝을 넘어 스크롤한다. 당긴 거리를 고정해 선두 빛 효과나 늘어남을 보고 놓은 뒤 정지까지 기다린다. 플랫폼에 따라 효과가 달라져도 내용 순서를 유지하는지 확인한다. |

## 화면에 남는 것

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi61"></a> FI61 | 5 | [`MaterialApp.color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L529) | 앱 전환기 색은 일반 앱 내부 배경에서 뺀다. 앱 테마를 고정하고 메타데이터만 바꾼다. 같은 색을 표면에서도 쓰면 별도 경로를 추적한다. |
| <a id="fi62"></a> FI62 | 7 | [`LeaderLayer.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2503) | 기준 레이어를 옮기고 조상을 스크롤한다. 같은 프레임에 지역·전역 오프셋, 변환한 휠 자식, 표 셀 인덱스를 남긴다. 추종 요소와 입력 영역이 한 번만 움직이는지 본다. |
| <a id="fi63"></a> FI63 | 4 | [`SelectableText.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/selectable_text.dart#L275) | 빈 글자, 긴 글자, 양방향 글자를 쓴다. 일반형과 선택형을 비교한다. 숫자를 유지하고 범위 라벨만 바꾼다. 잘림, 선택할 글자, 읽히는 값을 따로 검증한다. |
| <a id="fi64"></a> FI64 | 8 | [`ScrollView.primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L229) | 중첩 스크롤 두 개에서 주 대상 참, 거짓, [상속 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L517)을 비교한다. 스크롤 동작 뒤 어느 컨트롤러가 움직였는지 본다. 명시 컨트롤러와 주 대상 참을 함께 주면 [단언 사례](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L131)다. |
| <a id="fi65"></a> FI65 | 1 | [`CupertinoSlider.divisions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L211) | 4등분하고 정규화한 끌기 0.62, 0.63을 순서대로 준다. [반올림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L478)하면 0.5, 0.75다. [부모 반영](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L236), 같은 값, 비활성, [접근성 단계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/slider.dart#L622) 0.25를 비교한다. 연속형 null과 잘못된 0도 대조한다. |
