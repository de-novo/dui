[English](../en/flutter-areas.md) | [简体中文](../zh-CN/flutter-areas.md) | 한국어

# Flutter 소스 영역별 관측 기준

[고정 판본](flutter-audit.md)에서 이 표와 [선언 역할](flutter-roles.md)을 함께 쓴다. 레코드가 있는 파일 679개를 61개 묶음으로 나눴다. 선언을 원본 파일의 묶음에 연결한다. 마지막 열의 질문은 선택한 앱이나 SDK 경로에서 해당 선언을 사용할 때만 적용한다.

파일명에서 `.dart`를 생략했다. [수집기](../../scripts/platforms/reference/flutter.dart)의 경로 첫 구간을 이름 공간으로, 끝 파일명을 키로 쓴다. 묶음 ID는 이 페이지 안에서만 쓴다. 명시 행을 먼저 적용하고 이름 공간별 나머지를 찾는다. 괄호 안은 이 판본에서 나머지에 해당하는 파일이다. 낯선 파일은 자동 배정하지 않는다.

ID 링크는 대표 소스를 가리킨다. 공개 수는 선언 또는 소유자의 공개 여부를 따르며 인자는 해당 생성자를 따른다. 사용 전에 내부 주석, 타입 제한과 플랫폼 조건을 검사한다. 미등록 멤버나 읽기도 소스 영역에 따라 확인할 지점을 갖는다.

## `dart:ui`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [U01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart) | 기하 | `geometry`, `lerp`, `math` | 260 | 260 | 배치 전에 논리 단위, 변환과 보간을 확인한다. |
| [U02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart) | 픽셀과 레이어 | `painting`, `compositing` | 545 | 545 | 효과 순서, 경로, 셰이더, 클립과 자산 소유자를 보존한다. |
| [U03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart) | 문단 | `text` | 334 | 334 | 문자 범위, 글꼴, 방향과 조판 결과를 본다. |
| [U04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart) | 포인터와 키 | `pointer`, `key` | 137 | 137 | 소비 전 이벤트 순서와 좌표계를 추적한다. |
| [U05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart) | 엔진 접근성 | `semantics` | 219 | 219 | 플래그, 역할, 동작 ID와 전달을 확인한다. |
| [U06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart) | 엔진 환경 | `window`, `platform_dispatcher` | 383 | 383 | 뷰 ID와 인셋·화면·로케일·생명주기를 짝짓는다. |
| [U07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/annotations.dart) | 런타임 기반 | (`annotations`, `channel_buffers`, `isolate_name_server`, `natives`, `platform_isolate`, `plugins`) | 32 | 32 | 결과 해석 전에 엔진 연결, 격리 실행과 채널 가용성을 확인한다. |

## `animation`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [A01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart) | 시간과 값 | (`animation`, `animation_controller`, `animation_style`, `animations`, `curves`, `listener_helpers`, `tween`, `tween_sequence`) | 445 | 445 | 컨트롤러 상태, 적용 곡선, 트윈과 경과 프레임을 대조한다. |

## `physics`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [A02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/clamped_simulation.dart) | 물리 시뮬레이션 | (`clamped_simulation`, `friction_simulation`, `gravity_simulation`, `simulation`, `spring_simulation`, `tolerance`, `utils`) | 114 | 114 | 초기 조건, 단위, 오차와 완료를 기록한다. |

## `scheduler`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [A03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart) | 스케줄링 | (`binding`, `debug`, `priority`, `service_extensions`, `ticker`) | 105 | 105 | 예약된 콜백과 실제 틱·프레임을 구분한다. |

## `gestures`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [G01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart) | 입력 중재 | (`arena`, `binding`, `constants`, `converter`, `debug`, `drag`, `drag_details`, `eager`, `events`, `force_press`, `gesture_details`, `gesture_settings`, `hit_test`, `long_press`, `lsq_solver`, `monodrag`, `multidrag`, `multitap`, `pointer_router`, `pointer_signal_resolver`, `recognizer`, `resampler`, `scale`, `tap`, `tap_and_drag`, `team`, `velocity_tracker`) | 1307 | 1307 | 원본 입력, 적중 경로, 경쟁과 인식 콜백을 순서대로 확인한다. |

## `semantics`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [S01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/binding.dart) | 의미 트리 | (`binding`, `debug`, `semantics`, `semantics_event`, `semantics_service`) | 697 | 697 | 병합, 제외, 순서, 값, 실시간 갱신과 동작 전달을 확인한다. |

