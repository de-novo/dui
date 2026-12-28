[English](../en/flutter-text.md) | [简体中文](../zh-CN/flutter-text.md) | 한국어

# Flutter 텍스트, 글꼴과 행 지표

[레이아웃 기준](flutter-layout.md), [상태 사례](flutter-state.md)와 [편집 사례](flutter-input.md)에 아래 소스 검사를 더한다. 구간, 해석한 스타일, 언어, 기본 방향, 글꼴 자원, 사용 크기별 배율 결과, 가용 폭, 자리표시자 크기와 선택을 기록한다. 내용, 측정 행, 그리기와 접근성 레이블을 구별한다. 이번에 글꼴·텍스트 측정은 하지 않았다.

## 소스 추적

각 기본 생성자에서 호출 이름과 [등록된 수신 표기](flutter-declarations.md)를 대조한다. 이름이 맞아도 묶음, 사유, 읽기와 쓰기로 나뉜다. 이름이 다른 입력에도 별도 경로가 있을 수 있다. [콘텐츠 표](../../rules/input/content.v1.json), 조상, 구간과 텍스트 환경을 따로 본다.

| 타입 | 입력 | 이름 일치 | 나머지 이름 |
| --- | --- | --- | --- |
| [`widgets.Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L497) | 18 | 15 | `key`, `semanticsLabel`, `semanticsIdentifier` |
| [`widgets.RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6514) | 16 | 13 | `key`, `text`, `selectionRegistrar` |
| [`painting.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L468) | 26 | 24 | `inherit`, `package` |
| [`painting.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L291) | 11 | 8 | `leading`, `debugLabel`, `package` |
| [`painting.TextPainter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L620) | 12 | 11 | `text` |
| [`painting.TextSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L74) | 11 | 1 | `text`, `children`, `style`, `recognizer`, `mouseCursor`, `onEnter`, `onExit`, `semanticsLabel`, `semanticsIdentifier`, `spellOut` |
| [`widgets.WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L71) | 4 | 0 | `child`, `alignment`, `baseline`, `style` |
| [`painting.PlaceholderDimensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L75) | 4 | 3 | `baselineOffset` |

1. [`Text` 구성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L723)은 일반 데이터나 서식 구간을 고른다. 상속 스타일은 가장 가까운 `DefaultTextStyle`과 합친다. `inherit = false`를 명시하면 이 병합을 건너뛴다. 병합 후 굵은 글자와 [간격 재정의](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L1445)를 확인한다. 이 재정의는 정확히 `TextSpan`인 자식에 재귀 적용하고 다른 인라인 자식은 그대로 둔다. 같은 구성에서 행 높이, 자간과 단어 간격 재정의를 읽는다. 문단 간격 재정의에는 별도 사용 근거가 필요하다.
2. 명시한 [`TextScaler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L20), 이전 선형 계수, 주변 배율 함수 순으로 해석한다. 동시 입력에 대한 생성자 제한을 지킨다. [비선형 확대](https://docs.flutter.dev/release/breaking-changes/deprecate-textscalefactor)는 사용한 크기마다 결과를 측정한다. 한 번 관측한 비율을 전체 구간에 대입하지 않는다.
3. 여기서 넘침 우선순위는 위젯, 유효 스타일, 기본 텍스트 스타일이다. 직접 생성한 [`RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6514)는 기본 시작 정렬, 줄바꿈, 잘림, 부모 폭 기준, 수동 하이픈과 확대 없음이다. [`RenderParagraph`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L913)는 줄바꿈이나 말줄임 시 폭 제한을 쓴다. 그 외에는 반환 박스가 제한돼도 줄 나눔은 무제한 폭을 볼 수 있다.
4. [`TextPainter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1270)는 배치 전 텍스트와 방향이 필요하다. 폭은 NaN이 아니며 순서가 맞아야 한다. 행 제한은 지정 시 양수이고 [말줄임 설정자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L975)는 빈 문자열을 단언으로 거부한다. 실제 [행 지표](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1843), [선택 박스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1712)와 [오프셋의 논리 위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1760)를 읽는다. 선호 행 높이만으로 이들을 대신할 수 없다.

## 스타일과 지표

| 타입 | 값 |
| --- | --- |
| `dart:ui.TextAlign` | `left`, `right`, `center`, `justify`, `start`, `end` |
| `dart:ui.TextDirection` | `rtl`, `ltr` |
| `dart:ui.TextBaseline` | `alphabetic`, `ideographic` |
| `dart:ui.FontStyle` | `normal`, `italic` |
| `dart:ui.TextLeadingDistribution` | `proportional`, `even` |
| `dart:ui.TextDecorationStyle` | `solid`, `double`, `dotted`, `dashed`, `wavy` |
| `dart:ui.PlaceholderAlignment` | `baseline`, `aboveBaseline`, `belowBaseline`, `top`, `bottom`, `middle` |
| `dart:ui.Hyphens` | `manual`, `hidden` |
| `painting.TextWidthBasis` | `parent`, `longestLine` |
| `painting.TextOverflow` | `clip`, `fade`, `ellipsis`, `visible` |

[`TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L482)은 기본 상속이다. 나머지 입력 25개에 널 이외의 호출 기본값은 없다. 상속·패키지 해석·그리기 결정 전까지 생략을 유지한다.

