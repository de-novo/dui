[English](../en/flutter-screen-replay.md) | 简体中文 | [한국어](../ko/flutter-screen-replay.md)

# Flutter · Compass · 从首屏到下一操作

[顺序](flutter-replay-order.md) · [操作](flutter-replay-actions.md) · [数据](flutter-replay-results.md) · [几何](flutter-replay-geometry.md) · [源码保存](flutter-replay-saves.md) · [验证](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

**首个问题** · 选好欧洲和两个日期后，添加一位旅客是否启用同一提交控件，提交后是否打开正确结果网格并允许操作首张可见卡片？从[官方案例](https://docs.flutter.dev/app-architecture/case-study)的[实际默认入口](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L17)开始。按[步骤](flutter-replay-order.md)完成首次预订并返回。[指定路由的简短场景](flutter-search-scenarios.md)用于局部对照。

**状态** · 仅静态分析和重算预期。应用帧、交互结果、本项目转换、宿主准入、计时和独立对照均为 `unverified`。未构建或运行项目，未使用设备、运行渲染器、部署或发布。本样例没有特殊支持地位，也不计入演示名额。

## 首次对照

| 检查点 | 路径成功时的预期 | 反例 |
| --- | --- | --- |
| [`FR01–05`](flutter-replay-order.md#fr01) | 本地提供方、已认证首页、空行程、搜索禁用。 | 已保存路由、其他入口、替代数据或有效回调都会改变条件。 |
| [`FR06–11`](flutter-replay-order.md#fr06) | 已选日期时 0 → 1 改变可用性。`L01` 前后预期边框均为 `(20, 768, 350, 52)`。 | 分别检查元素替换、标签偏移和陈旧无障碍操作。参见[输入对照](flutter-replay-actions.md)。 |
| [`FR12–17`](flutter-replay-order.md#fr12) | 接受一次提交，目的地 39 项，首张卡片 `D002`。`L01` 预期完整 6 张、部分 2 张。 | [可见子集不同](flutter-replay-geometry.md)、浮层截获命中或下一页错误均使相应部分失效。 |
| [`FR18–23`](flutter-replay-order.md#fr18) | 切换 `A0021`，确认一次，检查创建，回首页并查看已存预订。 | 区分[重复引用](flutter-replay-results.md)、过期摘要、父级额外写入与成功导航。 |
| [`RE01–04` · `R0–4`](flutter-replay-saves.md) | 适用时保留状态。变化后检查两种应用尺寸和两个查看器。 | 要求独立[模块证据](flutter-replay-evidence.md)。新归档可能与旧显示帧并存。 |

## 重现输入

1. 区分[开发入口](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main_development.dart#L18)、[集成测试](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L57)与独立宿主中的组件。仅第一种使用默认入口链。核对实际[清单](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L9)、应用锁文件、生成部分、目标、构建模式、字体及插件注册。所查应用根目录无受跟踪锁文件。`go_router ^16.0.0` 与 `material_ui: any` 未固定实际解析的包。页首两个包版本为独立参照。
2. 使用新的[本地提供方树](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99)、默认路由、无恢复状态与旧存储、英语 LTR、亮色、普通对比、标准密度、无粗体覆盖、传统焦点、固定字体字节、原始缩放及 Android 目标。逻辑像素先 `390 × 844` 后 `1440 × 920`，DPR 1，无边衬。另测 iOS 目标。分别记录[表面](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1441)与实际主体。
3. 提议在 UTC 环境把应用时间设为 `2026-06-15 12:00 UTC`。独立固定日历与调度器输入。使用当月[完整日期](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L79)并确认实际指针命中。样例[关闭未命中警告](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L74)，并选[首张卡片](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L108)和[首个勾选框](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/integration_test/app_local_data_test.dart#L115)。采信文字匹配前核对源键、槽、父级、挂载实例与帧。

4. 每项操作限定帧数和截止时间。保存输入前、首次响应、相关过渡及满足预期条件的稳定帧。[等待稳定](https://api.flutter.dev/flutter/flutter_test/WidgetTester/pumpAndSettle.html)依据[已调度帧](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L721)。无限动画可持续调度，待处理的响应却可能没有已调度帧。另设应用效果时限。
5. 禁用网络。仅使用已知[资源输入](flutter-compass-assets.md)与明确记录的替代值。先核查[宿主准入](flutter-host.md)。桌面组件测试可检查所选入口，但标准运行器使用环回。应用时钟、插件、随机输入、内存、超时和设备一致性需独立证据。仅有目标 APK、AAB 或 IPA 无法证明组件观测。

## 从固定输入复算

| 表 | 行 | 读取规则 |
| --- | --- | --- |
| [`project`](../evidence/flutter/3.50.4/replay/project.tsv) | 161 | 相对[应用](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml)路径。按大小、Git 对象 ID 和 SHA-256 核实字节。包括 111 个库文件、44 个[测试与辅助文件](flutter-search-tests.md)、2 个项目文件和 4 个本地资源。 |
| [`continents`](../evidence/flutter/3.50.4/replay/continents.tsv) | 7 | 按横向列表顺序从 1 编地区。含计数、首尾、网格行、活动及空晚间组。 |
| [`destinations`](../evidence/flutter/3.50.4/replay/destinations.tsv) | 137 | 来源 `D` 与 `A` 序号从 1 开始。筛选后索引、行和列从 0 开始。来源行标明对象起点。横杠表示无。 |
| [`repeated`](../evidence/flutter/3.50.4/replay/repeated.tsv) | 239 | 重复值按首次出现顺序分组。保留全局、目的地及分段计数和从 0 开始的段内索引。 |
| [`bounds`](../evidence/flutter/3.50.4/replay/bounds.tsv) | 12 | 每行一种配置。含预期查询框外宽、活动文字宽、勾选左边及确认右边。 |
| [`grid`](../evidence/flutter/3.50.4/replay/grid.tsv) | 252 | 配置 × 列距 × 地区。行距保持 8。基准 8，提议 12 和 16。末项底部按理论最大偏移计算，可见数按偏移 0 计算。仅在最后舍入到小数 6 位，中点取偶数。 |
