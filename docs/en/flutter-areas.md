English | [简体中文](../zh-CN/flutter-areas.md) | [한국어](../ko/flutter-areas.md)

# Flutter source areas by observation

Pair this table with [declaration roles](flutter-roles.md) at the [pinned revision](flutter-audit.md). The 679 files contributing records split into 61 groups. Assign each declaration to the group of its source file. The question in the last column applies only if the selected app or SDK path uses that declaration.

File names omit `.dart`. Use the first path segment from the [reader](../../scripts/platforms/reference/flutter.dart) as the namespace and the final filename as the key. Group IDs are local to this page. Select the explicit rows first, then the remainder within each namespace. Names in parentheses enumerate the remainder at this revision. Stop on an unfamiliar file.

The link on each ID points to a representative source. Export counts use a visible declaration or owner, including the declaring constructor for a parameter. Recheck internal annotations, type restrictions and platform conditions before using it. Source areas describe what to check, even for an unregistered member or a read.

## `dart:ui`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [U01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart) | Geometry | `geometry`, `lerp`, `math` | 260 | 260 | Resolve logical units, transforms and interpolation before layout. |
| [U02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart) | Pixels and layers | `painting`, `compositing` | 545 | 545 | Preserve ordered effects, paths, shaders, clips and asset ownership. |
| [U03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart) | Paragraphs | `text` | 334 | 334 | Check text ranges, fonts, direction and shaped lines. |
| [U04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart) | Pointer and keys | `pointer`, `key` | 137 | 137 | Track event order and coordinate space before consumption. |
| [U05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart) | Engine semantics | `semantics` | 219 | 219 | Require flags, roles, action IDs and delivery. |
| [U06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart) | Engine environment | `window`, `platform_dispatcher` | 383 | 383 | Pair a view ID with insets, display, locale and lifecycle. |
| [U07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/annotations.dart) | Runtime plumbing | (`annotations`, `channel_buffers`, `isolate_name_server`, `natives`, `platform_isolate`, `plugins`) | 32 | 32 | Check engine linkage, isolate and channel availability before interpreting results. |

## `animation`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [A01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart) | Timing and values | (`animation`, `animation_controller`, `animation_style`, `animations`, `curves`, `listener_helpers`, `tween`, `tween_sequence`) | 445 | 445 | Compare controller state, effective curve, tween and elapsed frame. |

## `physics`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [A02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/clamped_simulation.dart) | Simulation | (`clamped_simulation`, `friction_simulation`, `gravity_simulation`, `simulation`, `spring_simulation`, `tolerance`, `utils`) | 114 | 114 | Record initial conditions, units, tolerance and completion. |

## `scheduler`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [A03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart) | Scheduling | (`binding`, `debug`, `priority`, `service_extensions`, `ticker`) | 105 | 105 | Distinguish a scheduled callback from a delivered tick or frame. |

## `gestures`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [G01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart) | Input arbitration | (`arena`, `binding`, `constants`, `converter`, `debug`, `drag`, `drag_details`, `eager`, `events`, `force_press`, `gesture_details`, `gesture_settings`, `hit_test`, `long_press`, `lsq_solver`, `monodrag`, `multidrag`, `multitap`, `pointer_router`, `pointer_signal_resolver`, `recognizer`, `resampler`, `scale`, `tap`, `tap_and_drag`, `team`, `velocity_tracker`) | 1307 | 1307 | Verify raw input, hit path, arena and recognized callback in order. |

## `semantics`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [S01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/binding.dart) | Semantic tree | (`binding`, `debug`, `semantics`, `semantics_event`, `semantics_service`) | 697 | 697 | Check merge, exclusion, order, values, live updates and dispatched actions. |