## `services`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [S02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart) | 편집 서비스 | `autofill`, `clipboard`, `keyboard_inserted_content`, `live_text`, `process_text`, `scribe`, `spell_check`, `text_boundary`, `text_editing`, `text_editing_delta`, `text_formatter`, `text_input`, `text_layout_metrics`, `undo_manager` | 624 | 624 | 텍스트 변경, 조합, 자동 완성, 입력 연결과 호스트 응답을 확인한다. |
| [S03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart) | 입력 장치 | `hardware_keyboard`, `keyboard_key.g`, `keyboard_maps.g`, `mouse_cursor`, `mouse_tracking`, `raw_keyboard`, `raw_keyboard_android`, `raw_keyboard_fuchsia`, `raw_keyboard_ios`, `raw_keyboard_linux`, `raw_keyboard_macos`, `raw_keyboard_web`, `raw_keyboard_windows` | 1278 | 1278 | 논리 키와 물리 키를 나누고 대상별 가용성을 확인한다. |
| [S04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart) | 리소스 | `asset_bundle`, `asset_manifest`, `deferred_component`, `font_loader` | 47 | 47 | 번들·글꼴·지연 구성요소를 확인한 로컬 버전에 연결한다. |
| [S05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/browser_context_menu.dart) | 호스트 효과 | `browser_context_menu`, `haptic_feedback`, `platform_views`, `predictive_back_event`, `sensitive_content`, `system_chrome`, `system_navigator`, `system_sound` | 258 | 258 | 뒤로 가기, 시스템 바, 플랫폼 뷰, 민감도와 피드백 전달을 추적한다. |
| [S06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart) | 상태 복원 | `restoration` | 35 | 35 | 복원 입력과 재구성된 상태를 따로 기록한다. |
| [S07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_io.dart) | 채널과 메타데이터 | (`_background_isolate_binary_messenger_io`, `_background_isolate_binary_messenger_web`, `app_version`, `binary_messenger`, `binding`, `debug`, `flavor`, `flutter_version`, `message_codec`, `message_codecs`, `platform_channel`, `service_extensions`, `system_channels`) | 192 | 189 | 전송, 코덱, 핸들러와 빌드 식별자를 확인한다. 응답 누락은 미확인이다. |

## `foundation`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [F01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart) | 식별자와 관측 | `key`, `node`, `object`, `observer_list`, `persistent_hash_map` | 50 | 50 | 사용한 동등성, 조회, 변경과 리스너 순서를 보존한다. |
| [F02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart) | 플랫폼과 기능 | `platform`, `_platform_io`, `_platform_web`, `capabilities`, `_capabilities_io`, `_capabilities_web`, `_features`, `constants` | 27 | 19 | 적용 플랫폼, 조건부 가져오기와 기능 조건을 보존한다. |
| [F03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart) | 공통 기반 | (`_bitfield_io`, `_bitfield_web`, `_error_dumper_io`, `_error_dumper_web`, `_isolates_io`, `_isolates_web`, `_timeline_io`, `_timeline_web`, `annotations`, `assertions`, `basic_types`, `binding`, `bitfield`, `collections`, `consolidate_response`, `debug`, `diagnostics`, `isolates`, `licenses`, `memory_allocations`, `print`, `serialization`, `service_extensions`, `stack_frame`, `synchronous_future`, `timeline`, `unicode`) | 776 | 750 | 진단·유틸리티·메타데이터는 화면과 연결된 사용 근거를 확인한다. |

## `dart_plugin_registrant`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [F04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/dart_plugin_registrant.dart) | 플러그인 등록 | (`dart_plugin_registrant`) | 1 | 0 | 플러그인 존재와 대상 채널을 따로 확인한다. |

## `widget_previews`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [F05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart) | 미리보기 선언 | (`widget_previews`) | 59 | 59 | 미리보기 전용 래퍼와 설정은 원본 앱과 분리한다. |

## `web`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [X00](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart) | 범위만 집계 | (`web`) | 80 | 0 | 고정 행 해시 대조에만 포함한다. |

