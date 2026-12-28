[English](../en/flutter-host-scenarios.md) | 简体中文 | [한국어](../ko/flutter-host-scenarios.md)

# Flutter 宿主场景

为 [#1495](https://github.com/de-novo/dui/issues/1495)、[#2038](https://github.com/de-novo/dui/issues/2038) 与 [#2048](https://github.com/de-novo/dui/issues/2048) 提议的场景。**所有新运行均未验证。** [存档对照](flutter-host-evidence.md)涉及之前的样例。今后运行前复核[执行限制](flutter-host.md)。设备验证在默认路径之外。

## 每例的最小记录

- 固定[构建记录](flutter-builds.md)、路由与参数、种子、时间、内容、资源、字体哈希、OS、引擎、绑定与命令身份。选择含带标签操作、禁用变体和可编辑文本的真实项目页面。若单个页面不满足则分别记录入口。使用不敏感的合成数据。
- 保存每个事件的视图、输入设备、位置、时间与结果[帧事实](flutter-observations.md)。在输入前、派发后、下一帧后、指定中间时刻及有界终点采样。重复冷启动和同一实例的过渡。保留待处理任务、错误、诊断原因和缺失阶段。
- 分开记录原始 SDK 或设备、CLI 与版本模型、共享布局、GPUI 及独立对照。评分前固定阈值和差异归属标准。拒绝从待测转换中复制的预期值。即使像素一致也要保留模型或绘制未支持的事实。

## 初始帧与交互帧

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| O01 | 依次比较真实入口、直接挂载选定根和叶组件样例。 | 按定义保留首帧、加载、就绪、空值及错误分支。标出跳过的启动流程、依赖、导航与继承输入。 <a id="case-o01"></a> |
| O02 | 保持[按下](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L1885)，在目标上松开，再以[取消](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_pointer.dart#L595)重复。 | 比较命中路径、按下区间、识别手势、回调数、状态所有者、更新像素与清理。已取消的点击不得提交点击操作。 <a id="case-o02"></a> |
| O03 | 将同一按钮禁用后重新启用，计入长按回调。 | 分别重复触摸、[按键](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L2212)和[语义操作](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L418)。检查应用效果、焦点、样式、暴露动作与无关控件。 <a id="case-o03"></a> |
| O04 | 在韩文与拉丁字母混排文本设置[选择和组合区间](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L210)，移动焦点并隐藏键盘。 | 比较控制器、回调、光标、滚动、校验、焦点和语义。独立核查真实 IME。所有产物均移除密码内容。 <a id="case-o04"></a> |
| O05 | 将长列表[拖动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L1591)越过边界，停稳后重排带键的行再返回。 | 核查挂载范围、缓存、滚动修正、随键移动的状态、焦点和裁剪。不得推算缺失项的几何。 <a id="case-o05"></a> |
| O06 | 把正方形旋转 45°，叠加另一控件，再让子项离屏。 | 比较四角、实际裁剪、绘制顺序、命中和无障碍遍历。保留已布局但不可见的后代。 <a id="case-o06"></a> |
| O07 | 更改[初始路由](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L690)，在子导航器上打开对话框再[请求返回](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1125)。 | 核查所属栈、屏障、焦点、结果、拒绝与恢复的页面。原生预测性返回另需证据。 <a id="case-o07"></a> |
| O08 | 发送[生命周期变化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1344)，分别在有无已注册状态时尝试[恢复](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L755)。 | 将所选标签页、字段和滚动位置与声明的恢复行为对照。测试重建、OS 进程丢失和热重载各自独立。 <a id="case-o08"></a> |

## 逐项改变环境输入

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| O09 | [DPR](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1050) 从 1 改为 2，[物理尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1130)从 390 × 844 改为 780 × 1688，保持逻辑尺寸 390 × 844。再以逻辑尺寸 1440 × 920 重复。 | 核查实际[视图约束](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1477)、资源选择、像素对齐和逻辑边框。仅改变图片采样比例作为对照。 <a id="case-o09"></a> |
| O10 | 分别改变[内边距](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1102)、[键盘遮挡](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1210)与[显示特征](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1076)，再组合。 | 比较视图输入与继承的边距、安全区消耗、滚动调整及浮层边界。拒绝不一致的合成配置。 <a id="case-o10"></a> |
| O11 | 在系统、强制和局部覆盖主题下，将[亮度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L370)从亮切到暗再到亮。保持焦点或禁用状态。 | 分别检查过渡和全新挂载中各主题的最终值与边框。检查不变控件和图标[回退顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L395)。 <a id="case-o11"></a> |
| O12 | 调整[系统缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L341) 1 → 1.5 → 2 → 1，再使用已知的非线性[缩放器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1799)。 | 记录 12、16 和 32 的实际尺寸、换行、截断、基线、命中目标及无障碍文本。单独测试[行高](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L487)与[字距](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L539)。 <a id="case-o12"></a> |
| O13 | 更改[区域列表](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L301)顺序与方向，再移除一种回退字体。 | 核查实际区域解析、塑形、混合方向、语义与缺失字形。字体环境不匹配时拒绝像素比较。 <a id="case-o13"></a> |
| O14 | 逐一改变[无障碍特征](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L768)，再组合高对比度、大字体与减少动画。 | 比较实际主题、时间过程、焦点和阅读顺序。另在设备验证朗读、原生设置和输入路由。 <a id="case-o14"></a> |

## 负例与时效性

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| O15 | 缺少插件或资源，再提供显式测试响应。 | 识别失败、回退界面、缺失平台内容和替代来源。不得虚构成功或设备结果。 <a id="case-o15"></a> |
| O16 | 在全新进程中重复相同输入，分别改变时间与随机性。 | 固定设置下比较归一化的树、事件顺序、几何与像素哈希。记录允许的变化。无法控制的漂移阻断执行。 <a id="case-o16"></a> |
| O17 | 单独记录工具自身通信，评估准备与运行阶段的网络隔离。 | 需有独立的进程树证据。标准回环监听与严格禁止套接字冲突。模拟响应不足以证明隔离。 <a id="case-o17"></a> |
| O18 | 分别测试连续动画、待处理任务、显式取消和受控资源限制。 | 限制采样帧。核查实际耗时上限、内存峰值、完全退出、过期结果与回退。仅在 M1 16 GB 对应设备记录其测量。 <a id="case-o18"></a> |
| O19 | 指定、更改、移除光标宽度和滚动条厚度。加入模型未表达的样式及未支持的绘制操作。 | 沿[转换](flutter-traces.md)追踪默认值恢复与残余差异。分开保留 `unmodeledStyle`、渲染限制与缺失验证。 <a id="case-o19"></a> |
| O20 | 逐一改动声明、资源、主题或生成输入。触发重叠请求、错误和修复。 | 比较 CLI 重载、原始更新和全新重启。拒绝较旧回复、错误变体、混合输入哈希与[未处理失败](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L997)。保留证据缺口。 <a id="case-o20"></a> |

每组结束后重置[测试视图](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1294)、[分派器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L804)、表面尺寸覆盖、全局标志、回调、输入设备与活动资源。重新运行基线检查泄漏。仍需全新进程的对照。