## `services`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [S02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart) | Editing services | `autofill`, `clipboard`, `keyboard_inserted_content`, `live_text`, `process_text`, `scribe`, `spell_check`, `text_boundary`, `text_editing`, `text_editing_delta`, `text_formatter`, `text_input`, `text_layout_metrics`, `undo_manager` | 624 | 624 | Resolve text deltas, composing, autofill, input connection and host responses. |
| [S03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart) | Input devices | `hardware_keyboard`, `keyboard_key.g`, `keyboard_maps.g`, `mouse_cursor`, `mouse_tracking`, `raw_keyboard`, `raw_keyboard_android`, `raw_keyboard_fuchsia`, `raw_keyboard_ios`, `raw_keyboard_linux`, `raw_keyboard_macos`, `raw_keyboard_web`, `raw_keyboard_windows` | 1278 | 1278 | Keep logical and physical keys separate and check target-specific availability. |
| [S04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart) | Resources | `asset_bundle`, `asset_manifest`, `deferred_component`, `font_loader` | 47 | 47 | Bind a bundle, font or deferred component to a known local version. |
| [S05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/browser_context_menu.dart) | Host effects | `browser_context_menu`, `haptic_feedback`, `platform_views`, `predictive_back_event`, `sensitive_content`, `system_chrome`, `system_navigator`, `system_sound` | 258 | 258 | Track back, system bars, platform views, sensitivity and feedback with actual delivery. |
| [S06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart) | Persistence | `restoration` | 35 | 35 | Capture restoration payload and the reconstructed state independently. |
| [S07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_io.dart) | Channels and metadata | (`_background_isolate_binary_messenger_io`, `_background_isolate_binary_messenger_web`, `app_version`, `binary_messenger`, `binding`, `debug`, `flavor`, `flutter_version`, `message_codec`, `message_codecs`, `platform_channel`, `service_extensions`, `system_channels`) | 192 | 189 | Check transport, codec, handler and build identity. Missing responses stay unknown. |

## `foundation`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [F01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart) | Identity and observations | `key`, `node`, `object`, `observer_list`, `persistent_hash_map` | 50 | 50 | Preserve equality, lookup, changes and listener ordering where used. |
| [F02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart) | Platform and capabilities | `platform`, `_platform_io`, `_platform_web`, `capabilities`, `_capabilities_io`, `_capabilities_web`, `_features`, `constants` | 27 | 19 | Keep effective platform, conditional import and feature gates. |
| [F03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart) | Shared infrastructure | (`_bitfield_io`, `_bitfield_web`, `_error_dumper_io`, `_error_dumper_web`, `_isolates_io`, `_isolates_web`, `_timeline_io`, `_timeline_web`, `annotations`, `assertions`, `basic_types`, `binding`, `bitfield`, `collections`, `consolidate_response`, `debug`, `diagnostics`, `isolates`, `licenses`, `memory_allocations`, `print`, `serialization`, `service_extensions`, `stack_frame`, `synchronous_future`, `timeline`, `unicode`) | 776 | 750 | Require use at a screen boundary before promoting diagnostics, utilities or metadata. |

## `dart_plugin_registrant`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [F04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/dart_plugin_registrant.dart) | Plugin registration | (`dart_plugin_registrant`) | 1 | 0 | Check plugin presence and target channel separately. |

## `widget_previews`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [F05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart) | Preview declarations | (`widget_previews`) | 59 | 59 | Retain preview-only wrapper and setup apart from the original app. |

## `web`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [X00](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart) | Scope only | (`web`) | 80 | 0 | Included only to verify the pinned row digest. |

