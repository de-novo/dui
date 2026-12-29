[English](../en/flutter-topics.md) | 简体中文 | [한국어](../ko/flutter-topics.md)

# Flutter 分主题分析资料

查类从[组件查询](flutter-widget-lookup.md)开始。方法、构造、设值与全局函数从[参数查询](flutter-arguments.md)开始。通过声明库与包锁定文件区分相似名称。遇到观测差异时，通过[对照记录](flutter-evidence.md)找到首次偏离的阶段。

## 决策、项目与执行

| 主题 | 文档 |
| --- | --- |
| 起点 | [移动端分析](flutter-audit.md) · [下一版本决策](flutter-next.md) · [对照记录](flutter-evidence.md) · [场景索引](flutter-scenario-index.md) |
| 项目案例 | [项目案例 · Compass 搜索](flutter-search.md) · [项目案例 · 测试证据边界](flutter-search-tests.md) · [项目案例 · 搜索几何与颜色](flutter-search-layout.md) · [项目案例 · 追踪提交控件在 dui 中的路径](flutter-search-model.md) · [项目案例 · 搜索重放场景](flutter-search-scenarios.md) · [· Compass · 从首屏到下一操作](flutter-screen-replay.md) · [· Compass · 单条路径的执行顺序](flutter-replay-order.md) · [· Compass · 区分外观相近的操作](flutter-replay-actions.md) · [· Compass · 记录、绘制的行与选择](flutter-replay-results.md) · [· Compass · 定位下一操作目标](flutter-replay-geometry.md) · [· Compass · 主题、字号与源码保存](flutter-replay-saves.md) · [· Compass · 判定所需证据](flutter-replay-evidence.md) |
| 平台选择 | [移动端源码范围与平台选择](flutter-mobile-scope.md) · [在 Android 与 iOS 上的平台分支](flutter-platform-choices.md) · [分支选择式之外的平台读写](flutter-platform-reads.md) · [Android 与 iOS 上的 Flutter 自适应控件](flutter-adaptive.md) · [自适应输入与子项调用](flutter-adaptive-inputs.md) · [自适应行为场景](flutter-adaptive-scenarios.md) |
| 官方宿主 | [移动构建证据](flutter-builds.md) · [无移动模拟器的 Flutter 执行](flutter-host.md) · [采样帧的可观测事实](flutter-observations.md) · [参照宿主与存档对照](flutter-host-evidence.md) · [宿主场景](flutter-host-scenarios.md) |
| 路由 | [CLI 中的 Flutter 页面发现](flutter-routes.md) · [导航与页面状态](flutter-navigation.md) · [Compass 源码交叉核查](flutter-compass.md) · [路由场景](flutter-route-scenarios.md) |
| 通用模型 | [输入与公共模型](flutter-model.md) · [取值转换与 Rust 判定](flutter-conversion.md) · [转换路径与产品可达范围](flutter-migration.md) · [证据跟踪实例](flutter-traces.md) · [SDK 与 DUI 登记表双向核对](flutter-registry.md) · [登记数据表与关联规则](flutter-registry-fields.md) · [登记路径的读取与写入](flutter-registry-access.md) · [构造字段与延后依赖](flutter-registry-storage.md) · [输入类型和接收值的比较](flutter-registry-values.md) · [定义、选择与模型写入](flutter-registry-writes.md) · [登记路径对照场景](flutter-registry-cases.md) · [构造核对后的值来源](flutter-origins.md) · [值来源表](flutter-origin-fields.md) · [系统与引擎值](flutter-origin-system.md) · [对象值与默认值](flutter-origin-objects.md) · [几何值与有效时段](flutter-origin-geometry.md) · [使用期间的取值变化](flutter-origin-session.md) · [仅同名的构造参数对](flutter-origin-spelling.md) · [主题与样式输入](flutter-bundles.md) · [主题与样式场景](flutter-bundle-cases.md) · [绘制前的选择](flutter-bundle-controls.md) · [样式表外的 UI 输入](flutter-bundle-extra.md) · [主题证据表说明](flutter-bundle-fields.md) · [界面还原依据](flutter-paint-evidence.md) · [缺少对照的取值形式](flutter-paint-values.md) · [更新前后的行度量](flutter-paint-text.md) · [编辑、焦点与选区](flutter-paint-controls.md) · [编辑与布局界面对照场景](flutter-paint-cases.md) · [对照表说明](flutter-paint-fields.md) |
| 样例证据 | [输入的样例证据](flutter-fixtures.md) · [间接匹配与反例](flutter-fixture-joins.md) · [样式样本及别名对照](flutter-fixture-style.md) · [474 条路径的案例索引](flutter-fixture-cases.md) · [431 条路径的 SDK 追查](flutter-fixture-followup.md) · [直接样式写入之外的界面影响](flutter-screen-effects.md) · [界面空间与方向](flutter-context-boxes.md) · [视口及位置](flutter-context-scrolling.md) · [绘制、图像与字体](flutter-context-paint.md) · [控件状态和浮层](flutter-context-controls.md) · [可见部位及控件](flutter-screen-parts.md) · [依赖使用方的取值](flutter-screen-values.md) · [界面环境与过渡](flutter-screen-states.md) · [触摸、内容和下一操作](flutter-screen-input.md) · [界面证据表](flutter-screen-fields.md) |
| SDK 值核对 | [样本输入与 SDK 值](flutter-sample-values.md) · [样式样本的 SDK 索引](flutter-sample-index.md) · [样式输入重放对照](flutter-sample-controls.md) · [别名类型及值解析](flutter-alias-types.md) · [按类型关系查别名](flutter-alias-index.md) |
| 源码证据 | [SDK 逐项声明索引](flutter-records.md) · [源码记录字段](flutter-record-fields.md) · [逐项声明判定](flutter-decisions.md) · [操作证据](flutter-operation-fields.md) · [操作核查实例](flutter-operation-cases.md) · [公开访问路径查询](flutter-access-paths.md) · [访问路径判定规则](flutter-access-rules.md) · [继承及外部定义](flutter-access-bases.md) · [访问路径对照](flutter-access-cases.md) |

