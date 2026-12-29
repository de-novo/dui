[English](../en/flutter-adaptive-scenarios.md) | 简体中文 | [한국어](../ko/flutter-adaptive-scenarios.md)

# Flutter 自适应行为场景

[平台选择](flutter-mobile-scope.md) · [控件规则](flutter-adaptive.md) · [输入路径](flutter-adaptive-inputs.md) · [宿主约束](flutter-host.md)

以下为拟议的对照步骤。先固定 SDK、包锁、操作系统、构建模式、断言、语言区域、方向、字体、尺寸和时钟。按需提供 Material 祖先、媒体数据与本地化。除保留状态测试外，每对都用新进程启动。分别运行 SDK 与独立包导入进行比较。

分别记录初始、输入、回调、重建后与稳定帧。记录组件、返回的子项、部件、解析状态、边界、方向、文字度量、语义所有者与动作。按来源、出现位置、部件和帧配对。独立检查[模型转换](flutter-conversion.md)、[几何](flutter-layout.md)与[绘制](flutter-paint.md)。缺失的原生事件留作未验证。绘制失败单独记录原因。

## 分离输入

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| AP01 | Linux、开启断言、`FLUTTER_TEST=false`、无覆盖 | 键存在，默认值应为 Android，IO 身份为 Linux。 <a id="case-ap01"></a> |
| AP02 | 仅将主题更改为 iOS | 复选框更换子项。[格式化器调用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1158)看到 iOS，全局图标选择保留 Android。 <a id="case-ap02"></a> |
| AP03 | 保留 Android 主题，设置 iOS 调试覆盖 | 自适应开关保留 Android 分支。检查[返回图标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L39)并还原覆盖值。 <a id="case-ap03"></a> |
| AP04 | 运行移动变体后再执行普通测试 | 记录三个目标成员和覆盖值复原。另查缓存对象。 <a id="case-ap04"></a> |
| AP05 | 在 `0.49`、`0.5` 和 `0.51` 从 Android 向 iOS 插值 | 依次记录 Android、iOS、iOS。分开比较连续颜色变化和子项替换。 <a id="case-ap05"></a> |
| AP06 | 仅更改滚动包装器平台 | 对比包装器平台、委托的滚动物理及过度滚动行为。保留差异。 <a id="case-ap06"></a> |
| AP07 | 返回手势期间更改主题 | 检查开始、中途与取消后保留的平台。再对比自定义过渡构建器。 <a id="case-ap07"></a> |
| AP08 | 只在桌面宿主上传入输入动作 | 区分调试系统检查与目标 UI。设备输入法接受行为未验证。 <a id="case-ap08"></a> |

