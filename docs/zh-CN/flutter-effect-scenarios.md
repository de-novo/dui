[English](../en/flutter-effect-scenarios.md) | 简体中文 | [한국어](../ko/flutter-effect-scenarios.md)

# Flutter 效果与回读场景

[判断依据](flutter-effect-checks.md) · [其他调用者](flutter-extra-callers.md) · [访问器配对](flutter-accessors.md) · [场景](flutter-effect-scenarios.md)

以下是针对[补查集合](flutter-effect-checks.md)的核查建议。固定 SDK、包图、设备配置、模式、帧、字体与区域，每次只改变一项。记录声明与默认值、接受值与选中操作、模型字段或缺口、独立观测与渲染结果。保留首次分歧。本次未运行应用、引擎测试或桥接。

## 无障碍与文本

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| EC01 | 普通字段从未聚焦到聚焦，再切到只读。 | 比较[替换注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1383)、发布的 `setText` 与平台操作。此路径预期只有中间阶段注册。 <a id="case-ec01"></a> |
| EC02 | 维持焦点和可编辑性，关闭再开启选择。 | 分别比较 [`setSelection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1379) 与 `setText`。再改变选区有效性并核查光标操作。 <a id="case-ec02"></a> |
| EC03 | 使用一个补充平面字符作为合成样本并切换遮蔽。 | 在[渲染对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1341)中，一个标量应产生两个遮蔽字符。分别核对标记、平台值长度与可见字形数。 <a id="case-ec03"></a> |
| EC04 | 通过语义操作替换为超出格式化限制的文本。 | 检查[提议选区](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1402)、[格式化结果](flutter-formatting.md)、接受选区与下一次发布的节点。 <a id="case-ec04"></a> |
| EC05 | 给只读且未遮蔽的移动控件文本片段设置识别器。 | 检查[显式子节点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1330)、边界与操作目标。先核对子节点再判断是否缺值。 <a id="case-ec05"></a> |
| EC06 | 阻止已注册文本处理器的节点操作，再解除。 | 分别查看[发布的操作掩码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4065)与处理器表。以获得和失去无障碍焦点作对照。 <a id="case-ec06"></a> |
| EC07 | 在合并的祖先下放入一个匹配子节点，移除后尝试旧 ID。 | 记录发布的 ID 和[处理器所有者](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5295)。没有匹配节点时无处理器。逐帧复核。 <a id="case-ec07"></a> |
| EC08 | 依次写入混合真、混合假、勾选假，再交换首尾。 | [第一种顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6545)以假结束，第二种以混合结束。对照枚举、两个取值与平台状态。 <a id="case-ec08"></a> |

## 绘制与引擎观测

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| EC09 | 分别为新尖角描边设置 `0`、`4` 和 `6`。 | 对比[取值和生效限制](flutter-accessors.md)。固定宽度并改变连接角度，检查角落像素。 <a id="case-ec09"></a> |
| EC10 | 复制限制为 `6` 的描边，与从取值结果赋值的新对象对比。 | [存储复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1301)保留 `6`。重新赋值预期为 `2`。以非尖角连接作对照。 <a id="case-ec10"></a> |
| EC11 | 重复应用同一滤镜，替换后清除。 | 对比[创建者相等性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1693)、新绘制及独立边缘像素。仅凭日志读取无法确认绘制。 <a id="case-ec11"></a> |
| EC12 | 固定目标裁剪后将画布放大 `2` 倍，再恢复。 | 比较[边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/canvas_test.dart#L977)。局部坐标减半，目标边界不变。核查恢复，区分保守边界与路径覆盖。 <a id="case-ec12"></a> |
| EC13 | 各自从保存计数 `6` 开始，恢复到 `2`、`0`、`7`。 | [预期计数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/canvas_test.dart#L1277)为 `2`、`1`、`6`。核查下一操作的变换与裁剪。 <a id="case-ec13"></a> |
| EC14 | 测量长度为 `10` 的水平线段，再强制闭合。 | [长度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/path_test.dart#L134)变为 `20`。核对距离 `1` 时的位置与角度，换轮廓后验证迭代器归属。 <a id="case-ec14"></a> |
| EC15 | 使用有效标量统一变量和无效分量索引 `-1`、`2`。 | 分别检查 [`IndexError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L179) 与编译后着色器缺失。保留接受的槽位及采样结果。 <a id="case-ec15"></a> |
| EC16 | 在同一着色器程序中选取已知采样器与未知名称。 | 此样本的[已知名称](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1215)选取槽位 `0`。未知名称查找失败。另行验证采样图像。 <a id="case-ec16"></a> |

## 状态变化与宿主边界

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| EC17 | 在调试读取之间释放图像着色器，对照关闭断言的条件。 | [测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/image_shader_test.dart#L20)预期从假变真。[调试取值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4845)只在断言中初始化局部变量。独立追踪发布模式生命周期。 <a id="case-ec17"></a> |
| EC18 | 维持相同区域列表，变更后替换监听器再恢复。 | [相同列表](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1104)跳过此次更新。变更时检查配置回调是否先于区域回调、注册区域、重建和选定字符串。 <a id="case-ec18"></a> |
| EC19 | 复用相等的动态色。浅色模式下仅改变深色高对比备选，再切换模式。 | [相等性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1067)可先于可见色变化。记录环境、生效色和绘制。哈希相等无法单独证明相等或重绘。 <a id="case-ec19"></a> |
| EC20 | 设定视口比例，重复后清除缓存范围。 | [同值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L603)在此跳过失效操作。空值恢复为 [`250` 逻辑像素](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L289)。比较布局请求、已创建与可见子节点。 <a id="case-ec20"></a> |
| EC21 | 先省略方向复制轮播指标，再明确指定反方向。 | 核对[继承轴](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/carousel.dart#L1630)和显式替换。分别比较滚动位置、绘制项目顺序与语义遍历。 <a id="case-ec21"></a> |
| EC22 | 在更严格的父约束下重复首选高度示例。 | [示例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/test/widgets/preferred_size/preferred_size.0_test.dart#L27)比较声明高度与布局高度。在各父约束下分别记录。首选尺寸无法单独决定最终几何。 <a id="case-ec22"></a> |
| EC23 | 比较测试所有者与移动默认值。在同一桌面宿主只切换目标平台覆盖。 | 核查[测试注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1301)与[实际操作系统选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_io.dart#L33)。仅覆盖目标无法使测试窗口变成移动窗口。 <a id="case-ec23"></a> |
| EC24 | 启用语义，额外获取一个句柄，释放并重置样本。 | 与[初始句柄数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L1090)对比。分别记录句柄泄漏、[操作重置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L1145)与语义输出变化。 <a id="case-ec24"></a> |
