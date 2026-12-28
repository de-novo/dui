[English](../en/flutter-widget-context.md) | [简体中文](../zh-CN/flutter-widget-context.md) | 한국어

# Flutter 콘텐츠, 접근성, 환경 대조

[입력 지도](flutter-widget-roles.md) · [상태와 이벤트](flutter-widget-state.md) · [스타일과 레이아웃](flutter-widget-paint.md) · [콘텐츠와 환경](flutter-widget-context.md) · [소유 타입](flutter-widget-lookup.md)

[dui `4030b7f3f`](https://github.com/de-novo/dui/tree/4030b7f3fc09b2b67aa53529f0a394f6e8d767af) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[입력 지도](flutter-widget-roles.md)의 `check`와 정확한 생성자를 고른다. 수에는 보조 타입도 포함한다. 각 행은 링크한 위치의 대조 제안 한 가지다. 같은 그룹의 다른 위치에는 해당하는 관점만 적용하고 각각의 [기본값](flutter-input-paths.md)과 [조건](flutter-predicates.md)을 따른다. 실행하지 않은 대조안이다.

## 콘텐츠

| `check` | 입력 | 예와 위치 | 변경과 독립 근거 |
| --- | --- | --- | --- |
| <a id="check-slot"></a> `slot` | 646 | [`Ink.new(child)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L158) [`sdk21699.7`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 장식과 제약을 고정한다. 자식 생략, 크기 0, 고유 크기를 비교한다. 슬롯 식별자, 크기 기여분, 그리기 순서를 기록한다. |
| <a id="check-items"></a> `items` | 132 | [`Row.new(children)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5734) [`sdk38554.9`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 빈 목록, 키가 있는 자식 두 개, 역순을 시도한다. 원본 순서, 마운트된 객체 식별자와 순회 순서를 구분한다. |
| <a id="check-part"></a> `part` | 2 | [`CupertinoTextSelectionToolbarButton.buttonItem(buttonItem)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_selection_toolbar_button.dart#L51) [`sdk05772.2`](../evidence/flutter/3.50.4/widget-inputs/cupertino.tsv) | 복사 항목과 사용자 지정 레이블을 차례로 쓴다. 현지화된 문구, 활성 동작과 콜백을 직접 구성한 버튼과 대조한다. |
| <a id="check-builder"></a> `builder` | 148 | [`ListView.builder(itemBuilder)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1421) [`sdk44726.12`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 개수를 정하고 작은 뷰포트를 둔다. 스크롤 전후 호출한 인덱스와 반환 자식을 기록한다. 캐시, 그리기, 미요청 인덱스를 구분한다. |
| <a id="check-payload"></a> `payload` | 4 | [`Draggable.new(data)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L188) [`sdk39337.4`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 같은 자식에 서로 다른 식별값을 사용한다. 허용 타입, 전달값, 수신처를 확인한다. 시각 변화는 실제 사용하는 빌더에 따라 확인한다. |
| <a id="check-content"></a> `content` | 83 | [`Text.new(data)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L508) [`sdk46334.1`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 빈 문자열, `A`, 방향이 섞인 여러 줄 문자열을 비교한다. 원문, 스팬, 조판한 줄, 명시적 접근성 재정의를 구분한다. |
| <a id="check-source"></a> `source` | 30 | [`Image.asset(name)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L711) [`sdk41097.1`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 두 장치 배율에서 로컬 에셋 키를 찾는다. 번들, 선택된 변형과 누락 처리를 기록한다. 바이트가 없으면 미확정으로 둔다. |
| <a id="check-delivery"></a> `delivery` | 10 | [`Autocomplete.new(optionsBuilder)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/autocomplete.dart#L63) [`sdk08818.2`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 검색 두 개를 보내고 먼저 요청한 결과를 나중에 반환한다. 빈 결과도 포함한다. 요청, 반환 항목, 표시 항목, 확정한 선택을 비교한다. |
| <a id="check-decode"></a> `decode` | 43 | [`Image.memory(scale)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L784) [`sdk41123.3`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 원본 픽셀을 고정하고 지정 너비 없이 배율 `1`과 `2`를 비교한다. 고정 제약에서도 반복한다. 디코딩 크기, 고유 크기, 그려진 사각형을 기록한다. |

## 접근성

| `check` | 입력 | 예와 위치 | 변경과 독립 근거 |
| --- | --- | --- | --- |
| <a id="check-access"></a> `access` | 280 | [`Semantics.new(label)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7855) [`sdk38812.39`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 레이블이 있는 자식에 부모 레이블을 더한다. 병합과 명시적 자식을 비교한다. 노드 식별자, 레이블, 플래그, 순서, 영역을 기록한다. |
| <a id="check-accessevent"></a> `accessEvent` | 44 | [`Semantics.new(onTap)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871) [`sdk38812.55`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 가능한 접근성 동작을 확인한다. 접근성 탭과 포인터 탭을 별도로 보낸다. 콜백, 초점, 다음 접근성 갱신을 비교한다. |
| <a id="check-tip"></a> `tip` | 23 | [`InputChip.new(tooltip)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_chip.dart#L112) [`sdk21999.17`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 짧은 문구와 긴 문구를 쓴다. 호버, 길게 누르기, 접근성 노출을 비교한다. 도달한 경우 지연, 오버레이 배치, 닫기를 기록한다. |

## 환경과 플랫폼

| `check` | 입력 | 예와 위치 | 변경과 독립 근거 |
| --- | --- | --- | --- |
| <a id="check-platform"></a> `platform` | 46 | [`AndroidView.new(viewType)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L78) [`sdk43108.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 뷰 종류를 고정하고 맞는 코덱으로 생성 인자를 변경한다. 생성 요청, 플랫폼 응답, 실제 표면, 입력 전달을 구분한다. |
| <a id="check-locale"></a> `locale` | 85 | [`Directionality.new(textDirection)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L180) [`sdk37818.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 같은 문자열과 방향 여백에 `ltr`와 `rtl`을 적용한다. 결정된 시작점, 문자열 순서와 순회를 기록한다. 로캘은 따로 바꾼다. |
| <a id="check-system"></a> `system` | 18 | [`Title.new(title)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L18) [`sdk46834.2`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 제목만 바꾼다. 시스템 요청과 대상 지원을 추적한다. 화면 내 문자열을 따로 확인하고 외부 표면은 근거가 없으면 미검증으로 둔다. |
| <a id="check-environment"></a> `environment` | 33 | [`SafeArea.new(top)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L66) [`sdk43988.3`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 중첩된 안전 영역에서 위 여백 `0`과 `24`를 대조한다. 소비한 여백, 하위 미디어 데이터, 최종 원점을 확인한다. 키보드 인셋은 따로 바꾼다. |
| <a id="check-scale"></a> `scale` | 16 | [`Text.new(textScaler)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L523) [`sdk46334.11`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 상속한 배율과 명시적 선형 `1.0`, `2.0`을 비교한다. 명목 글자 크기 두 개를 쓴다. 비선형 배율에서는 두 결과와 줄바꿈을 보존한다. |
| <a id="check-privacy"></a> `privacy` | 13 | [`TextField.new(obscureText)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L274) [`sdk26699.21`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | 합성 입력만 사용한다. 가림 상태를 바꾸고 보이는 길이, 접근성 플래그, 편집 동작을 확인한다. 입력 내용은 저장하지 않고 플랫폼 정책은 추측하지 않는다. |

## 식별자, 진단 및 제외

| `check` | 입력 | 예와 위치 | 변경과 독립 근거 |
| --- | --- | --- | --- |
| <a id="check-key"></a> `key` | 725 | [`Row.new(key)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5726) [`sdk38554.1`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 같은 하위 트리를 같은 키와 다른 키로 다시 만든다. 객체 재사용, 하위 상태, 재마운트를 기록한다. 형제 키 중복은 따로 확인한다. |
| <a id="check-cache"></a> `cache` | 65 | [`ListView.new(cacheExtent)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1344) [`sdk44702.15`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 뷰포트와 위치를 고정하고 캐시 거리 0과 양수를 비교한다. 고정한 API에서 요청, 보존, 그리기 자식 수를 따로 센다. |
| <a id="check-diagnostic"></a> `diagnostic` | 44 | [`Focus.new(debugLabel)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L146) [`sdk40055.14`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) | 디버그 레이블만 바꾼다. 진단 출력과 그리기 및 접근성을 비교한다. 빌드 모드를 보존하고 선택적 오버레이와 앱 콘텐츠를 구분한다. |
| <a id="check-ignore"></a> `ignore` | 7 | [`YearPicker.new(initialDate)`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) [`sdk09593.5`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) | `selectedDate`를 고정하고 폐기 예정 인자를 바꾼다. 해당 인자에 따른 선택 변화가 없어야 한다. 이후 대조를 위해 유효한 입력을 바꾼다. |