## 组件与声明

| 主题 | 文档 |
| --- | --- |
| 组件 | [查询 Flutter 组件](flutter-widget-lookup.md) · [组件统计与查询示例](flutter-widget-counts.md) · [到达其他路径的 Flutter 组件输入](flutter-widget-paths.md) · [组件输入到达的已登记字段](flutter-widget-fields.md) · [组件输入和接收路径不一致时](flutter-widget-exceptions.md) · [组件查询场景](flutter-widget-comparisons.md) |
| 输入核对 | [组件输入与对照表](flutter-widget-roles.md) · [状态和交互核对](flutter-widget-state.md) · [样式和布局核对](flutter-widget-paint.md) · [内容、无障碍和环境核对](flutter-widget-context.md) |
| 组件场景 | [按构造函数划分的组件场景](flutter-widget-runs.md) · [Cupertino 组件场景](flutter-widget-cupertino-runs.md) · [Material 场景 A–C](flutter-widget-material-a-c-runs.md) · [Material 场景 D–I](flutter-widget-material-d-i-runs.md) · [Material 场景 J–R](flutter-widget-material-j-r-runs.md) · [Material 场景 S](flutter-widget-material-s-runs.md) · [Material 场景 T–Z](flutter-widget-material-t-z-runs.md) · [Widgets 场景 A–B](flutter-widget-widgets-a-b-runs.md) · [Widgets 场景 C–D](flutter-widget-widgets-c-d-runs.md) · [Widgets 场景 E–K](flutter-widget-widgets-e-k-runs.md) · [Widgets 场景 L–P](flutter-widget-widgets-l-p-runs.md) · [Widgets 场景 Q–S](flutter-widget-widgets-q-s-runs.md) · [Widgets 场景 Sliver](flutter-widget-widgets-slivers-runs.md) · [Widgets 场景 T–Z](flutter-widget-widgets-t-z-runs.md) |
| 控件 | [组件目录与 SDK 范围](flutter-widget-catalog.md) · [控件绑定与遗漏](flutter-bindings.md) · [移动端场景](flutter-scenarios.md) · [转换检查](flutter-transitions.md) · [状态、主题和文本解析](flutter-state.md) · [控件之外的组件用例](flutter-widget-scenarios.md) |
| SDK 范围 | [声明及其实际所有者](flutter-declarations.md) · [API 索引核对](flutter-index.md) · [声明角色](flutter-roles.md) · [按观测划分的源码范围](flutter-areas.md) · [样式候选与缺失路径](flutter-style-gaps.md) · [样式候选 · 缺少精确键的 23 条路径](flutter-missing-paths.md) · [缺少样式路径的实际效果](flutter-missing-effects.md) |
| 参数规则 | [声明与参数查询](flutter-arguments.md) · [成员写入和带检查的读取](flutter-argument-access.md) · [声明场景](flutter-argument-cases.md) · [枚举取值域与默认值](flutter-enums.md) · [构造函数缺口](flutter-construction.md) · [输入位置查询](flutter-input-paths.md) · [省略、默认值与空值](flutter-input-defaults.md) · [按输入位置对照取值](flutter-input-probes.md) |
| 值域 | [值、转发及校验](flutter-values.md) · [边界用例](flutter-boundaries.md) · [回调参数及结果](flutter-callables.md) · [回调签名索引](flutter-signatures.md) · [回调场景](flutter-callback-scenarios.md) |

