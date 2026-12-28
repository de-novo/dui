[English](../en/react-native-view-config.md) | 简体中文 | [한국어](../ko/react-native-view-config.md)

# React Native 视图属性与事件注册

[UI 地图](react-native-ui.md) · [宿主输入](react-native-host-inputs.md) · [视图配置](react-native-view-config.md) · [界面核对](react-native-input-cases.md)

对[宿主输入](react-native-host-inputs.md)区分三件事。JS 类型上可能存在字段。选中的视图配置可能列出键或监听器。原生写入可能改变布局、像素或语义。表格支持前两项源码核查。实际送达均为 `unverified`。

<a id="static"></a>

## 静态注册

[`NativeComponentRegistry.get`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/NativeComponentRegistry.js#L55)查询运行时提供方。没有结果且使用桥接时优先原生查询。[原生反射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/getNativeComponentAttributes.js#L40)与传入的静态配置可能不同。记录可用与选中的配置、验证标志和诊断。[文字类](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L82)直接调用静态组合函数。虚拟文字与可选择文字存在回退分支。

[静态索引](../evidence/react-native/0.89.1/inputs/static.tsv)按层、系统、种类和键共 `963` 行。[组合函数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfig.js#L27)分别合并属性与两类事件字典，局部键最后加入。`491` 行局部配置中有 `68` 行与同一字典的基础键重叠。`RCTTextEffect` 的 `2` 项在此无主要系统路径。嵌套[样式处理](react-native-processing.md)另有清单。

| 基础配置 | 属性 | 直接事件 | 分阶段事件 | 本基础配置独有属性名 |
| --- | --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L434) | 195 | 8 | 22 | 24 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L462) | 210 | 16 | 21 | 39 |

`171` 个同名属性仍需独立核对取值。[`ConditionallyIgnoredEventHandlers`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfigIgnore.js#L39)在 iOS 上增加键。[手势标注](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfigIgnore.js#L19)标记可能注入的对象。保留 `4` 行标注以便辨认。不能据此推断已安装手势支持或实际事件。

<a id="templates"></a>

## Codegen 输入

[模板候选](../evidence/react-native/0.89.1/inputs/codegen.tsv)核查 `15` 个规范，含无新增字段的规范，共有 `78` 个局部字段。按[官方生成器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L68)，`44` 个普通属性、`19` 个颜色属性和 `1` 个颜色数组处理方式不同。通过[名称转换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L183)、[条件属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L281)和[注册名](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L216)跟踪 `12` 个直接注册和 `2` 个分阶段注册。`attributePlatform` 仅在选定宿主的平台内解释。
采用候选前检查[实际构建产物](https://reactnative.dev/docs/the-new-architecture/using-codegen)。`9` 个规范设置 `interfaceOnly`。[描述符生成器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateComponentDescriptorH.js#L85)跳过这些定义。[未转换的运行时辅助函数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/codegenNativeComponent.js#L40)另有名称与查找路径。将选中名称与[管理器证据](react-native-views.md#ledger)一并保存。

<a id="cross"></a>

## 缺少键的含义

[配置对照](../evidence/react-native/0.89.1/inputs/config.tsv)有 `35` 对已选宿主与系统，另有 `3` 行没有这类路径。`19` 对使用手写局部配置，`16` 对为模板候选。把已命名的[位置](../evidence/react-native/0.89.1/inputs/placements.tsv)按选定系统展开得到 `3900` 项。按名称完全一致分为下表。开放输入类型没有枚举位置。

| 属性 | 监听器 | 位置数 | 下一项核对 |
| --- | --- | --- | --- |
| Y | — | 2049 | 设置函数、处理器、布局或原生状态 |
| Y | Y | 655 | 同一事件的注册与送达 |
| — | Y | 536 | 直接、冒泡或捕获监听器 |
| — | — | 660 | 包装层消费、平台筛选、子项通道或未解析路径 |

这些数字衡量名称对应。报告缺口前应用[界面核对](react-native-input-cases.md)。没有任何一行证明原生执行、模型覆盖或像素一致。
