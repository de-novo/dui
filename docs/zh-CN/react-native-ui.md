[English](../en/react-native-ui.md) | 简体中文 | [한국어](../ko/react-native-ui.md)

# React Native 移动端 UI 分析

从[首个开关](react-native-next.md#first)入手，或查找[组件](react-native-views.md#cases)和[场景](react-native-scenarios.md#topics)。分析覆盖 RN `0.89.1` 的 iOS 和 Android。完整应用路径仍为 `unverified`。

从一个可见变化开始。[同一个按钮](react-native-entry.md#button)的标题、颜色所在的图层和可按条件都可能改变。比较前固定项目版本、依赖锁文件、平台、构建变体、数据、方向、视口和字体缩放。

<a id="map"></a>

## 查阅入口

### 首次移动端比对

- [决策与阻碍](react-native-next.md)
- [首个应用界面、开关与验收检查](react-native-screen.md)
- [按主题查找 170 个画面场景](react-native-scenarios.md)

### 条目和字段在哪里

- [入口和平台分支](react-native-entry.md) · [顶层名称](../evidence/react-native/0.89.1/entry/roots.tsv) · [各平台首个模块](../evidence/react-native/0.89.1/entry/modules.tsv)
- [移动视图、系统效果和全部组件案例](react-native-views.md)
- [画面属性、必填名称和覆盖](react-native-props.md)
- [取值、默认值与边界](react-native-values.md)
- [复合输入、回调与事件载荷](react-native-events.md)

### 显示为何不同

- [样式字段、值边界与模型路径](react-native-styles.md)
- [样式处理、变换与绘制](react-native-processing.md)
- [主题、尺寸、无障碍和其余入口名称](react-native-environment.md)
- [手势、键盘、动画和系统界面](react-native-actions.md)

### 使用何种构建与宿主

- [构建产物、Hermes 与源码标识](react-native-builds.md)
- [无界面观测与宿主案例](react-native-host.md)
- [宿主字段与视图配置](react-native-host-inputs.md)
- [Fabric 属性路径与重置案例](react-native-fabric-props.md)

### 哪个视图发生变化

- [Android 视图更新](react-native-android-writes.md)
- [iOS Fabric 更新](react-native-ios-writes.md)
- [应用专有视图、标签与嵌套根视图](react-native-app-views.md)
- [起始界面和 Android 弹出菜单](react-native-companions.md)

### 哪些结果可以对照

- [模型转换、已有示例及边界](react-native-model.md)
- [已存 Yoga 与 GPUI 布局、模型和像素边界](react-native-layout-evidence.md)
- [官方示例界面与视觉检查目标](react-native-catalog.md)
- [已存文本与图像参考检查](react-native-reference.md)

<a id="layers"></a>

## 每类结果的证明范围

| 阶段 | 每例保留的资料 | 停止判断的条件 |
| --- | --- | --- |
| 声明 | 选中的导出、文件、归属、输入、显式值或省略、来源范围 | 仅凭类型名称无法选择实际分支。 |
| 观测 | 选定状态和操作、已挂载宿主标识、边界、行、无障碍树、时钟和事件顺序 | 单凭解析后的样式或 JSX 标签无法确定挂载结果。 |
| 转换 | 生效值与单位、条件、目标和损失原因 | 缺少生效值时保持未解析。将模型无法表示的已知样式保留在 `unmodeledStyle`。 |
| 渲染 | 带版本的模型、共享布局、两端查看器的绘制、裁剪和缺失资源 | 确定无法绘制时记录无法渲染（`unrenderable`）及原因。 |
| 验证 | 分开记录同一状态的 iOS 和 Android 观测。两端查看器均记录 390 × 844 与 1440 × 920。 | 缺少对照时标为未验证（`unverified`），来源无法确认的事实标为未确认（`unconfirmed`）。 |

[已有 Yoga 比对](react-native-layout-evidence.md#counts)覆盖 136 棵配对树、548 个框。88 次移除试验涉及 41 个样式名称和 42 条路径。`flexBasis` 用于不同子项。[宿主](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/scripts/platforms/react-native-host/README.md)接收已解析的视图。设备文字、取整、输入及绘制需单独证据。本次分析未运行应用或查看器。 [原始记录](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/.github/pr-evidence/react-native-layout/README.md)

[路线图](roadmap.md#visual-priority) · [平台清单](platform-inventory.md) · [实际画面](https://github.com/de-novo/dui/issues/2241) · [宿主](https://github.com/de-novo/dui/issues/1495) · [查看器验证](https://github.com/de-novo/dui/issues/2039)
