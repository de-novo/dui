[English](../en/react-native-environment.md) | 简体中文 | [한국어](../ko/react-native-environment.md)

# React Native 组件以外的 UI 输入

[UI 地图](react-native-ui.md) · [颜色与应用状态](react-native-appearance.md) · [窗口和字号](react-native-metrics.md) · [无障碍](react-native-accessibility.md) · [示例](#examples)

`0.89.1` 的 [`100` 个入口名称](../evidence/react-native/0.89.1/entry/roots.tsv)中，[`32` 个有组件案例](react-native-views.md#cases)。[其余 `68` 个](../evidence/react-native/0.89.1/environment/roots.tsv)分别记录唯一审查范围、各平台可找到的首个模块及示例直接绑定。分类用于避免重复计算。同一源码依赖仍可影响多个画面。

| 范围 | 名称数 | 每个画面应保留的内容 |
| --- | --- | --- |
| `environment` | 14 | 当前和变化后的主题、窗口、倍率、方向、应用状态、系统边缘和无障碍偏好。区分钩子订阅和单次读取。 |
| `motion` | 6 | 时钟、驱动、进度、插值、中断与最近提交布局。 |
| `interaction` | 4 | 键盘几何、响应者归属、按压状态和处理返回请求的对象。 |
| `system` | 5 | 警告框、操作表、提示、权限与分享请求。分开记录应用可见变化和独立观测的系统表面。 |
| `source` | 11 | [入口、表面、原生注册、命令](react-native-views.md)和进入路径。只追踪能到达所选状态的依赖。 |
| `reuse` | 9 | 复用[样式和颜色处理](react-native-processing.md)、[文本](react-native-view-cases.md)及[图像和虚拟化案例](react-native-collection-cases.md)。不额外创建可见节点。 |
| `excluded` | 17 | 开发工具、事件传递、数据服务及非视觉效果。只保留应用展示或响应的给定值。排除服务调用和开发浮层。 |
| `compatibility` | 2 | [`Touchable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L430) 是兼容值。[`InteractionManager`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L442) 在开发模式拒绝访问。两者均不计入当前组件。 |

<a id="examples"></a>

## 上游移动示例的直接绑定

检查 [RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L1) 在 [`83347d9dad0e9049beaa0ed77826832534af0bc2`](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester) 的 `packages/rn-tester/js/` 下排除 `__tests__` 后的 `273` 个 `.js` 文件。其中 `237` 个位于 `examples/`。[绑定索引](../evidence/react-native/0.89.1/environment/uses.tsv)中的 `tester/` 表示 `packages/rn-tester/`。没有运行示例。文件存在不能证明所选应用路径包含该文件。

- `218` 个文件中有 `938` 个不同的 `react-native` 根名与文件对。具名值导入 `831` 个，`require` 解构 `96` 个，通过局部别名解构 `11` 个。排除仅类型导入。`24` 个组件名有 `564` 对，其他 `39` 个名称有 `374` 对。
- `sites` 记录局部名称的 `4308` 个词法匹配及行号。统计含成员标签的开始标签、直接非计算成员访问及直接调用或构造。`8` 个绑定无匹配。例如 [`RootTagContext`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/TurboModule/SampleTurboModuleExample.js#L20) 作为值传入。其他别名、作用域、包装、内部导入及计算属性需另行解析。
- 单列[内部测试引用](react-native-host-cases.md#inputs)。这些数量提供检查位置。不能视为设备覆盖率或 [#2247](https://github.com/de-novo/dui/issues/2247) 中未来的两个独立演示。
