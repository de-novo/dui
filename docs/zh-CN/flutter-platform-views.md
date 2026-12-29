[English](../en/flutter-platform-views.md) | 简体中文 | [한국어](../ko/flutter-platform-views.md)

# Flutter 平台视图及模型边界

[参数](flutter-native-arguments.md) · [Android](flutter-android-views.md) · [iOS](flutter-uikit-views.md) · [纹理](flutter-textures.md) · [场景](flutter-native-scenarios.md)

以 Flutter `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` 与 dui `fdc6ff05ae4fe5a5888e26085f716e6c835c793f` 为准。将源码出现位置与挂载所有者、引擎、视图类型、创建尝试及帧关联。纹理标识和平台视图标识属于两个注册表，可跨帧保留，均无法充当稳定源码身份。

## 创建和替换

| 边界 | 对比内容 |
| --- | --- |
| [`AndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L76) · [`UiKitView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L317) | 均要求 `viewType`。非空 `creationParams` 通过断言要求编解码器。命中行为均默认 `opaque`。Android 默认 `Clip.hardEdge`，iOS 默认由插件决定手势阻止策略。将有限尺寸、方向和环境变化与工厂数据分开核查。 |
| [`getNextPlatformViewId`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L52) | 框架计数从 0 开始，在递增前断言上界 2147483647。区分引擎目标视图、原生视图、平台视图实例、渲染对象、图层与可选外部纹理。新引擎或重启可改变关联。 |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1382) · [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L283) | 外层方法调用前先编码创建参数。两处都从缓冲区偏移 0 按编码长度创建字节视图。自定义编解码器若返回 `[9, 8, 1, 2]` 从字节 2 开始、长度 2 的切片，对比预期 `[1, 2]` 和构造出的 `[9, 8]`。这是静态边界预测。检查原生工厂编解码器，不保留内容。 |
| [`PlatformViewLink`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1273) | 无控制器时展开空盒。创建前若布局非空且控制器在等待，可触发 `create`。缓存[表面工厂](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1289)的结果。逐项追踪 `onCreatePlatformView`、回调连接、首个非空尺寸、创建响应、表面构造和绘制。 |
| [替换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1308) | 更改 `viewType` 会安排旧控制器释放并清除缓存表面。此路径保持 `_platformViewCreated` 不变。[完成处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1329)检查 `mounted`，未比较回调 ID 与当前 ID。分别比较已创建和仍等待时的替换、迟到的完成、键变化及移除。画面影响未验证。 |

## 命中测试、手势裁决与无障碍


对盒内点对比[平台表面](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L852)与 [Darwin 分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L358)。盒外均不添加条目。命中返回真可令父项停止访问后方同级。存在条目不能证明手势获胜。

| `PlatformViewHitTestBehavior` | 添加条目 | 返回 |
| --- | --- | --- |
| `opaque` | `true` | `true` |
| `translucent` | `true` | `false` |
| `transparent` | `false` | `false` |

[识别器更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L824)断言工厂类型唯一，类型集合相同时可跳过替换。拖动中依次测试同类型的新工厂和另一类型集合。[指针缓存](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L656)在接受时送出、拒绝时丢弃，对非 0 手势标识有单独的拒绝回调。单独核对 [iOS 裁决](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L560)。

[通用渲染盒](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L796)与 [Darwin 渲染盒](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L395)用 `platformViewId` 和透明语义命中行为标记语义边界。独立核实原生后代、遍历、焦点、动作和变换。不要从工厂名称推断原生角色或标签。

## 只映射有证据的范围

| 阶段 | dui 判断建议 |
| --- | --- |
| [声明](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L269) | 保留可表达的源码位置、父分支、槽、键、声明约束与工厂引用。[样式图层](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L594)记录样式操作，不承载平台注册表或引擎句柄。 |
| [观测](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1024) | 关联盒、变换、裁剪、绘制顺序、焦点、语义、创建与释放。分别追踪[场景放置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L1057)与原生帧。通道夹具和 Flutter 图层可证明请求矩形，无法单独显示原生内容。 |
| [转换](flutter-conversion.md) | 外部合成内容的通用表达需要出现位置、边界、变换、裁剪、堆叠顺序、生命周期、生产者类别及证据状态。分别追踪交互、生命周期与无障碍缺失概念。`unmodeledStyle` 仅用于最终胜出样式事实的词汇缺口。 |
| [渲染](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L830) | 通过模型绘制可表达的周围几何。未解决内容使用带位置和原因的标签占位符。占位符自身没有实测矩形。没有独立依据时不填入系统面板、地图、相机、广告或视频帧。 |
| [验证](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/model/capture/cell.rs#L30) | 缺少确认时保持 `unverified`。若目标单元无法绘制，使用附原因的 `unrenderable` 且[不含图像](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/model/capture/cell.rs#L113)。区分可见外壳中的未解决区域与整个单元无法绘制。渲染器不得根据原生视图 ID 调用插件。 |
