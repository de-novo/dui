[English](../en/react-native-values.md) | 简体中文 | [한국어](../ko/react-native-values.md)

# React Native 属性取值与默认值

[UI 索引](react-native-ui.md) · [声明与分支](react-native-props.md#inputs) · [省略场景](react-native-value-cases.md)

要判断弹窗首次渲染时是否出现，查找 `Modal` → `visible` → `NP0163`。声明允许布尔值和显式空缺值。类提供 `true`，另一个原生声明则写有 `false`。确定初始状态前先追踪到达宿主的值。[RN11](react-native-value-cases.md#modal) 还涵盖关闭过程。

<a id="domains"></a>

## 保留上下文读取属性值

使用 `0.89.1` 的[固定输入](react-native-entry.md#inputs)。先查[位置](../evidence/react-native/0.89.1/props/positions.tsv)和[编辑](../evidence/react-native/0.89.1/props/edits.tsv)，找到保留的声明。592 个声明包含在所选公开分支中均被替换的 4 个。仅在相同分支中比较取值。

| 证据 | 行 | 核对事项 |
| --- | --- | --- |
| [`records`](../evidence/react-native/0.89.1/values/records.tsv) | 592 | 展开简单别名后有哪些外层选项？ |
| [`options`](../evidence/react-native/0.89.1/values/options.tsv) | 2,308 | 每项的类别、值、别名路径和出处是什么？ |
| [`hints`](../evidence/react-native/0.89.1/values/hints.tsv) | 592 | 紧邻上方的注释是否标明默认值、条件、平台或弃用信息？ |
| [`sites`](../evidence/react-native/0.89.1/values/sites.tsv) | 75 | 哪些赋值或短路求值会影响值及其用途？ |
| [`native`](../evidence/react-native/0.89.1/values/native.tsv) | 38 | 下一层原生规范声明的值是什么？ |

1. 读取 [`owners`](../evidence/react-native/0.89.1/props/owners.tsv) 的 Flow 语法，展开只读及精确对象包装、可空标记和联合。跟踪未传类型参数的本地或导入别名，最多 12 层，重访时停止。保留带参数的引用和索引访问。分别记录声明和别名终点。这些是语法证据，类型事实仅由项目的官方工具确认。
2. `options` 的 `branch` 是单个声明内的外层选项编号。从同一布尔类型展开的两个值共用编号。竖线分隔各步或多个值。`choices` 统计显式标量选项，包括展开的布尔值。区分字符串与 `tabIndex` 的 `0`、`-1` 等数值。短横线表示无记录。
3. 排除空值和未定义值后，`finite` 涵盖 188 个声明和 731 个选项。`mixed` 的 4 个声明另有 53 个显式选项。`accessibilityRole` 还有字符串路径，`size` 和 `decelerationRate` 还有数字路径，`dataDetectorTypes` 还有集合路径。`shape` 包含 399 个声明，其中有 163 处回调。`empty` 指 `Image.children`。可选键仍可省略。
4. [直接标记](react-native-props.md#inputs)和别名展开回答不同的问题。沿别名追踪后，`null` 在 513 个声明中出现 536 次，`undefined` 在 511 个声明中出现 512 次。在允许时分别测试键的有无、上述两种显式值、`false`、零和空字符串。不要把任意数值列成有限选项或把缺失值设成零。

<a id="defaults"></a>

## 核对四类证据

**注释。** 仅取前面只隔空白的注释。452 处注释中有 96 处包含 `@default`，另有 59 处出现完整单词 `default` 或 `defaults`，忽略大小写。155 处命中中有 121 处直接给出候选值。其余涉及条件、继承、平台、推导、渲染槽位、关联属性、上下文或选项名。没有标记的 437 个声明仍须查找回退值。141 处平台提示包含内嵌限定符。`NP0348` 和 `NP0349` 的 `horizontal` 是 iOS 上的方向条件。

**JavaScript。** 检查 32 个[组件](../evidence/react-native/0.89.1/entry/modules.tsv)的 35 个不同首选文件，另加列表包的 `VirtualizedList`、`VirtualizedSectionList`、`VirtualizedListProps` 和按压辅助模块 `Pressability`。保留简单绑定、类默认值，以及左侧标识符或末尾非计算成员与保留字段同名的逻辑表达式。`selectedBy` 记录模块选择，`nameMatches` 列出同入口声明候选。75 处包含 15 处绑定、2 处类默认值、48 处空值判断和 10 处假值判断。绑定默认值在 `undefined` 时生效。空值判断还包括 `null`。假值判断可替换零或空字符串。

**用途。** 采用同名匹配前先看外层分支。已解析的图片宽度、`refreshing` 诊断和惯性滚动监听器组合各有用途。计算键、改名的局部变量、条件语句和原生设置函数可能在扫描范围外提供其他值。[场景](react-native-value-cases.md)单独跟踪这些路径。

**原生规范。** 检查固定库文件中 Flow 对象字段直接使用的 `WithDefault` 标注。11 个组件共有 38 个字段，包括经注册表绑定的 5 个 `AndroidTextInput` 字段。`array-element` 记录数组上的标量类型参数。空字符串用 `(empty)` 表示。即使包装层提供其他值，也保留规范。安装、生成代码、原生管理器、挂载时默认值、绘制及事件仍为 `unverified`。
