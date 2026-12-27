[English](../en/flutter-scenarios.md) | [简体中文](../zh-CN/flutter-scenarios.md) | 한국어

# Flutter 모바일 시나리오

단일 입력을 바꾸거나 실패 동작을 볼 때 [경계 사례](flutter-boundaries.md)를 추가한다.

관련 사례는 L01–L05를 포함한 [패키지와 로케일 변형](flutter-packages.md)으로 반복한다.

[분석](flutter-audit.md)과 [컨트롤 바인딩](../../rules/controls/bindings.v1.json)을 함께 본다. 82개 사례는 바인딩 186개를 종류별로 묶는다. 클래스 179개, 이름 있는 생성자 5개, 검색 외형 2개다. 전부 미실행이다. 실제 앱이 제공하는 동작만 적용한다. 근거가 없으면 사례를 유지하고 사유를 남긴다.

## 모든 사례의 증거

리비전, 앱 진입점, 플랫폼, 로케일, 글꼴, 픽셀 배율, 시계, 시드와 제공 응답을 기록한다. 초기 상태, 동작, 첫 프레임, 확정 상태, 다시 불러온 상태를 관측한다. 가능한 경우 390×844와 1440×920 논리 픽셀에서 비교한다. 밝고 어두운 테마, 글자 확대, 방향을 따로 바꾼다. 지원하지 않는 창을 표시하고 iOS와 Android 결과를 분리한다.

변환 중 노드·부품·순서·단위·상태·출처를 유지한다. 독립 앱 결과를 공유 배치 및 GPUI와 대조한다. 동작 순서·값·접근성 결과는 정확히 일치해야 한다. 기하·픽셀 허용치는 실행 전에 정한다. 관측이 없으면 미검증이다. 표현할 수 없는 승자는 `unmodeledStyle`에 남긴다. 렌더 불가 셀에는 사유를 기록한다.

## 연속 시나리오

- C08 → C42 → C01. 꺼짐에서 행과 스위치를 따로 탭한다. 변경을 수락하고 다음 변경은 거절한 뒤 비활성에서 재시도한다. 제안값·확정값·읽어 주는 값을 대조한다. 중복 저장이나 비활성 중 변경은 실패다.

- C13 → C19 → C01. 빈 상태에서 한글 조합·확정·선택·삭제·제출 순서로 진행한다. 읽기 전용에서도 반복한다. 조합 범위·선택·커서·포커스·콜백을 대조한다. IME 근거 부재는 따로 기록한다.

- C41 → C22 → C27. 키가 있는 목록을 스크롤하고 새로 고친 뒤 순서를 바꾸고 시트를 연다. 목록 중간과 맨 위에서 드래그한다. 닫은 뒤 테마 변경·글자 확대·다시 불러오기를 수행한다. 항목 식별자와 포커스를 대조한다. 빠른 저장 뒤 이전 결과는 거부한다.

## 사례 목록

