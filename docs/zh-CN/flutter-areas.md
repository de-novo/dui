[English](../en/flutter-areas.md) | 简体中文 | [한국어](../ko/flutter-areas.md)

# Flutter 按观测划分的源码范围

在[固定版本](flutter-audit.md)上结合[声明角色](flutter-roles.md)使用本表。产生记录的 679 个文件分为 61 组。按源文件分配声明。仅在所选应用或 SDK 路径使用该声明时核查末栏问题。

省略文件名后缀 `.dart`。用[收集器](../../scripts/platforms/reference/flutter.dart)的路径首段作为命名空间，末尾文件名作为键。组 ID 仅在本页内使用。先用显式行，再取各命名空间余项。括号内列出本版余项。遇到新文件时停止自动分配。

ID 链接指向代表来源。导出数依据声明或归属类型是否可见，参数依据所属构造。使用前复查内部标记、类型限制和平台条件。未登记成员与读取同样按源码范围确定核查点。

## `dart:ui`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [U01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart) | 几何 | `geometry`, `lerp`, `math` | 260 | 260 | 布局前核实逻辑单位、变换和插值。 |
| [U02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart) | 像素与图层 | `painting`, `compositing` | 545 | 545 | 保留效果顺序、路径、着色器、裁剪和资源归属。 |
| [U03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart) | 段落 | `text` | 334 | 334 | 核查文字范围、字体、方向和整形行。 |
| [U04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart) | 指针与按键 | `pointer`, `key` | 137 | 137 | 消费前跟踪事件顺序和坐标系。 |
| [U05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart) | 引擎语义 | `semantics` | 219 | 219 | 核实标志、角色、动作 ID 及传递。 |
| [U06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart) | 引擎环境 | `window`, `platform_dispatcher` | 383 | 383 | 视图 ID 与边距、显示、区域和生命周期配对。 |
| [U07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/annotations.dart) | 运行时基础 | (`annotations`, `channel_buffers`, `isolate_name_server`, `natives`, `platform_isolate`, `plugins`) | 32 | 32 | 解释结果前核查引擎连接、隔离区与通道能力。 |

## `animation`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [A01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart) | 时间与值 | (`animation`, `animation_controller`, `animation_style`, `animations`, `curves`, `listener_helpers`, `tween`, `tween_sequence`) | 445 | 445 | 对照控制器状态、生效曲线、补间和已过帧。 |

## `physics`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [A02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/clamped_simulation.dart) | 物理模拟 | (`clamped_simulation`, `friction_simulation`, `gravity_simulation`, `simulation`, `spring_simulation`, `tolerance`, `utils`) | 114 | 114 | 记录初始条件、单位、容差和完成。 |

## `scheduler`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [A03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart) | 调度 | (`binding`, `debug`, `priority`, `service_extensions`, `ticker`) | 105 | 105 | 区分已调度回调与实际时钟或帧。 |

## `gestures`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [G01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart) | 输入仲裁 | (`arena`, `binding`, `constants`, `converter`, `debug`, `drag`, `drag_details`, `eager`, `events`, `force_press`, `gesture_details`, `gesture_settings`, `hit_test`, `long_press`, `lsq_solver`, `monodrag`, `multidrag`, `multitap`, `pointer_router`, `pointer_signal_resolver`, `recognizer`, `resampler`, `scale`, `tap`, `tap_and_drag`, `team`, `velocity_tracker`) | 1307 | 1307 | 依次检查原始输入、命中路径、竞争和识别回调。 |

## `semantics`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [S01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/binding.dart) | 语义树 | (`binding`, `debug`, `semantics`, `semantics_event`, `semantics_service`) | 697 | 697 | 核实合并、排除、顺序、值、即时更新和动作分发。 |

