[English](../en/flutter-screen-values.md) | [简体中文](../zh-CN/flutter-screen-values.md) | 한국어

# Flutter 쓰이는 곳에 따라 달라지는 값

[화면 영향](flutter-screen-effects.md) · [부위](flutter-screen-parts.md) · [상태](flutter-screen-states.md) · [동작](flutter-screen-input.md) · [표](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

모든 입력 이름과 공식 출처는 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)에 있다. 아래는 그룹마다 한 입력을 예로 든다. 해당 입력을 쓰는 요소가 화면에 있거나 다음 동작을 바꿀 때만 효과를 확인한다. 새 비교는 모두 `unverified`다.

## 그리기와 위치

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi19"></a> FI19 | 16 | [`Gradient.colors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L181) | 두 색에 위치 생략과 (0.25, 0.75)를 비교한 뒤 같은 위치를 반복한다. 상자를 고정해 π/2 회전한다. 타일 모드별 중앙, 경계, 바깥을 본다. 방사 초점과 회전 구간은 별도 사례로 둔다. |
| <a id="fi20"></a> FI20 | 6 | [`Shadow.blurSigma`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8724) | 이 SDK에서 반경 0과 10의 시그마는 0과 6.2735다. 어느 값을 받았는지 기록한다. 확산, 오프셋, 흐림 방식과 색을 하나씩 바꾼다. 가장자리 잘림을 본다. |
| <a id="fi21"></a> FI21 | 2 | [`FontFeature.feature`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L966) | 기능과 축 태그 모두 생성자 검사 길이는 4다. 가변 글꼴에서 `tnum` 켬·끔과 `wght` 값을 비교한다. 지원하지 않는 태그와 잘못된 이름도 둔다. 실제 글꼴과 측정한 숫자를 본다. |
| <a id="fi22"></a> FI22 | 20 | [`AlignmentDirectional.start`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L524) | 가로 여유 100에서 LTR 정렬 −1, 0, 1의 오프셋 0, 50, 100을 비교한다. RTL로 바꿔 방향 의존 성분만 반전한다. [라이선스 화면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/about.dart#L1052)의 들여쓰기 2는 시작 쪽에 32를 더한다. |
| <a id="fi23"></a> FI23 | 6 | [`BoxConstraints.maxHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L182) | 너비 범위 0에서 120, 선호 너비 60을 고정 120과 상한 없는 부모에 대조한다. 강제·느슨한 플렉스 배분을 비교한다. 제약 진단과 측정 크기를 분리한다. |
| <a id="fi24"></a> FI24 | 2 | [`SliverVisibility.maintainSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L685) | 자식을 숨겨 대체와 크기 유지를 비교한다. [상자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L253)와 [슬리버](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L562)는 기본 거짓이다. 크기 유지에는 애니메이션과 상태 유지가 필요하다. 의미, 포커스, 탭은 따로 확인한다. |

## 환경과 선택

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi25"></a> FI25 | 2 | [`CupertinoDatePicker.dateOrder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L441) | 날짜를 유지하고 로캘을 바꾼 후 날짜 순서를 덮어 열을 비교한다. 단계 화면은 활성 단계를 유지하며 가로·세로를 바꿔 연결선, 내용, 동작 위치를 본다. |
| <a id="fi26"></a> FI26 | 43 | [`CupertinoDynamicColor.darkHighContrastElevatedColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L926) | 밝기 2종, 대비 2종, 인터페이스 높이 2종을 조합한다. 8개 변형마다 다른 색을 쓴다. 시스템 팔레트 역할은 실제 환경이 필요하다. 고정 색 견본을 대조군으로 둔다. |
| <a id="fi27"></a> FI27 | 2 | [`SearchAnchor.isFullScreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L228) | 검색을 [모바일 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L559)과 부분 화면 지정으로 연다. 크기를 바꾸고 기준점을 옮긴 뒤 다시 연다. 해당 오버레이의 메뉴 위치, 보이는 제안, 포커스 복귀를 본다. |
| <a id="fi28"></a> FI28 | 3 | [`BottomNavigationBar.type`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L290) | 위젯과 테마 유형이 없으면 [3개는 고정이고 4개는 이동형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_navigation_bar.dart#L822)이다. 다른 항목을 선택하고 유형을 지정한 뒤 기존 색상 플래그만 바꾼다. 라벨, 너비, 배경을 본다. |
| <a id="fi29"></a> FI29 | 6 | [`Paint.style`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1461) | 같은 경로에서 채우기와 선을 비교한다. 그린 시점의 페인트, 실제 잘림, 캔버스 변환, 둘러싼 재료를 기록한다. 캔버스 참조만 있으면 보이는 내용은 미확정이다. |
| <a id="fi30"></a> FI30 | 3 | [`RangeValues.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L921) | 경로 너비 200, 간격 20이면 연속 끌기의 정규화 간격 0.1을 본다. [이산 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1007)는 여기서 0을 쓴다. 양쪽 값이 같은 경우와 처음부터 뒤집힌 값을 비교하고 부모 반영을 확인한다. |

## 측정값과 분기 선택

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi31"></a> FI31 | 17 | [`LineMetrics.baseline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2976) | 한 줄과 두 줄, 양방향 혼합, 글꼴 변경을 비교한다. 배치 뒤 줄 번호, 기준선, 보이는 글자 상자를 기록한다. 논리 시작·끝과 물리 경계를 대조하고 문단 제한과 글자 경계를 구분한다. |
| <a id="fi32"></a> FI32 | 34 | [`RRect.width`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1228) | (10, 20)에서 (50, 80)인 사각형은 너비 40, 높이 60, 중심 (30, 50)이다. 단위와 좌표계를 보존한다. 이동과 회전을 적용해 원래 반경을 유지한 채 둥근 모서리와 초타원 모서리를 비교한다. |
| <a id="fi33"></a> FI33 | 2 | [`DateTimeRange.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L460) | 하루 선택과 달을 넘는 범위를 비교한다. [범위 순서 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date.dart#L454)는 같은 양 끝을 허용한다. 역순은 진단 사례로 둔다. 지역화한 경계와 강조 셀을 확인한다. |
| <a id="fi34"></a> FI34 | 5 | [`MaterialApp.themeMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L502) | [시스템 모드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L247)에서 밝은 테마를 강제한 뒤 시스템 밝기를 바꾼다. 실제 선택 테마, 플랫폼 변형, Material 세대, 화면에서 읽은 확장과 적응 값만 기록한다. |
| <a id="fi35"></a> FI35 | 5 | [`RenderShaderMask.shaderCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1152) | 한 마스크에 크기 두 개를 쓴다. [콜백은 지역 경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1194)를 받는다. 크기별 반환 셰이더와 합성 모드가 필요하다. 자식 없음, 불투명, 반투명 표본을 비교한다. |
| <a id="fi36"></a> FI36 | 4 | [`DropdownMenu.decorationBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L423) | 메뉴나 시트를 열고 닫는다. 선택 상태의 실제 빌더 결과와 아이콘 덮어쓰기, 가림막 입력 동작을 기록한다. 얻지 못하면 아는 내용을 유지하고 해당 부위만 미확정으로 둔다. |
