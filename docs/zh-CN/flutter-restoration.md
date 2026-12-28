[English](../en/flutter-restoration.md) | 简体中文 | [한국어](../ko/flutter-restoration.md)

# Flutter 状态恢复与保留边界

[声明索引](flutter-restoration-index.md) · [元素身份](flutter-identity.md) · [路由](flutter-navigation.md) · [生命周期](flutter-lifecycle.md) · [场景](flutter-lifecycle-scenarios.md)

以[声明核查](flutter-declarations.md) 的 Flutter 3.50.4 为准。区分维持已挂载子项、读取仍在内存的桶、以序列化数据恢复新树以及加载应用持久化数据。最后一项需要应用自身证据。把恢复值当作具有来源、时间与作用域的独立初始条件。

## 从作用域到存储值

| 检查点 | 源码规则与失败边界 |
| --- | --- |
| [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1813) · [`RootRestorationScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L313) | 应用作用域 ID 传入根包装器。有 ID 且没有祖先桶及有效根时，标准路径延后首帧等待根。也可由已有祖先充当父级。[管理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L210) 禁用时可能提供空根。分别记录请求、完成、启用状态和首帧。 |
| [`RestorationScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L154) · [`UnmanagedRestorationScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L194) | 托管作用域在父级与 ID 均存在时申请子桶。非托管作用域暴露所属对象传入的桶。ID 为空或无父级时此混入没有桶。使用完整祖先 ID 链及属性 ID。同级桶 ID 在父级内唯一，属性 ID 在所属对象内唯一。 |
| [`restorePending`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L884) · [`_doRestore`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L923) | 初次解析依赖时即使没有数据也会在首次构建前走恢复流程。替换中的父桶可触发再次恢复，每次都要重新注册属性。一般 ID 或父级变化时同一个桶可能被[重命名或接管](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L979)。只凭 ID 变化无法证明读取了历史值。 |
| [`registerForRestoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L772) · [`_updateProperty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L1007) | 转换前检查是否存在。有值时调用 `fromPrimitives`，包括允许的已存空值，缺失时调用 `createDefaultValue`。随后均调用 `initWithValue`。启用属性发通知会更新条目，禁用属性则移除。把类型不符与无效数据同缺失分开记录。 |
| [`RestorationManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L352) · [`flushData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L421) | 变化会安排序列化，完成时向引擎发送编码后的根。已有计划帧时可能推迟刷新。使用紧凑的[编解码器兼容](https://api.flutter.dev/flutter/services/RestorationManager-class.html) 值。分别观测修改、序列化、引擎接收及后续恢复。 |

## 属性保留的值

| 属性 | 存储形式与边界 |
| --- | --- |
| [`RestorableValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L137) | 数字、整数、浮点、字符串及布尔包装器保存原值。`N` 形式允许空值。分别核对编解码类型与默认值。自定义属性需检查转换、相等性及通知钩子。 |
| [`RestorableDateTime`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L348) · [`RestorableDateTimeN`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L376) | 保存纪元毫秒。标准解码器构造本地时间。缺少毫秒以下精度和原 UTC 标记。更改时区后比较时刻及本地日历结果。 |
| [`RestorableTimeOfDay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time.dart#L194) · [`RestorableCupertinoTabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_scaffold.dart#L535) | 时间按 `[minute, hour]` 顺序存储，标签控制器使用整数索引。保存分钟和小时不同的时间，在会话间重排标签数据以检测按位置复用。 |
| [`RestorableEnum`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L669) · [`RestorableEnumN`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L577) | 按给定值的名称查找。重排和更名的影响不同。分别在断言开启和关闭时测试未知字符串，区分断言与回退到默认值。 |
| [`RestorableListenable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L413) · [`RestorableChangeNotifier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L441) | 前者在替换时迁移监听器。后者还负责释放包装的通知对象。混入在[释放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L1025) 时移除监听。分别跟踪每个自有属性的释放。 |
| [`RestorableTextEditingController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L495) · [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5985) | 此控制器仅序列化文本。选择及组合范围需要单独证据。`EditableText` 将 ID 传给滚动区域。外层字段自有的控制器可单独注册。传入的控制器需核对提供方。 |

## 状态使用方

| 组件 | 对照项 |
| --- | --- |
| [`FormFieldState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L778) · [`DropdownMenuFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_form_field.dart#L249) | 基础注册覆盖错误文本及交互历史。下拉菜单表单可将本地控制器文本映射到第一个同名标签并应用非空结果。测试重复、缺失及本地化标签。此 SDK 的 `DropdownButtonFormField` 状态继承了混入，但构造器未暴露该 ID。 |
| [`Scaffold`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L2200) · [`CupertinoTabScaffold`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_scaffold.dart#L242) | 前者注册两侧抽屉打开标志。后者在有内部标签控制器时注册。比较帧前记录实际子树是否存在、选中索引及活动控制器所属。 |
| [`DatePickerDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L489) · [`DateRangePickerDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L1523) · [`TimePickerDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker.dart#L2434) | 检查选中值或两个端点、输入方式与校验。时间选择器也注册方向。对话框恢复取决于能否经过可恢复路由重新进入。输入 ID 本身不能提供返回路径。 |

## 滚动存储与路由历史

| 通道 | 判定 |
| --- | --- |
| [`ScrollPosition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L1054) · [`ScrollableState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L640) | 滚动结束时调用恢复用的 `saveOffset`。[页面存储](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L514) 由独立的 `keepScrollOffset` 控制。仅关闭该标志仍可能注册 `offset`。初次恢复可校正像素，后续恢复可跳转。应用视口及内容约束后再次比较偏移。 |
| [`PageView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L435) · [`TwoDimensionalScrollable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L2102) | 两个通道都按页值保存页面位置。保留视口比例、起始值及后续像素转换。双轴组件在作用域中为垂直、水平子项使用不同 ID。保留两个位置。 |
| [`Router`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L627) · [`RouteInformation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1619) | 存储的 URI 文本和状态可进入解析器及 `setRestoredRoutePath`。缺少恢复信息时可经提供者及 `setInitialRoutePath`。将解析完成与结果页面同导航历史分开追踪。 |
| [`NavigatorState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L3856) · [历史](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L6155) | 作用域有效时页面按 ID 开启新的可恢复区段。无页面条目需要先行链可恢复且自身有恢复元数据。普通压栈会中断链，直至下个可恢复页面。仅打开同名路由不能证明恢复。 |
| [`RestorableRouteBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L77) · [`RestorableRouteFuture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L6406) | 构建器形式需核对带 `vm:entry-point` 的静态入口和可序列化参数。异步包装器保存路由作用域 ID，可重新连接恢复后的路由并在弹出时报告完成。验证完成一次及释放后的行为。 |

## 独立证据

| 层级 | 验证与限制 |
| --- | --- |
| [`WidgetTester.restartAndRestore`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L755) | 在允许的测试宿主上先确认根访问。捕获恢复数据，修改独立内存对照值，比较重建树、干净启动及[显式替换数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L794)。辅助方法在同一进程更换根、推进帧、恢复数据并重新挂接先前的根配置。全局值、隔离区、插件和系统终止另行验证。 |
| [Android](https://docs.flutter.dev/platform-integration/android/restore-state-android) · [`FlutterActivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivity.java#L1498) | 显式意图设置优先。没有覆盖时，默认活动在有缓存引擎 ID 时关闭恢复，否则开启。跟踪状态的[保存](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L696) 与[传入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L432)。对照活动重建及已确认的进程重建。Android [Binder 缓冲区](https://developer.android.com/reference/android/os/TransactionTooLargeException) 的 1 MB 由各事务共享。保持数据精简。 |
| [iOS](https://docs.flutter.dev/platform-integration/ios/restore-state-ios) · [`FlutterViewController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L287) | 核对控制器恢复标识及引擎配置。追踪[编码与解码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L2238)。单独真机验证按照[官方步骤](https://api.flutter.dev/flutter/services/RestorationManager-class.html) 先让应用进入后台，再由 Xcode 停止并在手机上重开。记录进程及场景身份。 |

上述检查为建议，本次未运行。dui 仅将有依据且模型可表达的可见结果关联到所选状态。未知数据保持未知。独立对照使用合成值，报告排除敏感数据。捕获前像素一致性为 `unverified`。设备验证仍需单独选择。