## 控件、列表行和语义

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| AP09 | [复选框](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/checkbox_test.dart#L2310)为空，再关闭三态 | 先记录混合语义。空值下关闭三态应触发构造断言。 <a id="case-ap09"></a> |
| AP10 | [复选行](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/checkbox_list_tile_test.dart#L1159)提供 `enabled=false` 和回调 | 分别点击行和控件。检查两处条件与合并后的动作。 <a id="case-ap10"></a> |
| AP11 | 父组件拒绝复选框变更 | 记录回调值，确认重建后保留原值。再测试接受变更及三种状态。 <a id="case-ap11"></a> |
| AP12 | [单选按钮](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/radio_test.dart#L1979)分别使用显式、继承和缺省注册表 | 检查选择顺序与焦点节点。无回调及注册表而强制启用时应触发调试断言。 <a id="case-ap12"></a> |
| AP13 | 点击已选[单选行](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/radio_list_tile_test.dart#L1343)两次 | 交叉测试可取消与父项接受。独立统计注册表与回调分派。 <a id="case-ap13"></a> |
| AP14 | 反转方向，仅更改行选择状态 | 核对单选项位于逻辑首部，复选与开关位于尾部。比较选中色与实际值。 <a id="case-ap14"></a> |
| AP15 | 省略三行[开关行](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_list_tile_test.dart#L2053)的副标题 | 布局前检查断言。恢复副标题并放大文字至两倍，核对行高与点击范围。 <a id="case-ap15"></a> |
| AP16 | 为行与复选框指定不同形状，再改变子项缩放 | 独立比较形状归属、绘制范围、布局范围、命中目标与合并语义边界。 <a id="case-ap16"></a> |

## 边界与状态变化

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| AP17 | [滑块](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3318)设置 `min = max = value = 0.5` | 对比 Android 禁用结果与 iOS 归一化风险。分别测试首次创建与从非空区间更新。 <a id="case-ap17"></a> |
| AP18 | 分别让次级值越界和分段数为 0 | 即使使用 iOS 路径也检查断言。改成有效范围后检查 iOS 省略项。 <a id="case-ap18"></a> |
| AP19 | [同时更改分段数与数值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3724) | 检查中点前、中点及中点后的吸附。比较回调顺序、语义值和稳定滑块位置。 <a id="case-ap19"></a> |
| AP20 | 在两种亮度下先省略再提供[滑块颜色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/slider_test.dart#L3812) | 核对 iOS 白色默认值与显式覆盖值。另查轨道色。 <a id="case-ap20"></a> |
| AP21 | [开关](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_test.dart#L1188)仅设置旧激活色 | 检查目标是滑块还是轨道。在 iOS 上核实内部开关配置且没有 CupertinoSwitch 子项。 <a id="case-ap21"></a> |
| AP22 | 添加显式颜色，再添加状态属性 | 同时设置选中与禁用。比较非空结果和空值回退。另查[焦点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/switch_test.dart#L4034)。 <a id="case-ap22"></a> |
| AP23 | 逐项修改内边距、主题适配和触控区域 | 比较外层大小、绘制轨道与语义命中边界。再核对禁用不透明度。 <a id="case-ap23"></a> |
| AP24 | 未提供对应图像时设置错误监听器 | 检查两个图像条件。提供图像后再验证解码失败。 <a id="case-ap24"></a> |

## 指示器、对话框与共享对象

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| AP25 | [进度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/progress_indicator_test.dart#L1160)从空改成 `-1`、`0`、`0.5`、`1`、`2` | 比较动画与截断后的进度。分别记录省略的语义标签和[刻度色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/progress_indicator_test.dart#L1185)。 <a id="case-ap25"></a> |
| AP26 | 下拉[刷新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/refresh_indicator_test.dart#L810)，推迟完成后再结束 | 比较隐藏、就绪、等待与稳定状态。独立记录返回指示器、回调与滚动偏移。 <a id="case-ap26"></a> |
| AP27 | 省略关闭参数后点击[自适应对话框](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2809)外部 | 预期 Android 关闭而 iOS 保留。分别显式提供两个布尔值并统计路由结果。 <a id="case-ap27"></a> |
| AP28 | 改用[自适应关于窗口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/about_test.dart#L1822)重试 | 传入的默认值允许两端关闭。另触发许可证操作并核对下一路由。 <a id="case-ap28"></a> |
| AP29 | 设置遮罩颜色和[动画样式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2877) | 核对转发、浅深色结果与过渡时间。分别比较路由和内容。 <a id="case-ap29"></a> |
| AP30 | 在较长[提示内容](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/dialog_test.dart#L2772)中指定操作和两个控制器 | 文字放大至两倍。比较各自偏移、溢出、标题语义、操作顺序与焦点。 <a id="case-ap30"></a> |
| AP31 | 选中文本后仅更改主题，再仅更改全局默认值 | 比较工具栏、按钮标签与实际回调。核对两种工具栏类及显式子列表。 <a id="case-ap31"></a> |
| AP32 | 读取放大镜配置后在同进程中更改覆盖值 | 将保留的手柄标志及后续构建器选择与新进程中的逆序执行对比。 <a id="case-ap32"></a> |

所链接的 SDK 测试是参考位置。此处增加的组合与预期失败情形需要独立证据。既有结果见[宿主证据](flutter-host-evidence.md)，失败处理见[验证场景](flutter-host-scenarios.md)。
