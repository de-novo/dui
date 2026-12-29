[English](../en/flutter-scaling.md) | 简体中文 | [한국어](../ko/flutter-scaling.md)

# Flutter 文字缩放和更新通知边界

[媒体输入矩阵](flutter-environment.md) · [文本字体度量](flutter-text.md) · [官方宿主分析](flutter-host.md) · [场景](flutter-environment-scenarios.md)

使用 [Flutter 3.50.4 快照](flutter-declarations.md)。保留缩放对象、来源及各输入字号的结果。单个数值不足以描述[非线性缩放](https://docs.flutter.dev/release/breaking-changes/android-14-nonlinear-text-scaling-migration)。以下为源码推导差异。宿主及设备执行均未验证。

## 从声明到缩放字号

| 来源 | 分支和证据 |
| --- | --- |
| [`MediaQueryData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L247) · [`textScaler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L458) | 省略缩放对象时使用旧倍率。取 1 时不缩放，否则线性。即使同时提供两个参数，构造条件也允许倍率为 1 且显式指定缩放对象，此时对象优先。 |
| [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L892) · [`applyTextStyleOverrides`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L939) · [`applyDisplayCornerRadii`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L980) | 复制检查在倍率为 1 时也排斥两个非空缩放输入。其 22 个命名输入以外的 5 个字段直接保留。使用专门调用替换或清除全部四个文字覆盖值，或替换圆角半径。 |
| [`Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L753) · [`withNoTextScaling`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1512) | 在组件自身参数检查下，优先级为局部缩放对象、局部旧倍率、环境缩放对象。禁用环境缩放不能覆盖优先级更高的局部输入。跟踪实际文字片段及字号。 |
| [`TextScaler.linear`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L79) · [`clamp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L62) | 输入字号须有限且非负。线性倍率断言排除负数和 NaN，正无穷可通过。限制使用有限非负最小值及不低于最小值且非 NaN 的最大值。默认零和正无穷。 |
| [`withClampedTextScaling`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1536) · [逐字号边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L127) | 原字号 `s` 的结果限制在 `s × min` 和 `s × max` 之间。边界相等时选择单一线性倍率。嵌套且不相交的边界收敛为单一倍率。单独检查零字号及无穷上限。 |
| [`SystemTextScaler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2521) · [`PlatformDispatcher.scaleFontSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1568) | 构造时保存旧倍率，但实际大小由调度器决定。倍率为 1 时引擎返回输入。其他整数大小使用[配置查询](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1597)。小数大小在相邻整数结果间插值。任一查询不可用时采用字号乘倍率。记录配置身份及[缓存失效](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1358)。 |
| [`TestFlutterView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L1026) · [`TestPlatformDispatcher`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/window.dart#L354) | 官方测试调度器执行倍率相乘，可演示线性变化。手动选择非线性对象只检验消费方对所给曲线的响应。实际 Android 系统曲线需匹配设备设置和字体数据独立验证。 |

## 文字段实际变化

1. 适用继承时[合并默认和局部样式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L724)，再应用粗体覆盖。记录更具体的后代片段样式及加载字体支持的实际字重。关闭继承的局部样式仍可经过后续粗体步骤。
2. [行高、字距和词距](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L735) 进入覆盖样式。高度成为样式高度并可能影响已有的[支撑行高](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L749)。[递归](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L1464) 仅进入类型恰为 `TextSpan` 的子项。分别测试自定义子类、组件片段与普通嵌套片段。
3. [段距输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L832) 有 [dui 目标](flutter-model.md)，但未进入[这条文本应用路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L733)。在固定框架的可执行声明中，除媒体数据和查询定义外未找到使用者。应用仍可直接读取。确认消费方及间距变化后方可归因。

## 订阅方能否收到变化

1. [视图更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2431) 用视图和可选父级重建数据。指标变化触发更新。无障碍、倍率及亮度监听器在局部刷新前检查父数据。分开记录[调试亮度覆盖](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2494)。记录视图 ID 及新旧媒体值身份。
2. [整体通知](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2289) 使用比较倍率和显示特征列表内容的[数据相等性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1182)。[继承元素](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6421) 仅在整体判定允许时沿此路径通知。之后[依赖过滤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_model.dart#L256) 可检查[个别分项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2298)。
3. [缩放分项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2311) 比较缩放对象。如果两个自定义对象旧倍率一致但某个字号结果不同，前面的相等判断可能抑制通知。再同时改变另一个分项。[显示特征分项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2331) 使用列表不等，可能与逐元素比较不同。固定子实例并记录其他重建原因。

分别记录请求环境、有效继承事实、订阅、通知、重建、布局及像素测量。重复构建仍可能选中相同值。未观测依赖或缺失字体是 [#2038](https://github.com/de-novo/dui/issues/2038) 和 [#2048](https://github.com/de-novo/dui/issues/2048) 的未解决缺口。
