[English](../en/react-native-catalog.md) | 简体中文 | [한국어](../ko/react-native-catalog.md)

# React Native 在 iOS 和 Android 上的示例界面

[UI 地图](react-native-ui.md) · [示例目录](react-native-catalog.md) · [路径检查](react-native-catalog-cases.md) · [视觉检查](react-native-visual-tests.md)

从 [`SwitchExample/basic`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L3) 开始。在[模块索引](../evidence/react-native/0.89.1/catalog/modules.tsv)按系统查 `SwitchExample`，从[示例索引](../evidence/react-native/0.89.1/catalog/examples.tsv)选 `basic`。打开声明、渲染位置与检查链接。同一项可以出现在模块列表中，也可以单独选中。两种状态的祖先视图、周边控件和返回行为不同。

[固定版本](react-native-host.md)的 [RNTester 项目](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L3)为 [#2241](https://github.com/de-novo/dui/issues/2241) 提供实际应用案例。清单依据源码。未构建或启动应用。可达性与像素比较均为 `unverified`。[#2247](https://github.com/de-novo/dui/issues/2247) 的两项未来演示独立处理。

<a id="totals"></a>

## 计数单位

| 源码单位 | iOS | Android | 含义 |
| --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L15) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L17) 注册 | 85 | 81 | 组件、API、试验页，含条件项。 |
| 保留 UI 模块 | 70 | 68 | 组件分别 `32`、`29` 项，API 分别 `38`、`39` 项。 |
| 全部示例位置 | 658 | 628 | 包含所有条件分支，按系统、注册项及源码位置各计一次。 |
| UI 示例位置 | 617 | 589 | 含平台筛选可能隐藏的声明。 |
| 列表内示例 | 514 | 486 | [行内呈现](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L57)。 |
| 独立卡片 | 49 | 48 | [点击选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L45)。 |
| 唯一示例 | 20 | 21 | [单项路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L79)。 |
| 列表中隐藏 | 11 | 11 | [显式隐藏](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L69)。 |
| 另一平台 | 23 | 23 | [列表渲染时跳过](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L39)。 |
| 可命名路径 | 307 | 325 | 独立维度，包括隐藏和另一平台的示例。 |
| 视觉流程目标 | 37 | 36 | [截图请求](react-native-visual-tests.md)可重复使用同一目标。 |

五种模块显示行划分 `1206` 个 UI 位置，涉及 `707` 个不同声明行引用与 `684` 个渲染行引用。这是位置计数，不能代表独立界面数。[根绑定计数](react-native-environment.md#examples)还包括辅助文件，单独统计。

<a id="method"></a>

## 复核范围

1. 沿两个列表与[空的内部补充项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterListFbInternal.js#L13)检查相对路径、平台后缀、具名及默认导出、本地数组、展开、固定映射与平台追加。保留注册条件和各[示例标记](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/types/RNTesterTypes.js#L11)。`tester/` 对应版本 `83347d9dad0e9049beaa0ed77826832534af0bc2` 的 `packages/rn-tester/`。未执行示例代码。
2. 主题影响可见控件、布局、绘制、无障碍、输入、系统界面或影响显示的环境时保留。包括用于可见失败检查的[无效样式值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/InvalidProps/InvalidPropsExample.js#L26)。其他主题仅保留索引、路径和计数。`diagnostic`、`system-api` 与 `sandbox` 覆盖 `28` 个注册项和 `80` 个位置。附带按钮不会使网络、定时器或开发工具示例成为视觉要求。
3. 本版本按 `os`、`key`、`ordinal` 连接。跨版本重新检查名称和来源。`formation` 说明加入数组的方式，`selectedWrapper` 是单独选中时的父项。`inModule` 假定未搜索。`directTests` 和 `captureIds` 只记录明确目标。短横线表示该维度无值。缩小范围时保留继承条件。
