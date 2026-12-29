[English](../en/flutter-observations.md) | 简体中文 | [한국어](../ko/flutter-observations.md)

# Flutter 采样帧的可观测事实

[官方测试宿主](flutter-host.md)可向同一进程内的测试提供以下事实。本文规定在 [Flutter 3.50.4](flutter-builds.md) 应比较什么。本次未运行项目以观测状态。观测绑定一次运行及一帧。可归因的[源码声明](flutter-declarations.md)可能为零、一个或多个。仅凭测量值无法断言来源表达式。

## 分别记录各棵树

| 证据 | 采样时读取 | 边界与核查 |
| --- | --- | --- |
| [入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L589) | `pumpWidget` 挂接根节点，默认用视图包裹并请求一帧。默认阶段为 `sendSemanticsUpdate`。 | 区分应用、样例和工具包装。记录阶段、时间、错误和待处理任务。帧完成后仍可能处于加载中。 |
| [Widget](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L813) | 每处实例的类、配置、键和已知类型的公开字段。 | 同一实例可多次出现。省略值和显式默认值可能已经相同。回查源码。 |
| [Element](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L873) | `allElements` 是 `skipOffstage` 为假的惰性前序遍历。不要推进帧，记录父节点、子序、[槽位](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3615)、键、视图和对象身份。 | 通过[访问子节点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3937)记录边。区分离屏、非活动和未创建子节点。[查找器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/finders.dart#L124)可跳过离屏节点。惰性列表不会为每个声明项都保留元素。 |
| [State](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L915) | `StatefulElement` 提供其 `State`。将已知的公开控制器、焦点、值、动画及选择数据关联到所有者与采样时间。 | 没有通用方法枚举私有字段、闭包或未来状态。区分[更新匹配条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L384)与[实际子节点更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4000)。追踪移动、替换与销毁。 |
| [RenderObject](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L975) | `allRenderObjects` 将元素映射到渲染对象，以 `!` 要求非空。使用[元素查询](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3797)保留所有者及链接，另记渲染父节点与顺序。 | 多个元素可能指向同一对象。[视图](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L136)外可返回空。对象只计一次。保留全部来源元素及缺失链接。 |
| [Semantics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L95) | [标准组件测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L153)默认启用语义。保留当前视图中的节点 ID、父节点、遍历、变换、矩形、标签、值、标记、操作和合并。 | 查询可能返回合并的祖先数据或失败。比较遍历和[平台暴露](flutter-semantics.md)。语义关闭时缺少观测。 |

## 几何、样式与绘制

| 通道 | 保留 | 失败情形 |
| --- | --- | --- |
| [Box](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L2243) | [挂接状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2480)、约束、布局完成情况、局部尺寸、偏移、基线、变换、视口和设备像素比。 | 尺寸为 0 的盒也可能有效。已脱离、缺失或过期的几何保持未知。在重建失效前检查当前帧。 |
| [Sliver](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1346) | 轴向、增长方向、重叠、滚动偏移、剩余绘制范围以及[滚动、绘制、布局、命中和缓存范围](flutter-scroll.md)。 | 盒尺寸查询无法表达这些信息。保留已生成子项的索引与键，跨帧追踪修正。 |
| [变换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3692) | 每个视图单独使用坐标系。记录完整矩阵与局部角点。有限仿射变换先映射全部角点再取轴对齐边界。 | [`getRect`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L2345)仅用两个对角点。正方形旋转 45° 可令两点 X 坐标相同。标记奇异矩阵、透视、不同根及非有限点。 |
| [可见性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3662) | 区分[绘制边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3608)、[近似裁剪](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3768)、绘制顺序、不透明度、遮挡、[命中路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L1902)与语义。 | 未绘制的子节点也可以具有变换。单点命中无法证明手势识别或整体可见。 |
| [文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L1145) | 文本区段、方向、区域、缩放器、字体、选择框、[光标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1810)和[行证据](flutter-text.md)。 | 选择框可分裂或为空。用猜测的回退字体重新计算的段落属于另一实验。遮盖输入和组合内容。 |
| [样式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L382) | 普通按钮状态属性记录当前状态集合、组件、主题和默认候选值。另查实际子节点或渲染值。 | 没有通用的计算样式查询。考虑特定属性例外与局部覆盖。再次调用任意解析函数可能改变行为。未观测的最终值保持未知。 |
| [绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3540) | 仅在显式验证中采集已绘制的边界和比例、范围、颜色及透明度约定。将漏掉的浮层和外部图层保留为缺口。 | 图片无法还原任意绘制调用、着色器输入、原生视图或源样式。新插入边界可改变合成。 |

## 关联与拒绝条件

1. 将项目、解析符号、源码范围和声明 ID 与实例、父节点、槽位、列表键或索引、视图、状态和帧分开。[创建位置追踪](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L2522)依赖编译。键可能仅在局部有效或缺失。运行身份随进程结束而失效。模糊关联仅作候选。
2. 记录输入来自显式声明、继承、替代、框架解析还是推断。禁止从参照像素恢复样式或将参照矩形输入布局。分别对照 [Rust 转换](flutter-conversion.md)、`dui-layout` 和 GPUI，包括缺失输入与未支持概念。
3. 拒绝跨帧混合、选择器改变、几何无效或观测失败的样本。将原因与[场景](flutter-host-scenarios.md)一起保留。记录上次有效来源与当前输入标明的静态回退结果。
