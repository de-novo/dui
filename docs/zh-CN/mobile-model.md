[English](../en/mobile-model.md) | 简体中文 | [한국어](../ko/mobile-model.md)

# 移动 UI · 追踪模型属性

[首批屏幕](mobile-comparison.md) · [源码模型](source-model.md) · [按属性](../evidence/mobile/comparison/properties.tsv) · [按来源](../evidence/mobile/comparison/scopes.tsv)

**从画面差异入手，识别值的所有者。** 值可能属于控件部件、子项、祖先、覆盖层或系统表面。先将生效输入对应到实际实例，再检查共用属性。交互状态、无障碍语义及动作单独判定。本次审查未改动模型或判定。

## 映射的含义

在 `0540e6d5d7933bbe43bdd7ec27831f2c2687265d`，6 个框架组指向 353 个不同属性名。6 组都有的仅 45 个，仅在一组出现的有 122 个。QuartzCore 另增 19 个，并集为 372 个。即使只有一个工具包提供也应按画面含义保留概念。这些数量不能用于排名或估计支持率。

| 输入范围 | 键 | 有映射 | 其余键 | 映射对 | 属性 | 6 个框架中仅此处 |
| --- | --- | --- | --- | --- | --- | --- |
| [`Flutter`](../evidence/flutter/3.50.4/registry/receivers.tsv) | 3,740 | 2,568 | 1,172 | 8,474 | 200 | 38 |
| [`React Native`](../evidence/react-native/0.89.1/style/links.tsv) | 163 | 163 | 0 | 278 | 96 | 3 |
| [`SwiftUI`](../evidence/ios/catalog/paths.tsv) | 901 | 328 | 573 | 730 | 145 | 11 |
| [`UIKit`](../evidence/ios/catalog/paths.tsv) | 1,468 | 549 | 919 | 1,105 | 176 | 23 |
| [`Compose`](../evidence/android/model/compose/paths.tsv) | 1,481 | 873 | 608 | 1,984 | 190 | 28 |
| [`Views/XML`](../evidence/android/model/views/paths.tsv) | 661 | 428 | 233 | 1,385 | 163 | 19 |
| [`QuartzCore`](../evidence/ios/catalog/paths.tsv) | 161 | 88 | 73 | 137 | 88 | — |

按完整输入路径与属性名对每对映射计一次。区分别名，保留平台前缀。合并 `SwiftUI` 与 `SwiftUICore`。单列 `QuartzCore`，避免把图层同时归给两个 UI 框架。末列比较排除该层。缺少映射可能对应复合输入、样式以外的事实、空写入、未解析路径或单独规则。

React Native 统计已注册样式路径。[SDK 对照](react-native-styles.md)找到 154 个共同拼写、3 个仅 SDK 与 9 个仅注册表的拼写，故其余键为 0 仍有待验证项。[Flutter 接收者列表](flutter-registry.md)统计选定成员。[iOS](ios-inputs.md) 和 [Android](android-inputs.md) 的一个输入可提供多个属性。保留这些不同的起始集合。

## 双向读取一行

1. 在属性表查找 `fontSize`。按 `matrixPointer` 到 [`rules/support-matrix.v1.json`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/rules/support-matrix.v1.json) 的 `modelProperties` 索引 41，查看各平台的 `sourceInputs`。候选路径为 Flutter 182、React Native 1、SwiftUI 3、UIKit 18、Compose 3、Views 3、QuartzCore 1。对照同帧的未缩放输入、环境、实际字体、生效大小、文字段、换行、基线与裁剪。

2. 用 [Flutter 映射](../evidence/flutter/3.50.4/registry/destinations.tsv)、合并别名前的 RN `path` 与各原生 `properties` 列表反查。与矩阵选出的 5 个来源比较双向差集。8,575 个输入键中 4,997 个有映射。该版本全部 14,093 对一致。无属性的键留在原表。`affectsGeometry` 和 `inherited` 描述模型特性，特定用法是否改变帧需另行验证。

<a id="switch"></a>

## 开关外观一致仍可能失败

区分请求、所有者接受的值、可见部件和可访问的下一操作。记录点击前状态、初次反馈、回调次数、接受值、稳定画面、朗读值与第二次尝试。值修正后滑块可能回到初始位置。

| 来源 | 对照内容 | 避免的误判 |
| --- | --- | --- |
| [Flutter](https://api.flutter.dev/flutter/material/Switch-class.html) | 检查 `value`、`onChanged` 可用性与当前状态下生效的滑块和轨道色。 | 提出新值但所有者不接受。仅回调不能证明下一帧。 |
| [React Native](react-native-switch.md#platform) | `controlThumbColor` 的 RN 样式映射为 0。将 [`thumbColor` 和 `trackColor`](https://reactnative.dev/docs/switch)追踪到[宿主字段](../evidence/react-native/0.89.1/inputs/declarations.tsv)。 | `RN106` 拒绝写入。区分 iOS 动画、Android 输入限制与 JS 提交。 |
| [SwiftUI](ios-swiftui.md#is03) | 先跟踪相同标识的绑定，再更换标识。`IS04` 对照祖先与子项启用状态。 | 检查生效状态及暴露的操作。`Toggle` 可能选择其他呈现方式。 |
| [UIKit](ios-uikit.md#iu02) | UIKit 的 2 条 `controlTrackColor` 路径分别用于进度视图和滑块。单独检查 [`UISwitch.onTintColor`](https://developer.apple.com/documentation/uikit/uiswitch/ontintcolor)。未找到完全匹配的样式键。 | 此前 [`thumbTintColor`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/.github/pr-evidence/uikit-switch-tint/README.md#L1-L5) 案例中模型保留蓝色，参考滑块仍为白色。在所选 SDK 上比较实际部件填充及状态。 |
| [Compose](https://developer.android.com/reference/kotlin/androidx/compose/material3/SwitchColors) | 检查 `SwitchColors` 的启用与勾选共 4 种组合。区分滑块、轨道和图标。 | 在 `AC02` 和 `AR02C` 点击开关外标签。仅后者的行请求变更。 |
| [Views/XML](https://developer.android.com/reference/android/widget/Switch) | [属性表](../evidence/android/sdk/attributes.tsv)把 `thumbTint` 与 `trackTint` 映射到不同属性。在该路径之外检查 `checked` 和 `contentDescription`。 | `AV01` 布局后复查滑块。色调或另一库中的同名属性不能证明状态和事件送达。 |

## 记录缺口的位置

区分值未解析、共用概念缺失、布局错误和绘制缺失。对于已确认生效而版本模型无法表达的样式，保留 `unmodeledStyle` 与来源。渲染器不可直接应用原始输入。缺少动作、焦点转移、无障碍状态或窗口所有者时分别取证。定位实际差异后再验证共用概念。

## 版本核对

[7 个基线](../evidence/mobile/comparison/matrix.tsv)的 `modelProperties` 等 6 个矩阵区段相同。差异仅限网页回放区段。[12 份原表](../evidence/mobile/comparison/ledgers.tsv)的 275 行指向 222 个不同文件。[11 个变化引用](../evidence/mobile/comparison/changes.tsv)涉及 7 个文件，含矩阵、文档与仅修改描述的 3 个规则文件。更新后复核来源。文件一致不能证明迁移后的读取器已执行。
