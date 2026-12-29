[English](../en/react-native-ios-reuse.md) | 简体中文 | [한국어](../ko/react-native-ios-reuse.md)

# iOS Fabric 复用与延迟变化

[UI 地图](react-native-ui.md) · [iOS 更新](react-native-ios-writes.md) · [复用](react-native-ios-reuse.md) · [案例](react-native-ios-cases.md)

对每个[类](../evidence/react-native/0.89.1/ios/views.tsv)对比全新挂载、原位更新、移除再挂接及另一项复用同一原生对象。联合核对表面、对象、组件句柄、标签历史与提交。属性不变，改变宽度、内容大小类别和颜色外观后重复。另做一次干净运行作为对照。

没有类重写时，[工厂复用条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L125)默认为真。[注册表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm#L53)分配标签并在[归还时清零](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm#L67)。按句柄从池中[取最后一个对象](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm#L93)。[入池前](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm#L110)，数量严格大于 [`1024`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm#L22) 或描述符不允许复用时执行失效处理。恰好 `1024` 时，仅从数量判断仍允许再放一个。候选须已分离并接收 `prepareForRecycle`。[内存警告](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewRegistry.mm#L122)清空池。以上为源码边界，没有测量对象数量。

## 下一项要比较的值

[14 个重置声明](../evidence/react-native/0.89.1/ios/methods.tsv)包含 `UIView` 分类。十三个注册类有自己的方法。还需跟踪父类调用。下表列出主要状态变化和独立检查。

| 类 | 复用前变化 | 比较 |
| --- | --- | --- |
| [视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L856) | 从保存属性恢复动画变换和不透明度。移除效果图层、发射器、响应及裁剪状态，清空布局度量。 | 同一百分比变换下调整尺寸。检查残留圆角、事件和首帧跳动。 |
| [根](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Root/RCTRootComponentView.mm#L33) | 重置内容出现标志。 | 区分首个子项挂接和首个完整帧。 |
| [文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L211) | 清除绘制状态和无障碍提供者。可选文本继承此行为。 | 同一字符配不同链接、区段边界或附件。 |
| [输入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L404)与[辅助视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/InputAccessory/RCTInputAccessoryComponentView.mm#L145) | 取消待处理编辑，清除文本、计数、辅助视图及焦点。辅助视图也丢弃状态和输入引用。 | 尝试旧命令，重连不同 ID 的辅助视图。检查选区和原生焦点。 |
| [图片](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L135) | 退订状态观察者并清空图片。 | 将响应标识与上一项已投递的工作对比。 |
| [滚动视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L731) | 缩放回到 `1`。偏移和基础边衬取保存属性。移除旧内容、锚点和虚拟容器引用。 | 考虑负边衬，对比属性偏移、[恢复状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L510)和最终偏移。 |
| [内容](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollContentViewComponentView.mm#L96)与[安全区](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/SafeAreaView/RCTSafeAreaViewComponentView.mm#L89) | 两者重置状态。内容还清除保存的状态数据、安全填充和边衬调整。 | 再次挂载前旋转。分别检查填充和偏移。 |
| [刷新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L82)和[开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L59) | 刷新有新控件和复用标记。开关清除初值标记。 | 重新应用相同值。观察初始动画与变化事件。 |
| [模态框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L284) | 移除状态、控制器与呈现标志。 | 核对场景、呈现方、关闭完成和第一响应者。 |
| [虚拟视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L119) | 离开父容器，取消隐藏，清除布局标记、模式和目标矩形。 | 上次模式事件与下一次初始可见性分开保留。 |

活动指示器、调试覆盖层、未实现视图及可选段落在此集合没有本地重置。查看继承方法。对屏幕上的[指示器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ActivityIndicator/RCTActivityIndicatorViewComponentView.mm#L65)保持颜色与尺寸，暂停后重启动画。所有行均未证明设备上的清理结果。