## `painting`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [P01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart) | Image lifecycle | `_network_image_io`, `_network_image_web`, `_web_image_info_io`, `_web_image_info_web`, `image_cache`, `image_decoder`, `image_provider`, `image_resolution`, `image_stream` | 305 | 247 | Capture variant, decoded size, cache state, frame, stream and error. |
| [P02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart) | Text painting | `inline_span`, `placeholder_span`, `strut_style`, `text_painter`, `text_scaler`, `text_span`, `text_style` | 301 | 301 | Check resolved run metrics, placeholders, scaling and paragraph placement. |
| [P03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart) | Bounds and fitting | `alignment`, `box_fit`, `edge_insets`, `fractional_offset`, `geometry`, `matrix_utils` | 301 | 301 | Keep units, fractions, direction, insets, transforms and fit. |
| [P04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/binding.dart) | Paint setup | `binding`, `debug`, `shader_warm_up` | 45 | 45 | Separate binding, diagnostics and warm-up from an actual frame. |
| [P05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart) | Color and decoration | (`basic_types`, `beveled_rectangle_border`, `border_radius`, `borders`, `box_border`, `box_decoration`, `box_shadow`, `circle_border`, `clip`, `colors`, `continuous_rectangle_border`, `decoration`, `decoration_image`, `flutter_logo`, `gradient`, `linear_border`, `notched_shapes`, `oval_border`, `paint_utilities`, `rounded_rectangle_border`, `shape_decoration`, `stadium_border`, `star_border`) | 800 | 800 | Compare shape, fill, border, shadow and clipping in paint order. |

## `rendering`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [R01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/decorated_sliver.dart) | Viewport and slivers | `decorated_sliver`, `list_wheel_viewport`, `proxy_sliver`, `sliver`, `sliver_clip`, `sliver_fill`, `sliver_fixed_extent_list`, `sliver_grid`, `sliver_group`, `sliver_list`, `sliver_multi_box_adaptor`, `sliver_padding`, `sliver_persistent_header`, `sliver_tree`, `viewport`, `viewport_offset` | 819 | 819 | Separate scroll extent, layout, paint, cache and hit geometry. |
| [R02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart) | Rendering and input | `editable`, `mouse_tracker`, `paragraph`, `selection` | 436 | 436 | Compare caret, selection, pointer targets, styled text and semantics. |
| [R03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart) | Compositing | `custom_paint`, `image`, `image_filter_config`, `layer`, `platform_view`, `texture`, `table_border` | 496 | 496 | Check layer order, clip and external surface ownership. |
| [R04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart) | Diagnostics and binding | `binding`, `debug`, `debug_overflow_indicator`, `error`, `performance_overlay`, `service_extensions` | 110 | 110 | Separate diagnostic overlays and error paths from screen content. |
| [R05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart) | Frame changes | `animated_size`, `tweens` | 53 | 53 | Distinguish interpolation and changed geometry. |
| [R06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart) | Layout and render lifecycle | (`box`, `custom_layout`, `flex`, `flow`, `layout_helper`, `list_body`, `object`, `proxy_box`, `rotated_box`, `shifted_box`, `stack`, `table`, `view`, `wrap`) | 1521 | 1521 | Check incoming constraints, child layout, offsets, transforms and invalidation. |

