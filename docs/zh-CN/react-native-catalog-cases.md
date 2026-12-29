[English](../en/react-native-catalog-cases.md) | 简体中文 | [한국어](../ko/react-native-catalog-cases.md)

# 比较 React Native 界面前的路径检查

[UI 地图](react-native-ui.md) · [示例目录](react-native-catalog.md) · [路径检查](react-native-catalog-cases.md) · [视觉检查](react-native-visual-tests.md)

[检查指定目标](../evidence/react-native/0.89.1/catalog/routes.tsv)按每个源请求及适用系统各列一行。`resolution` 只说明固定的 JS 选择规则。未打开链接。按案例保留启动方式、模块键、示例名、搜索、列表位置、父边界、焦点和返回目标。状态变化后复核。

<a id="rn86"></a>

## RN86 · 正确配对模块

- 从未选模块的[组件页签](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/testerStateUtils.js#L27)开始。固定[目录和最近使用项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/testerStateUtils.js#L51)。[索引](../evidence/react-native/0.89.1/catalog/modules.tsv)中 `67` 对键与文件相同。[iOS 的文本与输入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L128)和 [Android 对应项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L129)同键不同文件。[布局事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L54)会出现在[不同分组](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L264)。搜索或最近使用项重复出现不增加模块数。
- [`SectionListIndex`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L109) 和 [`SectionListExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L109) 指向同一模块。[简名](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/sectionlist-viewability.yml#L5)可经[后缀扩展](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L202)分别解析。保留输入与所选键。用另一平台完整键重试。无候选时保留未解。另一对共享文件的是 [`AnExApp`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L199) 与 [Android 键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L194)。

<a id="rn87"></a>

## RN87 · 无直接 URL 的项目

[允许的语法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L188)接受每段中的 ASCII 英文字母、数字、下划线和连字符。模块候选必须唯一，指定示例时还需[唯一精确匹配](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L226)。比较缺段、多段、大小写变化、空格和百分号编码。[带空格的示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/CombineExample.js#L20)仍可经卡片选择。标题搜索是另一条路径。

UI 模块内有 `554` 项无名称，`20` 项名称不合语法。Android 的[文本输入键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L139)及上述动画键也含空格。检查手动选择，不从显示标题推导 URL。绕过、缺少或歧义路径的项目为 `unverified`。

<a id="rn88"></a>

## RN88 · 隐藏行与平台限制

[普通列表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L66)搜索前移除隐藏示例，渲染时检查平台。[直接选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L276)在整个数组中按名称查找。[单项父视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L82)绕过这些列表测试。还需检查所选渲染函数会否拒绝显示或需要缺失的原生服务。名称匹配无法保证系统可显示。

- 全部 `22` 个隐藏位置有名称。对比[隐藏分节案例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/SectionList/SectionList-onViewableItemsChanged-horizontal-waitForInteraction.js#L19)和[功能检查请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/sectionlist-viewability.yml#L25)。展开平台后功能链接指向 `11` 个隐藏位置。记录交互前后的可见行、滚动偏移、焦点与回调时刻。
- 另一平台的 `46` 个位置中 `16` 个名称符合要求。[图像示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1970)标为 iOS。[视觉流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/image.yml#L17)也仅在那里请求。Android 名称符合语法不能提供 Android 截图。

<a id="rn89"></a>

## RN89 · 模块存在但示例有条件

- 在 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L371) 和 [Android 列表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L399)枚举前记录观察器 API 与性能条目查询可用性。UI 子集有 `32` 个条件位置。[变更观察示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/MutationObserver/MutationObserverIndex.js#L25)除外层模块检查外，第二项要求交叉观察器已定义。缺失时重新判定单项或多项呈现。
- 每次改变一个[动画后端标记](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AnimationBackendIndex.js#L19)。比较每系统可能的 `4` 个示例与空数组。区分已注册模块及其说明与具体动画支持。性能示例只涉及可见控件，不评判性能。

<a id="rn90"></a>

## RN90 · 返回上一界面

1. 通过[卡片](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L106)打开独立示例。返回时应保留当前模块。改用[直接链接](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L131)时，[返回](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L113)清除模块并选中组件页签。同时比较焦点恢复、最近项与保留的列表位置。
2. 区分[初始与运行中 URL 投递](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L261)。[视觉检查辅助流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3)请求重启应用并两次打开相同链接。比较挂载次数、状态重置或保留、重复回调及[屏幕高度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L301)。文件中两次请求无法确定实际两次投递或两个独立样本。