## 从声明到效果

| 主题 | 文档 |
| --- | --- |
| 条件 | [构造函数约束](flutter-checks.md) · [组件层构造函数检查](flutter-widget-checks.md) · [引擎与框架构造函数检查](flutter-sdk-checks.md) · [边界与异常场景](flutter-guard-cases.md) · [构造条件查询](flutter-predicates.md) · [构造异常](flutter-throws.md) · [公开构造记录之外的检查](flutter-predicate-targets.md) · [SDK 全部检查位置](flutter-guards.md) · [条件表与解读规则](flutter-guard-fields.md) · [对照输入与执行顺序](flutter-guard-runs.md) · [重新抛出与断言退出](flutter-rethrows.md) · [源码分支及输入](flutter-branches.md) · [分支表与匹配规则](flutter-branch-fields.md) · [按值选择模式](flutter-switches.md) · [有限取值与守卫用例](flutter-branch-finite.md) · [开放取值用例](flutter-branch-open.md) · [源码分支复核计划](flutter-branch-runs.md) |
| 逐条件用例 | [零及符号](flutter-predicate-zero.md) · [界限及有限性](flutter-predicate-bounds.md) · [关系及索引](flutter-predicate-pairs.md) · [数量与结构](flutter-predicate-collection.md) · [时间及文本](flutter-predicate-time.md) · [互斥输入](flutter-predicate-exclusive.md) · [输入依赖](flutter-predicate-required.md) · [模式及类型](flutter-predicate-modes.md) · [状态及诊断](flutter-predicate-lifecycle.md) |
| 使用路径 | [声明的使用方](flutter-consumers.md) · [构造输入与字段读取](flutter-field-uses.md) · [重写与接收者检查](flutter-dispatch.md) · [官方示例和测试的输入使用](flutter-sample-uses.md) · [间接读取与未找到读取的字段](flutter-field-review.md) · [仍需验证效果的输入](flutter-use-gaps.md) · [使用方验证场景](flutter-use-scenarios.md) |
| 值传递 | [跨调用与接收者的值](flutter-handoffs.md) · [输入路径选择与列指南](flutter-handoff-fields.md) · [未匹配决策的输入](flutter-handoff-limits.md) · [比较覆盖与其他操作数](flutter-handoff-operands.md) · [跨 API 边界的值验证用例](flutter-handoff-cases.md) |

## 绘制与状态

| 主题 | 文档 |
| --- | --- |
| 接收者查询 | [按接收者查找实现](flutter-implementations.md) · [接收者表与一致性核验](flutter-implementation-fields.md) · [形参身份、默认值与类型收窄](flutter-implementation-types.md) · [原始读取路径为空的输入](flutter-implementation-unread.md) · [外部重写的形参依据](flutter-implementation-samples.md) · [主体未读取形参的验证用例](flutter-implementation-effects.md) · [接收者与调用用例](flutter-implementation-cases.md) |
| 补充证据 | [需要进一步核查效果的声明](flutter-effect-checks.md) · [调用 Flutter 声明的其他官方源码](flutter-extra-callers.md) · [取值、设值与效果测量](flutter-accessors.md) · [效果与回读场景](flutter-effect-scenarios.md) |
| 按源码领域 | [效果核查 · 引擎与绘制](flutter-effect-engine.md) · [效果核查 · 手势与语义](flutter-effect-input.md) · [效果核查 · Material 与 Cupertino](flutter-effect-design.md) · [效果核查 · 组件树与控件](flutter-effect-widgets.md) · [效果核查 · 绘制与渲染](flutter-effect-render.md) · [效果核查 · 基础、服务与工具](flutter-effect-services.md) · [效果核查 · 移动入口之外](flutter-effect-other.md) |
| 布局与绘制 | [布局证据](flutter-layout.md) · [滚动与 Sliver 几何](flutter-scroll.md) · [文本、字体与行指标](flutter-text.md) · [绘制、绘图记录与资源](flutter-paint.md) · [动画与帧证据](flutter-motion.md) |
| 主题与环境 | [主题解析](flutter-themes.md) · [主题输入索引](flutter-theme-index.md) · [颜色和字体的来源](flutter-palette.md) · [命名颜色对照](flutter-swatches.md) · [视图和媒体输入](flutter-environment.md) · [文字缩放和更新通知边界](flutter-scaling.md) · [环境对照场景](flutter-environment-scenarios.md) |

## 交互、语言与原生集成