## `painting`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [P01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart) | 이미지 수명 | `_network_image_io`, `_network_image_web`, `_web_image_info_io`, `_web_image_info_web`, `image_cache`, `image_decoder`, `image_provider`, `image_resolution`, `image_stream` | 305 | 247 | 변형, 디코드 크기, 캐시, 프레임, 스트림과 오류를 기록한다. |
| [P02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart) | 문자 그리기 | `inline_span`, `placeholder_span`, `strut_style`, `text_painter`, `text_scaler`, `text_span`, `text_style` | 301 | 301 | 확정된 런 측정값, 자리 표시자, 배율과 문단 위치를 확인한다. |
| [P03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart) | 경계와 맞춤 | `alignment`, `box_fit`, `edge_insets`, `fractional_offset`, `geometry`, `matrix_utils` | 301 | 301 | 단위, 비율, 방향, 인셋, 변환과 맞춤을 보존한다. |
| [P04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/binding.dart) | 그리기 설정 | `binding`, `debug`, `shader_warm_up` | 45 | 45 | 바인딩, 진단과 예열을 실제 프레임과 구분한다. |
| [P05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart) | 색과 장식 | (`basic_types`, `beveled_rectangle_border`, `border_radius`, `borders`, `box_border`, `box_decoration`, `box_shadow`, `circle_border`, `clip`, `colors`, `continuous_rectangle_border`, `decoration`, `decoration_image`, `flutter_logo`, `gradient`, `linear_border`, `notched_shapes`, `oval_border`, `paint_utilities`, `rounded_rectangle_border`, `shape_decoration`, `stadium_border`, `star_border`) | 800 | 800 | 모양, 채우기, 테두리, 그림자와 클립을 그리기 순으로 비교한다. |

## `rendering`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [R01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/decorated_sliver.dart) | 뷰포트와 슬리버 | `decorated_sliver`, `list_wheel_viewport`, `proxy_sliver`, `sliver`, `sliver_clip`, `sliver_fill`, `sliver_fixed_extent_list`, `sliver_grid`, `sliver_group`, `sliver_list`, `sliver_multi_box_adaptor`, `sliver_padding`, `sliver_persistent_header`, `sliver_tree`, `viewport`, `viewport_offset` | 819 | 819 | 스크롤 길이, 배치, 그리기, 캐시와 적중 영역을 구분한다. |
| [R02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart) | 렌더링과 입력 | `editable`, `mouse_tracker`, `paragraph`, `selection` | 436 | 436 | 캐럿, 선택, 포인터 대상, 서식 텍스트와 의미를 대조한다. |
| [R03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart) | 합성 | `custom_paint`, `image`, `image_filter_config`, `layer`, `platform_view`, `texture`, `table_border` | 496 | 496 | 레이어 순서, 클립과 외부 표면 소유권을 확인한다. |
| [R04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart) | 진단과 바인딩 | `binding`, `debug`, `debug_overflow_indicator`, `error`, `performance_overlay`, `service_extensions` | 110 | 110 | 진단 오버레이와 오류 경로를 화면 내용에서 분리한다. |
| [R05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart) | 프레임 변화 | `animated_size`, `tweens` | 53 | 53 | 보간과 기하 변화를 구분한다. |
| [R06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart) | 배치와 렌더 수명 | (`box`, `custom_layout`, `flex`, `flow`, `layout_helper`, `list_body`, `object`, `proxy_box`, `rotated_box`, `shifted_box`, `stack`, `table`, `view`, `wrap`) | 1521 | 1521 | 입력 제약, 자식 배치, 오프셋, 변환과 무효화를 확인한다. |

