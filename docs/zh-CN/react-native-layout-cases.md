[English](../en/react-native-layout-cases.md) | 简体中文 | [한국어](../ko/react-native-layout-cases.md)

# 接下来要核验的四种 React Native 布局组合

[已存对照](react-native-layout-evidence.md#counts) · [比例](#ratio) · [包含块](#absolute) · [反向](#reverse) · [最小尺寸](#minimum)

[清单](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/docs/en/platform-inventory.md#L186)中仍有四种组合待查。从 `390 × 844` 下同名存档案例开始，保留实测值作对照。再用 `1440 × 920` 重复。新增组合均为 `unverified`。每步分开保存已解析输入、实际宿主配置、前序绝对坐标、转换属性、共享布局及两个查看器结果。每次修改后恢复起始案例。

<a id="ratio"></a>

## RN45 · 拉伸有宽高比的项目

[`ratio-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L58) 使用 `alignItems=flex-start`、左右内边距各 `6`、宽度 `60%` 和 `aspectRatio=2.5`。可用宽度为 `378`。保存的子节点约为 `226.8 × 90.72`。对照删除了宽高比。仍需隔离拉伸的影响。

在 `flex-start` 和 `stretch` 下分别给出与省略宽度，比较四种组合。高度保持未指定。检查 [Yoga 的交叉轴尺寸和宽高比分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L396)，再试 `maxHeight=80`。同时对照首个子节点高度和下一兄弟的 y。已有明确宽度可能掩盖拉伸规则缺失。

<a id="absolute"></a>

## RN46 · 带内边距的块内百分比

[`insets-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L48) 中 RTL 绝对定位子节点位于 `x=346.75`，来自 `390 − 19.25 − 24`。删除的是 `start`。[`anchored`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json#L68) 的绝对定位子节点也使用点数指定尺寸。该案例的百分比属于兄弟节点。

在相同实测宽度下使用[条件预测 `80` 和 `100`](react-native-collection-cases.md#rules)。将百分比从兄弟转移到绝对定位子节点，再分别改变内边距、边框和[包含块](https://www.yogalayout.dev/docs/advanced/containing-block)。记录解析出的尺寸和偏移。转换时保留模式及百分比基准。只存点数会丢失调整尺寸时的响应。


<a id="reverse"></a>

## RN47 · 反向轴上移动一个子节点

[`relative-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L53) 在 `top=-5.5` 时将第二项置于 `y=22.5`，删除后为 `y=28`。[`reverse-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L78) 通过移除 `justifyContent` 检查 `row-reverse`，没有施加该相对偏移。

保持键和兄弟节点不变。将列改为 `column-reverse`，相对新的反向基线测量有符号偏移。然后对 `row-reverse` 分别在两个书写方向下单独应用 `start` 和 `end`。涵盖零、负小数及省略。比较[解析边](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/node/Node.cpp#L299)、顺序、兄弟位置、绘制及触摸目标。分开检查节点自身相对位移与流顺序的变化。

<a id="minimum"></a>

## RN48 · 哪一项先停止收缩

[`minimum` 案例](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L101)在大视口中仍保持行宽 `192`。一个固定兄弟占 `125`。当 `flexShrink=1` 时首项宽度是 `67`，其子节点仍宽 `155`。省略收缩输入后首项恢复到 `170`。对照[存储坐标](react-native-layout-evidence.md#counts)与实际溢出。

将收缩项的 `minWidth` 分别设置为 `66`、`67` 和 `68`。检查首次触发限制的尺寸及剩余溢出。随后给两项设置正收缩因子，仅限制其中一个。分别在记录的兼容模式和独立标识的严格模式下对照[最小尺寸规则](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L997)及[首次分配](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L1332)。仅当宿主提供真实字体度量时再换用具有固有尺寸的文本。分别记录裁剪、溢出和行数。

出现差异时，在[证据链](react-native-ui.md#layers)中定位首次分歧。按顺序检查源值解析、[工具提供的单位和方向](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L146)、模型写入、布局、取整和绘制。历史比较成功不足以认证当前转换器或原生平台。
