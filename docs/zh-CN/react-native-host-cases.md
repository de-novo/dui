[English](../en/react-native-host-cases.md) | 简体中文 | [한국어](../ko/react-native-host-cases.md)

# React Native 宿主检查与反例

[UI 地图](react-native-ui.md) · [构建关联](react-native-builds.md#join) · [执行限制](react-native-host.md#limits) · [输入](#inputs) · [案例](#cases)

<a id="inputs"></a>

## 上游测试实际引用的项

直接检查 [`0.89.1` 版本](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native)。仅靠[包归档](react-native-entry.md#inputs)无法取得这些测试文件。表中 `rn/` 表示该提交的 `packages/react-native/`。有 `189` 条路径以 `-itest.js` 结尾，其中 `20` 条以 `-benchmark-itest.js` 结尾。只解析语法，没有运行断言。

| 索引 | 计数单位 | 核对方法 |
| --- | --- | --- |
| [组件](../evidence/react-native/0.89.1/host/components.tsv) | `32` 项中，仅公开 `19` 项、两者都有 `2` 项、仅内部 `2` 项、均未找到 `9` 项。 | 用 `case` 查[组件案例](react-native-views.md#cases)。将 `View`、`Text`、`SafeAreaView`、`unstable_VirtualView` 的内部路径分开。 |
| [JSX 位置](../evidence/react-native/0.89.1/host/tags.tsv) | `77` 个文件中有 `117` 个项与文件对、`1824` 个开始标签。包含 `10` 个基准文件的 `11` 对、`62` 个标签。 | `react-native` 的 `106` 个具名值导入和 `2` 个直接 `require` 成员绑定覆盖 `21` 项、`71` 个文件、`1793` 个标签。`9` 个内部对贡献 `31` 个标签。同一行多个标签保留重复行号。 |
| [观测位置](../evidence/react-native/0.89.1/host/observations.tsv) | 文件与名称对 `294` 个、名称 `25` 个、文件与名称及行的不同组合 `3580` 个。 | 在这些文件中统计直接写出的 `Fantom` 和 `NativeFantom` 方法及部分 `*.` 后缀。`coLocated` 仅表示同文件。调用可能指向其他对象。 |

关联文件内的值别名，如将 `experimental_LayoutConformance` 导入为 `LayoutConformance`。保留内部导入路径。词法核对无法解析任意包装、条件绑定、遮蔽、执行顺序或动态组件。例如[基准](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/__tests__/View-vs-ViewNativeComponent-benchmark-itest.js#L34)遍历组件值，[列表基准](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/__tests__/VirtualizedList-stickyHeaders-benchmark-itest.js#L77)使用静态方法。未找到标签不能证明没有测试。

<a id="cases"></a>

## 建议检查和拒绝条件

所有案例均为 `unverified`。分别保存提供的状态、目标、表面、动作、观测时间和独立证据。不得从上游断言推断设备结果。


<a id="rn50"></a>

### RN50 · 发现、记录和状态标识

对带参数的已知注册路径先看[纯源码归档](react-native-host.md#dui)。匹配 `sourceSnapshot`、`screenId`、`runtime`、`observedPath`、逻辑 `width` 和本地 PNG。单独核对解码尺寸。拒绝过期快照、未知 ID、歧义声明、记录目录外路径或无效图片。导入成功后仍需复核内容和状态。

[重复判定](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L140)使用 `screenId`、`runtime` 和 `width`。同一清单内三者相同的捕获即使值或路径不同也冲突。针对同一原始运行分开导入，并在外部保留状态、动作和主题标签。[状态构造](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L186)传入 `observedPath` 和运行环境，没有开关值或主题。不得伪造不同宽度或覆盖前次观测。

<a id="rn51"></a>

### RN51 · 几何与字体倍率

从[固定父项和百分比子项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/__tests__/View-itest.js#L35)开始。检查 `100 × 100` 与 `20 × 50` 逻辑框、相对父坐标和绝对坐标、扁平化和挂载变化。新根宽度改为 `320`，再将换行文本的字体倍率由 `1` 改为 `1.5`。检查销毁根后全局尺寸恢复。启用度量应只影响证据可用性，布局保持一致。不能仅凭替身判定字形、基线或行数通过。

<a id="rn52"></a>

### RN52 · 受控变化与回退

对[开关事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/__tests__/Switch-itest.js#L90)以 `value=false` 开始，提供 `true`。分别核对回调次数、载荷、所有者接受、提交属性、原生命令与观察到的滑块位置。比较接受、拒绝及禁用状态。手动分发事件可绕过实际命中测试。各系统独立检查禁用控件。

<a id="rn53"></a>

### RN53 · 平台与资源对照

[指示器测试](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/__tests__/ActivityIndicator-itest.js#L27)检查 Android 默认、大尺寸和指定数值 `20`、`36`、`42`。[`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/__tests__/InputAccessoryView-itest.js#L18)在 Android 预期无输出。两者均不能确定 iOS 分支。比较[已登记的 `100 × 100` 图片](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/__tests__/Image-itest.js#L1047)、错误和未登记 URI。独立复核事件顺序及实际解码资源。无需远程请求。

<a id="rn54"></a>

### RN54 · 滚动、时间和过期结果

确定稳定项键，[滚动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/__tests__/ScrollView-maintainVisibleContentPosition-itest.js#L80)后在开头插入一行，保存键和偏移轨迹。稳定前将[原生事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/__tests__/ScrollView-itest.js#L184)入队。比较分发前、工作循环后和固定帧数后。相同输入重复。在旧结果返回前改变选择，随后取消或超时。要求保留新选择和静态回退结果。缺少平台证据时，惯性、裁剪、无障碍焦点与显示时刻仍未验证。