## `widgets`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [W01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) | 조건부 소스 | `_platform_selectable_region_context_menu_io`, `_platform_selectable_region_context_menu_web`, `_web_image_io`, `_web_image_web`, `_window`, `_window_io`, `_window_linux`, `_window_macos`, `_window_positioner`, `_window_web`, `_window_win32` | 579 | 11 | 가져오기 선택, 공개 여부와 런타임 호스트 조건을 남긴다. |
| [W02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart) | 접근성 도구 | `_accessibility_evaluations`, `accessibility_inspector`, `semantics_debugger` | 75 | 8 | 진단 출력과 검사 중인 의미 트리를 구분한다. |
| [W03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart) | 애니메이션 위젯 | `animated_cross_fade`, `animated_scroll_view`, `animated_size`, `animated_switcher`, `dual_transition_builder`, `fade_in_image`, `heroes`, `implicit_animations`, `page_transitions_builder`, `repeating_animation_builder`, `status_transitions`, `ticker_provider`, `transitions`, `tween_animation_builder` | 904 | 904 | 장착, 경과 표본, 재지정, 중단과 제거를 재현한다. |
| [W04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart) | 이벤트와 포커스 | `actions`, `dismissible`, `drag_boundary`, `drag_target`, `feedback`, `focus_manager`, `focus_scope`, `focus_traversal`, `gesture_detector`, `interactive_viewer`, `keyboard_listener`, `notification_listener`, `raw_keyboard_listener`, `shortcuts`, `tap_region` | 1119 | 1119 | 대상, 동작 선택, 콜백, 포커스와 소비를 추적한다. |
| [W05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart) | 문자 입력 | `autocomplete`, `autofill`, `context_menu_button_item`, `context_menu_controller`, `default_selection_style`, `default_text_editing_shortcuts`, `desktop_text_selection_toolbar_layout_delegate`, `editable_text`, `form`, `magnifier`, `selectable_region`, `selection_container`, `spell_check`, `system_context_menu`, `text_editing_intents`, `text_selection`, `text_selection_toolbar_anchors`, `text_selection_toolbar_layout_delegate`, `undo_history` | 1212 | 1212 | 모델 텍스트, 편집 상태, 선택, 검증과 플랫폼 전달을 비교한다. |
| [W06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart) | 스크롤 | `draggable_scrollable_sheet`, `list_wheel_scroll_view`, `nested_scroll_view`, `overscroll_indicator`, `page_view`, `pinned_header_sliver`, `primary_scroll_controller`, `reorderable_list`, `scroll_activity`, `scroll_configuration`, `scroll_context`, `scroll_controller`, `scroll_delegate`, `scroll_metrics`, `scroll_notification`, `scroll_notification_observer`, `scroll_physics`, `scroll_position`, `scroll_position_with_single_context`, `scroll_simulation`, `scroll_view`, `scrollable`, `scrollable_helpers`, `scrollbar`, `single_child_scroll_view`, `sliver`, `sliver_clip`, `sliver_fill`, `sliver_floating_header`, `sliver_layout_builder`, `sliver_persistent_header`, `sliver_prototype_extent_list`, `sliver_resizing_header`, `sliver_tree`, `stretch_effect`, `two_dimensional_scroll_view`, `two_dimensional_viewport`, `viewport` | 2460 | 2460 | 오프셋, 물리, 활성 자식, 경계 초과, 캐시와 복원을 추적한다. |
| [W07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart) | 화면과 테마 | `display_feature_sub_screen`, `icon_theme`, `icon_theme_data`, `inherited_theme`, `localizations`, `media_query`, `orientation_builder`, `safe_area`, `view` | 404 | 404 | 뷰, 디스플레이 특성, 배율, 테마와 로케일을 따로 바꾼다. |
| [W08](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/annotated_region.dart) | 자산과 내용 | `annotated_region`, `color_filter`, `decorated_sliver`, `flutter_logo`, `grid_paper`, `icon`, `icon_data`, `image`, `image_filter`, `image_icon`, `placeholder`, `platform_view`, `scroll_aware_image_provider`, `sensitive_content`, `snapshot_widget`, `text`, `texture`, `title`, `widget_span` | 589 | 589 | 원본 식별자, 대체, 보이는 내용과 레이어 순서를 기록한다. |
| [W09](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart) | 탐색과 오버레이 | `app`, `bottom_navigation_bar_item`, `dialog`, `modal_barrier`, `navigation_toolbar`, `navigator`, `navigator_pop_handler`, `overlay`, `pages`, `platform_menu_bar`, `pop_scope`, `raw_menu_anchor`, `raw_tooltip`, `router`, `routes`, `will_pop_scope` | 1084 | 1084 | 스택, 배리어, 포커스 제한, 반환 결과와 닫기 조건을 기록한다. |
| [W10](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart) | 앱 상태와 복원 | `app_lifecycle_listener`, `async`, `automatic_keep_alive`, `date`, `expansible`, `inherited_model`, `inherited_notifier`, `lookup_boundary`, `page_storage`, `radio_group`, `raw_radio`, `restoration`, `restoration_properties`, `shared_app_data`, `toggleable`, `unique_widget`, `value_listenable_builder`, `widget_state` | 546 | 546 | 공급자, 데이터, 식별자, 상태 변경, 의존성과 재현을 나눈다. |
| [W11](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart) | 트리와 수명 | `adapter`, `binding`, `constants`, `debug`, `disposable_build_context`, `framework`, `performance_overlay`, `service_extensions`, `slotted_render_object_widget`, `standard_component_type`, `widget_inspector` | 757 | 756 | 콜백의 화면 영향을 판단하기 전에 키와 엘리먼트 재사용, 장착과 정리를 확인한다. |
| [W12](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart) | 구성과 배치 | (`banner`, `basic`, `container`, `indexed_stack`, `layout_builder`, `overflow_bar`, `preferred_size`, `size_changed_layout_notifier`, `spacer`, `table`) | 1427 | 1427 | 상자를 비교하기 전에 활성 슬롯, 부모 데이터, 정렬과 제약을 펼친다. |

