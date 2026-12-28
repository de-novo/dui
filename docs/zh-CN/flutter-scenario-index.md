[English](../en/flutter-scenario-index.md) | 简体中文 | [한국어](../ko/flutter-scenario-index.md)

# Flutter 场景索引

[逐构造函数场景与 SDK 直接调用](flutter-widget-runs.md)

[综合评估](flutter-audit.md) · [后续决策](flutter-next.md) · [对照记录](flutter-evidence.md) · [查询组件](flutter-widget-lookup.md)

**`33` 份文档、`31` 组中有 `849` 个不同案例 ID。** 各 ID 对应问题或对照建议。一个案例可涵盖多个控件、分支、环境及反例。数量描述计划规模。本次未运行 Flutter 应用或组件测试。

<a id="supplements"></a>

## 有交集的对照

849 个 ID 按下文规则统计。其他单位回答不同问题。按出现、状态与版本匹配。不可累加或当作覆盖率。

| 单位 | 选择对应证据 |
| --- | --- |
| [`WC`](flutter-widget-runs.md) · 697 | 构造入口或框架作用域。从 7,526 个[位置](flutter-widget-roles.md#lookup)选取一项，再从 75 个对照方法中取对应项。 |
| [`FX01–74` · `FI01–65`](flutter-screen-effects.md) | 跟踪上下文操作或受影响部分。登记输入 905 个分别分成 216 与 689 个。只有 62 个上下文操作参与此划分。 |
| [`FP01–17`](flutter-paint-cases.md) | 检查[实际值形式](flutter-paint-values.md)，再分别比较输入中文字、选择、效果与裁剪。 |
| [`FR01–23`](flutter-replay-order.md) · [`RA01–13`](flutter-replay-actions.md) | 从真实入口开始。改变输入、路由、时序或错误时先重放前序步骤。 |
| [`RB01–04`](flutter-replay-results.md) · [`RG01–05`](flutter-replay-geometry.md) | 核查行标识、计数、裁剪、绘制及实际目标。 |
| [`RE01–04` · `R0–4`](flutter-replay-saves.md) | 区分应用数据、环境变化与代码保存。[完整路径](flutter-screen-replay.md)共 54 个检查点与对照，含观测及失败探针。 |

## 建议起点

| 问题 | 案例 | 判定 |
| --- | --- | --- |
| 官方宿主实际能运行什么？ | [B01](flutter-builds.md#case-b01) · [B02](flutter-builds.md#case-b02) · [O01](flutter-host-scenarios.md#case-o01) · [O16](flutter-host-scenarios.md#case-o16) · [O17](flutter-host-scenarios.md#case-o17) · [O18](flutter-host-scenarios.md#case-o18) | 允许默认执行前核查入口、依赖、可重复性及进程限制。 |
| 同一页面能从禁用走到提交吗？ | [PS01](flutter-search-scenarios.md#case-ps01) · [PS02](flutter-search-scenarios.md#case-ps02) · [PS03](flutter-search-scenarios.md#case-ps03) · [PS04](flutter-search-scenarios.md#case-ps04) · [PS05](flutter-search-scenarios.md#case-ps05) | 保持同一显示实例。记录首次可用操作、保存结果与路由请求。 |
| 样式改变后状态是否保留？ | [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) · [PS15](flutter-search-scenarios.md#case-ps15) · [O11](flutter-host-scenarios.md#case-o11) · [O12](flutter-host-scenarios.md#case-o12) | 比较原位变更、恢复基线与冷启动重建。 |
| 独立输入路径结果是否一致？ | [PS18](flutter-search-scenarios.md#case-ps18) · [A12](flutter-input.md#case-a12) · [T03](flutter-traces.md#case-t03) · [T04](flutter-traces.md#case-t04) | 核查指针、键盘及语义分派。接受的状态与回调分别记录。 |
| 看似合理的帧是否掩盖缺口？ | [T01](flutter-traces.md#case-t01) · [T02](flutter-traces.md#case-t02) · [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) · [PS24](flutter-search-scenarios.md#case-ps24) · [O20](flutter-host-scenarios.md#case-o20) | 即使最终图像相似，也要拒绝缺失的效果、值、单位和过时证据。 |

下列范围链接首例。引用其他案例时在文档地址后加 `#case-` 和小写 ID，如 [`PS18`](flutter-search-scenarios.md#case-ps18)。各语言沿用相同 ID。在对照记录中另加平台、变体、状态与证据版本。

## 构建、宿主、导航与项目 · 70

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [B01–B06](flutter-builds.md#case-b01) | 6 | 构建入口、模式、资源、变体与重载 |
| [O01–O20](flutter-host-scenarios.md#case-o01) | 20 | 入口、挂载结构、帧、限制与时效 |
| [N01–N20](flutter-route-scenarios.md#case-n01) | 20 | 项目发现、路由、重定向与页面标识 |
| [PS01–PS24](flutter-search-scenarios.md#case-ps01) | 24 | Compass 搜索、提交、主题、字号缩放与拒绝 |

## 控件与组件选择 · 200

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [C01–C82](flutter-scenarios.md#case-c01) | 82 | 控件族。配合[过渡行](flutter-transitions.md)阅读。 |
| [W01–W55](flutter-widget-scenarios.md#case-w01) | 55 | 其余导出组件与有效宿主 |
| [S01–S10](flutter-state.md#case-s01) | 10 | 组合状态、优先级与环境 |
| [WL01–WL21](flutter-widget-comparisons.md#case-wl01) | 21 | 组件查询、转发、取值例外与路由所有者 |
| [AP01–AP32](flutter-adaptive-scenarios.md#case-ap01) | 32 | 平台选择、自适应控件与分支变更 |

## 输入、条件与使用者 · 143

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [D01–D16](flutter-argument-cases.md#case-d01) | 16 | 省略、参数标识、解析值与访问器 |
| [V01–V43](flutter-boundaries.md#case-v01) | 43 | 范围、默认值、单位与异常输入 |
| [Q01–Q20](flutter-guard-cases.md#case-q01) | 20 | 构造条件与仅断言开启时的失败 |
| [J01–J16](flutter-callback-scenarios.md#case-j01) | 16 | 函数签名、调用、构建器与异步结果 |
| [UC01–UC24](flutter-use-scenarios.md#case-uc01) | 24 | 读取方、调用分派与字段依赖 |
| [EC01–EC24](flutter-effect-scenarios.md#case-ec01) | 24 | 反向访问器、状态发布、裁剪与宿主专用引用 |

## 几何、绘制、环境与资源 · 138

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [G01–G10](flutter-layout.md#case-g01) · [G11–G20](flutter-scroll.md#case-g11) · [G21–G30](flutter-text.md#case-g21) | 30 | 盒约束、[滚动与分片](flutter-scroll.md)、[文本几何](flutter-text.md) |
| [P01–P20](flutter-paint.md#case-p01) | 20 | 绘制顺序、裁剪、路径、渐变与合成 |
| [M01–M20](flutter-motion.md#case-m01) | 20 | 时间轴、曲线、控制器、中断与模拟 |
| [E01–E32](flutter-environment-scenarios.md#case-e01) | 32 | 主题优先级、颜色、密度、媒体与文字缩放 |
| [R01–R36](flutter-resource-scenarios.md#case-r01) | 36 | 资源选择、图像、字体、图标与着色器 |

## 语言与包版本 · 79

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [L01–L05](flutter-packages.md#case-l01) | 5 | 控件案例的区域与兼容性变体 |
| [Z01–Z48](flutter-locale-scenarios.md#case-z01) | 48 | 区域变更、委托、消息、格式与日历 |
| [PK01–PK26](flutter-package-scenarios.md#case-pk01) | 26 | 独立包、主题桥与受影响的使用者 |

## 生命周期、输入与原生边界 · 196

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [U01–U36](flutter-lifecycle-scenarios.md#case-u01) | 36 | 键、元素复用、生命周期、恢复与进程终止 |
| [A01–A20](flutter-input.md#case-a01) | 20 | 命中测试、语义、操作与无障碍目标核查 |
| [I01–I48](flutter-interaction-scenarios.md#case-i01) | 48 | 指针、手势、拖动、键盘、快捷键与焦点 |
| [Y01–Y44](flutter-edit-scenarios.md#case-y01) | 44 | 编辑、选择、输入法、格式化、表单与自动填充 |
| [X01–X48](flutter-native-scenarios.md#case-x01) | 48 | 通道、插件、嵌入视图、纹理与不可用结果 |

## 模型、转换与证据 · 23

| ID | 数量 | 对照内容 |
| --- | --- | --- |
| [H01–H12](flutter-style-gaps.md#case-h01) | 12 | 缺少接收路径的公开样式候选 |
| [K01–K07](flutter-conversion.md#case-k01) | 7 | 转换单位、限制、缺失上下文与模型值 |
| [T01–T04](flutter-traces.md#case-t01) | 4 | 表现、回读、受控交互与无障碍操作 |

## 去重规则

1. 按上表每个 ID 计一个主行。`V` 和 `L` 取间隔点前的 ID。`H` 统计对照行，相关 `23` 条声明仅表示范围。`T` 计四个小节标题。`G` 合并三个不重复的区间。
2. 控件绑定、过渡行、布局覆盖、包变动与使用者表复用 ID。[`F001–F334`](flutter-signatures.md) 计为签名标识。关联流程、数据变体、[官方测试源码](flutter-search-tests.md)、[已存案例](flutter-bindings.md)及[图像对照](flutter-host-evidence.md)不计入。
3. 一个 ID 可能需要多次运行。按适用平台展开有限选择、有效交叉条件、边界及阴性对照。记录排除范围外对照的理由。适用性未知时保持未决。案例数一致无法证明已[通过平台验证](https://github.com/de-novo/dui/issues/2048)。
