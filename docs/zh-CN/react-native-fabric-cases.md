[English](../en/react-native-fabric-cases.md) | 简体中文 | [한국어](../ko/react-native-fabric-cases.md)

# 用可见变化核对 Fabric 字段

[UI 地图](react-native-ui.md) · [Fabric 字段](react-native-fabric-props.md) · [值与重置](react-native-fabric-defaults.md) · [案例](react-native-fabric-cases.md)

以下案例扩展 RN `0.89.1` 的[首屏](react-native-screen-cases.md)核对，均为 `unverified`。固定本地数据、路由、系统、构建、尺寸、密度、字体、方向、主题和时钟。每次只变一个因素。比较全新挂载、缺少该键的无关更新、显式移除和重新挂载。判断重置规则前记录包装层输出与原生层实际收到的输入。

<a id="rn163"></a>

## RN163 · 开关值和颜色

从[两个开关](react-native-switch.md#ownership)开始。只点 `on-off-initial-off`。检查其标签变化且相邻开关仍开启。分别在受控变体中检查拒绝变更、禁用及改色。将 Android 的 [`enabled`、`on`、`trackTintColor`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L243) 和 iOS 的 [`disabled`、`value`、`onTintColor`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L266) 各自与对应帧比对。跟踪 `FN06` 和 `FN21`。对照状态协调前后滑块位置。回调、暂时移动及最终受控值要各有证据。

<a id="rn164"></a>

## RN164 · 开关上方的模态框

首次渲染省略 `visible`。改为 `false`，在消失中途重开，最后关闭。对照 `FC485`、包装层默认值、窗口顺序、遮罩、焦点、触摸目标和关闭回调。遮挡期间及关闭后点击同一开关位置，记录下层动作何时恢复。窗口或过渡事件缺失时停止判定。

<a id="rn165"></a>

## RN165 · Android 内边距与文字历史

在两行输入框中使用带下伸部的文字和组合符号。重现[两种清除历史](react-native-fabric-defaults.md#padding)。将 `FC012` 和 `FC176` 与输出差异及实测基线比对。设 `paddingStart=0`，修改 `paddingLeft`，再清除逻辑边。分别在 RTL 和大字号下重复。记录主题各边内距、裁剪、选区手柄和光标边界。即使文字相同也要标记残留的起始边。

<a id="rn166"></a>

## RN166 · 换行、编辑与放大

将段落和输入框放在相同窄宽度内。把 `numberOfLines` 从 1 改为 2，再移除。编辑中保持选区并调整系统字号。比较行尾、截断、内容高度及下一行。Android 记录所选分支是否收到 `minimumFontScale`。iOS 记录两个字段中的 `autoCapitalize` 及实际输入特征。键盘建议或替换需真实输入证据。


<a id="rn167"></a>

## RN167 · 滚动行中的边优先级

分别在 Android `FN03` 和纵向滚动容器下放置同一行。先设 `marginStart=4` 与 `marginInlineStart=12`，再设 `marginTop=4` 与 `marginBlockStart=12`。两组都传入时，别名处理阶段预期起始为 12、顶部为 4。移除胜出的输入并记录各项结果。在 RTL 下重复，比较物理边界、裁剪、可见行和触点。比较 `normal` 与 `fast` 时固定初始偏移及手势。仅凭停止位置的变化无法确定减速率。

<a id="rn168"></a>

## RN168 · 主题切换中的背景别名

在固定方框中放置两种可区分的本地渐变。分别比较可通过的名称，项目允许时一起传入并交换顺序。清除正式键但保留实验键。在明暗两种画面跟踪 `FC227`、`FC285`、尺寸、位置和重复方式。保留包装层或样式过滤首次拒绝的位置。比较图层顺序、可见色标、裁剪和下一次按压。不得注入被拒绝的键来补足应用观测。

<a id="rn169"></a>

## RN169 · iOS 倍率与复用

在文字清晰、带圆角轮廓的行上切换 `shouldRasterizeIOS`。仅在实际路径分别到达两个名称时比较 `FC342` 与 `FC341`。在复用前、移除后和全新行上记录显示倍率、图层倍率、边界及像素。将行移出屏幕再移回。若图层变化而像素相同，保留两项观测，其他倍率仍待验证。

<a id="rn170"></a>

## RN170 · 角色、焦点与动作

在有标签的控件上设置冲突的 `role` 和 `accessibilityRole`，再移除前者。将选中状态从缺失改为 `false`、`true`，禁用再恢复。将 `FC098`、`FC100`、`FC110` 与系统树、焦点顺序、标记和操作结果对照。iOS 上从 `onMagicTap` 注册跟踪到 `FC108` 和回调。若缺少连接，即使手指点击有效也保留该动作缺口。

## 每次重放的证据

区分[声明](react-native-host-inputs.md)、[宿主观测](react-native-host.md)、[版本化转换](react-native-model.md)、共用布局、绘制与独立核对。保留胜出值、单位、状态及事件顺序。模型尚无法表达的已知样式放入 `unmodeledStyle`。其他缺口分别标出缺失的状态、资源、动作或测量。绘制限制需标 `unrenderable` 并记录原因。

分别与各系统同状态的独立原生基准对照。在 390 × 844 和 1440 × 920 核对两个 GPUI 入口。宿主启动失败、停滞或超时时保留最后确认的阶段和标记清楚的静态后备，记录缺失的原生观测。默认路径不使用模拟器或仿真器。