## `material`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [M01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart) | 아이콘 값 | `icons`, `animated_icons`, `animated_icons_data` | 8882 | 8882 | 글리프 식별자, 글꼴, 방향과 동작 진행률을 확인한다. |
| [M02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_icons_theme.dart) | 테마와 기본값 | `action_icons_theme`, `app_bar_theme`, `badge_theme`, `banner_theme`, `bottom_app_bar_theme`, `bottom_navigation_bar_theme`, `bottom_sheet_theme`, `button_bar_theme`, `button_style`, `button_theme`, `card_theme`, `carousel_theme`, `checkbox_theme`, `chip_theme`, `color_scheme`, `colors`, `constants`, `data_table_theme`, `date_picker_theme`, `dialog_theme`, `divider_theme`, `drawer_theme`, `dropdown_menu_theme`, `elevated_button_theme`, `elevation_overlay`, `expansion_tile_theme`, `filled_button_theme`, `floating_action_button_theme`, `icon_button_theme`, `list_tile_theme`, `material_state`, `material_state_mixin`, `menu_bar_theme`, `menu_button_theme`, `menu_style`, `menu_theme`, `navigation_bar_theme`, `navigation_drawer_theme`, `navigation_rail_theme`, `outlined_button_theme`, `page_transitions_theme`, `popup_menu_theme`, `progress_indicator_theme`, `radio_theme`, `scrollbar_theme`, `search_bar_theme`, `search_view_theme`, `segmented_button_theme`, `shadows`, `slider_theme`, `snack_bar_theme`, `switch_theme`, `tab_bar_theme`, `text_button_theme`, `text_selection_theme`, `text_theme`, `theme`, `theme_data`, `time_picker_theme`, `toggle_buttons_theme`, `tooltip_theme`, `typography` | 2935 | 2935 | 상태별 명시값, 컴포넌트, 상위 테마와 생성 기본값을 해석한다. |
| [M03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart) | 편집과 검증 | `adaptive_text_selection_toolbar`, `autocomplete`, `desktop_text_selection`, `desktop_text_selection_toolbar`, `desktop_text_selection_toolbar_button`, `dropdown_menu_form_field`, `input_border`, `input_date_picker_form_field`, `input_decorator`, `magnifier`, `search`, `search_anchor`, `selectable_text`, `selection_area`, `spell_check_suggestions_toolbar`, `spell_check_suggestions_toolbar_layout_delegate`, `text_field`, `text_form_field`, `text_selection`, `text_selection_toolbar`, `text_selection_toolbar_text_button` | 1245 | 1245 | 편집, 선택 조작, 검색, 제안과 오류 슬롯을 추적한다. |
| [M04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart) | 날짜·시간·로케일 | `calendar_date_picker`, `date`, `date_picker`, `material_localizations`, `time`, `time_picker` | 612 | 612 | 범위, 현재 선택, 로케일, 달력과 확인을 점검한다. |
| [M05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart) | 잉크와 동작 | `arc`, `curves`, `ink_decoration`, `ink_highlight`, `ink_ripple`, `ink_sparkle`, `ink_splash`, `ink_well`, `motion`, `no_splash`, `predictive_back_page_transitions_builder` | 316 | 316 | 상호작용 시작점, 테마, 유효 애니메이션, 클립과 취소를 나눈다. |
| [M06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/about.dart) | 탐색과 오버레이 | `about`, `app`, `app_bar`, `banner`, `bottom_app_bar`, `bottom_navigation_bar`, `bottom_sheet`, `dialog`, `drawer`, `drawer_header`, `flexible_space_bar`, `floating_action_button_location`, `menu_anchor`, `navigation_bar`, `navigation_drawer`, `navigation_rail`, `page`, `popup_menu`, `scaffold`, `snack_bar`, `tab_controller`, `tab_indicator`, `tabs`, `tooltip`, `tooltip_visibility`, `user_accounts_drawer_header` | 2124 | 2124 | 활성 목적지, 중첩 상태, 닫기, 포커스와 기하를 확인한다. |
| [M07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart) | 행과 컬렉션 | `carousel`, `data_table`, `data_table_source`, `expansion_panel`, `expansion_tile`, `grid_tile`, `grid_tile_bar`, `list_tile`, `paginated_data_table`, `refresh_indicator`, `reorderable_list`, `scrollbar`, `stepper` | 857 | 857 | 순서, 스키마, 개수, 활성 범위, 선택과 지연 생성을 추적한다. |
| [M08](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart) | 장식과 표면 | `badge`, `card`, `circle_avatar`, `debug`, `divider`, `material`, `mergeable_material` | 245 | 245 | 모양, 고도, 레이블, 채우기와 자식 클립을 대조한다. |
| [M09](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart) | 컨트롤 | (`action_buttons`, `action_chip`, `button`, `button_bar`, `button_style_button`, `checkbox`, `checkbox_list_tile`, `chip`, `choice_chip`, `dropdown`, `dropdown_menu`, `elevated_button`, `expand_icon`, `filled_button`, `filter_chip`, `floating_action_button`, `icon_button`, `input_chip`, `material_button`, `outlined_button`, `progress_indicator`, `radio`, `radio_list_tile`, `range_slider`, `range_slider_parts`, `segmented_button`, `slider`, `slider_parts`, `slider_value_indicator_shape`, `switch`, `switch_list_tile`, `text_button`, `toggle_buttons`) | 2562 | 2562 | 제어값, 활성 상태, 콜백, 피드백과 재빌드를 비교한다. |

