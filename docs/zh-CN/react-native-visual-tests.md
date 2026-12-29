[English](../en/react-native-visual-tests.md) | 简体中文 | [한국어](../ko/react-native-visual-tests.md)

# React Native 视觉检查点与边界

[UI 地图](react-native-ui.md) · [示例目录](react-native-catalog.md) · [路径检查](react-native-catalog-cases.md) · [视觉检查](react-native-visual-tests.md)

[上游视觉流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/README.md#L7)使用 [Android 模拟器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/visual-capture-rntester.yml#L56)（Pixel `7`、API `35`）和 [iOS 模拟器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/visual-capture-rntester.yml#L101)（iPhone `17` Pro、iOS `26.2`）。它们在[默认路径](react-native-host.md)之外。这里未运行设备、工作流、流程命令或应用代码。表格描述请求的证据。执行、本版本图像、模型转换和两个查看器比较仍为 `unverified`。

<a id="requests"></a>

## 从流程到截图范围

| 查询 | 数量 | 含义 |
| --- | --- | --- |
| [视觉请求](../evidence/react-native/0.89.1/catalog/crops.tsv) | 52 | `12` 个流程文件，`37` 个不同具名目标。共享 `51` 项，iOS 专用 `1` 项，展开后共 `103` 个系统截图请求。 |
| [视觉选择器](../evidence/react-native/0.89.1/catalog/selectors.tsv) | 262 | 按平台列出等待、点击、可见断言和裁剪。共 `54` 个不同 ID 字符串。源码匹配仅是候选。 |
| [明确路径请求](../evidence/react-native/0.89.1/catalog/routes.tsv) | 123 | 视觉 `73` 行、功能 `50` 行。功能请求中 `6` 行只指定模块。保留每次请求的平台条件。 |
| [功能流程声明](../evidence/react-native/0.89.1/catalog/functional.tsv) | 49 | 共 `48` 个主文件。[一个文件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/flatlist-maintainvisible.yml#L89)有第二对 YAML 配置与命令。单独记录，是否执行未知。 |

按位置解析 YAML 文档。平台条件内的命令声明按源码计一次。保留标签。不展开 `3` 个功能辅助流程或[视觉辅助流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3)。命令合计排除条件包装层。直接链接不含手动搜索。检查区间始于最近启动或前次截图。`order` 表示区间动作，`allTaps` 从启动时累计，`waitOrAssert` 列出目标顺序。超时等待无法确定最后一帧的绘制时刻。

在所选模块、相对路径 JS 依赖与单项父视图中查找 `testID` 字面量。得到 `204` 个单字面量匹配、由 [`scrollable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L84) 选择互斥父视图的 `32` 行、按处理器缩小的 `10` 个滚动控件、`12` 个转发标签和 `4` 个纯文本检查。`firstSource` 指所选来源或转发起点。还需检查挂载树、激活分支、无障碍暴露、裁剪和唯一性。

<a id="rn91"></a>

## RN91 · 找出套件目录漏项

`10` 份套件摘要列出 `35` 个示例键，均有对应流程。[文本摘要](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/suites/text.md#L3)含 `6` 项，[宽度模式](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-width-mode.yml#L6)和[末行裁切](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-last-line-clipping.yml#L6)另增 `2` 项。两者等待内容，截图前无额外动画等待。比较行尾、基线、下伸笔画和最后可见像素。文本断言通过仍可能裁掉笔画。

<a id="rn92"></a>

## RN92 · 穿过包装组件追踪目标

[输入检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-input.yml#L44)通过 `5` 次点击请求 `6` 张样式图。[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/TextInput/TextInputSharedExamples.js#L685)从偏移 `0` 开始。追踪按钮的 `cycle-styles` 与经 `textTestID` 传入[内层文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterButton.js#L31)的 `cycle-styles-label`。截图从按钮下方开始，断言标签在截图外。再点第六次验证回绕，并在放大字体后检查实际字段、占位符、多行裁切与焦点。

<a id="rn93"></a>

## RN93 · 滚动及反转吸附标题

[检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/scroll-view.yml#L51)选择 `invertStickyHeaders`，操作末尾和起始按钮。[初值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1279)为 `false`。[反转按钮](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1297)是另一控件，未列入点击序列。保留这些基准截图，另提议反转后执行同样滚动。比较吸附边缘、可见标题边界、首个未遮挡行及实际偏移。

通过[纵向](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L238)、[横向](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L841)或[吸附标题](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1291)的所有者与引用区分重复按钮 ID。判定端点前检查方向、视口、内容尺寸和实际剩余距离。

<a id="rn94"></a>

## RN94 · 按住与释放后结果

- [触摸反馈](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/touchable.yml#L17)在第二次截图前请求点击、断言与等待。分别记录按下、释放和结果日志。检查[事件顺序](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Touchable/TouchableExample.js#L172)、高亮与取消。路径以 `pressed` 结尾无法证明按住时的帧。
- [开关检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L21)在两个控件都改变后才检查组合。增加首次点击后的检查点。分别比较[指示文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L20)、所有者值、滑块位置、轨道色和无障碍选中状态。[禁用控件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L40)需要尝试操作以检查拒绝。截图只覆盖初始外观。

<a id="rn95"></a>

## RN95 · 检查裁剪边界和容差

比较[堆叠](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/view.yml#L48)、[边框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/border.yml#L3)、[按钮标签](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/button.yml#L3)、[图像](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/image.yml#L3)与[变换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/transform.yml#L3)。同时保留全局上下文及裁剪结果、祖先裁剪、抬升效果、遮挡物、变换后命中区域、比例与资源标识。裁剪外像素未知。

[上游默认](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/config.json#L2)包括抗锯齿像素，颜色阈值 `0`，允许差异 `0` 像素。`3` 个具名变换例外使用 `0.1`、排除抗锯齿并允许至多 `100` 像素。[尺寸不符](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflow-scripts/visual/compare.js#L42)另列。按 ID 固定规则。不得照搬为 dui 的标准、缩放参考图掩盖差异或将缺少基准视为通过。

<a id="rn96"></a>

## RN96 · 单独保留功能检查基准

[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/e2e-android-rntester.yml#L72) 与 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/e2e-ios-rntester.yml#L83)也引用功能流程。[文本宽度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/text-width-mode.yml#L21)、[Android 图像模糊](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-blur-prefetch.yml#L38)和 [Android 广色域](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-wide-gamut.yml#L45)使用 `assertScreenshot`，其中 `thresholdPercentage` 为 `95`。单独保留这 `4` 份平台参考。检查原尺寸、比较工具、源码版本、区域、字体及设备配置。已存 PNG 或设定百分比均无法说明与应用或查看器的实测一致度。
