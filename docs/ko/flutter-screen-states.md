[English](../en/flutter-screen-states.md) | [简体中文](../zh-CN/flutter-screen-states.md) | 한국어

# Flutter 화면 환경과 전환

[화면 영향](flutter-screen-effects.md) · [부위](flutter-screen-parts.md) · [값](flutter-screen-values.md) · [동작](flutter-screen-input.md) · [표](flutter-screen-fields.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

모든 입력 이름과 공식 출처는 [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv)에 있다. 아래는 그룹마다 한 입력을 예로 든다. 해당 입력을 쓰는 요소가 화면에 있거나 다음 동작을 바꿀 때만 효과를 확인한다. 새 비교는 모두 `unverified`다.

## 보이는 영역

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi37"></a> FI37 | 4 | [`MediaQueryData.orientation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L852) | 399 × 400, 400 × 400, 401 × 400을 비교한다. [방향](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L854)은 마지막에만 바뀐다. 시간 선택기 방향을 직접 지정하고 탐색 막대 배치는 따로 확인한다. |
| <a id="fi38"></a> FI38 | 3 | [`CupertinoNavigationBar.brightness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L547) | 밝고 어두운 탐색 표면을 비교하고 밝기를 덮는다. 앱 표면과 요청한 오버레이 스타일을 남긴다. 최종 상태 아이콘과 대비는 운영체제 근거가 필요하다. |
| <a id="fi39"></a> FI39 | 1 | [`ButtonThemeData.layoutBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L226) | 기존 막대에서 부모 버튼 테마만 바꾼다. [지역 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_bar.dart#L227)이 이를 가리는지 본다. 명시 여백형과 제약형의 [최소 높이 52](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_bar.dart#L254), 줄을 바꾼 동작을 비교한다. |
| <a id="fi40"></a> FI40 | 7 | [`SliverPrototypeExtentList.prototypeItem`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L165) | 글자 조절 전후 [기준 항목](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L304)을 두 축에서 측정한다. 실제 3행의 원점과 끝 스크롤 한계를 비교한다. 기준 측정과 보이는 항목 수를 분리한다. |
| <a id="fi41"></a> FI41 | 7 | [`CupertinoNavigationBar.bottom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L633) | 막대 아래 슬롯을 넣고 반쯤 접는다. 선호 높이, 실제 확보한 공간, 도구 막대 불투명도를 본다. 슬롯을 없애고 양 끝에서 반복해 첫 내용 행을 비교한다. |
| <a id="fi42"></a> FI42 | 8 | [`InputDecoration.error`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L3218) | 오류, 보조 위젯, 밑줄을 하나씩 넣는다. 높이, 읽기 순서, 해제 상태를 본다. 지정한 쓸기 중에만 삭제 배경을 드러내고 취소 뒤 행 복원을 확인한다. |
| <a id="fi43"></a> FI43 | 7 | [`TextStyle.debugLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L796) | 진단, 원시 버퍼 접근, 시간 측정 메타데이터, 브라우저 전용 키 위치는 일반 모바일 대조에서 뺀다. 라벨이 글자로 보이면 실제 글자 소비 경로를 따른다. |
| <a id="fi44"></a> FI44 | 6 | [`ModalRoute.offstage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1937) | 다른 경로에 덮인 화면, [무대 밖 화면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1945), 닫기를 비교한다. 가림막 표시, 흐림, 입력 차단, 포커스 복귀를 본다. 하위 트리가 남아도 그려지지 않을 수 있다. |
| <a id="fi45"></a> FI45 | 15 | [`FlutterView.padding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L271) | 기기 픽셀 비율 2와 물리 여백 48이면 지역 제거 전 논리 여백 24를 본다. 키보드, 회전, 화면 특징을 하나씩 바꾼다. 뷰 식별자, 모서리 정보, 지역 환경 덮어쓰기를 보존한다. |
| <a id="fi46"></a> FI46 | 11 | [`ImageInfo.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L126) | 추가 제약 없이 너비 100과 200 픽셀 자산을 배율 1과 2로 둔다. 둘 다 논리 너비 100을 제안한다. 선택한 키, 디코딩 프레임, 맞춘 목적지, 다음 애니메이션 프레임을 본다. |
| <a id="fi47"></a> FI47 | 2 | [`ImageCache.maximumSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L96) | 캐시 용량과 셰이더 준비는 일반 스타일 작업에서 뺀다. 새 실행과 재사용에서 보이는 프레임이 다를 때만 조사한다. 원인을 판단하기 전 자산, 시간, 크기, 입력을 맞춘다. |

## 첫 프레임 이후의 상태

| ID | 입력 | SDK | 판정과 대조 |
| --- | --- | --- | --- |
| <a id="fi48"></a> FI48 | 15 | [`TextPosition.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2614) | `A😀한`에서 이모지 뒤 위치는 UTF-16 코드 단위 3, UTF-8 바이트 5다. 양쪽 경계, 방향, 손잡이, 선택한 글자, 다음 편집을 확인한다. [편집](flutter-editing.md) 참조. |
| <a id="fi49"></a> FI49 | 8 | [`SliverGeometry.visible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L807) | 캐시의 한 행을 그리기 영역 안팎으로 옮긴다. 생성, 배치, 표시, 입력, 의미 대상을 나눈다. 두 스크롤축, 교차축 반전, 잘린 행, 그린 길이가 0인 행을 비교한다. |
| <a id="fi50"></a> FI50 | 8 | [`FocusNode.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L839) | 탐색 순위가 같은 대상 둘에서 키와 방향으로 이동한다. 포커스 경계, 보조 순서, 키 반복, 보이는 강조를 비교한다. 뷰 밖으로 나갔다 돌아온 후 다음 동작을 본다. |
| <a id="fi51"></a> FI51 | 19 | [`Interval.begin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L165) | 정규화 시간을 0, 0.5, 1과 구간 경계 전후로 고정한다. 역방향과 중단을 포함한다. 순서별 가중치, 경로, 스프링 상태, 실제로 그린 프레임을 보존한다. |
| <a id="fi52"></a> FI52 | 34 | [`ScrollController.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L176) | 끌기 전, 도중, 정지 후 연결 위치를 남긴다. 픽셀, 페이지 비율, 휠 인덱스, 시트 비율을 구분한다. 축을 뒤집고 탐색 뒤 복원을 본다. |
| <a id="fi53"></a> FI53 | 23 | [`RenderBox.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L2245) | 배치 뒤 같은 연결 객체에서 제약과 크기를 읽는다. 부모 크기를 바꾼다. 측정값 없음과 0을 구분하고 결과는 시험 입력과 분리해 비교한다. |
| <a id="fi54"></a> FI54 | 4 | [`AsyncSnapshot.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L244) | 로딩, 데이터 도착, 새 요청 실패, 재시도를 따른다. 대기 중 로캘과 경로를 바꾼다. 늦은 완료 뒤 남는 내용, 오류, 재시도 동작을 비교한다. 선택 분기는 실제 앱 근거가 필요하다. |
