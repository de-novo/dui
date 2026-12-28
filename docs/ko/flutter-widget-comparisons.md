[English](../en/flutter-widget-comparisons.md) | [简体中文](../zh-CN/flutter-widget-comparisons.md) | 한국어

# Flutter 위젯 조회 시나리오

[위젯 찾기](flutter-widget-lookup.md) · [집계와 예시](flutter-widget-counts.md) · [전달 입력](flutter-widget-paths.md) · [이름 예외](flutter-widget-exceptions.md) · [비교](flutter-widget-comparisons.md)

[공통 조건](flutter-scenarios.md)에 따라 생성자 식별자, 입력 유무와 값, 선택 대상, 상태 소유자, 연산과 독립 결과를 기록한다. 같은 앱과 환경을 고정하고 한 요소씩 바꾼 뒤 기준으로 돌아간다. 여기서는 소스에서 예상한 결과에 실행 판정을 붙이지 않는다.

## 같은 표기와 다른 경로

소유자와 이름 표기 `5,702`개 중 정확히 `6`개는 생성자에 따라 [첫 일치 분류](flutter-widget-counts.md)가 바뀐다. 다른 표기도 구체 대상이나 기본값, 쓰임은 다를 수 있다.

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| WL01 | 통제된 로컬 자료로 같은 바이트와 밀도에서 [`Image.scale`](flutter-widget-paths.md#image)을 비교한다. | 파일과 배율을 지정한 에셋, 메모리는 공급자 배율 필드에 닿는다. [네트워크 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L487)도 배율을 넘기지만 여기서 등록된 것은 이미지 의존 관계뿐이다. 네트워크는 끈다. <a id="case-wl01"></a> |
| WL02 | 두 생성자에서 같은 `CupertinoListSection.header`를 추가하고 제거한 뒤 여백을 지정한다. | [인셋 그룹](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L318)은 기본 여백에 헤더를 참조한다. [일반 그룹](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_section.dart#L238)과 대조한다. 헤더 콘텐츠는 따로 본다. <a id="case-wl02"></a> |
| WL03 | `AnimatedList.itemBuilder`에서 항목 `0`개와 `3`개로 구분선 유무를 바꾼다. | [구분선 포함 개수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L255)는 `0` 또는 `5`다. [중첩 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L180)에서 항목 인덱스 `0,1,2`와 구분선 인덱스 `0,1`을 본다. 실제 호출은 생성된 항목에 한정한다. <a id="case-wl03"></a> |
| WL04 | 같은 타입의 공급자를 포함한 로컬 재정의로 `Localizations.delegates`를 바꾼다. | 배치 측정 전에 [삽입 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L527), 선택 로케일 지원과 실제 메시지를 확인한다. <a id="case-wl04"></a> |
| WL05 | 고정한 수집기의 두 선언에서 `HtmlElementView.key`와 `HtmlElementView.hitTestBehavior`를 비교한다. | [태그 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L681)는 보조 함수를 부른다. 마지막 두 표기 변화는 모바일 범위 밖이다. 소스 수만 대조하고 모바일 실행에서는 제외한다. <a id="case-wl05"></a> |

## 값 선택과 기하

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| WL06 | 너비와 높이를 `24`로 맞추고 [`SizedBox.square`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2807)와 [`SizedBox.fromSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2802)를 비교한 뒤 부모를 제한한다. | 하나는 두 치수를 직접 넘기고 다른 하나는 크기 객체에서 읽는다. 요청 크기, 전달받은 제약과 실제 상자를 대조한다. <a id="case-wl06"></a> |
| WL07 | `dense` 값이 null인 `ListTileTheme.data`에 `dense`를 참으로 함께 주고 `style`로 반복한다. | [게터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile_theme.dart#L459)는 데이터 필드를 고른다. 충돌하는 null이 아닌 `shape`는 디버그 단언에 걸리는지 확인한다. 기본 글자와 확대 글자에서 타일을 비교한다. <a id="case-wl07"></a> |
| WL08 | `DataTable`에 같은 높이 한계를 준 뒤 서로 다르게 바꾼다. `PaginatedDataTable`에서도 반복한다. | 한계가 다르면 [이전 높이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L624)는 null이다. 두 한계, 실제 행 높이와 줄바꿈을 남긴다. <a id="case-wl08"></a> |
| WL09 | `AppBarTheme.toolbarHeight`를 `64`로 정하고 바 자체의 높이를 생략한 채 하단 높이를 `24`로 둔다. | [소비 높이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L237)는 안전 영역 적용 전 `88`로 예상한다. 바 높이를 `48`로 주면 `72`다. 저장 크기와 소비 크기를 모두 남긴다. <a id="case-wl09"></a> |
| WL10 | 단순 `Tab` 하나와 텍스트 및 아이콘이 있는 탭 하나를 쓰고 표시선 두께를 `2`로 둔다. | [탭 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L30)은 `46`과 `72`다. [바](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1508)는 `74`를 선호한다. 두 번째 탭을 제거하면 `48`이다. 더 큰 배율에서 실제 라벨 경계를 확인한다. <a id="case-wl10"></a> |

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| WL11 | 하단 높이 `20`인 `CupertinoNavigationBar`에서 기본형과 큰 제목형을 비교한다. | [기준](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/constants.dart#L29)은 `44`, [증가분](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L50)은 `52`다. [선호 높이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L645)는 `64`와 `116`이다. 인셋은 따로 본다. <a id="case-wl11"></a> |
| WL12 | 너비 `200`인 스택에서 자식 너비를 생략하고 `Positioned.directional`의 시작을 `8`, 끝을 `12`로 둔다. | 방향이 바뀌면 [물리적 가장자리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5003)가 서로 바뀐다. 이 제약에서 너비는 `180`이다. 배치와 입력 영역을 확인한다. <a id="case-wl12"></a> |

## 이벤트와 적용 범위

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| WL13 | `SearchAnchor.bar`를 탭으로 열고 새 컨트롤러로 편집해서 연다. | [열기 요청과 콜백 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1286), 첫 표시 프레임과 최종 포커스를 확인한다. 열기 요청만으로 보이는 경로를 입증할 수 없다. <a id="case-wl13"></a> |
| WL14 | 시간, 날짜와 시간, 날짜, 연월 모드마다 `CupertinoDatePicker`를 새로 만든다. | [네 위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L538)에서 상태 타입 세 개가 나온다. 같은 로케일에서 인스턴스 식별자, 휠, 보고값과 시맨틱을 비교한다. <a id="case-wl14"></a> |
| WL15 | `Ink.image`에 정상 로컬 소스와 실패하는 소스를 차례로 주고 `onImageError`를 바꾼다. | [콜백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L202)은 장식 생성의 의존 요소다. 호출과 대체 픽셀을 따로 비교한다. 픽셀이 같아도 로드 실패를 남긴다. <a id="case-wl15"></a> |
| WL16 | 텍스트 선택을 바꾼 뒤 같은 논리 선택에서 글자 배율을 바꾼다. | 글리프 높이와 끝점, 계산한 [`SystemContextMenu.anchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L79)를 본다. 테스트 대역으로 네이티브 메뉴나 보조 기술을 입증할 수 없다. <a id="case-wl16"></a> |
| WL17 | `AlertDialog.adaptive.insetPadding`에 null을 명시하고 생략과 비교한다. [검색 인자 두 개](flutter-values.md)도 반복한다. | 생성 전에 호출부 진단을 확인한다. 생략하면 대상에서 null 기본값을 쓸 수 있다. 컴파일러와 런타임 근거를 따로 보존한다. <a id="case-wl17"></a> |
| WL18 | `YearPicker.initialDate`만 바꾸고 별도로 [IO 컨텍스트 메뉴](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)의 빌드 메서드를 확인한다. | [효과가 없다고 명시한 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1389)과 `build`에서 예외를 던지는 위젯을 구분한다. 선택 날짜, 런타임 오류, 모델 누락과 렌더러 결과를 따로 확인한다. <a id="case-wl18"></a> |

## 별도 소유자

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| WL19 | 같은 이전 경로에서 `CupertinoSheetRoute.topGap`을 생략하고 이어서 `0.08`을 명시한다. | [비율](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L689)은 같다. [위임](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L819), 이전 경로에서 전환할 수 있는지와 중간 프레임을 본다. 입력 유무를 보존한다. <a id="case-wl19"></a> |
| WL20 | `ModalBottomSheetRoute` 직접 생성과 도우미를 비교한다. 테마 차단막 색만 바꾼다. | [선택 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_sheet.dart#L1328), [조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/bottom_sheet.dart#L1106), 애니메이션 불투명도, 외부 입력과 닫기 결과를 분리한다. <a id="case-wl20"></a> |
| WL21 | 앱의 `SearchDelegate`에서 재빌드 전에 `leadingWidth`를 바꾸고, 앞쪽 위젯을 제거한 뒤 자동 삽입을 끈다. | [앱 바 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L635)과 실제 슬롯, 검색 영역, 탭 대상과 포커스를 비교한다. 저장한 너비로 슬롯 존재를 입증할 수 없다. <a id="case-wl21"></a> |
