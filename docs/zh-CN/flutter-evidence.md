[English](../en/flutter-evidence.md) | 简体中文 | [한국어](../ko/flutter-evidence.md)

# Flutter 对照记录

[完整路径](flutter-screen-replay.md) · [按模块比较](flutter-replay-evidence.md) · [来源数据](flutter-replay-results.md)

[综合评估](flutter-audit.md) · [优先级](flutter-next.md) · [案例 ID](flutter-scenario-index.md) · [官方项目](flutter-search.md)

**首要问题** · 交付的 CLI 能否生成禁用按钮、在添加一名旅客后启用、仅提交一次，并在主题或字号变化后保留输入？在应用替换按钮前跟踪同一实例。分别在对应阶段核查事实。下例是 [#2038](https://github.com/de-novo/dui/issues/2038) 的验收记录建议，不改变架构定义或行为。

<a id="three-checks"></a>

## 跨三个模块核查一次操作

在 [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 选择 [`FR10–17`](flutter-replay-order.md#fr10) 与[保存顺序](flutter-replay-saves.md#r0)。这些是面向后续宿主的对照。保留输入版本、尝试、活动路由、出现、环境及事件 ID 顺序。转换、布局、绘制和独立验证见[完整模块对照](flutter-replay-evidence.md)。

| 模块 | 保留 | 反向对照 |
| --- | --- | --- |
| 执行运行时 | 实际命中、回调接受、写入和路由结果，分开记录事件时刻与帧时刻。 | 延迟写入并在所属对象被替换后完成。没有观测到效果就不能归于当前表单。 |
| 状态机 | 尝试顺序、接受的改变、相同画面访问、缺口、可用操作和所选历史。 | 比较被忽略的提交与人数 0 时已处理的递减。最终像素相同，后续路径仍可能不同。 |
| 查看器 | 两个查看器、两种尺寸各自的路径、模型版本、可见帧和下一命中目标。 | 在 `R2` 后放行 `R1`，使 `R3` 失败，再恢复 `R4`。验证最新绘制、明确过期标记、恢复以及恢复帧中的再次操作。 |

## 固定对照条件

采用 [Compass 搜索页](flutter-search.md)、[测试源码](flutter-search-tests.md)和[几何推导](flutter-search-layout.md)。记录两侧实际版本与摘要。包锁定文件、字体或输入顺序不符会使对照失效。前提变化后重新推导。

| 记录 | 首次对照建议 |
| --- | --- |
| 来源 | [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml)、Flutter `3.50.4` 及[构建记录](flutter-builds.md)的引擎与 Dart 版本。计算假设 `material_ui 1.5.0`。尚未确认应用解析后的依赖锁。记录实际导入与包配置。 |
| 状态 | 使用本地数据路径、合成登录状态和空行程。固定远离月界的日期、时区、应用与绑定时钟、种子和响应。不发布会话数据。 |
| 环境 | 先 Android 目标，再独立核查 iOS。正文与视图为 `390 × 844` 逻辑像素，DPR `1`，零内边距。从英语、LTR、浅色主题、原始文字倍率、固定字体和传统焦点开始。实际宿主系统与[平台选择](flutter-mobile-scope.md)分开记录。 |
| 标识 | 记录项目、构建和模型版本、页面、声明及源码范围、挂载实例、父级、槽位、键或索引、部位、状态版本、事件序号、帧时间与视图。结果绑定具体运行。缺失或重复匹配保持未解析。 |

## 预期过渡

依次进行前四行。后续分支如未另行指定起点，先重放到提交前的 `PS04`。用独立事件日志记录首帧、变更帧、中间帧和稳定帧。[完整场景](flutter-search-scenarios.md)涵盖逆向操作、保存竞争、失败与冷启动。

| ID | 变化 | 预期原版与检查 |
| --- | --- | --- |
| [PS01](flutter-search-scenarios.md#case-ps01) | 加载本地数据。 | 空表单和禁用提交按钮。分开核查节点可见标签与提交点击操作缺失。 |
| [PS02](flutter-search-scenarios.md#case-ps02) | 点击，再选洲。 | 禁用点击不保存也不导航。选择变化后提交仍禁用。 |
| [PS03](flutter-search-scenarios.md#case-ps03) | 选择并确认接下来两个日期。 | 选择器关闭。核查格式化范围。保留零旅客的禁用帧作对照。 |
| [PS04](flutter-search-scenarios.md#case-ps04) | 增加一名旅客。 | 同一按钮转为启用。分开核查视觉框和命中框，再检查操作可用性与下表颜色。 |
| [PS05](flutter-search-scenarios.md#case-ps05) · [PS09](flutter-search-scenarios.md#case-ps09) | 内部按下并释放。另行延迟完成，在保存中重试。 | 核查按下、反馈、释放、重叠期间一次写入、结果、路由请求与目的地。观测到目的地后才确认导航。 |

## 环境、替代操作与失败

| ID | 变化 | 预期原版与检查 |
| --- | --- | --- |
| [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) | 由浅转深再恢复。从 `PS03` 重复，并与深色冷启动对比。 | 比较解析颜色及过渡帧。原位更新时保留旅客数、日期、操作与实例。 |
| [PS15](flutter-search-scenarios.md#case-ps15) · [G21](flutter-text.md#case-g21) | 改变文字缩放器后恢复。 | 检查各输入的实际大小、选定内边距、基线、裁剪、命中及语义边界。拒绝重复缩放。 |
| [PS18](flutter-search-scenarios.md#case-ps18) · [A12](flutter-input.md#case-a12) | 通过语义激活，从 `PS03` 重复。可行时对照键盘激活。 | 每次获取当前节点。核查发布的操作、传递、回调及写入。直接调用回调会跳过此核查。 |
| [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) | 重新重放时改变目标。另行移除高度或其单位。 | 核查选定水波效果。静止时叠层可匹配但动态效果缺失。输入缺失与单位缺失须分别记录原因。 |
| [PS24](flutter-search-scenarios.md#case-ps24) · [O20](flutter-host-scenarios.md#case-o20) | 仅改变一侧的一项依赖。让旧任务在新编辑后完成。 | 评分或替换前拒绝过期结果。比较干净重建、重载与可保留状态。 |

## 待验证的预测

[源码推导](flutter-search-layout.md)使用提交按钮子级高度和表单自身间距。帧相对正文，单位为逻辑像素。颜色为合成前的 `RRGGBBAA` 解析值。以下值用于独立核查。不得将预测矩形或参考像素输入渲染器。

| 输入 | 预测结果 | 宿主 | dui |
| --- | --- | --- | --- |
| `390 × 844` · `PS04` | `(x, y, width, height) = (20, 768, 350, 52)` | `unverified` | `unverified` |
| `600 → 601 → 839 → 840` · `PS16` | `width = 560 → 401 → 639 → 800` | `unverified` | `unverified` |
| `PS03` · 浅色 / 深色 | `1010101f + 10101061` / `ffffff1f + ffffff61` | `unverified` | `unverified` |
| `PS04` · 浅色 / 深色 | `101010ff + fff7faff` / `fff7faff + 101010ff` | `unverified` | `unverified` |
| `PS05` · 按下叠层 | `fff7fa1a` / `1010101a` | `unverified` | `unverified` |
| `PS15` · `scale(18) = 18 → 28 → 36 → 42` | 单侧内边距 `144/7 → 12 → 60/7 → 6` | `unverified` | `unverified` |

颜色对依次为背景与前景。按下行仅含叠层。单独记录生效形状、裁剪、墨水动画、焦点高亮、密度和文字。宽度 `600` 与 `840` 属于外侧间距分支。用两个相邻宽度核查严格不等式。

## 记录首个分歧

| 阶段 | 保留证据 | 拒绝对照的条件 |
| --- | --- | --- |
| 声明 | 源码、所选构造、命名或位置参数、有无、默认值与覆盖链。 | 仅有拼写、包猜测或路由名。 |
| 观测 | 挂载元素、生效值、帧、部位、事件、渲染与语义树、实测命中与边界。 | 跨帧采样，或将替身当作平台原版结果。 |
| 转换 | 带版本模型、选择规则、源码顺序、单位转换、接受状态、写入属性或缺口与来源。 | 缺失单位被代入默认值，或虚构回调结果。 |
| 布局 | 共享 `dui-layout` 的约束、边界、换行、基线、裁剪与变换。 | 把预期矩形复制到结果或由另一渲染器重复布局。 |
| 渲染 | 模型位置上的 GPUI 输出、绘制顺序、可见文字、叠层、不支持功能与影响区域。 | 相似颜色掩盖缺失的水波、裁剪、图层或错误文字度量。 |
| 验证 | 独立原版、CLI 结果、相同案例与版本、对照策略、测量差值、日志、产物摘要和重复结果。 | 预期来自待测转换器，或遗漏必需的对照维度。 |

实例匹配、离散状态、操作顺序和写入次数须完全一致。收集结果前确定几何与像素容差、图像格式、色彩空间、文字度量和时间窗口。记录有符号边缘与基线误差、变更像素数及范围、最大通道差异，命中和语义另行判定。无法解释的差异保持未决。不预设数值通过阈值。

缺少必需原版时保留 `unverified`。若单元无法绘制，还须记录 `unrenderable` 及原因。可见占位或部分支持均不清除这些判定。参见[模型拒绝案例](flutter-search-model.md)与[宿主边界](flutter-host.md)。
