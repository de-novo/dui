[English](../en/flutter-bindings.md) | [简体中文](../zh-CN/flutter-bindings.md) | 한국어

# Flutter 컨트롤 바인딩과 누락

[이름으로 위젯 찾기](flutter-widget-lookup.md) · [입력 추적](flutter-widget-counts.md) · [조회 사례](flutter-widget-comparisons.md)

[2f0e2f23c](https://github.com/de-novo/dui/tree/2f0e2f23ccaceaa63b939449b0e26f4a5f48961b)의 [바인딩](../../rules/controls/bindings.v1.json) 중 Flutter 항목을 Flutter 3.50.4 [선언](flutter-declarations.md)과 대조했다. 소유자와 생성자로 연결하고 이름 없는 생성자는 클래스 표기를 쓴다. 해석된 URI를 근거로 남긴다. 이 조사는 이름 조회 범위다. CLI의 호출 추출이나 상태별 그리기 정확도는 입증하지 않는다.

## 관측할 객체

클래스 표의 키 186개 중 179개는 클래스 이름, 5개는 이름 있는 생성자, 2개는 검색 외형이다. 클래스 179개 중 상태 있는 위젯이 96개, 무상태 위젯이 75개이며 `ErrorWidget`은 렌더 객체를 직접 만든다. 나머지 7개는 사용하는 쪽을 따라간다.

| 이름 | 조사 지점 |
|---|---|
| `CupertinoSheetRoute`, `ModalBottomSheetRoute` | 내비게이터 항목, 배경 차단막, 경로 결과와 생성된 하위 트리 |
| `NavigationRailDestination`, `Step` | 부모 인덱스, 활성 부분, 레이블, 선택 아이콘 또는 단계 상태 |
| `SearchDelegate` | 구체 하위 클래스, 질의, 제안, 결과와 닫기 반환값 |
| `BannerPainter`, `FlutterLogoDecoration` | 호스트 배치, 그리기 명령과 다시 그리기 조건 |

[`SearchAnchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L558)는 별도 소유자다. `SearchAnchor.docked`와 `SearchAnchor.full-screen`은 외형을 기록한다. `isFullScreen`이 테마 플랫폼보다 우선한다. Android와 iOS의 기본은 전체 화면이다. 생성자 키 `material.SearchAnchor.bar`는 진입 컨트롤이다. 열린 화면과 구분한다.

## 생성자 중복 제거

[이름 인덱스](../../crates/dui-native-map/src/content/names.rs)는 명시적 클래스 항목을 생성자 덧쓰기보다 우선한다. Flutter 표에는 패키지 접두사가 없다. 생성자 규칙 53개 중 36개는 변경 없이 상속하며 17개는 기본 규칙을 바꾼다. `material.ExpansionPanelList.radio`는 클래스 표에도 있다. 고유 키는 186 + 53 − 1 = 238개다.

238개에서 외형 2개와 공개 무명 생성자가 없는 클래스 키 `widgets.SystemContextMenu`를 제외한다. 남은 235개는 SDK 무명 생성자 178개와 이름 있는 생성자 57개에 맞는다. 소유자 180개에 명시적 공개 생성자 246개와 인자 4,029개가 있다. 아래 생성자 11개와 인자 208개에는 정확한 키가 없다. 생산자가 다른 경로로 같은 사실을 제공할 수 있어 해당 경로의 근거를 먼저 확인한다.

| 사례 | 생성자 | 인자 | 확인 항목 |
| --- | --- | --- | --- |
| C21 | [`cupertino.CupertinoActivityIndicator.partiallyRevealed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L50) | 4 | 부분 표시 0, 0.5, 1과 회전 표시를 비교한다. |
| C49 | [`cupertino.CupertinoSliverNavigationBar.search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L1009) | 21 | 큰 제목이 접힐 때 필수 검색 필드를 추적한다. |
| C72 | [`material.ActionChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L134) | 26 | 같은 레이블에서 평상시와 누를 때 높이를 비교한다. |
| C71 | [`material.Badge.count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L67) | 13 | 기본 상한에서 999와 1,000을 비교한다. 초과 표시와 숨김을 확인한다. |
| C72 | [`material.ChoiceChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/choice_chip.dart#L114) | 32 | 선택을 누름과 높이와 별개로 바꾼다. |
| C25 | [`material.Dialog.fullscreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L92) | 6 | 일반 대화상자와 여백, 모양, 안전 영역, 뒤로 가기를 비교한다. |
| C72 | [`material.FilterChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filter_chip.dart#L126) | 37 | 필터 변경, 체크 표시와 삭제 콜백을 분리한다. |
| C15 / C16 | [`material.SearchAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L129) | 32 | 앱이 제공하는 두 생성 함수와 위 화면 선택 규칙을 기록한다. |
| C61 | [`material.TabBar.secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1067) | 32 | 같은 컨트롤러에서 기본형과 보조형의 기본값을 비교한다. |
| C69 | [`widgets.ErrorWidget.withDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5650) | 2 | 예외와 빌드 모드를 그리기 결과와 분리한다. |
| C19 | [`widgets.SystemContextMenu.editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L69) | 3 | 편집 상태와 플랫폼 사용 가능 여부, 네이티브 메뉴 표시를 기록한다. |

## 인자 규칙과 파생 사실

[컨트롤 인자 우선순위](../../crates/dui-native-map/src/content/bindings.rs)에 따라 정확한 바인딩과 생성자 덧쓰기를 공통 이름 38개보다 먼저 확인한다. 일치한 생성자 235개의 인자 위치마다 한 번 센다. 이름만으로 규칙 통과를 입증하지 않는다.

| 일치 | 합계 | 스타일 목적지 | 사유 | 묶음 또는 쓰기 없음 | 스타일 경로 없음 |
|---|---|---|---|---|---|
| 자체 규칙 | 82 | 12 | 35 | 0 | 35 |
| 공통 규칙 | 426 | 19 | 44 | 0 | 363 |
| 명시적 null 규칙 | 4 | 0 | 2 | 0 | 2 |
| 이 표에 일치 규칙 없음 | 3,309 | 1,414 | 122 | 64 | 1,709 |
| Σ | 3,821 | 1,445 | 203 | 64 | 2,109 |

null 규칙 4개는 중간·큰 슬리버 바의 `centerTitle`과 `FlutterLogo`의 `duration`, `curve`다. 기타 인자 3,309개에는 `Text`, `SelectableText`, `ErrorWidget`의 위치 인자 5개가 포함된다. 이름과 수신 경로가 모두 없는 1,709개는 [내용](../../rules/input/content.v1.json), 움직임, 스타일, 실행 이벤트 근거를 확인한 뒤 분류한다.

클래스 전용 인자 키 91개 중 바인딩 8개의 19개는 대응 생성자에 같은 이름이 없다. 누락 인자로 분류하기 전에 생산자를 확인한다.

| 사례 | 수 | 필요한 근거 |
|---|---|---|
| C37 | 1 | `CupertinoDatePicker.dateTimeOrder`는 [지역화 문구](../../rules/input/content/flutter-words.v1.json)에서 온다. `dateOrder`와 구분한다. |
| C43 | 1 | `CupertinoListSection.type`은 선택한 생성자에 의존한다. |
| C42 | 1 | `CupertinoTextFormFieldRow.child` 내부의 테두리 없는 편집기를 추적한다. |
| C09 | 1 | `Radio.checked`에는 실제 그룹과 항목 값의 비교가 필요하다. |
| C11 / C12 | 13 | 슬라이더 6개와 범위 슬라이더 7개 사실을 `sliderTheme`에서 따라간다. 트랙 간격, 모양, 오버레이, 값 표시를 부분별로 확인한다. |
| C74 | 2 | `FlutterLogo`와 `FlutterLogoDecoration`의 `picture`에는 생성된 표식이 필요하다. 그림 제공 여부를 따로 확인한다. |

## 외형과 측정 범위

바인딩 186개 중 83개는 [Flutter](../../rules/controls/flutter.v1.json)에서 직접 컨트롤 종류가 일치하고, 53개는 [Material 3 기반](../../rules/controls/material3.v1.json), 50개는 [Cupertino](../../rules/controls/cupertino.v1.json)에서 찾는다. 상속 뒤 개별 부분을 확인한다. 종류 조회만으로 슬롯·상태값을 검증할 수 없다.

[측정 파일](../../rules/controls/measured/flutter.v1.json)에 Material 3 항목 517개와 Cupertino 항목 81개가 있다. 사례 598개의 고유 종류는 39개다. 바인딩 종류 82개 중 38개가 겹치며 나머지 44개는 별도 근거가 필요하다. 측정에만 있는 `time-input`은 `TimePickerDialog` 입력 모드 10개 사례다. 상태 목록 598개 중 407개는 비어 있고 191개는 상태를 명시한다. 빈 목록은 이 파일에서 상태 표시가 없다는 뜻이다. 기본값, 비활성, 상호작용 검증의 근거가 되지 않는다.

[상태 규칙](flutter-state.md)과 [전환 사례](flutter-transitions.md)를 사용해 관측값과 독립 대조군을 선택한다.