## `widgets`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [W01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) | Conditional source | `_platform_selectable_region_context_menu_io`, `_platform_selectable_region_context_menu_web`, `_web_image_io`, `_web_image_web`, `_window`, `_window_io`, `_window_linux`, `_window_macos`, `_window_positioner`, `_window_web`, `_window_win32` | 579 | 11 | Preserve import selection, visibility and runtime host gates. |
| [W02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart) | Accessibility tools | `_accessibility_evaluations`, `accessibility_inspector`, `semantics_debugger` | 75 | 8 | Distinguish diagnostic output from the semantics tree under inspection. |
| [W03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart) | Motion widgets | `animated_cross_fade`, `animated_scroll_view`, `animated_size`, `animated_switcher`, `dual_transition_builder`, `fade_in_image`, `heroes`, `implicit_animations`, `page_transitions_builder`, `repeating_animation_builder`, `status_transitions`, `ticker_provider`, `transitions`, `tween_animation_builder` | 904 | 904 | Reproduce mount, elapsed samples, retarget, interruption and removal. |
| [W04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart) | Events and focus | `actions`, `dismissible`, `drag_boundary`, `drag_target`, `feedback`, `focus_manager`, `focus_scope`, `focus_traversal`, `gesture_detector`, `interactive_viewer`, `keyboard_listener`, `notification_listener`, `raw_keyboard_listener`, `shortcuts`, `tap_region` | 1119 | 1119 | Trace target, action selection, callback, focus and consumption. |
| [W05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart) | Text entry | `autocomplete`, `autofill`, `context_menu_button_item`, `context_menu_controller`, `default_selection_style`, `default_text_editing_shortcuts`, `desktop_text_selection_toolbar_layout_delegate`, `editable_text`, `form`, `magnifier`, `selectable_region`, `selection_container`, `spell_check`, `system_context_menu`, `text_editing_intents`, `text_selection`, `text_selection_toolbar_anchors`, `text_selection_toolbar_layout_delegate`, `undo_history` | 1212 | 1212 | Compare model text, editing state, selection, validation and platform handoff. |
| [W06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart) | Scrolling | `draggable_scrollable_sheet`, `list_wheel_scroll_view`, `nested_scroll_view`, `overscroll_indicator`, `page_view`, `pinned_header_sliver`, `primary_scroll_controller`, `reorderable_list`, `scroll_activity`, `scroll_configuration`, `scroll_context`, `scroll_controller`, `scroll_delegate`, `scroll_metrics`, `scroll_notification`, `scroll_notification_observer`, `scroll_physics`, `scroll_position`, `scroll_position_with_single_context`, `scroll_simulation`, `scroll_view`, `scrollable`, `scrollable_helpers`, `scrollbar`, `single_child_scroll_view`, `sliver`, `sliver_clip`, `sliver_fill`, `sliver_floating_header`, `sliver_layout_builder`, `sliver_persistent_header`, `sliver_prototype_extent_list`, `sliver_resizing_header`, `sliver_tree`, `stretch_effect`, `two_dimensional_scroll_view`, `two_dimensional_viewport`, `viewport` | 2460 | 2460 | Follow offset, physics, active children, overscroll, cache and restoration. |
| [W07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart) | Display and theme | `display_feature_sub_screen`, `icon_theme`, `icon_theme_data`, `inherited_theme`, `localizations`, `media_query`, `orientation_builder`, `safe_area`, `view` | 404 | 404 | Vary view, display features, scale, theme and locale independently. |
| [W08](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/annotated_region.dart) | Assets and content | `annotated_region`, `color_filter`, `decorated_sliver`, `flutter_logo`, `grid_paper`, `icon`, `icon_data`, `image`, `image_filter`, `image_icon`, `placeholder`, `platform_view`, `scroll_aware_image_provider`, `sensitive_content`, `snapshot_widget`, `text`, `texture`, `title`, `widget_span` | 589 | 589 | Record source identity, fallback, visible content and layer order. |
| [W09](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart) | Navigation and overlays | `app`, `bottom_navigation_bar_item`, `dialog`, `modal_barrier`, `navigation_toolbar`, `navigator`, `navigator_pop_handler`, `overlay`, `pages`, `platform_menu_bar`, `pop_scope`, `raw_menu_anchor`, `raw_tooltip`, `router`, `routes`, `will_pop_scope` | 1084 | 1084 | Record stack, barrier, focus trap, return result and dismissal condition. |
| [W10](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart) | App state and restoration | `app_lifecycle_listener`, `async`, `automatic_keep_alive`, `date`, `expansible`, `inherited_model`, `inherited_notifier`, `lookup_boundary`, `page_storage`, `radio_group`, `raw_radio`, `restoration`, `restoration_properties`, `shared_app_data`, `toggleable`, `unique_widget`, `value_listenable_builder`, `widget_state` | 546 | 546 | Keep provider, data, identity, state change, dependency and replay apart. |
| [W11](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart) | Tree and lifecycle | `adapter`, `binding`, `constants`, `debug`, `disposable_build_context`, `framework`, `performance_overlay`, `service_extensions`, `slotted_render_object_widget`, `standard_component_type`, `widget_inspector` | 757 | 756 | Check key and element reuse, mount and cleanup before treating a callback as visible. |
| [W12](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart) | Composition and layout | (`banner`, `basic`, `container`, `indexed_stack`, `layout_builder`, `overflow_bar`, `preferred_size`, `size_changed_layout_notifier`, `spacer`, `table`) | 1427 | 1427 | Expand active slots, parent data, alignment and constraints before comparing boxes. |

