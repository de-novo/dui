[English](../en/flutter-boundaries.md) | [简体中文](../zh-CN/flutter-boundaries.md) | 한국어

# Flutter 경계값 사례

[고정 SDK와 값 범위](flutter-values.md)를 기준으로 한 비교 제안이다. 시험, 앱, 호스트를 실행하지 않았다. 각 행은 유효한 최소 구성에서 시작한다. 나머지 입력을 고정하고 한 번에 한 조건만 어긴다. 소스 조회, 생성, 빌드, 배치, 그리기, 시맨틱 출력, 이벤트를 구분한다.

- `A` · 디버그 검사식. 유효한 이웃값은 대상 모드에서도 반복한다. 검사를 통과해도 실제 사용 가능성은 별개다.
- `E` · 검사식 밖의 명시적 예외. 실제 분기와 예외 타입을 확인한다.
- `R` · 해석 또는 후속 사용. 값이 유효해지는 시점을 관측한다. 관측하지 못한 결과는 미확인으로 둔다.

## 상태와 편집

| ID | 근거 | 입력 | 판정 기준 |
| --- | --- | --- | --- |
| V01 · A + R | [`Slider`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L170) | `min = max = value = 1`, `onChanged` | 같은 경계는 범위 검사를 통과한다. 변경 처리는 폭이 있는 구간이 필요하다. 콜백, 비활성 스타일과 의미를 따로 비교한다. <a id="case-v01"></a> |
| V02 · A | [`RangeSlider`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L154) | `0…1`, `[0,1] / [1,0]`, `divisions = null / 0 / 1` | 두 끝점은 구간 안에서 순서대로 둔다. 분할 수를 주면 양수여야 한다. <a id="case-v02"></a> |
| V03 · A + R | [`LinearProgressIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L418) | `null / −0.1 / 0 / 1 / 1.1` | null은 미확정 진행이다. 유효 수치는 0…1로 제한된다. 값과 컨트롤러는 함께 지정할 수 없다. 명시적 최소 높이는 양수다. <a id="case-v03"></a> |
| V04 · A | [`SegmentedButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart#L134) | `segments = 0 / 1 / 2`, `selected = ∅ / {a} / {a,b}` | 항목이 필요하다. 빈 선택과 다중 선택 허용을 따로 확인한다. 원소가 있어도 ID 일치가 입증되지는 않는다. <a id="case-v04"></a> |
| V05 · A | [`DropdownButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L988) | `items = [] / [a] / [b] / [a,a]`, `value = a` | 목록이 비어 있지 않고 값이 null이 아니면 일치 항목은 정확히 1개다. 빈 목록은 따로 본다. <a id="case-v05"></a> |
| V06 · A | [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L249) | `minLines / maxLines = 1 / 1, 2 / 1, null / null` | 지정한 줄 수는 양수이고 순서가 맞아야 한다. 확장하려면 둘 다 null이어야 하고 가림 입력의 최대 줄 수는 1이다. <a id="case-v06"></a> |
| V07 · A + R | [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L249) | `obscuringCharacter`, `maxLength = null / −1 / 0 / 1` | 가림 문자 검사는 UTF-16 코드 단위 1개를 센다. 보조 평면 문자와 결합 문자열을 대조한다. 길이 무제한 표시는 0 및 생략과 다르다. <a id="case-v07"></a> |
| V08 · A | [`InputDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2783) | `label / hint / helper / prefix / suffix / error` | 각 슬롯에서 위젯만, 텍스트만, 둘 다 없음, 둘 다 있음을 비교한다. 같은 쌍의 위젯과 텍스트는 동시에 지정할 수 없다. <a id="case-v08"></a> |
| V09 · A | [`ListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L391) | `isThreeLine = true`, `subtitle = null / Widget` | 세 줄 배치에는 부제가 필요하다. 글자를 키워 잘림을 확인한다. <a id="case-v09"></a> |
| V10 · A | [`CupertinoTimerPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L2199) | `−1 s / 0 / 23:59:59 / 24 h`, `1 / 7 / 15` | 시작은 0 이상 하루 미만이다. 두 간격은 60의 양의 약수이고 초기 분·초도 각 간격에 맞아야 한다. <a id="case-v10"></a> |
| V11 · A | [`DatePickerDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L312) | `first = last`, `initial = null / first / first + 1d` | 날짜 단위로 정규화한 경계를 비교한다. 범위와 별도로 초기 날짜를 거부하는 조건을 확인한다. <a id="case-v11"></a> |
| V12 · A | [`TabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L110) | `length = 0 / 1 / 2`, `initialIndex = −1 / 0 / length` | 인덱스는 음수가 아니다. 상한 검사는 길이가 0이 아닐 때 적용된다. 이후 탭 사용은 따로 확인한다. <a id="case-v12"></a> |

## 배치·스크롤·합성

| ID | 근거 | 입력 | 판정 기준 |
| --- | --- | --- | --- |
| V13 · A + R | [`Positioned`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4927) | `left / right / width`, `top / bottom / height` | 축마다 2개를 주고 이어 3개를 모두 준다. 마지막은 위치 제약 위반이다. 가장 가까운 스택과 부모 데이터를 확인한다. <a id="case-v13"></a> |
| V14 · A | [`Container`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L255) | `color + decoration`, `clipBehavior ≠ none` | 색과 장식은 충돌한다. 클리핑에는 장식이 필요하다. 바깥·안쪽 여백은 음수일 수 없다. <a id="case-v14"></a> |
| V15 · A + R | [`FractionallySizedBox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3273) | `null / −0.1 / 0 / 1 / 1.5` | 지정한 비율은 음수가 아니어야 한다. 1을 넘을 수 있다. 제약, 넘침, 클리핑을 별도 확인한다. <a id="case-v15"></a> |
| V16 · A | [`SliverGridDelegateWithFixedCrossAxisCount`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L353) | `crossAxisCount = 0 / 1 / 2`, `childAspectRatio = 0 / 1` | 개수와 비율은 양수다. 간격과 명시적 주축 크기 0은 자체 하한 검사를 통과한다. <a id="case-v16"></a> |
| V17 · A + R | [`Table`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L120) | `baseline`, `[2,2] / [2,1]` | 기준선 맞춤에는 기준선이 필요하다. 행마다 다른 길이와 중복 행 키를 따로 시험한다. 크기 비교 전에 디버그 실패를 확인한다. <a id="case-v17"></a> |
| V18 · A | [`WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L81) | `baseline / aboveBaseline / belowBaseline / middle` | 앞 3개 정렬은 기준선이 필요하다. 글자 배율을 바꾼 뒤 기준선 위아래 높이를 비교한다. <a id="case-v18"></a> |
| V19 · A + R | [`ListView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1409) | `itemExtent / prototypeItem / itemExtentBuilder` | 크기 전략은 최대 1개다. 빈 목록, 음수 개수, 유한 항목 수를 넘는 의미 항목 수를 시도한다. 요청한 인덱스를 기록한다. <a id="case-v19"></a> |
| V20 · A | [`ListView.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1528) | `findItemIndexCallback / findChildIndexCallback` | 하나씩 준 뒤 둘 다 준다. 둘의 동시 지정은 허용되지 않는다. 순서 변경 뒤 구분자 위치와 항목 키를 나눈다. <a id="case-v20"></a> |
| V21 · A + R | [`ScrollView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L107) | `anchor = −0.1 / 0 / 1 / 1.1` | 구체 하위 클래스에서 양끝을 포함한 0…1 구간을 확인한다. 컨트롤러는 명시적 primary와, 내용 크기 맞춤은 중심 키와 충돌한다. <a id="case-v21"></a> |
| V22 · A | [`PageView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L751) | `scrollCacheExtent`, `allowImplicitScrolling` | 캐시 범위를 지정하면 양수 여부가 플래그와 같아야 한다. 각 플래그에서 0과 양수를 검사한다. <a id="case-v22"></a> |
| V23 · A + R | [`DraggableScrollableSheet`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L306) | `min / initial / max = 0 / 0.5 / 1` | 크기는 0…1 안에서 순서를 지킨다. 양수 스냅 시간, 가장자리 드래그, 스크롤 자식으로의 전달을 확인한다. <a id="case-v23"></a> |
| V24 · A + R | [`InteractiveViewer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L69) | `minScale = 0 / 0.8 / ∞`, `maxScale = 0.7 / 2.5 / ∞` | 최소는 유한 양수다. 최대는 무한대일 수 있지만 최소 이상이어야 한다. 유한·무한 경계 여백 혼합을 따로 검사한다. <a id="case-v24"></a> |

## 동작·접근성·네이티브 자식

| ID | 근거 | 입력 | 판정 기준 |
| --- | --- | --- | --- |
| V25 · A + R | [`Visibility`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L246) | `visible = false` | 의미 또는 상호작용 유지에는 크기 유지가 필요하다. 크기는 애니메이션, 애니메이션은 상태, 포커스 가능성도 상태 유지가 필요하다. 각 조건을 분리한다. <a id="case-v25"></a> |
| V26 · A + R | [`Opacity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L346) | `−0.1 / 0 / 0.5 / 1 / 1.1` | 0…1 밖은 자체 검사 실패다. 0에서는 포인터 차단 전후 그리기, 입력, 의미, 포커스를 비교한다. <a id="case-v26"></a> |
| V27 · A + R | [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L238) | `pan + scale`, `pan + vertical + horizontal` | 시작 콜백을 쓴다. 두 조합 모두 디버그 검사에서 충돌한다. 한 축 입력과 중첩 스크롤 취소는 따로 시험한다. <a id="case-v27"></a> |
| V28 · A | [`Dismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L102) | `secondaryBackground` | 보조 배경에는 기본 배경이 필요하다. 양방향으로 밀고 한 번은 확인을 거부한다. <a id="case-v28"></a> |
| V29 · A | [`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1721) | `label / value / hint` | 일반 문자열과 서식 문자열, 둘이 충돌하는 경우를 각각 비교한다. 의미 값과 표시 문구가 다를 수 있다. <a id="case-v29"></a> |
| V30 · A | [`SemanticsData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1105) | `textDirection = null / ltr / rtl` | 비어 있지 않은 레이블, 값, 힌트, 도움말을 하나씩 준다. 방향이 필요하다. 트리와 글리프 순서를 따로 본다. <a id="case-v30"></a> |
| V31 · A | [`SemanticsHintOverrides`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1663) | `onTapHint / onLongPressHint` | null, 빈 문자열, 내용이 있는 힌트를 비교한다. 빈 문자열은 자체 검사 실패다. 실제 음성은 기기 근거가 필요하다. <a id="case-v31"></a> |
| V32 · A | [`AndroidMotionEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L455) | `pointerCount = 2` | 좌표와 속성 목록을 각각 1개, 2개, 3개로 바꾼다. 두 길이가 모두 포인터 수와 같아야 한다. <a id="case-v32"></a> |
| V33 · A + R | [`AndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L76) | `creationParams / creationParamsCodec` | 매개변수를 주면 코덱이 필요하다. `UiKitView`에서도 반복한다. 자식 사각형과 네이티브 입력 전달, 접근성을 나눈다. <a id="case-v33"></a> |

## 그리기와 시간

| ID | 근거 | 입력 | 판정 기준 |
| --- | --- | --- | --- |
| V34 · A + R | [`BorderSide`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L69) | `width = −1 / 0 / 1` | 두께는 음수가 아니다. 실선에서 0은 헤어라인이다. 테두리 없음과 여러 픽셀 배율에서 비교한다. <a id="case-v34"></a> |
| V35 · A | [`LinearBorderEdge`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/linear_border.dart#L38) | `size = −0.1 / 0 / 0.5 / 1 / 1.1` | 양끝을 포함한 0…1 구간이다. 부분 경계선의 정렬과 양끝 잘림을 비교한다. <a id="case-v35"></a> |
| V36 · A | [`BoxDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L93) | `backgroundBlendMode` | 혼합 모드에는 색 또는 그라디언트가 필요하다. 이미지만 있는 경우와 두 입력을 각각 더한 경우를 비교한다. <a id="case-v36"></a> |
| V37 · E | [`ImageFilter.matrix`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4391) | `15 / 16 / 17` | 행렬 길이가 16이 아니면 `ArgumentError`가 발생한다. 유효 입력은 변환 순서·샘플링을 별도로 확인한다. <a id="case-v37"></a> |
| V38 · A + E | [`Vertices.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6725) | `positions.length = 5 / 6` | 위치 수가 홀수면 `ArgumentError`가 발생한다. 좌표가 6개일 때 색을 주면 3개, 텍스처 좌표를 주면 6개다. 잘못된 인덱스는 검사식을 켜고 따로 시험한다. <a id="case-v38"></a> |
| V39 · A + E | [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L265) | `colorSchemeSeed / colorScheme / primaryColor` | 디버그에서 시드와 명시적 색 구성표, 기본색 또는 색 견본은 충돌한다. 별도로 null이 아닌 잘못된 앱 바 테마 타입은 `ArgumentError`를 일으킨다. <a id="case-v39"></a> |
| V40 · A | [`TweenSequence`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L53) | `[] / [1] / [1,3]` | 항목이 있고 총 가중치가 양수여야 한다. 항목마다 양수도 검사한다. 정규화 시간 0.25 전후를 비교한다. <a id="case-v40"></a> |
| V41 · R | [`Interval`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L176) | `begin / end = 0 / 1, 0.5 / 0.5, 0.8 / 0.2` | 변환 시 디버그에서 0…1 범위와 순서를 검사한다. 양끝이 같은 경우를 포함해 시간축 내부를 샘플링한다. 생성만으로는 이 조건을 놓친다. <a id="case-v41"></a> |
| V42 · A | [`SpringDescription.withDurationAndBounce`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L70) | `0 / 999 / 1,000 µs` | 정수 밀리초 값이 양수여야 한다. 1밀리초 미만의 양수 시간도 검사에 실패한다. <a id="case-v42"></a> |
| V43 · A | [`DrivenScrollActivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L696) | `0 / 999 / 1,000 µs` | 앞 사례와 대조한다. 여기서는 시간 자체가 양수여야 한다. 취소, 최종 위치와 뒤이은 관성 운동을 기록한다. <a id="case-v43"></a> |

## 결과 기록

각 입력을 생략 또는 유효한 이웃값과 짝지어 비교한다. dui를 보기 전에 독립 기준의 예상 관측값을 기록한다. 차이가 네이티브 자식, 외부 글꼴, 실제 키보드, 비동기 콜백, 접근성 서비스에만 있다면 해당 부분은 미확인으로 둔다. 반영·거절되는 변경은 [연결 흐름](flutter-scenarios.md)을 따른다.