## `services`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [S02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart) | 编辑服务 | `autofill`, `clipboard`, `keyboard_inserted_content`, `live_text`, `process_text`, `scribe`, `spell_check`, `text_boundary`, `text_editing`, `text_editing_delta`, `text_formatter`, `text_input`, `text_layout_metrics`, `undo_manager` | 624 | 624 | 解析文本增量、组字、自动填充、输入连接和宿主应答。 |
| [S03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart) | 输入设备 | `hardware_keyboard`, `keyboard_key.g`, `keyboard_maps.g`, `mouse_cursor`, `mouse_tracking`, `raw_keyboard`, `raw_keyboard_android`, `raw_keyboard_fuchsia`, `raw_keyboard_ios`, `raw_keyboard_linux`, `raw_keyboard_macos`, `raw_keyboard_web`, `raw_keyboard_windows` | 1278 | 1278 | 区分逻辑键和物理键并核实目标可用性。 |
| [S04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart) | 资源 | `asset_bundle`, `asset_manifest`, `deferred_component`, `font_loader` | 47 | 47 | 绑定资源包、字体或延迟组件到已知本地版本。 |
| [S05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/browser_context_menu.dart) | 宿主效果 | `browser_context_menu`, `haptic_feedback`, `platform_views`, `predictive_back_event`, `sensitive_content`, `system_chrome`, `system_navigator`, `system_sound` | 258 | 258 | 跟踪返回、系统栏、平台视图、敏感性和反馈的实际传递。 |
| [S06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart) | 状态恢复 | `restoration` | 35 | 35 | 分别采集恢复输入与重建状态。 |
| [S07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_io.dart) | 通道与元数据 | (`_background_isolate_binary_messenger_io`, `_background_isolate_binary_messenger_web`, `app_version`, `binary_messenger`, `binding`, `debug`, `flavor`, `flutter_version`, `message_codec`, `message_codecs`, `platform_channel`, `service_extensions`, `system_channels`) | 192 | 189 | 检查传输、编解码、处理器和构建标识。无响应保留未知。 |

## `foundation`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [F01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart) | 标识与观测 | `key`, `node`, `object`, `observer_list`, `persistent_hash_map` | 50 | 50 | 保留实际的相等性、查找、更改与监听顺序。 |
| [F02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart) | 平台与能力 | `platform`, `_platform_io`, `_platform_web`, `capabilities`, `_capabilities_io`, `_capabilities_web`, `_features`, `constants` | 27 | 19 | 保留实际平台、条件导入与功能条件。 |
| [F03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart) | 公共基础 | (`_bitfield_io`, `_bitfield_web`, `_error_dumper_io`, `_error_dumper_web`, `_isolates_io`, `_isolates_web`, `_timeline_io`, `_timeline_web`, `annotations`, `assertions`, `basic_types`, `binding`, `bitfield`, `collections`, `consolidate_response`, `debug`, `diagnostics`, `isolates`, `licenses`, `memory_allocations`, `print`, `serialization`, `service_extensions`, `stack_frame`, `synchronous_future`, `timeline`, `unicode`) | 776 | 750 | 诊断、工具与元数据需有界面使用证据。 |

## `dart_plugin_registrant`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [F04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/dart_plugin_registrant.dart) | 插件注册 | (`dart_plugin_registrant`) | 1 | 0 | 分开核查插件存在性与目标通道。 |

## `widget_previews`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [F05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widget_previews/widget_previews.dart) | 预览声明 | (`widget_previews`) | 59 | 59 | 将预览专用包装和配置与原应用分开。 |

## `web`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [X00](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/web.dart) | 仅作范围统计 | (`web`) | 80 | 0 | 仅用于核对快照行摘要。 |

