[English](../en/react-native-events.md) | 简体中文 | [한국어](../ko/react-native-events.md)

# React Native 复合属性与事件

[UI 索引](react-native-ui.md) · [外层取值](react-native-values.md#domains) · [事件场景](react-native-event-cases.md)

父级指定的选区可省略 `end`。选区变更上报的范围声明要求两端都有值。编辑事件可省略整个选区。对同一输入框追踪 `NP0464` → `NE117`、`NP0456` → `NE100` → `NE099` 和 `NP0446` → `NE095`。在同一宿主实例上比较[三条路径](react-native-event-cases.md#edit)。

<a id="join"></a>

## 从字段到事件载荷

| 表 | 行 | 读法 |
| --- | --- | --- |
| [`index`](../evidence/react-native/0.89.1/parts/index.tsv) | 592 | 用 `id` 连接保留的[声明](../evidence/react-native/0.89.1/props/positions.tsv)。对照简写形式、外层类别和直接连接的结构组。 |
| [`calls`](../evidence/react-native/0.89.1/parts/calls.tsv) | 169 | 核对参数数量、名称、返回形式及 `nativeEvent` 下的结构。 |
| [`routes`](../evidence/react-native/0.89.1/parts/routes.tsv) | 1,530 | 沿同一 `id` 和路径追踪。展开、继承或不同选项可使多个组共用一个路径。 |
| [`groups`](../evidence/react-native/0.89.1/parts/groups.tsv) | 283 | 查找各组唯一的源范围。偏移量从零开始按 UTF-16 单元计数，不含终点。 |
| [`fields`](../evidence/react-native/0.89.1/parts/fields.tsv) | 693 | 按各关系的声明顺序读取字段、方法、索引签名、展开、基类、组件输入、枚举项、函数参数及结果。 |
| [`boundaries`](../evidence/react-native/0.89.1/parts/boundaries.tsv) | 550 | 遇重复别名时停止。记录外部、宿主、应用、槽位、样式、颜色、动画、引用、异步或开放边界。 |

`($1)` 表示首个参数，`()` 表示返回，`[]` 表示集合中的一个元素，`<arg>` 表示查阅的类型实参。`via` 记录别名，`$T` 标示沿所写类型参数到所给实参的跳转。竖线分隔选项或路径步骤，和号表示交集。短横线表示无条目。`named` 是没有可选键标记的字段，前缀 `?` 表示可空值。分组与优先级以原文为准。

<a id="check"></a>

## 核对计数与所选分支

1. 沿[固定版本](react-native-entry.md#inputs)的 [Flow 源码](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L13)追踪。592 个声明中有 204 个到达结构组。283 个不同范围包含 187 个函数（含嵌套方法）、88 条记录、5 个接口、2 个枚举和 1 个组件签名。数组可通过元素到达组。索引访问可直接指向标量，见 `NP0021` 至 `NP0024`。
2. [外层扫描](react-native-values.md#domains)找到 163 处回调。再沿显式参数追踪 3 处[直接事件处理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CodegenTypes.js#L23)、2 处[条目渲染器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L52)和 1 处[分区渲染器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L64)，得到 166 个独立函数范围上的 169 个回调位置。其中 17 处无参数，143 处有一个参数，9 处有两个参数。仅 146 个名称以 `on` 开头。`onTintColor` 和两个边缘阈值均为取值。
3. 对照声明和路径读取。136 个回调有结构化首参。其中 114 处首参的 `nativeEvent` 还有结构。[Modal](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L74) 的 `onShow` 和 `onRequestClose` 使用 `DirectEventHandler<null>`，与具有记录的 `onOrientationChange` 共用一个函数范围。载荷组缺失无法确定事件是否触发。
4. 在 `NP0589` 中，先取[原生记录](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualViewNativeComponent.js#L22)并省略 `mode`，再加入[公开字段](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L46)。两个枚举均含 `0`、`1` 和 `2`，但含义不同。`NP0229` 接收的组件属性见[滚动属性清单](react-native-props.md#inputs)。遇到 `NativeTouchEvent` 和 `SectionData` 别名重复时分别在 86 和 6 条路径停止。表中只保留递归结构的有限证据。

表中追踪显式名称、参数及源范围。未运行类型检查器、应用、原生宿主、读屏程序或渲染器。在取得独立证据前，缺失字段、应用条目结构、返回承诺对象的回调及引用身份均保持未解析。
