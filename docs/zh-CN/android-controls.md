[English](../en/android-controls.md) | 简体中文 | [한국어](../ko/android-controls.md)

# Android 控件绑定

[屏幕](android-ui.md) · [属性路径](android-inputs.md) · [各系列类型](../evidence/android/model/kinds.tsv) · [宿主限制](android-host.md) · [Material 与 AndroidX](android-libraries.md)

在 [`1c52849964d004075f88f1a973eb6bba32444f2a`](https://github.com/de-novo/dui/commit/1c52849964d004075f88f1a973eb6bba32444f2a)，同一可见类型可能对应多个绑定。保留实际源系列、原名、实例和主题。比较操作后及重新进入后的活动状态。以下试验均未验证。

## 解析实例

| 系列 | 绑定 | 类型 | 类参数 | 共享规则 | 按类型选择的外观规则 |
| --- | --- | --- | --- | --- | --- |
| `android` | 90 | 52 | 40 | 17 | `android-views` 52 · `android-material` 36 · `material3` 2 |
| `android-material2` | 30 | 27 | 24 | ↑ `android` | `android-material2` 30 |
| `compose` | 176 | 61 | 193 | 14 | `compose` 139 · `material3` 37 |

296 行登记共 76 种声明类型。Views 有 52 种，Compose 有 61 种，重合 37 种。末列按初始类型在该外观或继承外观中找到规则的登记行数统计。无法保证每一种尺寸、变体、槽、样式覆盖和状态都有匹配规则。核对[名称顺序](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/crates/dui-native-map/src/content/names.rs#L63-L109)及[绑定解析](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/crates/dui-native-map/src/content/bindings.rs#L92-L137)。

| 记录 | 表 | 保留内容 |
| --- | --- | --- |
| `controls.tsv` | [Views](../evidence/android/model/views/controls.tsv) · [Compose](../evidence/android/model/compose/controls.tsv) | 记录绑定系列、类型、声明的 `look`、首个 `recipe`、变体、覆盖及参数缺失规则。分别保留 `size` 和初始 `state`。短横线表示缺失。 |
| `arguments.tsv` | [Views](../evidence/android/model/views/arguments.tsv) · [Compose](../evidence/android/model/compose/arguments.tsv) | `*` 表示共享规则。区分显式 null、省略、默认、绑定及回调产生的输入。检查槽、数值、范围及条件类型变化。 |
| `dui.tsv` | [Views](../evidence/android/model/views/dui.tsv) · [Compose](../evidence/android/model/compose/dui.tsv) | 其余上下文见固定文件。外观规则可能继承其他外观。短名可能对应多个平台所有者。用项目的官方工具链确定类型。 |

[Material 对比](../evidence/android/model/views/material.tsv)为 30 个 Material 2 键逐一加上 `com.google.android.material.`。其中 29 个在基础表中匹配同类名称。`switchmaterial.SwitchMaterial` 没有对应拼写。核对实际控件和所选主题后再与 `materialswitch.MaterialSwitch` 比较。区分 `MaterialCardView` 和 `MaterialDivider` 的外观回退规则。

## 按可见后果进行首轮检查

| 判断 | Views / XML | Compose | 观测前待定 |
| --- | --- | --- | --- |
| 状态 | `checked` → `checked`、`enabled=false` → `disabled`。检查 `MaterialButton` 的选中状态覆盖。 | `state` 区分 `Off`、`On`、`Indeterminate`。`RadioButton.selected` 使用 `checked`。 | 比较初始、按下、取消、接受、禁用和恢复状态。分别统计实际回调和值变化。 |
| 样式和布局 | `visibility` 可写入 `visibility` 或 `display`。检查 `gone` → `visible` 后是否残留 `display:none`。水平样式可能将环形进度变为条形。 | 有 71 项 `outer-first` 登记。交换 `padding` 和 `background` 再重复 `padding`。检查偏移、绘制区域和点击目标。 | 属性并集会丢失修饰符顺序、父约束和重置效果。逐个边界追踪生效分支。 |
| 值与默认值 | `RangeSlider.values` 提供 `start` 和 `value`。将两个端点与 `valueFrom` 和 `valueTo` 比较。 | 区分 `RangeSlider.value` 和 `valueRange`。`LinearProgressIndicator` 缺少 `progress` 时可能选择 `indeterminate`。 | 核对 0 与省略、滑块重合、反向输入、步长及无障碍值。区分错误和限幅。 |
| 文本与操作 | 开关文字可作为 `content`。核对标签、提示和 `contentDescription`。 | `Switch.thumbContent` 有图标槽。`Checkbox.onCheckedChange=null` 有 `shown-only` 规则。检查外层可点击行。 | 比较可见和朗读标签、焦点顺序、可用操作、父级处理、点击后的值和重组。绘出的开关无法证明回调已运行。 |