| 主题 | 文档 |
| --- | --- |
| 状态与生命周期 | [元素身份与状态归属](flutter-identity.md) · [状态归属索引](flutter-state-index.md) · [应用生命周期、帧传递与重载](flutter-lifecycle.md) · [状态恢复与保留边界](flutter-restoration.md) · [恢复声明索引](flutter-restoration-index.md) · [身份、生命周期与恢复场景](flutter-lifecycle-scenarios.md) |
| 资源 | [移动资源组装与查找](flutter-assets.md) · [图片选择、解码与缓存证据](flutter-images.md) · [字体选择与文字布局依据](flutter-fonts.md) · [图标标识、字体与变体](flutter-icons.md) · [动画图标路径](flutter-animated-icons.md) · [片元程序和滤镜证据](flutter-shaders.md) · [Compass 资源与重复项身份](flutter-compass-assets.md) · [资源场景](flutter-resource-scenarios.md) |
| 无障碍与触控 | [无障碍契约](flutter-semantics.md) · [输入与辅助交互检查](flutter-input.md) · [移动交互跟踪](flutter-interaction.md) · [移动端指针数据包](flutter-pointers.md) · [检测组件与识别器清单](flutter-detectors.md) · [手势判定与边界](flutter-recognition.md) · [点按、拖动、滑动移除与排序](flutter-drag.md) · [移动交互场景](flutter-interaction-scenarios.md) |
| 物理键盘与焦点 | [硬件按键事件](flutter-key-events.md) · [逻辑键标识](flutter-logical-keys.md) · [物理键标识](flutter-physical-keys.md) · [移动端快捷键](flutter-shortcuts.md) · [焦点与遍历](flutter-focus.md) |
| 编辑 | [移动端文本编辑](flutter-editing.md) · [键盘配置与返回操作](flutter-keyboard.md) · [文本输入连接与增量](flutter-ime.md) · [编辑操作与异步结果](flutter-edit-actions.md) · [自动填充提示与分组](flutter-autofill.md) · [编辑单位、过滤与长度限制](flutter-formatting.md) · [表单状态与校验](flutter-forms.md) · [编辑证据](flutter-edit-evidence.md) · [编辑场景](flutter-edit-scenarios.md) |
| 语言与区域 | [区域设置解析与变化](flutter-locales.md) · [翻译类](flutter-locale-index.md) · [消息键与替换](flutter-messages.md) · [应用消息](flutter-app-locale.md) · [日期、数字和复数数据](flutter-formats.md) · [日期和时间控件](flutter-calendars.md) · [区域与日历场景](flutter-locale-scenarios.md) |
| 包变更 | [包与区域设置差异](flutter-packages.md) · [兼容主题与委托](flutter-compatibility.md) · [独立包对比度与表现型按钮](flutter-expressive.md) · [包声明变化](flutter-package-deltas.md) · [包变化声明的使用方](flutter-package-consumers.md) · [包对控件的影响](flutter-package-effects.md) · [包验证场景](flutter-package-scenarios.md) |

## 按声明库查参数表

| 主题 | 文档 |
| --- | --- |
| 原生调用 | [移动边界参数索引](flutter-native-arguments.md) · [系统通道清单](flutter-channel-index.md) · [通道方法对照](flutter-channel-methods.md) · [移动通道证据](flutter-channels.md) · [移动插件选择与注册](flutter-plugins.md) · [Compass 插件路径及画面效果](flutter-compass-plugins.md) |
| 嵌入内容 | [平台视图及模型边界](flutter-platform-views.md) · [在 Android 的视图合成](flutter-android-views.md) · [中的 UIKit 视图](flutter-uikit-views.md) · [外部纹理证据](flutter-textures.md) · [原生边界场景](flutter-native-scenarios.md) |
| `material` | [`material A–C`](flutter-args-material-a-c.md) · [`material D–I`](flutter-args-material-d-i.md) · [`material J–R`](flutter-args-material-j-r.md) · [`material S`](flutter-args-material-s.md) · [`material T–Z`](flutter-args-material-t-z.md) |
| `widgets` | [`widgets A–D`](flutter-args-widgets-a-d.md) · [`widgets E–K`](flutter-args-widgets-e-k.md) · [`widgets L–P`](flutter-args-widgets-l-p.md) · [`widgets Q–S`](flutter-args-widgets-q-s.md) · [`widgets T–Z`](flutter-args-widgets-t-z.md) |
| `cupertino` · `dart:ui` | [`cupertino`](flutter-args-cupertino.md) · [`dart:ui`](flutter-args-dart-ui.md) |
| `painting` · `rendering` | [`painting`](flutter-args-painting.md) · [`rendering 1`](flutter-args-rendering-1.md) · [`rendering 2`](flutter-args-rendering-2.md) |
| 其他参数表 | [`foundation`](flutter-args-foundation.md) · [`gestures`](flutter-args-gestures.md) · [`services`](flutter-args-services.md) · [`animation · physics · scheduler · semantics · web · widget_previews`](flutter-args-others.md) |