## `painting`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [P01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart) | 图像生命周期 | `_network_image_io`, `_network_image_web`, `_web_image_info_io`, `_web_image_info_web`, `image_cache`, `image_decoder`, `image_provider`, `image_resolution`, `image_stream` | 305 | 247 | 记录变体、解码尺寸、缓存、帧、图像流与错误。 |
| [P02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart) | 文字绘制 | `inline_span`, `placeholder_span`, `strut_style`, `text_painter`, `text_scaler`, `text_span`, `text_style` | 301 | 301 | 核查文本段度量、占位、缩放与段落位置。 |
| [P03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart) | 边界与适配 | `alignment`, `box_fit`, `edge_insets`, `fractional_offset`, `geometry`, `matrix_utils` | 301 | 301 | 保留单位、比例、方向、边距、变换与适配。 |
| [P04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/binding.dart) | 绘制设置 | `binding`, `debug`, `shader_warm_up` | 45 | 45 | 区分绑定、诊断、预热与实际帧。 |
| [P05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart) | 色彩与装饰 | (`basic_types`, `beveled_rectangle_border`, `border_radius`, `borders`, `box_border`, `box_decoration`, `box_shadow`, `circle_border`, `clip`, `colors`, `continuous_rectangle_border`, `decoration`, `decoration_image`, `flutter_logo`, `gradient`, `linear_border`, `notched_shapes`, `oval_border`, `paint_utilities`, `rounded_rectangle_border`, `shape_decoration`, `stadium_border`, `star_border`) | 800 | 800 | 按绘制顺序对照形状、填充、边框、阴影与裁剪。 |

## `rendering`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [R01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/decorated_sliver.dart) | 视口与滑动片段 | `decorated_sliver`, `list_wheel_viewport`, `proxy_sliver`, `sliver`, `sliver_clip`, `sliver_fill`, `sliver_fixed_extent_list`, `sliver_grid`, `sliver_group`, `sliver_list`, `sliver_multi_box_adaptor`, `sliver_padding`, `sliver_persistent_header`, `sliver_tree`, `viewport`, `viewport_offset` | 819 | 819 | 区分滚动范围、布局、绘制、缓存与命中几何。 |
| [R02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart) | 渲染与输入 | `editable`, `mouse_tracker`, `paragraph`, `selection` | 436 | 436 | 比较插入符、选择、指针目标、样式文本与语义。 |
| [R03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart) | 合成 | `custom_paint`, `image`, `image_filter_config`, `layer`, `platform_view`, `texture`, `table_border` | 496 | 496 | 检查图层顺序、裁剪与外部表面归属。 |
| [R04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart) | 诊断与绑定 | `binding`, `debug`, `debug_overflow_indicator`, `error`, `performance_overlay`, `service_extensions` | 110 | 110 | 区分诊断浮层、错误路径和屏幕内容。 |
| [R05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart) | 帧变化 | `animated_size`, `tweens` | 53 | 53 | 区分插值与几何变化。 |
| [R06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart) | 布局与渲染生命周期 | (`box`, `custom_layout`, `flex`, `flow`, `layout_helper`, `list_body`, `object`, `proxy_box`, `rotated_box`, `shifted_box`, `stack`, `table`, `view`, `wrap`) | 1521 | 1521 | 检查输入约束、子项布局、偏移、变换和失效。 |

