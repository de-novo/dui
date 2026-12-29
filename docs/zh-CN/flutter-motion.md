[English](../en/flutter-motion.md) | 简体中文 | [한국어](../ko/flutter-motion.md)

# Flutter 动画与帧证据

以 [SDK 快照](flutter-audit.md)与 [DUI 基线](https://github.com/de-novo/dui/tree/2533adf13b631aad0ce9aeac82ed48e347987050)为准，覆盖 [W49–W52](flutter-widget-scenarios.md)、路由、物理与手势交接。M01–M20 源于静态分析，未运行动画。

## 先统计规则再解释结果

[动作输入](../../rules/input/motion-inputs.v1.json)有 80 个 Flutter 组和 189 项。185 个不同字符串含 71 条字面路径和 114 个通配模式。[判定顺序](https://github.com/de-novo/dui/blob/535fc4ba0da5986bd8ff7b423559d2b352e3eeae/crates/dui-native-map/examples/bridge/surroundings/content/verdicts/motion.rs)采用首个匹配组，未匹配才查询[动作表](../../rules/input/motion.v1.json)。

| 判定 | 组 | 字面路径 | 模式 | 首个匹配 |
| --- | --- | --- | --- | --- |
| `converted` | 51 | 43 | 73 | 631 |
| `needs-context` | 16 | 9 | 24 | 1533 |
| `not-visual` | 11 | 17 | 18 | 1535 |
| `open` | 2 | 5 | 0 | 5 |

两列输入包含重复项。首个匹配是独立的重叠测试。移除[声明](flutter-declarations.md)中的参数行，按 SDK 完整路径去重，保留 34,603 个名称。两端锚定，`*` 可匹配包括点的任意子串。查表前有 3,704 个命中，89 个匹配多组，79 个判定不同。宽泛模式也命中无关对象。此处只度量规则顺序。

71 条字面路径中 68 条直接出现。分析器从[继承字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L651)找到 `widgets.AnimatedGrid.physics` 与 `widgets.AnimatedList.physics`，从[私有混入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L818)找到 `cupertino.CupertinoSheetRoute.delegatedTransition`。保留全部 3 条接收路径。

| 重复项 | 首组 | 后组 |
| --- | --- | --- |
| `widgets.ScrollPhysics.tolerance` | 3 `converted` | 37 `needs-context` |
| `physics.Simulation.tolerance` | 3 `converted` | 37 `needs-context` |
| `widgets.PageTransitionsBuilder.*` | 58 `converted` | 59 `needs-context` |
| `widgets.ModalRoute.delegatedTransition` | 58 `converted` | 59 `needs-context` |

保留两种理由。测量过的模拟可以提供容差，平台路由可以提供已知转场。应用回调、自定义路由与变化目标仍需上下文。5 条开放路径均以 `velocity` 结尾。分配惯性运动前先确认拖动样本、回调、单位、符号和实际用途。

`gestures.DragEndDetails.velocity`, `gestures.LongPressEndDetails.velocity`, `gestures.ScaleEndDetails.velocity`, `gestures.TapDragEndDetails.velocity`, `widgets.DraggableDetails.velocity`

## 常量标识和取值形式


按限定名连接 43 个 [Curves](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1467) 字段和 9 个 [Easing](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/motion.dart#L161) 字段。65 个缓动键包含全部 52 个名称。依次比较数字参数，41 个直接 三次曲线一致，最后端点取 (1, 1) 时两组拼接 三次曲线也一致。`Easing.linear` 的对角控制点以恒等函数表示。

其余 8 个字段使用专用曲线。在中间位置比较 `linear`、`decelerate`、[弹跳](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1275)和[弹性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1341)。弹性默认周期 0.4。[求解器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L396)允许 x 误差小于 0.001。参数相同仍不能保证帧采样相同。保留超出范围的值直至消费端限幅。

| 调用 | 规则 | SDK 输入 |
| --- | --- | --- |
| `CatmullRomCurve` | `through` | `controlPoints!, tension=0.0` |
| `Cubic` | `bezier` | `a!, b!, c!, d!` |
| `ElasticInCurve` | `elastic` | `period=0.4` |
| `ElasticInOutCurve` | `elastic` | `period=0.4` |
| `ElasticOutCurve` | `elastic` | `period=0.4` |
| `FlippedCurve` | `flipped` | `curve!` |
| `Interval` | `interval` | `begin!, end!, curve=Curves.linear` |
| `SawTooth` | `sawtooth` | `count!` |
| `Split` | `split` | `split!, beginCurve=Curves.linear, endCurve=Curves.easeOutCubic` |
| `ThreePointCubic` | `joined` | `a1!, b1!, midpoint!, a2!, b2!` |
| `Threshold` | `threshold` | `threshold!` |

`!` 表示必需。11 种调用之外还有内部键 `$fling` 和 `$zoom`。分别检查[区间](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L176)在 [0, 1] 内且起点 ≤ 终点及相等情况、[分段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L238)端点、[阈值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L280)相等、[锯齿](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L138)重复边界与[样条](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L930)形状有效性。


## 控制器、时间与无障碍

| 归属 | 各次运行记录 |
| --- | --- |
| [AnimationController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L230) | 必须提供 `vsync`。默认范围 [0, 1]，上界 ≥ 下界，初值默认下界。赋值停止活动运行并限幅。无界构造从正负无穷之间的 0 开始。区分 `dismissed`、`forward`、`reverse`、`completed` 和活动计时。 |
| [方向与时长](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L645) | 调用未指定时长且区间有限为正时，以剩余距离绝对值除以区间长度再乘方向时长。反向优先 `reverseDuration`，缺省取 `duration`。无限范围使用整个时长。分别检查必需时长缺失、零时长和零区间。 |
| [AnimationBehavior](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L59), [fling](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L773) | 组 10 把 `animationBehavior` 判为 `not-visual`。组 11 转换 `disableAnimations`。两者都需保留。减少动态效果且为 `normal` 时，插值时长乘 0.05，初始惯性速度乘 200。无界默认 `preserve` 保持 1 倍。调用可覆盖惯性行为。 |
| [AnimationStyle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_style.dart#L29), [CurvedAnimation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L424) | 省略样式值由消费组件决定。`noAnimation` 将两个时长均设为零。中途换向可能保持原曲线至端点。记录父状态及实际曲线，包括 `reverseCurve`。 |
| [重复](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L714) | 默认使用上下界、控制器时长、重新开始和无限次数。检查正周期、指定次数为正整数且区间内最小值 ≤ 最大值。初相取决于当前值。[RepeatingAnimationBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/repeating_animation_builder.dart#L144) 另管暂停、模式和更新。 |
| [TickerMode](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L25), [Ticker](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L106), [timeDilation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L37) | 静音时计时器可保持活动，时间继续流逝。记录帧时间戳、调度起点、初始为 1 的 `timeDilation`、实际经过时间、活动及静音标志、生命周期和视图可见性。检查提供者是否遵循该模式。 |
| [stop](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L886), [TickerFuture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L433) | 跟踪开始、替换、停止、取消、重置、移除监听和销毁。控制器停止默认取消。已取消的基础异步结果可保持待定，而 `orCancel` 报告 `TickerCanceled`。销毁后结束使用。 |

## 从变化到帧

| 来源 | 采集时核查 |
| --- | --- |
| [ImplicitlyAnimatedWidgetState](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L390), [TweenAnimationBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tween_animation_builder.dart#L105) | 区分初次挂载、空目标、不变目标、修改与中断。已有补间从求值结果重新定位。同步换曲线会影响求值。分别记录更新标识和 `onEnd`。 |
| [Tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L267), [TweenSequence](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L45) | 保留真实类型、插值、可空性和链接顺序。非空序列的正权重决定区间。分界点属于下一段，末端在最后一段求值。 |
| [AnimatedSwitcher](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_switcher.dart#L274), [AnimatedCrossFade](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart#L123), [AnimatedSize](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_size.dart#L27) | 保存运行时类型和键、离场子项、反向进度、叠放顺序、布局构建器、裁剪、焦点排除和语义。快速替换可留下多个离场子项。 |
| [AnimatedPositioned](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1129), [SlideTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L190), [FadeTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L588) | 区分父布局变化和已布局子项的比例平移、圈数与弧度、不透明度与命中及语义。根据文字方向求对齐与 `transformHitTests`。 |
| [PageTransitionsTheme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L754), [PageRouteBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L89), [Hero](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L170) | 记录导航器、平台、入退栈、主次进度、委托转场、匹配标签与框、飞行路径、浮层、占位及手势取消。主题、自定义构建器与拖动可选择不同路径。 |
| [Simulation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/simulation.dart#L36), [Tolerance](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/tolerance.dart#L9), [SpringDescription](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L23), [BouncingScrollSimulation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L18) | 时间按秒记录，另记位置、速度、结束、边界和容差。一般容差默认 0.001。阻尼比默认 1，时长和回弹构造默认 500 ms 和 0。滚动保留实际模拟、有效刷新率与像素比。 |

## 采样步骤


选定单一时钟，固定区域、字体、像素比、视口、动画设置、键、目标和数据。自动测试宿主先建立首个时钟回调，再以 [pump](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L651) 推进采样时间差。一次大跳也只提供一次绘制机会。按顺序记录已过时间、值与速度、状态、完成、重建、布局、绘制、命中和语义。限制帧数。[pumpAndSettle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L692) 在无限活动时可能超时且会掩盖中间帧。

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| M01 | 默认有界，依次赋 −1、0.25、2 并重置。 | 期望 0、0.25、1、0。将监听顺序与初始状态对比无界情形。 <a id="case-m01"></a> |
| M02 | 由 0.25 开始总时长 400 ms 的线性前进，取 0、150、300、301 ms。 | 剩余 300 ms，值为 0.25、0.625、1、1。[插值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L966)判断经过时间严格大于时长。在最后一次回调检查[完成](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L934)。 <a id="case-m02"></a> |
| M03 | 反向时长 200 ms 从 0.75 返回，再显式传入调用时长 200 ms。 | 对照剩余 150 ms 和完整 200 ms。目标顺序变化时仍保留状态方向。 <a id="case-m03"></a> |
| M04 | 减少动态效果，从 0 至 1 线性 400 ms，在 10 ms 采样。 | `normal` 期望 0.5，`preserve` 期望 0.025。关闭设置再比较同一控制器。 <a id="case-m04"></a> |
| M05 | 减少动态效果下以速度 1 惯性运动，再用负速度和行为覆盖。 | 检查 `normal` 的初速度 200、越界目标、限幅值和容差。勿缩放全部模拟。 <a id="case-m05"></a> |
| M06 | 指定不同反向曲线，前进中途反向，再从完成状态反向。 | 对照中断时保留的正向曲线和完成后重选的方向。 <a id="case-m06"></a> |
| M07 | 开始并替换，分别取消和正常停止，随后销毁。 | 记录异步结果、取消错误、最后值和监听数。调试下另测时长缺失。 <a id="case-m07"></a> |
| M08 | 始于 0，在 0 与 1 间往返，周期 100 ms，次数 2。 | 50、100、150、200 ms 期望 0.5、1、0.5、0。分别检查[重复完成](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L998)、方向与速度。 <a id="case-m08"></a> |
| M09 | 100 ms 时静音，经过 200 ms 恢复。以显式暂停重复。 | 比较时间差、回调静默、恢复首帧与相位保留。 <a id="case-m09"></a> |
| M10 | 0 到 3 在 0.5 时对照[整数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L473)和[阶梯](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L501)。 | 舍入得 2，下取整得 1。负数重复。 <a id="case-m10"></a> |
| M11 | 权重 1 和 3，端点不连续。 | 比较 0.25 之前、正好到达和末帧。启用断言检查零权重。 <a id="case-m11"></a> |
| M12 | 同一输入用线性区间 [0.25, 0.75] 和阈值 0.5。 | 0.5 处分别期望 0.5 和 1。另用独立基准检查等端区间和不连续处。 <a id="case-m12"></a> |
| M13 | 隐式宽度从 100 线性到 200，半途改为 50。 | 曲线不变时从 150 重启，中途为 100。分别改变曲线和字号比例。 <a id="case-m13"></a> |
| M14 | 先用相同类型和键替换，再快速换键两次。 | 比较原位更新、同时离场、裁剪尺寸和重叠时的焦点及语义。 <a id="case-m14"></a> |
| M15 | 宽 120 的子项指定文字方向并移动 (0.25, 0)。 | 比较水平偏移 +30 与 −30。保持父框固定并切换 `transformHitTests`。 <a id="case-m15"></a> |
| M16 | 子项下方放按钮并淡至全透明，再加入指针屏蔽。 | 分别核查像素、命中目标、焦点和 `alwaysIncludeSemantics`。 <a id="case-m16"></a> |
| M17 | 位置与大小动画中在不同帧改变主题与字号比例。 | 逐次记录约束、真实框、文本换行、补间替换和颜色。 <a id="case-m17"></a> |
| M18 | 压入带共享标签的路由，在交互转场中途返回。 | 比较双路由时钟、路径、浮层归属、取消和焦点恢复。重复测试缺失与重复标签。 <a id="case-m18"></a> |
| M19 | 相同偏移与速度下，在 60 和 120 Hz 运行限制和回弹滚动。 | 比较位置、越界、方向与首个完成时钟。不能仅凭速度类型推断回调。 <a id="case-m19"></a> |
| M20 | 自定义模拟或无限动画丢失下一帧并达到采样上限。 | 保留最后观测时刻和不确定性。区分超时、暂停、取消、等待与完成。 <a id="case-m20"></a> |

## DUI 可核实的范围


沿[Rust 规则](../../crates/dui-native-map/src/motion/mod.rs)、[曲线](../../crates/dui-native-map/src/motion/curves.rs)、[时长](../../crates/dui-native-map/src/motion/timing.rs)、[模型轨道](../../crates/dui-core/src/source_model/animation.rs)、[采样](../../crates/dui-core/src/motion/running.rs)和[帧命令](../../crates/dui/src/motion_frame.rs)追踪真实目标与时钟。同一时刻核对几何和 GPUI 像素。`AnimationReducedMotion` 有 `Finish` 和 `Omit`。M04 和 M05 需要明确有效时长、速度或等效帧证据。仅有全局偏好时控制器选择未解析。

既有[物理](../../fixtures/native-motion/flutter-physics.json)与[路由](../../fixtures/native-motion/flutter-routes.json)文件分别标注 15 和 8 行宿主记录。[样本](../../fixtures/native-motion/samples.json)含 20 个 Flutter 组及来源。按平台过滤有 16 个[时序](../../fixtures/native-motion/timings.json)、61 个[帧](../../fixtures/native-motion/frames.json)和 2 个[共享案例](../../fixtures/native-motion/shared.json)。逐行保留出处，避免累加重叠文件。独立应用、设备和 GPUI 比较仍未验证。参见[控制器 API](https://api.flutter.dev/flutter/animation/AnimationController-class.html) 和[测试时钟](https://api.flutter.dev/flutter/flutter_test/WidgetTester/pump.html)。