| ID | 종류 | 조작→증거 | 바인딩 |
|---|---|---|---|
| C01 | button | 탭·길게 누름·밖으로 이동 후 해제 → 활성 상태와 호출된 콜백을 각각 확인 | cupertino.CupertinoButton, material.ElevatedButton, material.FilledButton, material.MaterialButton, material.OutlinedButton, material.SnackBarAction, material.TextButton |
| C02 | icon-button | 포커스 후 탭하고 비활성 상태에서 반복 → 수행된 명령과 접근성 이름이 일치 | material.CloseButton, material.DrawerButton, material.EndDrawerButton, material.ExpandIcon, material.IconButton |
| C03 | floating-action-button | 본문 스크롤 후 키보드와 하단 바를 표시 → 겹침과 실제 탭 영역이 원본과 일치 | material.FloatingActionButton |
| C04 | back-button | 하위 화면에서 뒤로 이동하고 루트에서 반복 → 경로 복귀 횟수·루트 처리·포커스 위치 일치 | cupertino.CupertinoNavigationBarBackButton, material.BackButton |
| C05 | dialog-action | 각 버튼을 별도로 선택 → 반환값과 강조 부품·닫힘 횟수 일치 | cupertino.CupertinoDialogAction |
| C06 | sheet-action | 취소 후 다시 열어 일반 항목 선택 → 취소와 선택 결과가 구별됨 | cupertino.CupertinoActionSheetAction |
| C07 | checkbox | false부터 세 번 탭하고 허용하지 않은 null도 분리 → 각 단계 값·혼합 의미와 잘못된 조합의 단언 구분 | cupertino.CupertinoCheckbox, material.Checkbox |
| C08 | switch | 탭 후 확정까지 기다리고 비활성에서 재탭 → 제안값과 최종값 구분·중복 변경 없음 | cupertino.CupertinoSwitch, material.Switch |
| C09 | radio-button | 다른 값 선택 후 선택된 항목 재탭 → 그룹 선택값과 해제 가능 여부 일치 | cupertino.CupertinoRadio, material.Radio |
| C10 | segmented-control | 양 끝 항목 선택 후 마지막 선택 해제 시도 → 선택 집합과 비활성 항목 유지 | cupertino.CupertinoSegmentedControl, cupertino.CupertinoSlidingSegmentedControl, material.SegmentedButton, material.ToggleButtons |
| C11 | slider | 가운데로 이동 후 양 끝과 키 증감 확인 → 선택값과 표시 손잡이·단계 일치 | cupertino.CupertinoSlider, material.Slider |
| C12 | range-slider | 서로 접근시켜 같은 값과 교차 시도 → 시작값이 끝값을 넘지 않고 활성 손잡이 일치 | material.RangeSlider |
| C13 | text-field | 한글 조합 후 확정·선택·삭제 → 표시·원문·선택·조합 범위·커서 분리 | cupertino.CupertinoTextField, cupertino.CupertinoTextField.borderless, material.InputDatePickerFormField, material.InputDecorator, material.TextField, material.TextFormField |
| C14 | autocomplete-field | 앞 요청을 늦게 반환하고 항목 선택 → 실제 앱의 응답 채택 순서와 선택 텍스트 일치 | material.Autocomplete |
| C15 | search-field | 검색어 입력 후 지우기와 취소를 각각 실행 → 포커스·텍스트·취소 이벤트 구별 | cupertino.CupertinoSearchTextField, material.SearchAnchor.bar, material.SearchBar |
| C16 | search-view | 전체 화면과 고정형에서 열고 뒤로 이동 → 경계·앵커 복귀·키보드 상태 비교 | SearchAnchor.docked, SearchAnchor.full-screen, material.SearchDelegate |
| C17 | text-label | 폭을 줄이고 글자 확대 후 선택 시도 → 줄 수·말줄임·선택 가능 여부 일치 | material.SelectableText, widgets.Text |
| C18 | text-magnifier | 첫 글자부터 화면 끝까지 선택점 이동 → 확대 표면과 선택점 위치·가림 일치 | cupertino.CupertinoMagnifier, cupertino.CupertinoTextMagnifier, material.Magnifier, material.TextMagnifier |
| C19 | text-selection-toolbar | 읽기 전용과 편집 상태에서 메뉴 열기 → 복사·잘라내기·붙여넣기 가용성 구별 | cupertino.CupertinoAdaptiveTextSelectionToolbar, cupertino.CupertinoDesktopTextSelectionToolbar, cupertino.CupertinoSpellCheckSuggestionsToolbar, cupertino.CupertinoSpellCheckSuggestionsToolbar.editableText, cupertino.CupertinoTextSelectionToolbar, material.AdaptiveTextSelectionToolbar, material.DesktopTextSelectionToolbar, material.SpellCheckSuggestionsToolbar, material.SpellCheckSuggestionsToolbar.editableText, material.TextSelectionToolbar, widgets.SystemContextMenu |
| C20 | progress-bar | 0·중간·1·범위 밖 입력 비교 → 불확정과 확정의 트랙·진행 의미 분리 | cupertino.CupertinoLinearActivityIndicator, material.LinearProgressIndicator |
| C21 | progress-ring | 동일 프레임 시각에서 진행과 정지를 비교 → 회전과 진행률을 구분하고 무한 대기하지 않음 | cupertino.CupertinoActivityIndicator, material.CircularProgressIndicator |
| C22 | refresh-indicator | 당김 취소 후 다시 당겨 완료·실패 → 갱신 횟수와 완료 시각·스크롤 앵커 일치 | cupertino.CupertinoSliverRefreshControl, material.RefreshIndicator, material.RefreshProgressIndicator |
| C23 | alert-dialog | 배경 탭·확인·시스템 뒤로 각각 시도 → 종료 조건과 반환값·배경 접근 차단 일치 | cupertino.CupertinoAlertDialog, material.AlertDialog |
| C24 | about-dialog | 라이선스 목록으로 이동해 복귀 → 원본 메타데이터와 복귀 위치 일치 | material.AboutDialog |
| C25 | dialog | 큰 글자에서 끝 항목 선택 → 내용 스크롤·결과값·버튼 노출 확인 | material.Dialog, material.SimpleDialog |
| C26 | action-sheet | 본문 스크롤 후 취소와 배경 탭 비교 → 고정 취소 영역과 반환값 일치 | cupertino.CupertinoActionSheet |
| C27 | bottom-sheet | 목록 중간과 최상단에서 아래로 드래그 → 스크롤과 시트 닫힘의 실제 소유자 일치 | cupertino.CupertinoSheetRoute, material.BottomSheet, material.ModalBottomSheetRoute |
| C28 | popover | 배경 대비와 클립 경계 변경 → 배경 합성·모서리·자식 경계 일치 | cupertino.CupertinoPopupSurface |
| C29 | menu | 열기·하위 메뉴 이동·외부 탭 → 앵커 방향과 닫힌 층 수 일치 | cupertino.CupertinoContextMenu, cupertino.CupertinoMenuAnchor, material.MenuAnchor |
| C30 | menu-bar | 포커스 이동 후 명령 실행 → 지원 호스트에서 명령 하나만 발생 | material.MenuBar, widgets.PlatformMenuBar |
| C31 | menu-button | 열고 취소한 뒤 재개방해 선택 → 취소·선택 콜백 분리 | material.PopupMenuButton |
| C32 | menu-item | 각각 탭한 후 재개방 → 선택 표시·비활성 동작과 닫힘 일치 | cupertino.CupertinoContextMenuAction, cupertino.CupertinoMenuItem, material.CheckboxMenuButton, material.CheckedPopupMenuItem, material.DropdownMenuItem, material.MenuItemButton, material.PopupMenuItem, material.SimpleDialogOption |
| C33 | menu-separator | 구분선 탭과 키보드 탐색 → 선택 명령이 새로 생기지 않음 | cupertino.CupertinoMenuDivider, material.PopupMenuDivider |
| C34 | drop-down-button | 같은 값 중복·없는 값·빈 목록 분리 → 유효 선택과 디버그 단언 조건이 구분됨 | material.DropdownButton |
| C35 | drop-down-list | 검색 후 선택하고 폼 초기화 → 표시 문자열·선택값·오류 초기화 일치 | material.DropdownButtonFormField, material.DropdownMenu, material.DropdownMenuFormField |
| C36 | calendar | 월 이동 후 윤일과 금지일 선택 시도 → 달력의 실제 선택 가능 범위 일치 | material.CalendarDatePicker, material.YearPicker |
| C37 | date-picker | 양 끝·역전·범위 밖·취소를 비교 → 허용 날짜·반환값·초기화 오류 구분 | cupertino.CupertinoDatePicker, material.DatePickerDialog, material.DateRangePickerDialog |
| C38 | time-picker | 자정 경계와 분 간격 변경 → 시각과 경과 시간의 단위·반환 타입 구별 | cupertino.CupertinoTimerPicker, material.TimePickerDialog |
| C39 | picker-wheel | 빠르게 돌리고 중간 정지 후 끝으로 이동 → 최종 인덱스와 변경 알림 시점 일치 | cupertino.CupertinoPicker, widgets.ListWheelScrollView |
| C40 | picker-overlay | 글자를 확대하고 방향 전환 → 강조 영역과 실제 선택 항목의 중심 일치 | cupertino.CupertinoPickerDefaultSelectionOverlay |
| C41 | list | 첫 항목을 끝으로 이동 후 취소도 비교 → 인덱스 보정 중복 없이 키와 상태 유지 | material.ReorderableListView |
| C42 | list-row | 행과 내부 컨트롤을 각각 탭 → 이벤트 중복 여부와 병합된 의미 확인 | cupertino.CupertinoFormRow, cupertino.CupertinoListTile, cupertino.CupertinoTextFormFieldRow, material.AboutListTile, material.CheckboxListTile, material.ListTile, material.RadioListTile, material.SwitchListTile |
| C43 | list-section | 행 삭제 후 큰 글자로 전환 → 구분선·모서리·머리말 순서 일치 | cupertino.CupertinoFormSection, cupertino.CupertinoListSection |
| C44 | panel-list | 두 패널을 순서대로 펼침 → 동시 펼침 가능 여부와 열린 ID 일치 | material.ExpansionPanelList, material.ExpansionPanelList.radio |
| C45 | expander | 입력 후 접고 다시 펼침 → 상태 보존 옵션과 실제 자식 수명 일치 | cupertino.CupertinoExpansionTile, material.ExpansionTile |
| C46 | grid-cell | 좁은 폭에서 긴 제목과 양쪽 아이콘 표시 → 제목 잘림과 아이콘 영역 일치 | material.GridTileBar |
| C47 | table | 정렬 후 페이지 이동·마지막 행 삭제 → 행 키·페이지·선택 개수 일치 | material.DataTable, material.PaginatedDataTable |
| C48 | carousel | 빠른 스와이프 후 역방향 이동 → 정지 항목과 노출 폭 일치 | material.CarouselView |
| C49 | navigation-bar | 최상단부터 끝까지 스크롤 후 복귀 → 제목 전환·안전 영역·고정 여부 일치 | cupertino.CupertinoNavigationBar, cupertino.CupertinoSliverNavigationBar, material.AppBar, material.FlexibleSpaceBar, material.SliverAppBar |
| C50 | navigation-drawer | 가장자리 드래그 후 뒤로 이동 → 서랍만 닫히는지와 포커스 복구 비교 | material.Drawer, material.NavigationDrawer |
| C51 | navigation-drawer-header | 상단 inset과 글자 확대 변경 → 상태바 여백·머리말 경계 일치 | material.DrawerHeader |
| C52 | navigation-drawer-item | 목적지 선택 후 재선택 → 선택 인덱스와 실제 이동 횟수 일치 | material.NavigationDrawerDestination |
| C53 | navigation-indicator | 목적지 변경 중 중간 프레임 비교 → 표시기 위치와 이전·다음 상태 구분 | material.NavigationIndicator |
| C54 | navigation-rail | 폭을 바꾼 뒤 끝 목적지 선택 → 레이블·선택 표시·스크롤 일치 | material.NavigationRail |
| C55 | navigation-rail-item | 선택하고 포커스를 다른 곳으로 이동 → 포커스와 선택 스타일 독립 | material.NavigationRailDestination |
| C56 | toolbar | 버튼 위치 변경 후 키보드 표시 → 노치·안전 영역·터치 영역 일치 | material.BottomAppBar |
| C57 | classic-tab-bar | 첫·마지막 항목 왕복 → 라벨 노출과 선택 색·위치 일치 | material.BottomNavigationBar |
| C58 | tab | 글자 확대 및 RTL 전환 → 내용 높이와 의미 이름 일치 | material.Tab |
| C59 | tab-bar | 끝 인덱스 선택 후 범위 밖 초기값 검토 → 선택 가능한 인덱스와 디버그 단언 구분 | cupertino.CupertinoTabBar, material.NavigationBar |
| C60 | tab-bar-item | 선택 전후 큰 글자로 변경 → 아이콘 교체·레이블·접근성 선택 일치 | material.NavigationDestination |
| C61 | tab-strip | 탭과 페이지 스와이프를 번갈아 수행 → 컨트롤러 인덱스와 표시기 동기화 | material.TabBar |
| C62 | page | 키보드 표시 후 회전하고 복귀 → 본문 크기·inset·탭별 보존 상태 일치 | cupertino.CupertinoPageScaffold, cupertino.CupertinoTabScaffold, material.Scaffold |
| C63 | page-indicator | 첫 페이지에서 끝으로 이동하고 취소 → 선택 점과 실제 페이지 인덱스 일치 | material.TabPageSelector, material.TabPageSelectorIndicator |
| C64 | step | 오류를 수정해 완료로 전환 → 아이콘·제목·상태 의미 일치 | material.Step |
| C65 | step-list | 다음·이전·직접 선택·취소 → 검증 실패 시 이동 여부와 입력 보존 일치 | material.Stepper |
| C66 | snack-bar | 첫 동작을 누르고 다음 알림의 종료 대기 → 대기열 순서·동작 횟수·종료 이유 일치 | material.SnackBar |
| C67 | message-bar | 본문 스크롤 후 닫기 → 배너가 차지한 높이와 해제 뒤 복원 일치 | material.MaterialBanner |
| C68 | tooltip | 길게 누름과 해제·다른 요소 탭 → 표시 지연·닫힘·접근성 설명 비교 | material.Tooltip |
| C69 | error-box | 오류 원본과 복구 후 화면 대조 → 앱 오류와 DUI 자체 실패 명확히 구분 | widgets.ErrorWidget |
| C70 | avatar | 이미지 없음과 디코딩 실패 비교 → 표시 우선순위·원형 클립·대체 표시 일치 | material.CircleAvatar |
| C71 | badge | 0·한 자리·상한 초과·RTL 비교 → 원본 숫자와 표시 문자열·위치 분리 | material.Badge |
| C72 | chip | 본문 탭 후 삭제 아이콘 탭 → 선택·삭제 콜백과 의미 영역 구별 | material.ActionChip, material.Chip, material.ChoiceChip, material.FilterChip, material.InputChip, material.RawChip |
| C73 | icon | RTL 전환과 진행 중간값 확인 → 방향 반전·프레임·의미 이름 일치 | cupertino.CupertinoListTileChevron, material.AnimatedIcon, material.BackButtonIcon, material.CloseButtonIcon, material.DrawerButtonIcon, material.EndDrawerButtonIcon |
| C74 | brand-logo | 크기와 표시 형태를 바꾸어 원본 대조 → 비율·텍스트 위치·클립 일치 | painting.FlutterLogoDecoration, widgets.FlutterLogo |
| C75 | corner-ribbon | 방향과 디버그 표시 조건 변경 → 부착 모서리와 빌드 모드 구분 | widgets.Banner, widgets.BannerPainter, widgets.CheckedModeBanner |
| C76 | card | 간격 변경 후 자식이 경계를 넘도록 관찰 → 그림자·클립·경계 결합 일치 | material.Card, material.MergeableMaterial |
| C77 | surface | 누르는 중 표면 색과 고도 변경 → 잉크·자식·표면 합성 순서 일치 | material.Material |
| C78 | divider | 두께 0과 양수·DPR 변경 → 레이아웃 여백과 실제 물리선 분리 | material.Divider, material.VerticalDivider |
| C79 | grid-paper | 배율과 간격·분할 수 변경 → 큰 선과 작은 선 위치·클립 일치 | widgets.GridPaper |
| C80 | placeholder-box | 제약이 있는 축과 없는 축 비교 → 원본 위젯과 DUI 미지원 표시가 구별됨 | widgets.Placeholder |
| C81 | scrollbar | 끝으로 이동 후 손잡이 드래그 → 스크롤 가능 여부·트랙 위치·연결 대상 일치 | cupertino.CupertinoScrollbar, material.Scrollbar, widgets.RawScrollbar |
| C82 | license-page | 항목을 열고 스크롤 후 돌아감 → 원본 등록 자료와 복귀 위치 일치 | material.LicensePage |