## `widgets`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [W01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) | 条件来源 | `_platform_selectable_region_context_menu_io`, `_platform_selectable_region_context_menu_web`, `_web_image_io`, `_web_image_web`, `_window`, `_window_io`, `_window_linux`, `_window_macos`, `_window_positioner`, `_window_web`, `_window_win32` | 579 | 11 | 保留导入选择、可见性和运行宿主条件。 |
| [W02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart) | 无障碍工具 | `_accessibility_evaluations`, `accessibility_inspector`, `semantics_debugger` | 75 | 8 | 区分诊断输出与被检查的语义树。 |
| [W03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart) | 动画组件 | `animated_cross_fade`, `animated_scroll_view`, `animated_size`, `animated_switcher`, `dual_transition_builder`, `fade_in_image`, `heroes`, `implicit_animations`, `page_transitions_builder`, `repeating_animation_builder`, `status_transitions`, `ticker_provider`, `transitions`, `tween_animation_builder` | 904 | 904 | 复现挂载、时间样本、重定位、中断和移除。 |
| [W04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart) | 事件与焦点 | `actions`, `dismissible`, `drag_boundary`, `drag_target`, `feedback`, `focus_manager`, `focus_scope`, `focus_traversal`, `gesture_detector`, `interactive_viewer`, `keyboard_listener`, `notification_listener`, `raw_keyboard_listener`, `shortcuts`, `tap_region` | 1119 | 1119 | 跟踪目标、动作选择、回调、焦点与消费。 |
| [W05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart) | 文字输入 | `autocomplete`, `autofill`, `context_menu_button_item`, `context_menu_controller`, `default_selection_style`, `default_text_editing_shortcuts`, `desktop_text_selection_toolbar_layout_delegate`, `editable_text`, `form`, `magnifier`, `selectable_region`, `selection_container`, `spell_check`, `system_context_menu`, `text_editing_intents`, `text_selection`, `text_selection_toolbar_anchors`, `text_selection_toolbar_layout_delegate`, `undo_history` | 1212 | 1212 | 比较模型文本、编辑状态、选择、校验和平台交接。 |
| [W06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart) | 滚动 | `draggable_scrollable_sheet`, `list_wheel_scroll_view`, `nested_scroll_view`, `overscroll_indicator`, `page_view`, `pinned_header_sliver`, `primary_scroll_controller`, `reorderable_list`, `scroll_activity`, `scroll_configuration`, `scroll_context`, `scroll_controller`, `scroll_delegate`, `scroll_metrics`, `scroll_notification`, `scroll_notification_observer`, `scroll_physics`, `scroll_position`, `scroll_position_with_single_context`, `scroll_simulation`, `scroll_view`, `scrollable`, `scrollable_helpers`, `scrollbar`, `single_child_scroll_view`, `sliver`, `sliver_clip`, `sliver_fill`, `sliver_floating_header`, `sliver_layout_builder`, `sliver_persistent_header`, `sliver_prototype_extent_list`, `sliver_resizing_header`, `sliver_tree`, `stretch_effect`, `two_dimensional_scroll_view`, `two_dimensional_viewport`, `viewport` | 2460 | 2460 | 跟踪偏移、物理、活动子项、越界、缓存和恢复。 |
| [W07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart) | 显示与主题 | `display_feature_sub_screen`, `icon_theme`, `icon_theme_data`, `inherited_theme`, `localizations`, `media_query`, `orientation_builder`, `safe_area`, `view` | 404 | 404 | 分别改变视图、显示特征、比例、主题和区域。 |
| [W08](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/annotated_region.dart) | 资源与内容 | `annotated_region`, `color_filter`, `decorated_sliver`, `flutter_logo`, `grid_paper`, `icon`, `icon_data`, `image`, `image_filter`, `image_icon`, `placeholder`, `platform_view`, `scroll_aware_image_provider`, `sensitive_content`, `snapshot_widget`, `text`, `texture`, `title`, `widget_span` | 589 | 589 | 记录来源、回退、可见内容和图层顺序。 |
| [W09](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart) | 导航与浮层 | `app`, `bottom_navigation_bar_item`, `dialog`, `modal_barrier`, `navigation_toolbar`, `navigator`, `navigator_pop_handler`, `overlay`, `pages`, `platform_menu_bar`, `pop_scope`, `raw_menu_anchor`, `raw_tooltip`, `router`, `routes`, `will_pop_scope` | 1084 | 1084 | 记录栈、屏障、焦点限制、返回结果和关闭条件。 |
| [W10](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart) | 应用状态与恢复 | `app_lifecycle_listener`, `async`, `automatic_keep_alive`, `date`, `expansible`, `inherited_model`, `inherited_notifier`, `lookup_boundary`, `page_storage`, `radio_group`, `raw_radio`, `restoration`, `restoration_properties`, `shared_app_data`, `toggleable`, `unique_widget`, `value_listenable_builder`, `widget_state` | 546 | 546 | 区分提供者、数据、标识、状态改变、依赖与重放。 |
| [W11](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart) | 树与生命周期 | `adapter`, `binding`, `constants`, `debug`, `disposable_build_context`, `framework`, `performance_overlay`, `service_extensions`, `slotted_render_object_widget`, `standard_component_type`, `widget_inspector` | 757 | 756 | 先核查键和元素复用、挂载与清理，再判断回调的界面影响。 |
| [W12](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart) | 组合与布局 | (`banner`, `basic`, `container`, `indexed_stack`, `layout_builder`, `overflow_bar`, `preferred_size`, `size_changed_layout_notifier`, `spacer`, `table`) | 1427 | 1427 | 比较布局框前展开活动槽、父数据、对齐和约束。 |

