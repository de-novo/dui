[English](../en/react-native-screen-cases.md) | 简体中文 | [한국어](../ko/react-native-screen-cases.md)

# React Native 首个界面验证计划

[UI 地图](react-native-ui.md) · [项目与 CLI](react-native-screen.md) · [开关路径](react-native-switch.md) · [界面场景](react-native-screen-cases.md)

各建议场景分别在 iOS 和 Android 核查。从[固定应用入口](react-native-screen.md#entries)开始，未列出其他后缀时用 `rntester://example/SwitchExample/basic`。A、B 指[第一和第二个控件](react-native-switch.md#ownership)。全部为 `unverified`。官方流程提供操作和截图请求。

<a id="series"></a>

## RN104 · 确认实例

从已知应用数据快照开始，记录区域、方向、浅色外观、默认文字尺寸与固定视口。[辅助流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3)停止并重启应用，发送两次链接，在 iOS 可能确认打开。记录两次交付、导航变化和挂载标识。目标与列表、旧路由或重挂载无法区分时停止。另记只发一次链接的对照。

<a id="rn105"></a>

## RN105 · 跟踪全部四种组合

| 步骤 | A, B | 独立核对 |
| --- | --- | --- |
| [冷启动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L17) | `Off, On` | A 请求 `purple`。记录 B 的默认外观、两个滑块边界和独立标签。 |
| [点 A](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L21) | `On, On` | 点 B 前增加截图。A 请求 `yellow`，B 的值和标识必须保留。 |
| [点 B](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L23) | `On, Off` | 检查[两个标签及终点](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L25)，核对原生值和无障碍状态。 |
| 再点 A | `Off, Off` | B 不变。核查两者仍独立操作。 |
| 再点 B | `Off, On` | 对比冷启动布局，单独保留焦点与历史。 |

[流程](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L7)指定可见性等待 `15000` ms、动画等待 `5000` ms。分别记录经过时间、原生变化、JS 提交、帧和稳定时刻。超时、选择器不唯一或宿主已脱离都使配对失效。新增检查点需另行观测。

<a id="rn106"></a>

## RN106 · 拒绝变化

选 [`controlled`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L308)。`controlled-switch` 无持有者更新。点一次，捕获临时原生变化、如有的[纠正命令](react-native-switch.md#control)及最终假值。区分快速连点和稳定后再点。单张静态图会遗漏滑块停滞、重复变化或回退延迟。

<a id="rn107"></a>

## RN107 · 禁用控件

在 [`disabled`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L98) 中核实[初始标签](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L37)，再分别对各行尝试触摸和辅助激活。预计无持有者更新并保持 `Off, On`。记录实际焦点顺序、启用状态、朗读及着色。上游截图在这些尝试之前。

<a id="rn108"></a>

## RN108 · 同级节点共享状态

在 [`events`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L163) 中点击 `event-switch-top`，核对同组两个控件及共用标签一起变化。[另一组](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L192)初始为真并保持为真，再切换其下方控件。区分同步更新和重复用户事件。沿用基本界面的独立行假设会丢失这一关系。

<a id="rn109"></a>

## RN109 · 轨道、滑块及外围像素

[`custom-colors`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L138)请求滑块 `#0000ff`、关 `#ff0000`、开 `#00ff00`。对比两个[选中断言](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L83)、部件蒙版、过渡终点、另例的禁用对比度、色彩空间和背景露出。区分 iOS 轮廓、Android 涟漪和纯色填充。

在相同轨道上比较 [`transparent-thumb-color`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L270) 的 `transparent` 和 `#FF000000`。保留原始词元、透明度、合成和露出的像素。在完整模块找到无名的[提示框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L242)、[蓝色容器及白色滑块](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L260)，以及 [iOS 附加项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L341)的[禁用控件背后 `#ffa500`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L216)。检查提示框前后的焦点转移和恢复。无名行按源码和实例识别，禁止编造路由后缀。


<a id="rn110"></a>

## RN110 · 挂载中切换外观

在 `On, Off` 时切换浅 → 深 → 浅。记录[主题选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L270)、[文本回退](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterText.js#L34)、[浅色标签](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L60) `#000000ff` 和[深色标签](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L101) `#ffffffff`。仅在可见处核查[分组背景](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L318)从 [`#f2f2f7ff`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L71) 到 [`#000000ff`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L112)。保留 A 的显式色，测 B 的默认色并核查宿主是否重建控件。另行冷启动深色模式，按其自身初值比较。

<a id="rn111"></a>

## RN111 · 放大文字

固定 `On, Off`、宽度和主题。对比 iOS 默认与具名的更大内容尺寸类别，以及 Android 支持的 `1.0`、`1.3` 字号缩放。分别记录有效设置，不假定等效。测量字体、实际字号、基线、标签边界、行数、行高、重叠、焦点环及命中区域。恢复默认再用 RTL 重复。重新启动另建序列。

<a id="rn112"></a>

## RN112 · 窗口阈值和外围控件

在实际[窗口高度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111)为 `599`、`600` 和 `601` 时分别对比有无[链接历史](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302)的表现。仅有历史且处于首个高度时请求隐藏外围控件。核对 [iOS 原生标签栏与上报边距](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L338)、[Android 状态和导航组件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L374)、返回操作、内容原点及截图在完整窗口的位置。区分设备像素和逻辑高度。

<a id="rn113"></a>

## RN113 · 服务缺失与过期结果

在未来[受限宿主](react-native-host.md#limits)请求缺少 iOS 标签栏支持或 Android 开关测量的界面。记录首个缺失注册或服务。保留带标记的源码回退，仅给已确认的绘制失败标 `unrenderable` 和原因，未知几何留空，未观测结果保持 `unverified`。在旧响应前切换选择，并用超时重试。禁止覆盖新选择或启动模拟器补全。

<a id="rn114"></a>

## RN114 · 验收与回归

1. 每次独立平台运行保留完整原帧和裁图、事件时间、原生层级及无障碍证据。记录包、系统、构建、路径、操作顺序、实例、资源和设置。只有选择器或存图不够。
2. 每个测量值追到版本模型字段或已记缺口、共享布局和 `390 × 844`、`1440 × 920` 下的两个 GPUI 查看器。对同一输入记录节点坐标、文字、控件部件、缺失资源及差异。预先约定各测量容差。即使整体像素得分通过，值错误、过期帧、丢失标签、裁切控件或虚构资源也不接受。
3. 以相同输入重复，按系统保留差异。日后共享部分变更时复查既有 Web 和 Flutter 案例。实际证据齐备前保持 [#2241](https://github.com/de-novo/dui/issues/2241) 开放。[演示](https://github.com/de-novo/dui/issues/2247)在视觉支持之后，未授权发布。
