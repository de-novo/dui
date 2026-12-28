[English](../en/flutter-next.md) | 简体中文 | [한국어](../ko/flutter-next.md)

# Flutter 下一版本决策

[综合评估](flutter-audit.md) · [分主题证据](flutter-topics.md) · [场景索引](flutter-scenario-index.md) · [首次对照](flutter-evidence.md)

**Flutter 默认路径保持静态分析。** 遵循[路线图](roadmap.md)的顺序，先 Web 再 Flutter。集成前先确定官方宿主边界。继续暂缓发布。SDK 审查提供源码证据与测试设计。执行、集成和平台验收仍待决策。

本综合依据 [dui `3b73d728c`](https://github.com/de-novo/dui/tree/3b73d728c11e19465c09014ff8276f44bfafede6) 和[固定清单](flutter-audit.md)。各项测量保留自己的版本。[模型对照](flutter-model.md)后共享[字体选择](https://github.com/de-novo/dui/blob/3b73d728c11e19465c09014ff8276f44bfafede6/crates/dui-core/src/font_matching.rs)与[图像元数据](https://github.com/de-novo/dui/blob/3b73d728c11e19465c09014ff8276f44bfafede6/crates/dui-core/src/image_header.rs)有变化，应在目标版本重查。

## 工作顺序与完成条件

| 顺序 | 决策 | 推进所需证据 |
| --- | --- | --- |
| 1 · [#1495](https://github.com/de-novo/dui/issues/1495) | 官方宿主能否安全执行所选 UI？ | 确定隔离与许可范围。在实际限制下测量进程树的可重复性。任何条件失败都保留静态发现标记并记录原因。 |
| 2 · [#2033](https://github.com/de-novo/dui/issues/2033) | 哪些事实与操作可以对照？ | 固定项目输入、实例与决策标识、适用分支、来源、未知项及单位。源码工作可独立进行。适用集合确定前不计算支持率。 |
| 3 · [#2038](https://github.com/de-novo/dui/issues/2038) | 实际项目能否经交付 CLI 到达 GPUI？ | 对照 [Compass 搜索](flutter-evidence.md)或条件相当的固定案例。要求官方入口、当前状态、带版本 Rust 模型、共享布局、GPUI 与独立原版。保留一项可见的故意转换失败。 |
| 4 · [#2048](https://github.com/de-novo/dui/issues/2048) | 候选版本是否支持所有适用案例？ | 要求可运行示例、矩阵条目、含重载、反例与无障碍的最新独立结果、各语言指南及路线图规定的同提交回归。所需证据中有任何不支持、未知、缺失或过期项即阻止验收。 |

## 执行受阻条件

[官方宿主调查](flutter-host.md)区分调试测试入口和 [Android 或 iOS 构建](flutter-builds.md)。组件测试无需模拟器即可挂载选定子树，检查元素、渲染对象、几何和语义，采样帧。独立测试入口可能跳过启动流程与原生依赖。记录所有替代。发行存档本身无法提供实时树。

| 条件 | 当前结论 | 建议 |
| --- | --- | --- |
| 时间与随机性 | 自动绑定始于 UTC `2015-01-01`。其他时钟、异步工作、隔离执行单元及未设种子的值待查。 | 在新进程间固定输入，再逐项改变。对照事件、定时器、状态、几何和帧输出。 |
| 网络 | 默认 `HttpClient` 返回 `400`。标准工具仍用回环监听和 WebSocket。发现流程可能在线重试恢复依赖。 | 保持禁网。准备阶段和所有子进程均需独立证据。不假设回环例外。 |
| 资源 | M1、16 GB 的耗时与内存未测。测试超时不能证明总耗时或峰值内存。 | 先确定上限。记录冷暖准备、首帧、交互、导出、取消、进程树峰值内存、期限与清理。保留失败及每个样本。 |
| 许可 | 框架和引擎源码采用 BSD 3-Clause。工具产物、插件、字体与样例仍需分别核查。 | 逐项记录实际依赖的许可与来源。未经审查的文件不纳入分发输入。 |

## 第一批模型与验证工作

从同一实例的可控状态变化开始。扩充属性前先追踪一条写入路径及其实际消费方。按下列顺序进行初次对照与扩大审查。

| # | 问题 | 建议与拒绝条件 | 案例 |
| --- | --- | --- | --- |
| 1 | 值来自哪个项目与帧？ | 按版本、实例和帧关联[构建事实](flutter-builds.md)及[运行观测](flutter-observations.md)。区分初始、加载、就绪与错误。拒绝将替代根节点当作完整应用。 | [B01](flutter-builds.md#case-b01) · [O01](flutter-host-scenarios.md#case-o01) · [O16](flutter-host-scenarios.md#case-o16) · [O17](flutter-host-scenarios.md#case-o17) · [O18](flutter-host-scenarios.md#case-o18) |
| 2 | 声明与生效值分别是什么？ | 解析包、[公开参数](flutter-argument-cases.md)、省略、覆盖、状态与[字段消费方](flutter-consumers.md)。区分调试断言与发行行为。拒绝以取值证明写入。 | [D02](flutter-argument-cases.md#case-d02) · [D03](flutter-argument-cases.md#case-d03) · [Q03](flutter-guard-cases.md#case-q03) · [T01](flutter-traces.md#case-t01) · [T02](flutter-traces.md#case-t02) |
| 3 | 何处接受了变更？ | 关联[控件状态](flutter-transitions.md)、焦点、回调、所有者及下一帧。区分已发布语义操作和处理器注册。拒绝从外观推断点击或把回调视作已提交变更。 | [PS01](flutter-search-scenarios.md#case-ps01) · [PS03](flutter-search-scenarios.md#case-ps03) · [PS04](flutter-search-scenarios.md#case-ps04) · [PS05](flutter-search-scenarios.md#case-ps05) · [T03](flutter-traces.md#case-t03) · [T04](flutter-traces.md#case-t04) |
| 4 | 更新后是否仍为同一界面？ | 核查[身份](flutter-identity.md)、继承主题、实际文字缩放、逻辑单位、约束、字体与行框。拒绝二次缩放、旧帧或 GPUI 重新计算共享几何。 | [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) · [PS15](flutter-search-scenarios.md#case-ps15) · [PS16](flutter-search-scenarios.md#case-ps16) · [O20](flutter-host-scenarios.md#case-o20) |
| 5 | 哪些缺口影响对照？ | 分别保留[缺失的水波效果](flutter-search-model.md)、缺失单位和平台所有的表面。来源或状态变化时停止评分。保留独立反例证据。 | [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) · [PS24](flutter-search-scenarios.md#case-ps24) · [O19](flutter-host-scenarios.md#case-o19) · [X48](flutter-native-scenarios.md#case-x48) |
| 6 | 余下效果优先核查什么？ | 在[移动端选择条件](flutter-platform-choices.md)与[编辑](flutter-editing.md)中检查光标露出、选择、文字几何及视图边距。原生输入法与无障碍在实际平台另行验证。拒绝以模拟响应证明系统行为。 | [H03](flutter-style-gaps.md#case-h03) · [H06](flutter-style-gaps.md#case-h06) · [H07](flutter-style-gaps.md#case-h07) · [O04](flutter-host-scenarios.md#case-o04) · [AP31](flutter-adaptive-scenarios.md#case-ap31) · [Y41](flutter-edit-scenarios.md#case-y41) |

## 待定问题

| 未决问题 | 建议与理由 |
| --- | --- |
| 哪些计入 Flutter 适用输入？ | 固定 [SDK 入口](flutter-mobile-scope.md)、依赖锁、生成文件、插件、目标、模式、功能及界面分支。排除需有证据。旧合计 3,269 在恢复行 ID 前单列，当时缺少的条目仍未知。 |
| 无法表达的原生胜出值如何记录？ | 为 [`unmodeledStyle`](flutter-traces.md) 确定带版本的来源标识。当前 `cssProperty` 要求妨碍如实记录原生值。保留输入、来源、原因和所选状态。不得虚构 CSS 或绘制原文。 |
| 共享 Rust 决策如何计数？ | 每个表与操作使用一个[分派标识](flutter-migration.md)。路径、选项、实现、产品接入和对照分别跟踪。仅上下文就有 427 条路径和 74 项操作。Rust 入口 40 项、脚本入口 34 项无法证明 74 项迁移已完成。 |
| 何种宿主结果可视为独立证据？ | 用实际应用入口和相同输入获取原版，避开候选转换器。标注模拟响应、缺失的原生表面、字体与语义。真实设备行为须显式独立验证。[历史存档对](flutter-host-evidence.md)用作对照。 |
| 场景验收前哪些必须一致？ | 运行前确定[分阶段标准](flutter-evidence.md)。结构、单位、状态、几何、像素、操作传递、焦点、朗读顺序及错误恢复分别判定。缺少必需维度则阻止该案例通过。 |

## 各层待补证据

| 层级 | 待补证据 |
| --- | --- |
| [声明](flutter-roles.md) | 保留清单中 20,698 条未决角色。通过[字段消费方](flutter-use-gaps.md)和[其他读取](flutter-effect-checks.md)选择下一具体分支。单一版本未使用某名称不足以排除。 |
| [来源路径](flutter-style-gaps.md) · [效果](flutter-missing-effects.md) | 对缺少精确公开路径的 22 个字段和 1 个设置器确定消费方、条件、单位、值形式和最终值。分开追踪有未转换原因的 905 个已登记写法。按声明核查重叠。 |
| [模型与渲染器](flutter-model.md) | 200 个目标中 5 个没有受支持的具体 GPUI 案例。先查 `lineStrutFontWeight`、`lineStrutFontStyle`、`caretCornerRadius`、`selectionHandles` 和 `selectionHandleColor`。对混合的 38 个和仅有正例的 157 个也须核查具体值、状态与生成方。 |
| [产品接入](flutter-migration.md) | 发现报告的 `cells` 为空。验证桥接到独立 Rust 路径。需要同一实例的最新 CLI 结果和仅用模型的 GPUI 重放。检查关闭执行与宿主不可用时的处理。 |
| [独立结果](flutter-host-evidence.md) | 存档的 316 个路径对包含重复图像。像素相符时仍可能目标错误或操作缺失。从 [849 个案例 ID](flutter-scenario-index.md)中选择具体变体。分别统计建议、适用、执行、验证与阻塞数量。 |