## `material`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [M01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart) | 图标值 | `icons`, `animated_icons`, `animated_icons_data` | 8882 | 8882 | 检查字形标识、字体可用性、方向与动画进度。 |
| [M02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_icons_theme.dart) | 主题与默认值 | `action_icons_theme`, `app_bar_theme`, `badge_theme`, `banner_theme`, `bottom_app_bar_theme`, `bottom_navigation_bar_theme`, `bottom_sheet_theme`, `button_bar_theme`, `button_style`, `button_theme`, `card_theme`, `carousel_theme`, `checkbox_theme`, `chip_theme`, `color_scheme`, `colors`, `constants`, `data_table_theme`, `date_picker_theme`, `dialog_theme`, `divider_theme`, `drawer_theme`, `dropdown_menu_theme`, `elevated_button_theme`, `elevation_overlay`, `expansion_tile_theme`, `filled_button_theme`, `floating_action_button_theme`, `icon_button_theme`, `list_tile_theme`, `material_state`, `material_state_mixin`, `menu_bar_theme`, `menu_button_theme`, `menu_style`, `menu_theme`, `navigation_bar_theme`, `navigation_drawer_theme`, `navigation_rail_theme`, `outlined_button_theme`, `page_transitions_theme`, `popup_menu_theme`, `progress_indicator_theme`, `radio_theme`, `scrollbar_theme`, `search_bar_theme`, `search_view_theme`, `segmented_button_theme`, `shadows`, `slider_theme`, `snack_bar_theme`, `switch_theme`, `tab_bar_theme`, `text_button_theme`, `text_selection_theme`, `text_theme`, `theme`, `theme_data`, `time_picker_theme`, `toggle_buttons_theme`, `tooltip_theme`, `typography` | 2935 | 2935 | 按状态解析显式值、组件、环境和生成默认值。 |
| [M03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart) | 编辑与校验 | `adaptive_text_selection_toolbar`, `autocomplete`, `desktop_text_selection`, `desktop_text_selection_toolbar`, `desktop_text_selection_toolbar_button`, `dropdown_menu_form_field`, `input_border`, `input_date_picker_form_field`, `input_decorator`, `magnifier`, `search`, `search_anchor`, `selectable_text`, `selection_area`, `spell_check_suggestions_toolbar`, `spell_check_suggestions_toolbar_layout_delegate`, `text_field`, `text_form_field`, `text_selection`, `text_selection_toolbar`, `text_selection_toolbar_text_button` | 1245 | 1245 | 跟踪编辑、选择控件、搜索、建议和错误槽。 |
| [M04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart) | 日期、时间与区域 | `calendar_date_picker`, `date`, `date_picker`, `material_localizations`, `time`, `time_picker` | 612 | 612 | 核实边界、当前选择、区域、日历和确认。 |
| [M05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart) | 墨迹与动画 | `arc`, `curves`, `ink_decoration`, `ink_highlight`, `ink_ripple`, `ink_sparkle`, `ink_splash`, `ink_well`, `motion`, `no_splash`, `predictive_back_page_transitions_builder` | 316 | 316 | 区分交互起点、主题、有效动画、裁剪与取消。 |
| [M06](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/about.dart) | 导航与浮层 | `about`, `app`, `app_bar`, `banner`, `bottom_app_bar`, `bottom_navigation_bar`, `bottom_sheet`, `dialog`, `drawer`, `drawer_header`, `flexible_space_bar`, `floating_action_button_location`, `menu_anchor`, `navigation_bar`, `navigation_drawer`, `navigation_rail`, `page`, `popup_menu`, `scaffold`, `snack_bar`, `tab_controller`, `tab_indicator`, `tabs`, `tooltip`, `tooltip_visibility`, `user_accounts_drawer_header` | 2124 | 2124 | 检查活动目标、嵌套状态、关闭、焦点与几何。 |
| [M07](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart) | 行与集合 | `carousel`, `data_table`, `data_table_source`, `expansion_panel`, `expansion_tile`, `grid_tile`, `grid_tile_bar`, `list_tile`, `paginated_data_table`, `refresh_indicator`, `reorderable_list`, `scrollbar`, `stepper` | 857 | 857 | 跟踪顺序、结构、数量、活动范围、选择与懒构建。 |
| [M08](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart) | 装饰与表面 | `badge`, `card`, `circle_avatar`, `debug`, `divider`, `material`, `mergeable_material` | 245 | 245 | 对照形状、高度、标签、填充和子项裁剪。 |
| [M09](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_buttons.dart) | 控件 | (`action_buttons`, `action_chip`, `button`, `button_bar`, `button_style_button`, `checkbox`, `checkbox_list_tile`, `chip`, `choice_chip`, `dropdown`, `dropdown_menu`, `elevated_button`, `expand_icon`, `filled_button`, `filter_chip`, `floating_action_button`, `icon_button`, `input_chip`, `material_button`, `outlined_button`, `progress_indicator`, `radio`, `radio_list_tile`, `range_slider`, `range_slider_parts`, `segmented_button`, `slider`, `slider_parts`, `slider_value_indicator_shape`, `switch`, `switch_list_tile`, `text_button`, `toggle_buttons`) | 2562 | 2562 | 比较受控值、启用状态、回调、反馈与重建。 |

