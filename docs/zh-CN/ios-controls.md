[English](../en/ios-controls.md) | 简体中文 | [한국어](../ko/ios-controls.md)

# iOS 控件与外观缺口

[iOS UI](ios-ui.md) · [样式输入](ios-inputs.md) · [宿主边界](ios-host.md) · [122 个控件试验](ios-control-inputs.md)

**即使没有样式写入，开关也可能改变。** [`SwiftUI.Toggle` 与 `UIKit.UISwitch`](../evidence/ios/catalog/controls.tsv)关联到共享的 `switch` 类型。[参数表](../evidence/ios/catalog/arguments.tsv)中 `isOn` 提供 `checked`，值为假的 `isEnabled` 提供 `disabled`，`isHighlighted` 提供 `pressed`。SwiftUI 的 `toggleStyle` 为 `button` 时类型变成 `toggle-button`。分别记录样式选择、有效状态、事件及可见变化。

Apple 记录了 [`UISwitch.isOn`](https://developer.apple.com/documentation/uikit/uiswitch/ison) 和 [`UIControl.isEnabled`](https://developer.apple.com/documentation/uikit/uicontrol/isenabled)。此处均无同名样式键。首次操作比较用户点击与直接赋值。独立于滑块位置检查回调次数。

## 每个声明绑定只计一次

| 绑定 | 名称 | 不同初始类型 | 检查 |
| --- | --- | --- | --- |
| SwiftUI | 54 | 38 | 5 项通过 `like` 继承 `SwiftUI.Button`。保留局部参数和所属对象。[`SwiftUI.Sheet`](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/input/content.v1.json#L911) 是由 `sheet` 生成的表内名称。 |
| UIKit | 68 | 55 | 多个控制器可使用同一类型。分别比较各控制器的操作与选中内容。 |
| 并集 | 122 | 67 | 共享 26 种类型。[短名称](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/names.rs#L63-L109)、样式、状态和变体不增加声明数。 |

72 条原始参数规则包含 24 个共享键（`*`）和 48 个类条目。[读取逻辑](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/bindings.rs#L122-L189)先确定类型，再应用普通值和覆盖值。类规则优先于共享规则。`SwiftUI.Slider.label` 等显式 null 规则在此消耗参数而不写入。分别测试省略、未知和显式值，包括无障碍输出。

<a id="panels"></a>

## 哪些面板已有测量值？

[原清单](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/docs/en/platform-inventory.md#L1425-L1436)把 12 种归在一起。[重新核对](../evidence/ios/catalog/panels.tsv)发现 7 种已在 [`uikit`](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/controls/uikit.v1.json) 中，对应 [iPhone 17 模拟器、iOS 26.5、英语](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/controls/measured/ios-panels.v1.json)下的 15 个用例键。其 22 个 `open` 条目记录外观表达限制。其余 5 种仍缺初始规则。

| 初始外观规则 | 绑定 | 独立核验 |
| --- | --- | --- |
| `uikit` | 113 | 对 `color-picker`、`font-picker`、`dictionary-panel` 分别控制保存颜色、已安装字体和词典。对 `file-picker`、`share-sheet`、`document-launch-screen` 控制文件及应用列表。单独比较 `text-format-panel` 的材质和阴影。 |
| `cupertino` | 3 | 继承的 `menu-button`、`swipe-actions`、`text-magnifier` 需要 iOS 参照。共享表无法证明 SDK 行为一致。 |
| 缺失 | 6 | `image-placeholder` 需要实际加载阶段。`photo-picker` 和 `video-editor` 使用安全媒体样例。比较 `print-dialog` 的两个控制器和取消操作。记录 `tooltip` 的指针停留与离开。保留[宿主限制](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/rules/input/content.v1.json#L1406-L1414)。 |

## 两条规则指向同一输入时

[内容分区](../evidence/ios/catalog/owners.tsv)的 287 个类型条目包含 238 个不同名称，其中 92 个也用作控件绑定。判断控件缺失前检查原所属对象、类参数和子项。

按优先级读取 [834 条输入模式](../evidence/ios/catalog/content.tsv)。按[文件名顺序](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/adapters/native-map/content.mts#L6-L14)把每个文件的[规则加在前面](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/crates/dui-native-map/src/content/mod.rs#L99-L117)。所得列表中[首次匹配](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/scripts/platforms/content-verdicts.mjs#L130-L205)决定该次查询。最终判定还可能依赖绑定、证明或动效数据。共有 825 个不同字符串，重复 9 对，其中 7 对标签不同。逐项复核。

例如 `SwiftUI.View.presentationSizing(_:)` 命中模式 114 和 220。前者标记 `not-visual`，后者标记 `needs-control`。改变大小后比较呈现边界、安全区域、滚动范围与无障碍关闭。`SwiftUI.CustomPresentationDetent.height(in:)` 命中 120 和 219。在给定最大高度下记录回调结果，再比较位置。

重现[重叠](../evidence/ios/catalog/overlap.tsv)时只移除键的 `iOS/`。完整匹配剩余字符串，令 `*` 匹配任意文本。1,566 个键至少匹配一次，432 个匹配多次。这些数字帮助定位竞争输入。应用支持仍未验证。
