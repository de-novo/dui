[English](../en/flutter-identity.md) | 简体中文 | [한국어](../ko/flutter-identity.md)

# Flutter 元素身份与状态归属

[状态索引](flutter-state-index.md) · [控件](flutter-transitions.md) · [生命周期](flutter-lifecycle.md) · [恢复](flutter-restoration.md) · [场景](flutter-lifecycle-scenarios.md)

区分声明位置、分支及重复项、父槽位、键比较、已挂载元素及状态寿命。同一个组件配置可以多次实例化，保留的元素也可以接收多个配置。先记录帧与变化来源，再比较可见状态。[SDK 版本](flutter-declarations.md) 提供规则，实例身份与变化仍需宿主证据。

## 构造参数

| 公开具体类型 | 类型 | 显式构造器 | `key` | 必填 | 含输入的类型 | 缺失 |
| --- | --- | --- | --- | --- | --- | --- |
| `Widget` | 544 | 689 | 682 | 1 | 540 | 4 |
| `StatefulWidget` | 229 | 291 | 290 | 1 | 229 | 0 |

按所属类型统计公开显式构造器，含重定向。[`Dismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L102) 要求键。其余 681 个输入中 670 个继承父级空默认值，4 个经重定向得到空值，7 个隐式为空。省略参数与内部生成键是不同事实。

| 例外 | 源码规则 |
| --- | --- |
| [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L175) | 重定向至私有子类型。与 `SearchAnchor.new` 对照时确认实际类型。 |
| [`RenderObjectToWidgetAdapter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart#L25) · [`WidgetToRenderBoxAdapter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7109) | 按容器或渲染盒生成 `GlobalObjectKey`。 |
| [`RepaintBoundary.wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7593) · [`KeyedSubtree.wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8135) | `ValueKey<Object>` 包装子键，缺失时使用子索引。无键子项换序可能改变匹配。 |
| [`ErrorWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5641) · [`ErrorWidget.withDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5650) | 每次构造生成新的 `UniqueKey`。 |
| [`SelectableRegionSelectionStatusScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3524) | 仅有私有构造器。计入具体类型，无公开构造器行。 |

## 匹配与更新

| 检查 | 判定边界 |
| --- | --- |
| [`Widget.canUpdate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L384) · [`updateChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4040) | 按候选的运行时类型及键用 `==` 比较。两个空键可以匹配。快速路径上相等的组件配置可只换槽位而不调用 `update`。匹配的新配置可更新元素。失败则停用旧子项。 |
| [`Key`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L44) · [`ValueKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L145) · [`ObjectKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L90) | 字符串键工厂选择 `ValueKey<String>`。值键比较运行时类型和值相等性，对象键比较运行时类型和对象同一性。[`UniqueKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L72) 仅与自身匹配。显示文本不能还原这些关系。 |
| [`updateChildren`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4206) · [`findIndexByKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L532) | 区分可匹配的首尾及中段带键旧子项。不能预设无键状态跟随数据记录。懒加载时保留从键到新索引的查询及其缺失结果。 |
| [`GlobalKey`](https://api.flutter.dev/flutter/widgets/GlobalKey-class.html) · [`_retakeInactiveElement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4499) · [`finalizeTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3357) | 带唯一全局键的兼容子树可以在同一帧内换父级。记录停用、重新激活和依赖变化。仍未激活的元素在收尾时卸载。新建键或延至下一帧会丧失这次复用机会。 |

## 状态寿命与监听

| 触发 | 顺序与证据 |
| --- | --- |
| [`StatefulElement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5921) · [`_firstBuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5966) | 创建并绑定状态，依次为一次 `initState`、`didChangeDependencies`、构建。继承依赖在后续阶段注册。同一声明不同挂载可有不同初始值。 |
| [`update`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6004) · [`performRebuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5996) | 先保存新配置，再将旧配置传给 `didUpdateWidget`。强制重建，等待中的依赖通知可在构建前介入。分开记录初始化所读值与当前字段。 |
| [`setState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1162) · [`mounted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L975) | 先同步修改再标记待构建。返回异步结果违反回调约定。分开记录计划与实际构建帧。[卸载](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6046) 时释放状态并断开元素连接。取消过期回调及订阅。系统终止时不保证调用 `dispose`。 |
| [`dependOnInheritedWidgetOfExactType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5099) · [`getInheritedWidgetOfExactType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5110) | 前者建立对最近匹配提供者的依赖，后者只读一次。提供者变化需满足[通知规则](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6421)。保留分项过滤、查询缺失及重新激活后的依赖变化。 |
| [`InheritedNotifier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_notifier.dart#L93) · [`ValueListenableBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/value_listenable_builder.dart#L113) | 区分通知对象与当前值。前者可合并重建前的多次通知。后者初次读取，来源变化时解除旧订阅、读取新值并订阅，释放时解除。分别比较监听数量与实际构建次数。 |
| [`ValueNotifier`](https://pub.dev/documentation/listen/1.0.1/listen/ValueNotifier-class.html) · [`foundation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/foundation.dart#L14) | 赋值时以 `==` 比较前后值。原地修改普通列表再赋同一列表可能不通知。用新列表及自定义相等性对照。[工作区锁文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L673) 与[官方归档](https://pub.dev/api/packages/listen/versions/1.0.1) 的 `listen` 1.0.1 和摘要 `47501a08016a43fcad79252439d723f50f14f88fa7bfd8a177e0a417e5c9e1f2` 一致。 |
| [`FutureBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L603) · [`StreamBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L431) | 同一个异步结果保留订阅。替换会使旧回调身份失效，同步完成可跳过等待。[流替换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L111) 时取消订阅并重连。区分等待中保留的数据、活动数据、错误与完成。构建调用可能只采样部分变化。 |

## 控制器交接与重置

| 所属 | 边界 |
| --- | --- |
| [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1275) · [`didUpdateWidget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1302) | 未传入控制器时创建可恢复的本地控制器。外部转本地时沿用旧编辑值，反向时注销并释放本地对象。焦点来源变化时单独迁移监听器。[释放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1366) 时处理所持对象。 |
| [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3485) · [`TextFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L394) | 同步观测外层表单和内层编辑监听器。替换外部控制器即使没有用户输入也可能改变显示文本。分别记录文本、选择、组合范围、焦点及表单值。外部控制器由提供方管理。 |
| [`TextFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L194) · [`initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L381) · [`reset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L432) | 同时提供控制器与非空初始文本违反断言。状态只缓存一次初始文本。重置先写入该文本，再调用读取当前组件初始值的 [`FormFieldState.reset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L687)。保留键更新配置后比较两个值及回调。不一致是否持续需要观测。 |
| [`AutomaticKeepAliveClientMixin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/automatic_keep_alive.dart#L425) · [`PageStorageBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_storage.dart#L104) | 保留懒加载子项取决于 `wantKeepAlive`、变化时更新请求、混入构建约定及可处理请求的祖先。移除后重建的子项可通过显式标识或非空祖先键链读取现有桶中的数据。两者均不能证明进程终止后还能保留状态。 |

dui 应分别保留声明输入与出处、观测值、所属寿命、原因、依赖、事件顺序及帧。无法解析的相等性、控制器共享或不可见的祖先决策保持未知。画面一致无法证明监听解除、释放、焦点转移或数据恢复。参见[转换限制](flutter-conversion.md) 和[独立宿主检查](flutter-host-scenarios.md)。