| 입력 | 로컬·상속 기본값 | 검사 |
| --- | --- | --- |
| `inherit`, `debugLabel` | `true`, `null` | 앞은 병합을 제어하고 뒤는 스타일 출처 추적에 쓴다. |
| `fontFamily`, `fontFamilyFallback`, `package`, `locale` | `null` | 패키지 한정, 글꼴 순서, 언어권과 글리프별 실제 대체를 남긴다. |
| `fontSize`, `fontWeight`, `fontStyle`, `fontFeatures`, `fontVariations` | `null` | 선택한 서체, 가변 설정, 활성 기능과 확대 후 크기를 구분한다. |
| `letterSpacing`, `wordSpacing`, `textBaseline`, `height`, `leadingDistribution` | `null` | 전진 폭, 기준선, 행 박스와 여분 높이를 나눈다. 높이 단언은 NaN을 거부한다. |
| `color`, `foreground`, `backgroundColor`, `background` | `null` | 색과 대응하는 페인트는 각 쌍이 상호 배타적이다. 해석 전 상속 페인트를 본다. |
| `shadows`, `decoration`, `decorationColor`, `decorationStyle`, `decorationThickness`, `overflow` | `null` | 그림자 순서, 밑줄·취소선 세부, 잉크 경계와 넘침 동작을 보존한다. |

- [`StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L300)에는 선택 입력 11개가 있다. 글꼴, 대체 글꼴, 패키지, 크기, 굵기, 스타일, 높이, 여분 높이, 분배, 강제 높이와 디버그 레이블을 확인한다. 디버그에서 지정한 크기는 양수, 여분 높이는 음수가 아니며 패키지에는 글꼴이나 대체 글꼴이 필요하다. 더 큰 글리프나 인라인 위젯이 있을 때 최소 행 지표와 강제 높이를 비교한다.
- [`TextHeightBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1487)는 기본적으로 첫 윗길이와 마지막 아랫길이에 높이를 적용하고 비례 배분한다. 실제 기준선, 배율 전 윗길이, 아랫길이와 맨 앞뒤 행 변화를 본다. `height = 1`이 글꼴 고유 행 높이를 그대로 재현한다는 보장은 없다.
- [`WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L71)은 자식이 필수이며 기본은 하단 정렬이다. 기준선 상대 정렬 3가지에는 기준선이 필요하다. [자리표시자 치수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1112)를 인라인 자식 순서와 맞춘다. 텍스트만 그리면서 자식 기하를 지어내면 안 된다.

## 글꼴 입력과 변환 한계

[`FontFeature`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L203) 28개와 [`FontVariation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1029) 6개 생성자 이름이 모두 해당 [Rust 정규화](../../crates/dui-native-map/src/flutter/font_settings.rs)에 등장한다. 분기 동작과 글꼴 지원은 따로 본다. 인식된 태그도 선택 글꼴에 영향이 없을 수 있다.

| 타입 | 생성자 | 값 범위 또는 분기 |
| --- | --- | --- |
| `FontWeight` | [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L62) | 정수 1–1000이다. `normal = 400`, `bold = 700`이다. 백 단위 이름은 부분집합이다. |
| `FontFeature` | `new`, `enable`, `disable` | 태그 길이 4, 일반 값은 음수가 아니며 기본 1이다. 켜짐 1과 꺼짐 0을 본다. |
| `FontFeature` | `characterVariant`, `stylisticSet` | 인덱스는 각각 1–99, 1–20이다. 앞자리 영과 양쪽 경계를 확인한다. |
| `FontFeature` | `alternative`, `notationalForms`, `swash`, `localeAware` | 명시 대안, 기본 1인 선택 값 또는 기본 참인 언어권 사용 여부다. 음수 대안은 따로 확인한다. |
| `FontFeature` | `alternativeFractions`, `contextualAlternates`, `caseSensitiveForms`, `denominator`, `fractions`, `historicalForms`, `historicalLigatures`, `liningFigures`, `numerators`, `oldstyleFigures`, `ordinalForms`, `proportionalFigures`, `randomize`, `stylisticAlternates`, `scientificInferiors`, `subscripts`, `superscripts`, `tabularFigures`, `slashedZero` | 고정 태그다. 지원 글꼴로 실제 글리프 치환이나 전진 폭을 확인한다. |
| `FontVariation` | `new` | 축 길이 4, `[−32768, 32768)`이다. 글꼴의 실제 축 범위는 별도 근거다. |
| `FontVariation` | `italic`, `opticalSize`, `slant`, `width`, `weight` | `[0, 1]` · `> 0` · `(−90, 90)` · `≥ 0` · `[1, 1000]` |