## `cupertino`

| ID | 范围 | 文件 | 行 | 导出 | 独立核查 |
| --- | --- | --- | --- | --- | --- |
| [C01](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart) | 配色与字形 | `colors`, `constants`, `debug`, `icon_theme_data`, `icons`, `interface_level`, `localizations`, `text_theme`, `theme` | 1673 | 1673 | 解析明暗、界面层级、对比度、排版与字体资源。 |
| [C02](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart) | 文本与菜单 | `adaptive_text_selection_toolbar`, `context_menu`, `context_menu_action`, `desktop_text_selection`, `desktop_text_selection_toolbar`, `desktop_text_selection_toolbar_button`, `magnifier`, `menu_anchor`, `search_field`, `spell_check_suggestions_toolbar`, `text_field`, `text_form_field_row`, `text_selection`, `text_selection_toolbar`, `text_selection_toolbar_button` | 657 | 657 | 对照编辑、清空、选择、菜单可见性与动作交接。 |
| [C03](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart) | 页面与面板 | `app`, `bottom_tab_bar`, `dialog`, `nav_bar`, `page_scaffold`, `route`, `sheet`, `tab_scaffold`, `tab_view` | 567 | 567 | 跟踪路由、标签、安全区、滑动、模态屏障与恢复。 |
| [C04](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/expansion_tile.dart) | 列表与表单 | `expansion_tile`, `form_row`, `form_section`, `list_section`, `list_tile`, `refresh`, `scrollbar` | 186 | 186 | 检查分组行、可见性、刷新状态与滚动几何。 |
| [C05](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart) | 控件 | (`activity_indicator`, `button`, `checkbox`, `cupertino_focus_halo`, `date_picker`, `picker`, `radio`, `segmented_control`, `slider`, `sliding_segmented_control`, `switch`, `thumb_painter`) | 455 | 455 | 核对选中或待定值、手势、回调和生效外观。 |

## 边界核查

快照含 714 个 Dart 文件。其余 35 个文件虽未为此收集器贡献标识，仍可能选择实现或导出声明。保留导入条件与[解析后的命名空间](flutter-index.md)。桌面、平台专用或预览路径均按条件处理。`X00` 组仅保留原摘要。
