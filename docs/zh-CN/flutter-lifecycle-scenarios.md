[English](../en/flutter-lifecycle-scenarios.md) | 简体中文 | [한국어](../ko/flutter-lifecycle-scenarios.md)

# Flutter 身份、生命周期与恢复场景

以下为 [#2038](https://github.com/de-novo/dui/issues/2038) 与 [#2048](https://github.com/de-novo/dui/issues/2048) 的对照建议。执行及像素为 `unverified`。使用互不相同的合成初始值、编辑值、默认值与恢复值。在每个检查点记录出现 ID、源码、父槽位、观测到的键比较、所属、帧、作用域路径与应用寿命。分别用新状态及保留状态比较同一操作。保留历史证据不变。

## [元素身份](flutter-identity.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| U01 | `StatefulWidget` · `A → B → A` | 保持类型、键及位置。替换前先编辑。检查保留元素只初始化一次、每次更新前后值及结果帧。 <a id="case-u01"></a> |
| U02 | `Key('x')` · `ValueKey<String>('x')` · `ValueKey<Object>('x')` | 检查前两个键相等以及最后一个键的运行时类型差异。使用新 `UniqueKey` 对照重新挂载。 <a id="case-u02"></a> |
| U03 | `ObjectKey` · `ValueKey` | 使用值相等、比较稳定的不同对象。交换后比较同一性、相等性与保留编辑。 <a id="case-u03"></a> |
| U04 | `[A,B,C] → [C,A,B]` | 对照无键同级、稳定键及有无索引回调的懒构建。核对各行状态归属、焦点保留及释放。 <a id="case-u04"></a> |
| U05 | `GlobalKey` · `F → F` · `F → F+1` | 在不同主题的父级之间同帧移动子项，再跨帧收尾重复。比较停用、激活、释放、依赖及颜色。 <a id="case-u05"></a> |
| U06 | `GlobalKey` × 2 | 在两个分支同时使用同一个全局键。记录诊断阶段和断言模式。区分标识冲突与内容缺失。 <a id="case-u06"></a> |
| U07 | [`CupertinoDatePicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L782) · `time → date` | 对照同一键与新键，记录已有时间状态的模式断言及独立创建的日期状态。 <a id="case-u07"></a> |
| U08 | `AutomaticKeepAliveClientMixin` · `true → false` | 移出缓存范围再返回。更新保留请求后重复。分别比较挂载寿命、滚动值与存储的行数据。 <a id="case-u08"></a> |

## [更新与控制器](flutter-state-index.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| U09 | `InheritedWidget` · `dependOnInheritedWidgetOfExactType` · `getInheritedWidgetOfExactType` | 保留子项仅更改提供者一项。比较订阅者、仅读取的子项、通知过滤及无提供者对照。 <a id="case-u09"></a> |
| U10 | `ValueNotifier<List>` · `A → A → B` | 修改同一列表并重新赋值，再提供新的普通列表。逐帧比较赋值、通知及构建次数。 <a id="case-u10"></a> |
| U11 | `ValueListenableBuilder` · `A → B → dispose` | 替换及释放后分别通知两个来源。只有活动订阅能传递新值。独立核对遗留监听器。 <a id="case-u11"></a> |
| U12 | `FutureBuilder` · `A → B` | 最后完成原异步请求。检查过期完成被忽略，对照同步及延迟完成。记录实际可见的等待帧。 <a id="case-u12"></a> |
| U13 | `StreamBuilder` · `data → error → done` | 在事件等待时替换并重复。将取消及保留值与实际显示的快照分开核对。 <a id="case-u13"></a> |
| U14 | `TextField` · `external → local → external` | 从存在选择和组合文本的状态开始。验证编辑值复制、监听迁移、本地对象释放及独立焦点归属。 <a id="case-u14"></a> |
| U15 | `TextFormField` · `initialValue A → edit B → initialValue C → reset` | 保留键。分别在同步阶段及下一帧比较缓存初始文本、当前字段值、可见文本及回调。换新键重复。 <a id="case-u15"></a> |
| U16 | `setState` · `dispose` | 安排延迟更新，移除子树后完成操作。启用断言对照已取消工作与迟到更新。记录状态是否仍挂载。 <a id="case-u16"></a> |

## [恢复](flutter-restoration.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| U17 | `restorationScopeId` × `restorationId` × `enabled` | 组合有无作用域、子 ID 及平台恢复。核对根到达、子桶、注册及存储值。初次恢复回调可在无数据时发生。 <a id="case-u17"></a> |
| U18 | `RestorableStringN` · `absent → null → '' → 'A'` | 使用非空默认值区分无键、已存空值及空字符串。比较默认值创建、解码与值初始化。 <a id="case-u18"></a> |
| U19 | `bucket A/x` · `bucket B/x` | 先在不同父级用相同局部 ID，再在同一父级保持冲突至帧结束。记录所属及冲突诊断。 <a id="case-u19"></a> |
| U20 | `A/x → A/y → B/y` | 保留状态重命名并移动桶，随后以不同数据替换根。区分接管、新注册和再次恢复。 <a id="case-u20"></a> |
| U21 | `RestorableTextEditingController` · `A → B` | 设置非空选择及组合范围。另行记录提交文本。与外部管理控制器对照恢复文本及缺失范围。 <a id="case-u21"></a> |
| U22 | `DropdownMenuFormField` · `A/X, B/X → B/Y` | 选择后一个重复标签并保存重排。切换语言后重复。比较第一个同名标签、可空结果、表单值及显示文本。 <a id="case-u22"></a> |
| U23 | `RestorableDateTime` · `UTC → local` · `09:37` | 使用带有非零亚毫秒部分的时刻并改变时区。分别解码日内时间与纪元时间。核对顺序 `[37, 9]`。 <a id="case-u23"></a> |
| U24 | `RestorableEnum` · `index → name` | 对照枚举重排、删除名称及不兼容存储类型。分开核对断言模式与默认值。 <a id="case-u24"></a> |
| U25 | `keepScrollOffset` × `restorationId` × `PageStorageKey` | 滚动至特定位置并等待停止。先仅重建子项，再重建整树。比较页面存储读取、注册偏移及布局后的范围校正。 <a id="case-u25"></a> |
| U26 | `PageView` · `1.5` · `320 → 480` | 关闭吸附，保存小数页后改变视口宽度。比较页号、视口比例及重算的像素。双轴视图分别验证两个方向。 <a id="case-u26"></a> |
| U27 | `Page A → push B → restorablePush C → Page D` | 与全部可恢复的链对照。核对普通压栈导致的中断、新页面边界、解析输入及已注册路由异步结果的重连。 <a id="case-u27"></a> |
| U28 | `WidgetTester.restartAndRestore` · `restoreFrom` | 修改注册值与未注册进程全局值。对照数据重放、新根及真正的新进程。存活的全局值不能证明恢复。 <a id="case-u28"></a> |

## [生命周期与重载](flutter-lifecycle.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| U29 | `∅ → P` · `D → P` · `P → P` | 对照仅目标、展开路径及无绑定变化。分别采集原始消息、生成状态、监听回调和帧。对矩阵 30 行重复。 <a id="case-u29"></a> |
| U30 | `R → P → R` | 预期 `I → H → P` 与 `H → I → R`。返回时检查 `onRestart` 和 `onShow`。分开记录调度条件与显示帧。 <a id="case-u30"></a> |
| U31 | `AppLifecycleListener` · `attach → dispose` | 首次转换后接入，改变状态并释放，再次重复。检查没有初始重放或释放后回调。单独观测退出请求。 <a id="case-u31"></a> |
| U32 | `Android` · `focus true → false → true` | 维持活动恢复。关联窗口焦点、应用状态、编辑焦点、文本选择、键盘与路由。跨停止和恢复重复。 <a id="case-u32"></a> |
| U33 | `iOS` · `active → inactive → active` | 再加入真实后台转换。比较场景、可见控制器、生命周期通道与恢复数据。不能根据中断推断进程死亡。 <a id="case-u33"></a> |
| U34 | `Image` · `PaginatedDataTable` · `reassemble` | 在已有重载记录中区分重新解析图像提供者、更新缓存及重新挂载。分别确认已有编辑及行顺序。 <a id="case-u34"></a> |
| U35 | `initState` · `build` · `main` | 使用不同初始化标记对照调试重载、热重启及干净进程启动。记录重载拒绝和保留的全局值。只在已知帧比较模型证据。 <a id="case-u35"></a> |
| U36 | `Android` · `iOS` · `cold → edit → restore` | 单独授权的真机运行中核对引擎设置及系统数据传递。关闭恢复、缺少 ID、缺失最后回调和干净安装基线各自重复。无真机证据保持未验证。 <a id="case-u36"></a> |

每个检查点对照[宿主记录](flutter-observations.md)、[模型追踪](flutter-traces.md)、可见几何、语义和独立像素证据。明确记录未知归属和缺失帧。缺失可表达概念与缺少参照捕获的结论不同。上述场景不改变[默认路径](flutter-host.md)。