## `cupertino`

| ID | 영역 | 파일 | 행 | 공개 | 독립 확인 |
| --- | --- | --- | --- | --- | --- |
| [C01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart) | 색상과 글리프 | `colors`, `constants`, `debug`, `icon_theme_data`, `icons`, `interface_level`, `localizations`, `text_theme`, `theme` | 1673 | 1673 | 밝기, 인터페이스 수준, 대비, 타이포그래피와 글꼴 자산을 해석한다. |
| [C02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart) | 문자와 메뉴 | `adaptive_text_selection_toolbar`, `context_menu`, `context_menu_action`, `desktop_text_selection`, `desktop_text_selection_toolbar`, `desktop_text_selection_toolbar_button`, `magnifier`, `menu_anchor`, `search_field`, `spell_check_suggestions_toolbar`, `text_field`, `text_form_field_row`, `text_selection`, `text_selection_toolbar`, `text_selection_toolbar_button` | 657 | 657 | 편집, 지우기, 선택, 메뉴 표시와 동작 전달을 대조한다. |
| [C03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart) | 페이지와 시트 | `app`, `bottom_tab_bar`, `dialog`, `nav_bar`, `page_scaffold`, `route`, `sheet`, `tab_scaffold`, `tab_view` | 567 | 567 | 화면 경로, 탭, 안전 영역, 스와이프, 배리어와 복원을 추적한다. |
| [C04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/expansion_tile.dart) | 목록과 양식 | `expansion_tile`, `form_row`, `form_section`, `list_section`, `list_tile`, `refresh`, `scrollbar` | 186 | 186 | 묶음 행, 가시성, 새로 고침 상태와 스크롤 기하를 확인한다. |
| [C05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart) | 컨트롤 | (`activity_indicator`, `button`, `checkbox`, `cupertino_focus_halo`, `date_picker`, `picker`, `radio`, `segmented_control`, `slider`, `sliding_segmented_control`, `switch`, `thumb_painter`) | 455 | 455 | 선택·대기 값, 제스처, 콜백과 실제 외형을 비교한다. |

## 범위 확인

스냅샷에는 Dart 파일 714개가 있다. 나머지 35개는 이 수집기에 식별자를 제공하지 않으나 구현을 선택하거나 선언을 공개할 수 있다. 가져오기 조건과 [해석된 이름 공간](flutter-index.md)을 보존한다. 데스크톱·플랫폼 전용·미리보기 경로의 적용 여부는 조건부다. `X00` 묶음은 원본 해시 유지용이다.