Rust 정규화는 32–126 사이 인쇄 가능 ASCII 4바이트와 2147483647까지의 음수가 아닌 정수 기능 값을 받는다. SDK 생성자 길이 검사, [디버그 인코딩 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L985)와 Rust 검증은 경계가 다르다. 정규화가 태그를 맵에 넣어 중복 키는 마지막 값이 남는다. 원래 순서를 보존하고 엔진 동작과 비교한다. [실제 글꼴 자원](https://docs.flutter.dev/cookbook/design/fonts)의 제공 여부도 확인한다.

## 독립 측정

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| G21 | 원본 크기 12, 16, 32에서 선형 1.5와 관측된 비선형 설정을 비교한다. | 선형 기대값은 18, 24, 48이다. 비선형 결과는 따로 남기고 줄바꿈과 기준선을 다시 잰다. <a id="case-g21"></a> |
| G22 | 같은 기본 스타일 아래 `Text`와 `RichText`를 둔다. 명시 배율과 상속을 차례로 없앤다. | 외부·내부 구간의 실제 크기와 스타일을 본다. 상속 해석과 직접 생성 기본값을 나눈다. <a id="case-g22"></a> |
| G23 | 한글·아랍어·이모지 문단 폭을 첫 줄바꿈 경계 전후로 바꾼다. 기본 방향, 글꼴 순서와 언어권을 따로 바꾼다. | 시각 구간과 논리 원본 범위를 남긴다. 줄바꿈, 윗길이, 아랫길이, 기준선, 글리프 누락과 선택 영역을 본다. <a id="case-g23"></a> |
| G24 | `maxLines`를 1, 2와 널로 바꾼다. 줄바꿈을 전환하고 모든 넘침 정책을 비교한다. | 행 수, 보이는 원본 끝, `didExceedMaxLines`, 흐림·말줄임과 최종 클립을 비교한다. 단언을 켜고 0도 시험한다. <a id="case-g24"></a> |
| G25 | 더 작은 행에 높이 24인 인라인 위젯을 넣는다. 기준선 모드를 바꾸고 보조 행 높이를 강제한다. | 자리표시자 인덱스, 자식 배율·위치, 행 위·아래, 넘침과 입력 영역을 본다. 필수 기준선 누락을 반례로 쓴다. <a id="case-g25"></a> |
| G26 | 행 높이·자간·단어·문단 간격 재정의를 각각 바꾸고 사용자 구간으로 반복한다. | 사용한 값과 영향받은 하위 트리를 확인한다. 바꾸지 않은 이웃 문단과 대조해 범위 누출과 미사용 재정의를 찾는다. <a id="case-g26"></a> |
| G27 | 사용자 굵기 450, `w400`과 충돌하는 `wght` 축을 비교한다. 가변 서체를 제거해 반복한다. | 글꼴 식별자, 보고 굵기, 가변 축과 실제 전진 폭을 기록한다. 대체 글꼴을 식별할 근거가 없으면 미확인이다. <a id="case-g27"></a> |
| G28 | 중복 `tnum` 키, 3자 태그, 미확인 4자 태그와 비ASCII 태그를 시도한다. | 단언, 변환 거절, 인식되지 않은 태그 수용, 글꼴 효과와 표시된 누락을 구분한다. 미지원 입력을 원문 적용 없이 보존한다. <a id="case-g28"></a> |
| G29 | 그린 글자와 글꼴은 고정하고 음성 레이블과 철자 읽기 플래그만 바꾼다. | 같은 배치와 독립 확인한 의미 차이를 요구한다. 기기 발음은 별도 근거가 필요하다. <a id="case-g29"></a> |
| G30 | 스타일, 언어권과 텍스트를 고정한 채 필요한 자원 하나를 제거한다. | 확인된 대체, 글리프 누락, 글꼴 지표 누락과 그리기 불가를 구별한다. 대체 박스로 원래 구간을 검증할 수 없다. <a id="case-g30"></a> |

해석한 입력을 [DUI 텍스트 준비](../../crates/dui-native-map/src/flutter/text_style.rs)와 대조한 뒤 공통 배치의 [행 지지 높이](../../crates/dui-layout/src/engine/line_strut.rs), [행 제한](../../crates/dui-layout/src/engine/line_clamp.rs)과 [선택](../../crates/dui-layout/src/engine/text_selection.rs)을 검증한다. 기하 확인 뒤 최종 글리프와 장식을 본다. 기준 자료에 글꼴 데이터, 대체 제공 여부와 엔진 판본을 남긴다.
