[English](../en/react-native-actions.md) | 简体中文 | [한국어](../ko/react-native-actions.md)

# React Native 操作及可见效果

[UI 地图](react-native-ui.md) · [输入](react-native-actions.md#fields) · [触摸与窗口](react-native-gesture.md) · [动画](react-native-motion.md) · [系统界面](react-native-system.md)

各操作保留源码处理器、给定输入、事件目标、所属界面和时钟。比较请求状态、提交状态及观测帧。系统窗口打开时单独记录后方应用。全部案例为 [`0.89.1`](react-native-entry.md#inputs) 的源码建议。没有发送输入、调用服务或运行动画。

<a id="fields"></a>

## 定位声明与边界

| 索引 | 范围 | 阅读方式 |
| --- | --- | --- |
| [直接成员](../evidence/react-native/0.89.1/actions/members.tsv) | [环境索引](react-native-environment.md)的 `15` 个根。交互 `10` 项、动画 `61` 项及系统 `23` 项。 | 统计含常量的直接实现键和每个钩子的一个 `call`。排除构造函数、内部辅助项与嵌套实例成员。分开 `mock` 和系统回退路径。 |
| [输入与结果记录](../evidence/react-native/0.89.1/actions/inputs.tsv) | `36` 个具名 Flow 记录有 `37` 条分支。必需字段 `80` 个、可选 `121` 个、展开记录引用 `9` 个。 | 先按名称追溯 `spread` 再应用分支覆盖。区分显式 `null`、`undefined` 与省略。布尔及字面选项描述声明。回调、引用和集合仍需实际内容。 |
| [按压信号](../evidence/react-native/0.89.1/actions/signals.tsv) | `8` 个状态名与 `7` 个信号。变化 `22` 个、不变 `7` 个、无效 `20` 个、错误保留行 `7` 个。 | 分别检查前置条件与副作用。状态不变时仍可能发出事件。表中有记录不能证明可达。 |
| [原生动画键](../evidence/react-native/0.89.1/actions/native.tsv) | 样式 `79` 个、变换 `13` 个、插值键 `6` 个。 | `requires` 表示条件声明。[样式路径和模型候选](react-native-styles.md)与驱动选择、渲染行为分开核对。 |

[RNTester 语法位置](react-native-environment.md#examples)中 `94` 个成员有 `64` 个出现直接引用，共 `484` 处。成员访问可读取常量。标签可能在未激活分支。未直接匹配的 `30` 项需要其他证据。例如组件可[内部调用 `usePressability`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L356)。总量无法证明支持或应用使用频率。
