[English](../en/flutter-edit-evidence.md) | [简体中文](../zh-CN/flutter-edit-evidence.md) | 한국어

# Flutter 편집 증거

[편집](flutter-editing.md) · [시나리오](flutter-edit-scenarios.md) · [테스트 호스트](flutter-host.md) · [모델](flutter-model.md)

## 독립적으로 확인할 네 가지

1. **선언.** [Compass 표본](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L24)에서 컨트롤러 두 개를 등장 위치로 구분하고 [해제](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L45)까지 수명, 두 [필드](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L66)와 [버튼 리스너](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/login_screen.dart#L70)를 찾는다. 두 번째 필드만 가림을 명시한다. 제출, 초기 문자열 저장, 백엔드 호출 없이 현재 값 둘에 대한 의존성을 본다.
2. **공식 호스트.** 별도 합성 표본에서 [클라이언트와 상태 메시지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L133), [일반 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L186), [명시적 편집값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L210), [액션](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L231), [연결 종료](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L274)를 비교한다. 프레임마다 컨트롤러, 포커스, 오버레이, 렌더 기하와 의미 트리를 독립적으로 읽는다. 스텁은 설정 갱신을 기록한다. 모바일 채널의 처리는 다를 수 있다.
3. **변환과 그리기.** 선언 출처, 테마·상태에 따라 선택된 실제 값, 관측 범위를 따로 보존한다. 레이아웃과 GPUI는 버전 모델만 읽는다. 고정한 깜박임 시점의 커서 기하, 선택 경계, 가림 길이, 줄바꿈과 의미 동작을 비교한다. 확인된 최종 스타일을 모델이 표현할 수 없을 때만 `unmodeledStyle`을 쓴다. 빠진 상태, 콜백과 미확정 최종 값은 별도 근거가 필요하다.
4. **독립 대조.** 원본 빌드, OS, 로케일, 글꼴, 글자 배율, 밀도, 키보드, 입력기와 캡처 시점을 맞춘다. 합성 입력으로 네이티브 선택, IME 조합, 자동 완성, 접근성을 채널 기록과 비교한다. 원본 대조가 없으면 `unverified`로 둔다. 그릴 수 없는 구체적 이유가 있을 때 `unrenderable`을 쓴다. 이 보고서를 위해 앱, 공식 테스트 호스트, 기기를 실행하지 않았다.

## 이름만으로 놓치는 정보

| 인벤토리 입력 | 보존할 차이 |
| --- | --- |
| `material.TextField.obscureText` · `obscuringCharacter` → `textMask` | 스위치, 글리프와 단위 수를 구분한다. [가림 사례](flutter-conversion.md), 일시 표시, 의미와 실제 출력을 비교한다. |
| `material.TextField.cursorColor` · `cursorErrorColor` · `showCursor` → `caretColor` | 표시 여부, 시점과 [오류별 색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1598)은 독립적이다. 색 일치만으로 깜박임이나 가시성을 확인할 수 없다. |
| `selectionHeightStyle` · `selectionWidthStyle` → `selectionHighlightHeight` · `selectionHighlightWidth` | 혼합 문자, 줄바꿈과 후행 공백의 상자를 비교한다. [핸들·커서 공백](flutter-conversion.md)을 강조색 그리기와 별도로 시험한다. |
| `widgets.EditableText.backgroundCursorColor` · `material.SearchAnchor.isFullScreen` | [인벤토리](platform-inventory.md) 사유는 각각 `surroundings`와 `context`이다. 후자는 두 생성자에서 일치한다. 직접 변환이 없어도 부동 커서와 검색 라우트를 살핀다. |

## 공식 테스트 소스 색인

Flutter 3.50.4로 고정했다. 선정한 파일 57개를 공식 Dart 분석기 14.8.0으로 파싱했다. 대상 표현식 없는 `testWidgets`와 `test` 호출을 구문 위치마다 한 번 센다. 모든 파일의 구문 진단은 없었다. `variant`와 `skip` 열은 이름 있는 인수를 세며 둘 다 있는 167곳을 포함한다. 10곳은 리터럴 설명을 읽을 수 없었다. 반복, 변형, 헬퍼, 플랫폼 필터와 조건부 생략은 실행 수를 바꿀 수 있다. 링크는 파일별 첫 위치를 가리킨다. [반복 포맷](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_test.dart#L11261), [부분 필터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L544)와 [불일치 시험](flutter-formatting.md)을 비교한다.

| 파일 | `testWidgets` | `test` | `variant` | `skip` |
| --- | --- | --- | --- | --- |
| [`cupertino/form_row_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/form_row_test.dart#L10) | 10 | 0 | 0 | 0 |
| [`cupertino/form_section_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/form_section_test.dart#L10) | 13 | 0 | 0 | 0 |
| [`cupertino/search_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/search_field_test.dart#L9) | 37 | 0 | 0 | 0 |
| [`cupertino/spell_check_suggestions_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/spell_check_suggestions_toolbar_test.dart#L14) | 3 | 1 | 0 | 1 |
| [`cupertino/text_field_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_field_cursor_test.dart#L16) | 2 | 0 | 2 | 0 |
| [`cupertino/text_field_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_field_restoration_test.dart#L12) | 2 | 0 | 0 | 0 |
| [`cupertino/text_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_field_test.dart#L238) | 228 | 0 | 108 | 31 |
| [`cupertino/text_form_field_row_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_form_field_row_restoration_test.dart#L12) | 4 | 0 | 0 | 0 |
| [`cupertino/text_form_field_row_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_form_field_row_test.dart#L15) | 26 | 0 | 2 | 3 |
| [`cupertino/text_selection_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_selection_test.dart#L122) | 16 | 0 | 10 | 10 |
| [`cupertino/text_selection_toolbar_button_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_selection_toolbar_button_test.dart#L11) | 4 | 0 | 0 | 0 |
| [`cupertino/text_selection_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/text_selection_toolbar_test.dart#L110) | 10 | 0 | 0 | 8 |
| [`material/autocomplete_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/autocomplete_test.dart#L47) | 22 | 0 | 0 | 0 |
| [`material/search_anchor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_anchor_test.dart#L53) | 112 | 0 | 7 | 2 |
| [`material/search_bar_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_bar_theme_test.dart#L10) | 8 | 3 | 0 | 0 |
| [`material/search_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_test.dart#L36) | 36 | 0 | 2 | 1 |
| [`material/search_view_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/search_view_theme_test.dart#L10) | 8 | 3 | 0 | 0 |
| [`material/selection_area_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/selection_area_test.dart#L22) | 13 | 0 | 7 | 9 |
| [`material/spell_check_suggestions_toolbar_layout_delegate_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/spell_check_suggestions_toolbar_layout_delegate_test.dart#L9) | 1 | 0 | 0 | 0 |
| [`material/spell_check_suggestions_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/spell_check_suggestions_toolbar_test.dart#L38) | 4 | 2 | 0 | 1 |
| [`material/text_field_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_cursor_test.dart#L16) | 4 | 0 | 3 | 0 |
| [`material/text_field_focus_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_focus_test.dart#L13) | 13 | 0 | 3 | 0 |
| [`material/text_field_helper_text_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_helper_text_test.dart#L9) | 1 | 0 | 0 | 0 |
| [`material/text_field_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_restoration_test.dart#L12) | 2 | 0 | 0 | 0 |
| [`material/text_field_splash_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_splash_test.dart#L79) | 2 | 0 | 0 | 0 |
| [`material/text_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_test.dart#L82) | 412 | 0 | 159 | 68 |
| [`material/text_form_field_restoration_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_form_field_restoration_test.dart#L9) | 4 | 0 | 0 | 0 |
| [`material/text_form_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_form_field_test.dart#L32) | 60 | 0 | 7 | 9 |
| [`material/text_selection_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_test.dart#L59) | 16 | 0 | 10 | 8 |
| [`material/text_selection_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_theme_test.dart#L10) | 8 | 3 | 0 | 0 |
| [`material/text_selection_toolbar_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_toolbar_test.dart#L83) | 8 | 0 | 0 | 1 |
| [`material/text_selection_toolbar_text_button_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_selection_toolbar_text_button_test.dart#L11) | 6 | 0 | 0 | 0 |
| [`services/autofill_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/autofill_test.dart#L28) | 0 | 4 | 0 | 0 |
| [`services/clipboard_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/clipboard_test.dart#L17) | 0 | 5 | 0 | 0 |
| [`services/delta_text_input_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/delta_text_input_test.dart#L29) | 0 | 5 | 0 | 0 |
| [`services/scribe_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/scribe_test.dart#L12) | 0 | 4 | 0 | 3 |
| [`services/spell_check_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/spell_check_test.dart#L9) | 0 | 2 | 0 | 0 |
| [`services/text_boundary_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_boundary_test.dart#L60) | 0 | 12 | 0 | 0 |
| [`services/text_editing_delta_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_editing_delta_test.dart#L13) | 0 | 16 | 0 | 0 |
| [`services/text_formatter_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L22) | 0 | 36 | 0 | 0 |
| [`services/text_input_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_input_test.dart#L17) | 13 | 56 | 0 | 1 |
| [`services/undo_manager_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/undo_manager_test.dart#L15) | 0 | 2 | 0 | 0 |
| [`widgets/autocomplete_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/autocomplete_test.dart#L58) | 52 | 0 | 2 | 0 |
| [`widgets/autofill_group_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/autofill_group_test.dart#L14) | 4 | 0 | 0 | 0 |
| [`widgets/default_text_editing_shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/default_text_editing_shortcuts_test.dart#L60) | 22 | 0 | 22 | 2 |
| [`widgets/editable_text_cursor_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_cursor_test.dart#L71) | 26 | 0 | 7 | 0 |
| [`widgets/editable_text_scribble_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_scribble_test.dart#L34) | 10 | 0 | 10 | 9 |
| [`widgets/editable_text_scribe_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_scribe_test.dart#L81) | 5 | 0 | 5 | 5 |
| [`widgets/editable_text_shortcuts_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_shortcuts_test.dart#L124) | 121 | 0 | 115 | 0 |
| [`widgets/editable_text_show_on_screen_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_show_on_screen_test.dart#L63) | 14 | 0 | 0 | 0 |
| [`widgets/editable_text_styles_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_styles_test.dart#L87) | 4 | 0 | 0 | 0 |
| [`widgets/editable_text_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/editable_text_test.dart#L142) | 337 | 1 | 73 | 85 |
| [`widgets/form_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/form_test.dart#L14) | 49 | 0 | 0 | 0 |
| [`widgets/spell_check_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/spell_check_test.dart#L24) | 13 | 0 | 13 | 0 |
| [`widgets/text_selection_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/text_selection_test.dart#L144) | 49 | 2 | 14 | 1 |
| [`widgets/text_selection_toolbar_layout_delegate_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/text_selection_toolbar_layout_delegate_test.dart#L9) | 1 | 0 | 0 | 0 |
| [`widgets/undo_history_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/undo_history_test.dart#L31) | 12 | 0 | 6 | 3 |
| 57 | 1827 | 157 | 587 | 261 |