## `material`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [M01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart) | Icon values | `icons`, `animated_icons`, `animated_icons_data` | 8882 | 8882 | Check glyph identity, font availability, direction and animation progress. |
| [M02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_icons_theme.dart) | Theme and defaults | `action_icons_theme`, `app_bar_theme`, `badge_theme`, `banner_theme`, `bottom_app_bar_theme`, `bottom_navigation_bar_theme`, `bottom_sheet_theme`, `button_bar_theme`, `button_style`, `button_theme`, `card_theme`, `carousel_theme`, `checkbox_theme`, `chip_theme`, `color_scheme`, `colors`, `constants`, `data_table_theme`, `date_picker_theme`, `dialog_theme`, `divider_theme`, `drawer_theme`, `dropdown_menu_theme`, `elevated_button_theme`, `elevation_overlay`, `expansion_tile_theme`, `filled_button_theme`, `floating_action_button_theme`, `icon_button_theme`, `list_tile_theme`, `material_state`, `material_state_mixin`, `menu_bar_theme`, `menu_button_theme`, `menu_style`, `menu_theme`, `navigation_bar_theme`, `navigation_drawer_theme`, `navigation_rail_theme`, `outlined_button_theme`, `page_transitions_theme`, `popup_menu_theme`, `progress_indicator_theme`, `radio_theme`, `scrollbar_theme`, `search_bar_theme`, `search_view_theme`, `segmented_button_theme`, `shadows`, `slider_theme`, `snack_bar_theme`, `switch_theme`, `tab_bar_theme`, `text_button_theme`, `text_selection_theme`, `text_theme`, `theme`, `theme_data`, `time_picker_theme`, `toggle_buttons_theme`, `tooltip_theme`, `typography` | 2935 | 2935 | Resolve explicit, component, ambient and generated defaults by state. |
| [M03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart) | Editing and validation | `adaptive_text_selection_toolbar`, `autocomplete`, `desktop_text_selection`, `desktop_text_selection_toolbar`, `desktop_text_selection_toolbar_button`, `dropdown_menu_form_field`, `input_border`, `input_date_picker_form_field`, `input_decorator`, `magnifier`, `search`, `search_anchor`, `selectable_text`, `selection_area`, `spell_check_suggestions_toolbar`, `spell_check_suggestions_toolbar_layout_delegate`, `text_field`, `text_form_field`, `text_selection`, `text_selection_toolbar`, `text_selection_toolbar_text_button` | 1245 | 1245 | Trace edits, selection controls, search, suggestions and error slots. |
| [M04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart) | Dates, time and locale | `calendar_date_picker`, `date`, `date_picker`, `material_localizations`, `time`, `time_picker` | 612 | 612 | Check bounds, current selection, locale, calendar and confirmation. |
| [M05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart) | Ink and animation | `arc`, `curves`, `ink_decoration`, `ink_highlight`, `ink_ripple`, `ink_sparkle`, `ink_splash`, `ink_well`, `motion`, `no_splash`, `predictive_back_page_transitions_builder` | 316 | 316 | Separate interaction origin, theme, effective animation, clipping and cancellation. |
| [M06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/about.dart) | Navigation and overlays | `about`, `app`, `app_bar`, `banner`, `bottom_app_bar`, `bottom_navigation_bar`, `bottom_sheet`, `dialog`, `drawer`, `drawer_header`, `flexible_space_bar`, `floating_action_button_location`, `menu_anchor`, `navigation_bar`, `navigation_drawer`, `navigation_rail`, `page`, `popup_menu`, `scaffold`, `snack_bar`, `tab_controller`, `tab_indicator`, `tabs`, `tooltip`, `tooltip_visibility`, `user_accounts_drawer_header` | 2124 | 2124 | Check active destination, nested state, dismissal, focus and geometry. |
| [M07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart) | Rows and collections | `carousel`, `data_table`, `data_table_source`, `expansion_panel`, `expansion_tile`, `grid_tile`, `grid_tile_bar`, `list_tile`, `paginated_data_table`, `refresh_indicator`, `reorderable_list`, `scrollbar`, `stepper` | 857 | 857 | Track ordering, schema, count, active range, selection and lazy construction. |
| [M08](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart) | Decoration and surfaces | `badge`, `card`, `circle_avatar`, `debug`, `divider`, `material`, `mergeable_material` | 245 | 245 | Compare shape, elevation, label, fill and child clip. |
| [M09](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart) | Controls | (`action_buttons`, `action_chip`, `button`, `button_bar`, `button_style_button`, `checkbox`, `checkbox_list_tile`, `chip`, `choice_chip`, `dropdown`, `dropdown_menu`, `elevated_button`, `expand_icon`, `filled_button`, `filter_chip`, `floating_action_button`, `icon_button`, `input_chip`, `material_button`, `outlined_button`, `progress_indicator`, `radio`, `radio_list_tile`, `range_slider`, `range_slider_parts`, `segmented_button`, `slider`, `slider_parts`, `slider_value_indicator_shape`, `switch`, `switch_list_tile`, `text_button`, `toggle_buttons`) | 2562 | 2562 | Compare controlled value, enabled state, callback, feedback and rebuild. |

