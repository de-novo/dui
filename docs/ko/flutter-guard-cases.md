[English](../en/flutter-guard-cases.md) | [简体中文](../zh-CN/flutter-guard-cases.md) | 한국어

# Flutter 경계값과 예외 시나리오

[생성자 검사](flutter-checks.md)와 [값 사례](flutter-boundaries.md)를 함께 본다. 고정 소스에서 단언을 켠 비상수 호출의 예측이다. 통과는 지정한 지역 검사에 한정한다. 다른 검사, 상수 진단, 이후 변환과 릴리스 관측은 따로 기록한다. 실행이나 픽셀 확인 결과는 없다.

## 소유 선언에 따른 경계

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Q01 | [`Stepper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L232) · [`24`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L122) · [`80`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L125) · `24/24`, `80/80`, `24/null`, `24/25`, `23/23`, `81/81` | 앞 세 쌍은 통과하고 뒤 세 쌍은 실패한다. 안내는 하한을 제외하고 짝을 요구하지만 판정식은 24와 한쪽만 지정한 경우도 허용한다. 빈 단계는 별도로 실패한다. <a id="case-q01"></a> |
| Q02 | [`VisualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3188) · `-4.01`, `-4`, `0`, `4`, `4.01` | 다른 축은 기본 0으로 두고 각 축을 바꾼다. 가운데 세 값이 축별로 통과한다. 구성 요소 보정은 따로 확인한다. <a id="case-q02"></a> |
| Q03 | [`DropdownButton.itemHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1035) · [`kMinInteractiveDimension`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/constants.dart#L27) · `null`, `47.99`, `48` | 널과 48은 통과한다. 해당 인수에 적용되는 최솟값이다. 내재 행 높이와 적중 영역은 별도 판정한다. <a id="case-q03"></a> |
| Q04 | [`TabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L116) · [`DefaultTabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L368) · `length = 0`, `initialIndex = -1`, `0`, `1` | 첫 생성자는 음수 인덱스를 즉시 거부한다. 래퍼는 길이가 영이면 이 검사를 건너뛴다. 이후 컨트롤러 생성을 추적한다. 길이 1에서는 0만 양쪽을 통과한다. <a id="case-q04"></a> |
| Q05 | [`SpellCheckSuggestionsToolbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/spell_check_suggestions_toolbar.dart#L38) · [`CupertinoSpellCheckSuggestionsToolbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/spell_check_suggestions_toolbar.dart#L36) · `3`, `4`, `5` | 버튼 3개는 둘 다 허용하고 4개는 Material만 허용하며 5개는 둘 다 거부한다. [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/spell_check_suggestions_toolbar.dart#L88)과 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/spell_check_suggestions_toolbar.dart#L92) 모두 제안은 3개까지 취한다. 제안과 버튼을 따로 센다. <a id="case-q05"></a> |
| Q06 | [`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1826) · [`SemanticsData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1165) · `null`, `0`, `1`, `6`, `7` | 속성은 널 또는 1부터 6까지 허용한다. 데이터는 널을 허용하지 않고 0부터 6까지다. 해석 전에는 부재를 보존한다. <a id="case-q06"></a> |
| Q07 | [`IntrinsicWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3831) · [`stepWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3854) · [`RenderIntrinsicWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L644) · `-1`, `0`, `1`, `null` | 영은 위젯에서 통과하고 전달 시 널이 된다. 렌더 생성자 직접 호출은 영을 거부한다. 높이도 반복한다. 둘 다 음수는 거부한다. <a id="case-q07"></a> |
| Q08 | [`CupertinoDatePicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L319) · [`initialDateTime`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L362) · `minuteInterval = 0, 7, 15` | 영과 7은 간격 검사를 통과하지 못한다. 간격 15에 30분과 31분을 대입하면 30분만 정렬된다. 날짜 생략 시 시계를 고정한다. <a id="case-q08"></a> |

## 표현 단위와 시점

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Q09 | [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L330) · [`CupertinoTextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L313) · [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L944) · [`RenderEditable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L348) · `가`, `가`, `😀` | 가림 문자로 앞 세 선언은 UTF-16 코드 단위 하나를 요구한다. 완성형 예시만 통과한다. 렌더 검사는 세 입력 모두 한 문자소다. 정규화 전에 코드 포인트를 비교한다. <a id="case-q09"></a> |
| Q10 | [`TextStyle.height`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L514) · `null`, `0`, `-1`, `NaN`, `±∞` | 자기 동등성 검사는 NaN만 거부한다. 이 검사로 유한한 줄 상자나 글꼴 지원을 추정하지 않는다. <a id="case-q10"></a> |
| Q11 | [`RawMagnifier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L467) · `-1`, `-0.0`, `0.0`, `1`, `NaN` | 부호가 다른 영은 모두 실패한다. 음의 일과 NaN은 지역 불일치 검사를 통과한다. 기본 배율은 1이다. 렌더링은 미검증이다. <a id="case-q11"></a> |
| Q12 | [`InteractiveViewer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L90) · `(minScale, maxScale)` = `(1, 1)`, `(2, 1)`, `(1, +∞)`, `(+∞, +∞)` | 유한한 같은 경계와 유한한 양의 하한에 무한 상한을 둔 경우는 통과한다. 역전과 무한 하한은 실패한다. 여백은 왼쪽과 위만 무한으로 두고 나머지를 영으로 둔다. 두 축의 합이 모두 무한이므로 합계 분기를 충족한다. <a id="case-q12"></a> |
| Q13 | [`Title.color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L19) · `a = 0.998`, `0.999`, `1` | 명시한 실수 알파를 유지하면 255를 곱해 반올림하고 제한한 값이 254, 255, 255다. 뒤 둘만 통과한다. 양자화한 값과 원래 값을 함께 보존한다. <a id="case-q13"></a> |
| Q14 | [`FontVariation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1039) · `wght`, `wgh` · `-32768`, `32767.5`, `32768` | 네 단위 축에서 앞 두 수는 통과한다. 상한은 실패한다. 짧은 축은 별도로 실패한다. 축 태그 검사를 통과해도 선택한 글꼴의 지원 여부는 별개다. <a id="case-q14"></a> |
| Q15 | [`weight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1147) · [`slant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1113) · [`width`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1129) · [`opticalSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1095) · [`italic`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1066) | 굵기는 1과 1000을 포함한다. 기울기는 −90과 90을 제외한다. 너비는 0을 허용하고 광학 크기는 양수여야 한다. 이탤릭은 0.5를 포함해 0부터 1까지 허용한다. 각 끝점의 양쪽을 확인한다. <a id="case-q15"></a> |
| Q16 | [`TextEditingDelta.fromJSON`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L272) · `assert(false)` | 알려진 편집 분기 뒤의 도달 가능성을 확인한다. 도달하면 활성 단언은 비텍스트 갱신 전에 실패한다. 단언이 꺼지면 뒤의 반환을 별도 확인한다. 여기에 도달한 구체적 입력은 미검증이다. <a id="case-q16"></a> |

## 예외와 지연 작업

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| Q17 | [`SliverList.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L302) · `itemCount = 2`, `separatorBuilder → null` | 먼저 두 인덱스 콜백을 모두 제공해 생성자 검사를 분리한다. 하나만 제공하고 위임 인덱스 0과 1을 따로 요청한다. 널 구분자는 홀수 분기를 구성할 때만 검사한다. <a id="case-q17"></a> |
| Q18 | [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L318) · [`Table`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L139) | 이동과 확대를 조합하고 이어 이동과 두 축 드래그를 조합한다. 표는 서로 다른 행에 같은 키, 불균일한 길이 또는 빈 행을 각각 넣는다. 원인을 분리하고 도달한 분기의 첫 진단을 기록한다. <a id="case-q18"></a> |
| Q19 | [`Vertices.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6733) · `positions.length = 5, 6`, `colors.length = 3` · `indices = [2], [3]` | 홀수 길이는 단언 밖에서 실패한다. 좌표값 여섯 개는 꼭짓점 3개와 색 3개에 대응한다. 인덱스 2는 상한 검사를 통과하고 3은 단언 안에서 실패한다. 네이티브 초기화 결과는 따로 추적한다. <a id="case-q19"></a> |
| Q20 | [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L389) · [`appBarTheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L535) · `inputDecorationTheme` | 각 인수에 널, 올바른 래퍼, 해당 데이터와 무관한 객체를 적용한다. 래퍼 해제와 정규화를 확인한다. 분기에 도달했다면 널이 아닌 잘못된 타입은 단언이 꺼져도 일반 인수 오류가 된다. <a id="case-q20"></a> |

## 범위 내 모든 명시적 예외 발생 위치


[위젯](flutter-widget-checks.md)과 [엔진 및 프레임워크](flutter-sdk-checks.md) 표에 개별 줄을 남겼다. 단언 안 10곳과 밖 49곳을 대조한다. 암시적 캐스트 실패나 콜백에서 전파되는 예외 등은 59곳에 포함하지 않는다. 데스크톱 사례는 이 SDK 집계에만 포함한다.

| 형태 | 예외 | 위치 | 소유 선언과 실패 조건 |
| --- | --- | --- | --- |
| `assert-throw` | `ArgumentError` | 2 | `Vertices`, `Vertices.raw` · 인덱스 상한 |
| `assert-throw` | `FlutterError` | 8 | `GestureDetector` ×2, `Table` ×3, `SliverList.separated`, `StatefulElement`, `FlutterError.fromParts` · Q17, Q18, 부적합 상태와 중복 요약 |
| `throw` | `ArgumentError` | 11 | `ThemeData` ×2, `ImageFilter.matrix`, `ImageShader`, `Vertices` ×3, `Vertices.raw` ×4 · Q20, 16이 아닌 행렬 길이, 배열 불일치 또는 초기화 실패 |
| `throw` | `FlutterError` | 3 | `KeyHelper`, `RawKeyEvent.fromMessage` ×2 · 도구 모음, 키맵 또는 이벤트 종류 |
| `throw` | `StateError` | 2 | `ImageFilter.shader`, `DialogWindowControllerLinux` · 셰이더 유니폼 또는 부모 창 해석 실패 |
| `throw` | `Exception` | 6 | `ImageShader`, `Win32` ×5 · 엔진 또는 창 생성 실패 |
| `throw` | `UnsupportedError` | 27 | `ImageFilter.shader`, `RawWebImage`, `_window.dart` ×16, `Linux` ×2, `macOS` ×2, `Win32` ×5 · 백엔드, 대상 또는 창 지원 전제 |
