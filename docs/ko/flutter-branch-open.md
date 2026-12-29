[English](../en/flutter-branch-open.md) | [简体中文](../zh-CN/flutter-branch-open.md) | 한국어

# Flutter 값 집합이 열린 대상의 사례

[분기 탐색](flutter-branches.md) · [표 읽기](flutter-branch-fields.md) · [값별 경로](flutter-switches.md) · [유한 도메인 사례](flutter-branch-finite.md) · [그 밖의 패턴](flutter-branch-open.md) · [재현 절차](flutter-branch-runs.md) · [검사](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[선택식 표](../evidence/flutter/3.50.4/branches/selectors.tsv)에서 스위치 `164`개는 값 집합이 열려 있다. 분기 `638`개에는 수치와 문자열, 객체 필드, 런타임 타입과 열린 성분이 있는 레코드의 검사가 포함된다. 패턴 조건문 `46`개도 별도 열거가 없다. 선언 타입이 허용하는 한 일치, 한 조건만 불일치, 구조 불일치를 각각 검사한다. 바인딩과 분기를 따로 남긴다.

## 추가 조건 사례

| 소스 | `guard` | 변경과 점검 |
| --- | --- | --- |
| [`cb12566`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L1165) · `DataTable` | `cp12677` | 열 `0`과 `1`을 비교한다. 체크박스가 보이고 체크박스 여백을 생략하면 첫 여백이 절반이다. 영을 명시해도 지정한 값이다. |
| [`cb21391`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1742) · `SearchBar` | `cp21262` | 지역 아이콘 색을 기본값에 맞춘 뒤 색만 바꾼다. 사용자 테마 유지와 최종 아이콘을 구분한다. |
| [`cb21556`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart#L314) · `SegmentedButton.styleFrom` | `cp21430` | 전경을 고정한다. 묶은 값 `0`과 알파만 영이고 색 채널이 남은 값을 비교한다. 모두 생략한 경우의 선행 경로를 먼저 확인한다. |
| [`cb23651`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L331) · `Tab` | `cp23480` | 상속 아이콘 색을 크기와 분리해 바꾼다. 선택 및 미선택 탭을 각 기본값과 대조한다. |
| [`cb28505`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/matrix_utils.dart#L52) · `MatrixUtils.getAsScale` | `cp28162` | 대각 배율이 같은 상태에서 한쪽만 바꾸고 별도로 평행 이동을 추가한다. 동등성 검사와 전체 행렬 패턴을 구분한다. |
| [`cb29332`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1629) · `TextPainter` | `cp29021` | 영과 양의 오프셋을 양쪽 선호 방향과 조합한다. 이전 방향은 같은 오프셋에서 줄바꿈 직후와 일반 문자 직후를 비교한다. 그리기 전에 커서가 붙는 쪽을 비교한다. |
| [`cb29702`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L1349) · `TextStyle.getTextStyle` | `cp29443` | 글자 크기 생략 후 크기를 지정하고 `noScaling`과 별도 스케일러를 나눠 쓴다. 구형 계수와 스케일러를 결합하기 전에 호환성 단언을 확인한다. |
| [`cb32442`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2689) · `RenderObject.markNeedsLayout` | `cp32412` | 부착된 깨끗한 객체를 재배치 경계와 그 아래에서 시험한다. 대기 객체, 부모 전달과 이미 변경 표시된 상태의 반복을 확인한다. |
| [`cb34597`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3679) · `RenderRepaintBoundary` | `cp34718` · `cp34719` | 그리기 `4`회와 `5`회를 비교한다. 가능하면 낮은 비율에서 비대칭 그리기의 유무도 본다. 진단 출력은 화면 콘텐츠에서 분리한다. |
| [`cb38749`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L236) · `ServicesBinding` | `cp38901` | 구분자 없음, 위치 `0` 및 그 이후를 시험한다. 패키지 이름과 라이선스 본문을 따로 확인한다. |
| [`cb39207`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L670) · `AndroidViewController` | `cp39322` · `cp39323` | 첫 포인터와 추가 포인터의 누름, 추가 포인터와 마지막 포인터의 해제를 비교한다. 제거 전 인덱스와 활성 개수를 남긴다. Android 전달은 독립 증거가 필요하다. |
| [`cb41433`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L198) · `Action` | `cp41271` | 디버그 검사에서 허용할 때 널 인텐트에 호환 및 비호환 제네릭 타입을 비교한다. 진단과 호출을 분리한다. |
| [`cb43785`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4360) · `EditableText` | `cp43585` · `cp43586` · `cp43588` · `cp43590` | 도구 모음 예약 유무에 따라 스크롤을 시작하고 끝낸다. 종료 전에 편집 값을 바꾼다. 내부, 같은 하위 트리, 무관한 출처를 비교한다. 널 단언 전에 조기 종료를 확인한다. |
| [`cb44804`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L460) · `Focus.maybeOf` | `cp44574` | 제공자 없음, 일반 노드, 범위 노드를 비교한다. 마지막 경우 `scopeOk`를 바꾼다. 조회와 실제 포커스를 분리한다. |
| [`cb45706`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4827) · `Element` | `cp45503` | 의존 집합이 없거나 비거나 채워진 채 비활성화한다. 이전 상속 소유자에서 제거 횟수를 센다. |
| [`cb48879`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L2766) · `Overlay` | `cp49147` | 지연 자식이 없는 경우와 있는 경우에 분리한다. 후자는 표시 부모의 부착 여부를 바꿔 분리 순서를 기록한다. |
| [`cb55634`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L1607) · `WidgetInspectorService` | `cp55832` · `cp55834` | 같은 요소를 두 번 선택한 뒤 다른 렌더 객체를 선택한다. 사용자 탭을 가정하지 않고 선택 알림을 비교한다. |
| [`cb56095`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L104) · `WidgetSpan` | `cp56272` | 크기가 생략되거나 같거나 다른 스팬을 중첩한다. 자식마다 전후 스택을 기록한다. |

## 관계 패턴

[관계표](../evidence/flutter/3.50.4/branches/relations.tsv)의 각 경계에서 직전 표현 가능 실수, 정확한 경계와 직후 실수를 비교한다. 해석할 때 앞선 분기를 다시 적용한다. 잘못된 입력이나 진단 전용 결과는 화면 승인 증거에서 제외한다.

| 대상 | 순서별 경계 | 점검 |
| --- | --- | --- |
| [`cb03119`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/dialog.dart#L1553) | `17` · `19` · `21` · `24` | 글자 변화 시 상한 포함을 확인한다. 보간값과 상수가 만날 때 분기와 반환 크기를 모두 기록한다. |
| [`cb03481`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L954) | `0.4` · `0.6` | 정확한 두 비율 모두 가운데 범위다. |
| [`cb10401`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L300) | `1` · `2` · `3` | 같을 때 각각 첫 형태, 두 번째 보간 시작과 마지막 형태를 본다. |
| [`cb16433`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2381) | `0.25` · `0.75` | 같을 때 각각 첫 흔들림 구간과 마지막 구간을 본다. 인접 애니메이션 표본의 위치를 비교한다. |
| [`cb23878`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1847) | `0` | 정확한 `-1`, `1`, `0`은 먼저 처리된다. 이웃 위치가 있을 때만 보간을 확인한다. |
| [`cb27415`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L41) | `60` · `120` · `180` · `240` · `300` | 같을 때 다음 색상 구간으로 간다. 입력 색 모델과 채널 순서를 유지한다. |
| [`cb27852`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/flutter_logo.dart#L337) | `0` · `0` | 양수, 음수와 영 위치를 비교한다. 선택된 종횡비와 맞춘 크기를 분리한다. |
| [`cb29846`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L290) | `0` · `0` | 유효한 스프링 입력으로 임계 감쇠 양쪽과 경계를 본다. 시간 표본을 취하기 전에 계산된 판별식을 비교한다. |
| [`cb30699`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/debug_overflow_indicator.dart#L131) | `10` · `1` | 같으면 초과 조건이 거짓이다. 진단의 표시 정밀도를 픽셀 기하와 분리한다. |
| [`cb34597`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3679) | `0.9` · `0.5` · `0.3` · `0.1` | 그리기 횟수 조건이 모든 경계를 건너뛸 수 있다. 같으면 다음 가능한 분기를 쓴다. |
