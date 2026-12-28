[English](../en/flutter-recognition.md) | 简体中文 | [한국어](../ko/flutter-recognition.md)

# Flutter 手势判定与边界

[交互](flutter-interaction.md) · [检测器索引](flutter-detectors.md) · [数据包](flutter-pointers.md) · [场景](flutter-interaction-scenarios.md)

## 从位置到胜者

结合[手势指南](https://docs.flutter.dev/ui/interactivity/gestures)与[竞技场约定](https://api.flutter.dev/flutter/gestures/GestureArenaManager-class.html)阅读。固定 3.50.4 源码按下列顺序检查。

| 阶段 | 跟踪需区分的内容 |
| --- | --- |
| [`hitTestInView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L407) | 按下和平移缩放开始按指针保存路径。悬停与信号使用新路径。活动移动复用路径。抬起、取消和平移缩放结束时移除路径。移动或移除目标前记录变换。 |
| [`HitTestBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L197) | 框内子项命中即可。不透明还命中自身。半透明可添加条目却返回假。后方同级仍取决于父级遍历。[省略策略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1572)取决于有无子项。 |
| [`PointerRouter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/pointer_router.dart#L124) · [`GestureBinding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L537) | 先路由。按下或平移缩放开始时关闭报名。抬起或平移缩放结束时清算。取消无此清算分支。检查各项拒绝与清理。[信号](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/pointer_signal_resolver.dart#L86)保留首个注册。没有时检查平台默认响应。 |
| [`close`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L134) · [`resolve`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L232) | 开放时记住首个接受。[关闭后](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L254)单个参与者会调度微任务。记录与拒绝的先后顺序。显式获胜会[先拒绝其他参与者](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L281)。 |
| [`sweep`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L157) · [`release`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L211) | 未决清算先接受首个剩余成员，再拒绝其余成员。保留会延迟清算。[团队](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/team.dart#L45)可指定队长。检查外部判定和[团队选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/team.dart#L84)。 |
| [`SemanticsGestureDelegate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1712) | [语义点按](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1731)可按未知设备种类在框中心调用按下、抬起与点按处理器。对照长按和两轴拖动。保留单独来源及排除标志。 |

## 运动阈值

[手势设置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/gesture_settings.dart#L29)将物理触摸容差除以视图密度。平移容差为其两倍。对照[命中、平移、缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2550)与[主指针默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L668)。后者对鼠标也用触摸设置。表中为默认情况以及物理容差 24、密度 3 下的逻辑像素。缩放列仅采用缩放辅助函数。

| 类型 | `touchSlop` | `computeHitSlop` | `computePanSlop` | `computeScaleSlop` | `PrimaryPointerGestureRecognizer` |
| --- | --- | --- | --- | --- | --- |
| `touch` | — | 18 | 36 | 18 | 18 |
| `touch` | 8 | 8 | 16 | 18 | 8 |
| `mouse` | — | 1 | 2 | 1 | 18 |
| `mouse` | 8 | 1 | 2 | 1 | 8 |
| `stylus` | — | 18 | 36 | 18 | 18 |
| `stylus` | 8 | 8 | 16 | 18 | 8 |
| `invertedStylus` | — | 18 | 36 | 18 | 18 |
| `invertedStylus` | 8 | 8 | 16 | 18 | 8 |
| `trackpad` | — | 18 | 36 | 18 | 18 |
| `trackpad` | 8 | 8 | 16 | 18 | 8 |
| `unknown` | — | 18 | 36 | 18 | 18 |
| `unknown` | 8 | 8 | 16 | 18 | 8 |

| 手势 | 待查条件 |
| --- | --- |
| [点按](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L343) | 按下可在接受时或 100 ms 时触发。跟踪按下后拒绝。[主指针移动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L723)超出容差才拒绝，接受前后分别检查。空值关闭对应距离测试。 |
| [长按](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L283) | 默认 500 ms，接受后默认无距离限制。比较[按钮准入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L602)、[期限](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L641)、提前释放、移动和按钮变化。 |
| [双击](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L223) | [首按跟踪器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L77)启动 40 ms 最小计时。[首次完成](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L328)保留竞技场并启动 [300 ms 超时](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L357)。检查按钮一致、两起点距离至多 100、各次移动至多 18。相等时记录计时顺序。 |
| [`MultiTap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L419) · [`SerialTap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L906) | 短间隔、按钮或位置变化时对照各指针跟踪与连续计数。连续路径还单独检查待定点按。 |
| [拖动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L654) | [累积](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L693)用变换后的距离及适用的轴符号。[垂直](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L969)和[水平](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L1033)须严格超过命中阈值。[平移](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L1090)用平移阈值。检查 `onlyAcceptDragOnThreshold` 两值下的[提前接受](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L738)。 |

## 多点、缩放、压力与速度

| 路径 | 边界与分支 |
| --- | --- |
| [`MultitouchDragStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L127) | 基础行为在 iOS 选择 `averageBoundaryPointers`，在 Android 选择 `latestPointer`。核查[实际配置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1172)、`sumAllPointers`、按钮变化与抬起一指。[多指拖动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L344)及[延迟拖动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L543)分别跟踪接触点。 |
| [点按与拖动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L750) | 比较[水平](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1410)、[平移](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1445)与[组合](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1475)阈值。检查[提前获胜](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L1204)、节流更新和连续点按期间取消。 |
| [缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L746) | 检查跨度变化超过缩放容差、焦点移动超过平移容差或较大的缩放比超过 1.05。[触控板转换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L79)可将平移向量与系数点积的指数值乘入比例。默认系数下，垂直平移 −200 仅启用时得到乘数 `e`。单独记录旋转。 |
| [压力](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/force_press.dart#L133) | [最大压力](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/force_press.dart#L224)须超过 1。默认插值压力超过 0.4 才开始，超过 0.85 才满足峰值回调条件。未决且尚未开始时，将[单次增量距离平方](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/force_press.dart#L255)与未平方命中容差比较。容差 18 时距离 4 和 5 得 16 和 25。加入竞争识别器以保持未决。 |
| [速度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/velocity_tracker.dart#L142) | 默认历史保存 20 个样本。检查 100 ms 窗口、超过 40 ms 的间隔、距末次采样的时间和拟合至少 3 个样本。对照 [iOS 滚动跟踪](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L213)与[排除合成样本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L656)。 |
| [惯性滑动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L942) | 默认同时要求速度超过 50、位移超过命中容差。对照轴分量和[平移模长](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L1063)。检查[速度上限 8000](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L954)、自定义设置及[平移限制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L1071)。已识别的惯性滑动仍可被滚动物理机制消耗。 |