## `cupertino`

| ID | Area | Files | Rows | Export | Independent check |
| --- | --- | --- | --- | --- | --- |
| [C01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart) | Palette and glyphs | `colors`, `constants`, `debug`, `icon_theme_data`, `icons`, `interface_level`, `localizations`, `text_theme`, `theme` | 1673 | 1673 | Resolve brightness, interface level, contrast, typography and font asset. |
| [C02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart) | Text and menus | `adaptive_text_selection_toolbar`, `context_menu`, `context_menu_action`, `desktop_text_selection`, `desktop_text_selection_toolbar`, `desktop_text_selection_toolbar_button`, `magnifier`, `menu_anchor`, `search_field`, `spell_check_suggestions_toolbar`, `text_field`, `text_form_field_row`, `text_selection`, `text_selection_toolbar`, `text_selection_toolbar_button` | 657 | 657 | Compare edit, clear, selection, menu visibility and action handoff. |
| [C03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart) | Pages and sheets | `app`, `bottom_tab_bar`, `dialog`, `nav_bar`, `page_scaffold`, `route`, `sheet`, `tab_scaffold`, `tab_view` | 567 | 567 | Trace route, tab, safe area, swipe, modal barrier and restoration. |
| [C04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/expansion_tile.dart) | Lists and forms | `expansion_tile`, `form_row`, `form_section`, `list_section`, `list_tile`, `refresh`, `scrollbar` | 186 | 186 | Check group rows, visibility, refresh state and scroll geometry. |
| [C05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart) | Controls | (`activity_indicator`, `button`, `checkbox`, `cupertino_focus_halo`, `date_picker`, `picker`, `radio`, `segmented_control`, `slider`, `sliding_segmented_control`, `switch`, `thumb_painter`) | 455 | 455 | Compare selected or pending value, gesture, callback and effective appearance. |

## Check the boundary

The snapshot includes 714 Dart files. The other 35 contribute no identity to this reader. They may still select an implementation or export a declaration. Preserve import conditions and the [resolved namespace](flutter-index.md). Treat every desktop, platform-specific or preview path as conditional. Group `X00` only preserves the original digest.
