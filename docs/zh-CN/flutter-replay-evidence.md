[English](../en/flutter-replay-evidence.md) | 简体中文 | [한국어](../ko/flutter-replay-evidence.md)

# Flutter · Compass · 判定所需证据

[首次重放](flutter-screen-replay.md) · [顺序](flutter-replay-order.md) · [操作](flutter-replay-actions.md) · [数据](flutter-replay-results.md) · [几何](flutter-replay-geometry.md) · [源码保存](flutter-replay-saves.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

本案例的提议对照均为 **Planned**。[12 个模块职责](https://github.com/de-novo/dui/blob/9cbdf956112f51adc679b3f187e951453766772f/docs/en/modules.md)适用于同一个产品。无需单独发布或新建包。分别记录产品、源模型、探索图、适配器载荷和归档读取器版本。每次对照记录模块、平台、案例、版本、命令、结果、缺口与下一步。此处没有运行产品命令。

## 定位首个分歧

| 模块 | 测试边界 | 揭示误判的条件 |
| --- | --- | --- |
| 源码分析 | 入口、[声明](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L66)、槽、候选操作、位置、分支条件与缺失类型。 | 保留未挂载分支与两个同名声明。实际出现需另证。 |
| 执行运行时 | [官方宿主](flutter-host.md)、实际调用及顺序、被阻输入、资源限制、取消。 | 分别延迟资源和写入。已调度帧可先于两项响应结束。 |
| 平台适配器 | 把测量单位、显式状态、槽与来源转为事实。保留原始位置、观测 ID 与未决输入。 | 交换两个同名[行](flutter-replay-results.md)或省略来源。信任转换结果前须检出二者。 |
| 核心 | 版本化模型、[控件](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/source_model/control.rs#L12)、部件、槽序、显式变量与来源。 | [状态集合](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/source_model/control.rs#L22)中缺省表示假。未知状态单独保留。拒绝损坏引用。 |
| 状态机 | 记录输入尝试、成功转换与效果顺序。保留相同帧但历史不同的路径。 | 对比 `FR05` 与 [`RA01`](flutter-replay-actions.md#ra01)，换存储再测。 |
| 样式引擎 | 比较[解析值](flutter-search-model.md)、优先级、主题、回退、密度、动画阶段及单位。 | 仅改胜出的遮层。适用时无法表达的胜出值保留在 `unmodeledStyle` 中。不得绘制原始声明。 |
| 布局引擎 | 核查 `dui-layout` 中的[槽边界](flutter-replay-geometry.md)、文字段、基线、裁剪、命中区与滚动位置。 | 跨越 600 与 601，再与冷计算比较最终几何。独立检查命中和绘制。 |
| 渲染器 | GPUI 只按传入坐标绘制模型内容。对照区域像素及[已知绘制限制](flutter-paint-evidence.md)。 | 故意移动字形原点。检出二次布局、墨迹缺失或不支持的裁剪，给出明确原因。 |
| 查看器 | 桌面与 WebAssembly 分别显示所选路径、活动版本和可见帧。 | 仅在一个查看器延迟 [`R1`](flutter-replay-saves.md#r1)。比较两边最新可见区域。 |
| 存储 | 用原读取器及兼容的新读取器重新打开已接受归档。 | 改变格式标识或破坏关联快照。要求迁移、明确拒绝或标明证据未决。 |
| CLI / MCP | 要求接口之间应用、选择状态、源链接、版本化输出及限制一致。 | 固定[原生归档](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui/src/native_map.rs#L268)可能有空单元。仅命令成功无法完成对照。 |
| 验证 | 独立宿主证据、源码计算、实际模型和各可见帧使用相同输入。 | 移除一份参考、更改时钟或混配版本。测误差前判定比较无效。 |

## 不虚构转换的投影

按[状态机](state-machine.md)规定证据投影方式。[操作计划](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/action_replay.rs#L11)的 16 步限制、[操作种类](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/action_replay.rs#L24)及[标记观测](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine/recorded/trace.rs#L89)描述另一输入路径。23 个检查点还含数据与帧边界。此分析没有可执行的 Flutter 重放记录。

| 字段 | 采集与拒绝测试 |
| --- | --- |
| [`Replay`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L55) | 每次使用独立尝试 ID、单个已接受版本、固定环境及[访问 0](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L168)的初始观测。跨保存换版本。[拒绝](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L130)重复尝试或混合版本。 |
| [`Observation`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L19) | 分开路由、表单、模态层与命令区域，记录来源和观测所属者、活动路径、已知变量与可用操作。[拒绝](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L139)重复区域或显式空路径。缺失路径保持未知。 |
| [`Step`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L43) | 关联操作、[受控样本](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L28)、来源、观测条件、有序效果与结果。保留指针、回调、写入、监听、路由与显示时刻。通知未必形成可见帧。不得存储真实用户会话。 |
| [`Gap`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L35) | 确认不可操作用 `Disabled`，已知未尝试路径用 `Unvisited`，缺少必要响应用 `MissingResponse`，尝试失败用 `Failed`。成功观测到的错误页也可以是到达状态。操作缺证据则未验证。 |
| [`project`](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L173) | 缺口保留当前访问。成功时[查找观测](https://github.com/de-novo/dui/blob/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e/crates/dui-core/src/state_machine.rs#L157)，即使键相同也增加访问。从访问 0 开始，禁用 → 已处理无变化 → 缺响应 → 已处理有变化，得到 0 → 0 → 1 → 1 → 2。移除最后观测以验证拒绝。 |

## 保持参照独立

1. 在单独授权的参考宿主上记录原应用元素、渲染对象、语义和帧。使用真实输入。核对字体与资源摘要及相同逻辑边界。需要真机的平台视图、IME 或插件另计。
2. 独立核查模型、几何、渲染输出与每个查看器实际显示区域。匹配相同出现、槽和状态。分冷暖运行记录入口到首个有效帧、输入到可见响应、保存到最新帧、内存峰值和超时。按区域预先声明容差。
3. 未测结果保留 `unverified`。确实无法绘制时报 `unrenderable` 和原因。测试文字变化、缺失标签、基线偏移及旧帧。对照若漏检则不能认可该效果。独立决定[支持](platform-inventory.md)、后续[演示](https://github.com/de-novo/dui/issues/2247)与[发布](roadmap.md#release-gate)。
