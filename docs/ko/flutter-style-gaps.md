[English](../en/flutter-style-gaps.md) | [简体中文](../zh-CN/flutter-style-gaps.md) | 한국어

# Flutter 스타일 후보와 빠진 경로

[키별 읽기와 쓰기 확인](flutter-registry-access.md) · [전체 후보 조회](flutter-registry-fields.md)

[소스 경로 23개와 테스트 참조](flutter-missing-paths.md) · [효과, 조건과 모델 판단](flutter-missing-effects.md)

[e3d68e46b](https://github.com/de-novo/dui/tree/e3d68e46b60524d0e8c4a924b296f3079bc37d5f)의 [선언 검토](flutter-roles.md)에서 스타일 후보 1,672개를 찾았다. 공개 선언 중 23개는 정확히 일치하는 [매트릭스](../../rules/support-matrix.v1.json) 경로가 없다. 이름과 소스 대상을 비교한 결과다. 적용 조건, 변환과 화면 출력은 따로 판정한다.

이전 요약에는 스타일 입력 3,269개 중 값 완료 656개, 부분 2,612개, 목록 누락 1개가 있었다. 합계만 확인할 수 있다. 당시 행 ID, 판본과 완료 정의를 복구하지 못했다. 누락 항목의 정체는 미확인이다. 두 모집단을 빼거나 그 한 건을 아래 목록에 배정하지 않는다.


## 선택과 문서 대조


[dart_input](https://github.com/de-novo/dui/blob/e3d68e46b60524d0e8c4a924b296f3079bc37d5f/tools/check/src/inventory/classification.rs#L269)에 따라 비정적 필드와 쓰기 멤버를 본다. 리더가 읽은 타입 끝의 물음표를 제거하고 안쪽 물음표는 유지한다. `material`, `cupertino`, `widgets`, `painting`, `rendering`으로 한정한다. 첫 규칙은 `dart:ui`도 포함한다. 순서대로 적용한다.

| 일치 | 행 | 정확한 이름 |
| --- | --- | --- |
| 타입 | 1,464 | `Alignment`, `AlignmentGeometry`, `AxisDirection`, `BlendMode`, `Border`, `BorderRadius`, `BorderRadiusGeometry`, `BorderSide`, `BoxBorder`, `BoxConstraints`, `BoxFit`, `BoxShape`, `Clip`, `Color`, `ColorFilter`, `ColorScheme`, `CrossAxisAlignment`, `CupertinoDynamicColor`, `Decoration`, `DecorationImage`, `EdgeInsets`, `EdgeInsetsDirectional`, `EdgeInsetsGeometry`, `FilterQuality`, `FlexFit`, `FontStyle`, `FontWeight`, `Gradient`, `IconThemeData`, `ImageFilter`, `ImageRepeat`, `MainAxisAlignment`, `MainAxisSize`, `MaskFilter`, `MaterialAccentColor`, `MaterialColor`, `OutlinedBorder`, `PaintingStyle`, `ShapeBorder`, `StackFit`, `StrokeCap`, `StrokeJoin`, `StrutStyle`, `TextAlign`, `TextBaseline`, `TextDecoration`, `TextHeightBehavior`, `TextOverflow`, `TextStyle`, `TextTheme`, `TileMode`, `VerticalDirection`, `WrapAlignment`, `WrapCrossAlignment` |
| 상태 타입 | 107 | `WidgetStateProperty<BorderSide?>`, `WidgetStateProperty<Color?>`, `WidgetStateProperty<EdgeInsetsGeometry?>`, `WidgetStateProperty<OutlinedBorder?>`, `WidgetStateProperty<TextStyle?>` |
| `int` 또는 `double` 멤버 | 101 | `borderWidth`, `crossAxisSpacing`, `disabledElevation`, `elevation`, `focusElevation`, `fontSize`, `highlightElevation`, `hoverElevation`, `iconSize`, `indicatorWeight`, `letterSpacing`, `mainAxisSpacing`, `runSpacing`, `strokeAlign`, `strokeWidth`, `wordSpacing` |

고정 [색인](flutter-index.md)에 [목록 범위](../../scripts/platforms/catalog.py)와 [결합 키](../../tools/check/src/inventory/join.rs)를 적용한다. 멤버는 전체 경로와 종류 `16`을 쓴다. 한 파일의 읽기·쓰기 쌍은 키를 공유할 수 있다. 서로 다른 정의가 경쟁하면 모호하게 둔다. 표기는 1,670개, 모호하지 않은 문서 일치는 1,666건이다. 이 부분집합에서만 후자가 내보내기 검사와 일치함을 확인했다.

수량 대조를 위해서만 기록한다. `widgets.RawWebImage.fit`과 `widgets.RawWebImage.alignment`은 정의가 각각 둘로 모호한 4건이다. `widgets.RenderWebImage.fit`과 `widgets.RenderWebImage.alignment`은 문서에 없는 2건이다. 6건 모두 공개 모바일 집합에서 제외한다.


## 양방향 대조

| 후보 | `linked` | `bundle` | `noWrites` | `unconverted` | 키 없음 | 합계 |
| --- | --- | --- | --- | --- | --- | --- |
| 선택된 필드 | 1,373 | 47 | 30 | 92 | 0 | 1,542 |
| 선택된 읽기 멤버와 같은 경로의 쓰기 | 78 | 3 | 8 | 12 | 0 | 101 |
| 키에 없음 | 0 | 0 | 0 | 0 | 29 | 29 |
| 합계 | 1,451 | 50 | 38 | 104 | 29 | 1,672 |

[선언 경로 규칙](flutter-declarations.md)을 따른다. 쓰기의 변경 효과를 몰라도 읽기 멤버는 찾을 수 있다. 반대 방향에서 수신 타입 표기 3,740개는 선택된 필드 1,542개, 읽기 경로 101개, `CircularProgressIndicator`와 `LinearProgressIndicator`의 상속 `color` 표기 2개, 기타 2,095개다.

고유 대상 3,678개는 스타일 후보 1,542개, `dart-member-effect-not-reviewed` 1,457개, `screen-effect-not-reviewed` 655개, 경로 55개가 가리키는 리더 스냅샷 밖 대상 23개, 타입 위치와 같은 `BaselineOffset` 표현 필드 1개다. 매트릭스에 있더라도 미검토 두 집단은 실제 소비자를 기준으로 다시 살핀다.


## 검토할 공개 경로


필드 22개와 쓰기 1개다. 각 행은 선언과 비교할 사례를 연결한다. 모든 결과에는 근거가 필요하다. 경로에 따라 다른 방식으로 추적하거나, 선택한 상태에서 무관하거나, 한 단계에서만 미지원일 수 있다.

| ID | 선언 | 타입 | 역할 |
| --- | --- | --- | --- |
| H01 | [`dart:ui.Paint.maskFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589) | `MaskFilter?` | `appearance` |
| H02 | [`dart:ui.SystemColor.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1722) | `Color?` | `environment`, `appearance` |
| H03 | [`cupertino.CupertinoTextField.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L752) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.DropdownMenu.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L695) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.SearchBar.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1588) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`material.TextField.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L694) | `EdgeInsets` | `geometry`, `appearance` |
| H03 | [`widgets.EditableText.scrollPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L1761) | `EdgeInsets` | `geometry`, `appearance` |
| H04 | [`material.ColorScheme.onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L840) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L889) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L992) | `Color` | `appearance` |
| H04 | [`material.ColorScheme.onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1017) | `Color` | `appearance` |
| H05 | [`material.PredictiveBackPageTransitionsBuilder.fallbackColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L56) | `Color?` | `time`, `appearance` |
| H05 | [`material.PredictiveBackFullscreenPageTransitionsBuilder.fallbackColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L139) | `Color?` | `time`, `appearance` |
| H06 | [`material.ScaffoldPrelayoutGeometry.minInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L729) | `EdgeInsets` | `geometry`, `appearance` |
| H06 | [`material.ScaffoldPrelayoutGeometry.minViewPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L739) | `EdgeInsets` | `geometry`, `appearance` |
| H06 | [`widgets.MediaQueryData.viewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L506) | `EdgeInsets` | `environment`, `geometry`, `appearance` |
| H07 | [`rendering.RenderEditable.floatingCursorAddedMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1187) | `EdgeInsets` | `geometry`, `appearance` |
| H08 | [`rendering.ViewConfiguration.logicalConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L53) | `BoxConstraints` | `geometry`, `appearance` |
| H08 | [`rendering.ViewConfiguration.physicalConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L60) | `BoxConstraints` | `geometry`, `appearance` |
| H09 | [`widgets.InteractiveViewer.boundaryMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L189) | `EdgeInsets` | `input`, `geometry`, `appearance` |
| H10 | [`widgets.MediaQueryData.systemGestureInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L578) | `EdgeInsets` | `environment`, `geometry`, `appearance` |
| H11 | [`widgets.MediaQueryData.displayCornerRadii`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L850) | `BorderRadius?` | `environment`, `appearance` |
| H12 | [`widgets.SemanticsDebugger.labelStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L38) | `TextStyle` | `semantics`, `appearance` |

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| H01 | [마스크](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1589) 생략, 흐림, null로 해제 | 부동소수점 정밀도를 고려해 스타일과 시그마를 읽고 이미지 필터와 분리해 마스크 경계를 비교한다. <a id="case-h01"></a> |
| H02 | 플랫폼 값이 있는 [시스템 색상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1722)과 없는 경우 | 대소문자를 구분하는 이름과 `isSupported`를 남긴다. 플랫폼 결과가 null이면 호출자의 대체 근거가 필요하다. <a id="case-h02"></a> |
| H03 | 각 래퍼에서 [편집기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4633)에 포커스, 각 변 기본 20, 0과 비대칭, 상위 스크롤 유무 | `scrollPadding`을 커서 노출 영역까지 추적한다. 핸들 크기가 아래 공간을 늘릴 수 있다. 상위 스크롤 위치와 필드 배치를 따로 본다. <a id="case-h03"></a> |
| H04 | [전경 역할 네 가지](https://github.com/de-novo/dui/blob/e3d68e46b60524d0e8c4a924b296f3079bc37d5f/rules/controls/flutter.v1.json#L69), 밝게·어둡게와 회차마다 한 필드를 바꾼 명시적 색 구성 | 소비자와 최종 색칠을 추적한다. 기존 컨트롤 토큰이 기본값을 제공할 수 있다. 사용자 값과 비활성 상태 해석을 따로 확인한다. <a id="case-h04"></a> |
| H05 | [뒤로 가기 제스처](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L95)와 코드로 돌아가기, 구분되는 대체 색상 | 전진 페이드와 [전체 화면 확대](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L171)의 대체 배경을 확인하고 진행 중인 제스처와 비교한다. Android 제스처 전달은 미확인으로 둔다. <a id="case-h05"></a> |
| H06 | [Scaffold](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3217)에서 하단 뷰 패딩 24, 하단 뷰 인셋 0에서 300, 크기 조정 켜기·끄기 | 조정 시 `minInsets.bottom`과 `minViewPadding.bottom`은 (0,24)에서 (300,0)으로 바뀐다. 끄면 두 번 다 (0,24)다. 실제 플로팅 버튼 배치를 확인한다. <a id="case-h06"></a> |

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| H07 | [플로팅 커서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2456)를 기본 LTRB (4,4,4,5)와 0으로 각 경계 밖까지 이동 | 텍스트와 상자 중 작은 크기를 기준으로 제한한다. 아래쪽은 선호 줄 높이를 뺀다. 편집 동작은 따로 비교한다. <a id="case-h07"></a> |
| H08 | [표면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L41) 기본값과 비율 3에서 고정 물리 크기 1,080 × 2,400 | 기본 비율 1의 0과 `fromView`의 논리 360 × 800을 비교한다. 곱셈 후 물리 제약을 확인한다. <a id="case-h08"></a> |
| H09 | [이동 경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L517) 0, 유한, 모두 무한과 한 변만 무한 | 확장한 자식 경계와 변환을 기록한다. 한 변만 무한이면 디버그 거부를 예상한다. 모두 무한인 경우는 일반 무한 상자로 가정하지 않고 확인한다. <a id="case-h09"></a> |
| H10 | [시스템 제스처 변](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L314)은 비율 3에서 왼쪽 물리 0에서 36, 나머지 인셋 유지 | 구독자와 명시적 소비자의 논리값 0과 12를 확인한다. 운영체제 제스처 우선순위는 기기 확인이 필요하다. <a id="case-h10"></a> |
| H11 | [뷰 반경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L361) null, 0과 비율 2의 비대칭 모서리 | 알 수 없음과 직각을 구분하고 물리 반경을 절반으로 환산한다. [예측 전환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L531)의 대체 경로를 확인한다. <a id="case-h11"></a> |
| H12 | [디버거](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L29) 끄기, 검정 크기 10 높이 0.8 기본값으로 켜기, 사용자 스타일 | 오버레이 글자만 비교한다. 앱 스타일과 의미 라벨의 내용은 분리한다. <a id="case-h12"></a> |

H03의 전달 지점은 [CupertinoTextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1621), [DropdownMenu](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L1317), [SearchBar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1826), [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1737)다. 판정을 바꾸기 전 [스크롤 계약](https://api.flutter.dev/flutter/material/TextField/scrollPadding.html), [뷰 인셋](https://api.flutter.dev/flutter/widgets/MediaQueryData/viewInsets.html)과 [경계 계약](https://api.flutter.dev/flutter/widgets/InteractiveViewer/boundaryMargin.html)을 고정 소스와 대조한다.
