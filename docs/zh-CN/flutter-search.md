[English](../en/flutter-search.md) | 简体中文 | [한국어](../ko/flutter-search.md)

# Flutter 项目案例 · Compass 搜索

[测试源码](flutter-search-tests.md) · [尺寸与样式](flutter-search-layout.md) · [转换与比较](flutter-search-model.md) · [场景](flutter-search-scenarios.md)

[#2038](https://github.com/de-novo/dui/issues/2038) 从已知会话、本地仓库和全新搜索表单开始。人数为零时按钮没有按压回调。选择大洲和日期范围，再增加一名旅客。同一控件可变为可操作。保存、重试和导航需分别观测。此为源码分析计划。本次没有运行应用、测试或宿主。

[dui `161e57876`](https://github.com/de-novo/dui/tree/161e578767df53d77510eae6b8e43bbe707f5d2e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · [`material_ui 1.5.0`](https://pub.dev/packages/material_ui/versions/1.5.0) · [Flutter architecture](https://docs.flutter.dev/app-architecture/case-study)

应用为 dui 外部的[固定示例](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L17)。[清单](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L24) 允许 `material_ui: any`。该快照无项目锁文件。上述独立包按 [SDK 锁](flutter-packages.md)作为条件对照。应用数值前记录项目实际的锁文件和包位置。

## 首帧的决定因素

| 源码 | 状态与依据 |
| --- | --- |
| [`MainApp`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_development.dart#L18) · [`/search`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/routing/router.dart#L53) | 使用本地提供方。固定[认证](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/routing/router.dart#L127)和请求路径。重定向可能显示登录。路由创建视图模型后再标识本次搜索实例。 |
| [`SearchFormViewModel`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L26) · [`load`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L91) | 构造时开始加载。初始记录无大洲或日期范围，人数为零。首帧可能在完成后。分别存储构造、首帧和稳定帧。 |
| [`getContinents`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L99) · [`SearchFormContinent`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L32) | 加载命令控制加载中、错误和重试、列表。大洲加载错误会在读取配置前返回。配置错误也会到达外层错误显示。其他控件仍在[列](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L52)中。 |
| [`getItineraryConfig`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L112) · [`ItineraryConfig`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/itinerary_config/itinerary_config.dart#L13) | 成功时替换大洲并直接采用存储人数或零。存储负数绕过设置器下限。仅两端日期齐全才替换范围。晚到的加载可能覆盖编辑或保留先前的日期范围。 |
| [`ListenableBuilder`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L59) · [`child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L1172) | 提交构建器监听视图模型。分别追踪复用的标签子项、[键](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L67)、状态对象和监听器。命令另有结果监听器。每个通知不一定对应单独一帧。 |

## 全部输入组合

`C` 指[大洲](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L51)非空，`R` 指[范围](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L63)非空，`G` 指[人数](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L74)为正。独立于加载、保存计算[有效性](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L38)。[按钮](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L68)仅在有效时有按压回调。所有组合均无长按回调。末列是命中测试、焦点和语义树核查前的静止态点按资格。

| C | R | G | `valid` | `onPressed` | `WidgetState.disabled` | 点按 |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 0 | 0 | 0 | `null` | 1 | 0 |
| 0 | 0 | 1 | 0 | `null` | 1 | 0 |
| 0 | 1 | 0 | 0 | `null` | 1 | 0 |
| 0 | 1 | 1 | 0 | `null` | 1 | 0 |
| 1 | 0 | 0 | 0 | `null` | 1 | 0 |
| 1 | 0 | 1 | 0 | `null` | 1 | 0 |
| 1 | 1 | 0 | 0 | `null` | 1 | 0 |
| 1 | 1 | 1 | 1 | `execute` | 0 | 1 |

| 变更 | 边界及效果 |
| --- | --- |
| [`C`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L146) | 按名称选择。再次点按已选名称会取消。重名影响选择和[子项键](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L58)。空字符串或陈旧非空名称也通过此条件。另验[结果筛选](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/view_models/results_viewmodel.dart#L73)。 |
| [`R`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L32) | 选择器读取两次当前时间并使用 365 天时长。[选择器](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/date_picker.dart#L1237)把端点化为日期。[取消](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/date_picker.dart#L1592)不返回范围，[后续处理](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L36)会写入该结果。没有传入初始范围。[相同日期](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/date.dart#L470)通过顺序断言。逆序另作调试拒绝案例。 |
| [`G−`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L68) · [`G+`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L87) | 在零时减少仍会调用设置器并通知。从一降至零会失去点按资格。此设置器未强制上限。另测多位数文字。 |

## 保存与重试

| 源码 | 按序保留的内容 |
| --- | --- |
| [`Command0`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L81) · [`running`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L56) | 运行中再次调用会在启动另一操作前返回。否则先标记运行、清除旧结果并通知，再启动操作。分别比较回调次数、命令入口次数及写入次数。视图模型的有效性检查不读取运行状态。 |
| [`_updateItineraryConfig`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L133) | 记录写入时的大洲、两个日期和人数。重新构造配置。[目的地和活动](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/itinerary_config/itinerary_config.dart#L27)恢复默认值。后续编辑是另一状态。测试结果待定时修改表单。 |
| [`Result.ok`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/itinerary_config/itinerary_config_repository_memory.dart#L24) · [`_onResult`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L78) | [本地](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L124)和[远程](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L81)提供方均在内存中写入行程。该路径返回成功。完成后已挂接的监听器先[清除并通知](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L47)再请求[结果页](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L81)。调用方恢复时命令可能已清空。分查路由请求、重定向和[结果加载](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/view_models/results_viewmodel.dart#L24)。 |
| [`Result.error`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L84) · [`SnackBarAction`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L91) | 用单独标识的错误仓库测试该分支。返回错误会清除、反馈并允许重试。重试直接调用命令，使用当时的数据。若已清除日期，需分查[断言](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L134)和后续强制日期访问。未确认生产环境发生此错误。 |
| [`finally`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/utils/command.dart#L66) | 操作抛出的异常会清除运行标记并通知。命令不会将抛出变成返回错误。分开记录失败的异步调用、错误结果和监听器缺失。 |
| [`initState`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L34) · [`didUpdateWidget`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L39) · [`dispose`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L46) | 替换视图模型或离开路由时跟踪移除与注册。替换后完成原命令。写入可完成而该控件不导航。检查活动监听器的数量与所有者。 |
