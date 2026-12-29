[English](../en/react-native-motion.md) | 简体中文 | [한국어](../ko/react-native-motion.md)

# React Native 从输入到显示帧的动画

[UI 地图](react-native-ui.md) · [输入](react-native-actions.md#fields) · [触摸与窗口](react-native-gesture.md) · [动画](react-native-motion.md) · [系统界面](react-native-system.md)

每次[动画](https://reactnative.dev/docs/animations)记录目标节点、属性、起始值、驱动、功能开关、时间原点、请求延迟、采样值、原生更新及呈现帧。区分布局、绘制、裁剪与命中。开始前、过程中、结束后及中断时采样。这些是建议测试，帧时序和原生视觉一致性仍为 `unverified`。

<a id="rn73"></a>

## RN73 · 确定实际驱动

1. [`Animated`](https://reactnative.dev/docs/animated) 导出[包装列表与视图 `6` 个](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedExports.js#L24)及 `25` 个实现成员。`Platform.isDisableAnimations` 选择替身。[替身的定时和弹簧动画](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedMock.js#L93)可设置终值并立即完成。终值一致无法证明动画过程。
2. 检查[驱动选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/animated/NativeAnimatedHelper.js#L419)。强制原生要求 `animatedForceNativeDriver`、`cxxNativeAnimatedEnabled` 和 `useSharedAnimatedBackend` 全部启用。否则采用显式 `useNativeDriver`。省略可能警告。缺少原生动画模块会回退 JS。[JS 启动条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/Animation.js#L74)拒绝以 JS 驱动重用已原生化节点。
3. [共享后端回退值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L589)为 `false`。[iOS 稳定版选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/AppDelegate/RCTReactNativeFactory.mm#L330)应用 [`true`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsOverridesOSSStable.h#L33)。[Android 稳定版选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/defaults/DefaultNewArchitectureEntryPoint.kt#L49)有[相同覆盖](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/internal/featureflags/ReactNativeFeatureFlagsOverrides_RNOSS_Stable_Android.kt#L16)。[示例组](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AnimationBackendIndex.js#L19)检查两个原生开关。预测可用行前记录发布级别和实际覆盖。

<a id="rn74"></a>

## RN74 · 有直接示例的属性

- [原生键表](../evidence/react-native/0.89.1/actions/native.tsv)区分含 `10` 种颜色的 `34` 个无条件样式键与依赖共享后端的 [`45` 个布局键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/NativeAnimatedAllowlist.js#L63)。变换有 `12` 个无条件键及 `shouldUseAnimatedObjectForTransform` 下的 [`matrix`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/NativeAnimatedAllowlist.js#L134)。区分顶层 `scaleX`、`scaleY`、`translateX`、`translateY` 和变换操作。[固定清单](../evidence/react-native/0.89.1/style/inventory.tsv)里无这些同名直接样式声明。
- 在 [`AllAnimatedPropsExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AllAnimatedPropsExample.js#L129) 中统计数值、颜色、半径、变换数组及[文字与图片样式](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AllAnimatedPropsExample.js#L256)。`41` 行示例含 `43` 个所选语法位置，对应含 `transform` 容器的 `29` 个样式名和 `12` 个变换操作。包含两种旋转单位及复合行。本比较排除 `6` 个插值参数。条件布局组、`filter`、四个顶层别名与条件矩阵在此无直接匹配键。
- [循环请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AllAnimatedPropsExample.js#L34)以实际开始为基准在 `0`、`750`、`1500`、`2250`、`3000` ms 采样。核对透明度、文字颜色、图片色调、旋转顺序、遮挡和边框裁剪。另用宽度变化检查相邻项移动。仅变换时像素可能移动而兄弟布局不变。


<a id="rn75"></a>

## RN75 · 改变或替换值

比较[标量钩子](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/useAnimatedValue.js#L14)、[坐标对](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/useAnimatedValueXY.js#L14)与[颜色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/useAnimatedColor.js#L16)。各自用引用保留实例。依次在渲染中改变初始输入、显式更新及重新挂载。[`setValue`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedValue.js#L142)停止活动动画。区分[基础值与偏移](https://reactnative.dev/docs/animatedvalue)。检查基础 `20` 加偏移 `5` 在 `flattenOffset` 和 `extractOffset` 前后，显示合计保持 `25`。保留偏移时检查重置及停止回调返回值。

对 [`ValueXY`](https://reactnative.dev/docs/animatedvaluexy) 比较 [`left` 和 `top` 与平移变换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedValueXY.js#L210)。用[手势示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/PanGestureExample.js#L42)保留双轴与触摸原点。[颜色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedColor.js#L145)在主题改变时对比通道输入和原生颜色。记录解析帧，避免从令牌名推测通道。

<a id="rn76"></a>

## RN76 · 时间、速度与稳定

| 驱动输入 | 固定版本默认值与边界 | 独立检查 |
| --- | --- | --- |
| [基础](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/Animation.js#L54) | `iterations=1`，`isInteraction` 默认与是否使用原生相反。 | 区分安排、执行、完成、中断 `finished=false` 及末次显示帧。 |
| [定时](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/TimingAnimation.js#L79) | `500` ms，延迟 `0`，`Easing.inOut(Easing.ease)`。原生帧生成将时长除以 `1000 / 60` 后舍入并加入终点。 | 比较 `0`、小于一帧、延后启动和延迟中断。请求样本无法证明刷新率。 |
| [弹簧](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/SpringAnimation.js#L113) | 不限制过冲，速度和延迟 `0`，位移和速度阈值各 `0.001`。 | 解析后的刚度、阻尼与质量必须为正。比较另一弹簧中断、过冲和[两个静止检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/SpringAnimation.js#L345)。 |
| [衰减](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/DecayAnimation.js#L51) | 提供速度。减速默认 `0.998`。[JS 停止检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/DecayAnimation.js#L105)采用相邻值变化小于 `0.1`。 | 改变采样间隔和符号。将减速 `1` 作为未解数值边界测试。拒绝非有限几何值。 |

[弹簧参数组](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/animations/SpringAnimation.js#L122)互斥。提供任一物理参数后其余默认刚度 `100`、阻尼 `10`、质量 `1`。弹性与速度组为 `8` 和 `12`。其余情况转换前张力和摩擦默认 `40` 与 `7`。比较全省略与仅显式指定一个物理默认值，二者分支不同。


<a id="rn77"></a>

## RN77 · 范围和缓动边界

1. [开发检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L463)调用[范围验证](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L314)。检查输入少于 `2` 个、长度不等、递减、相邻相等及无穷对 `[-Infinity, Infinity]`。相等可通过顺序检查。比较重复点之前、正好及之后的值。发布与原生行为独立核对。
2. [插值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L55)默认线性和 `extend`。各侧选项优先于公共 `extrapolate`。输入 `[0, 1]`、输出 `[10, 20]` 时，在 `1.5` 预计延伸为 `25`、`clamp` 为 `20`、`identity` 为 `1.5`。使用单位、颜色与[原生缓动采样](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedInterpolation.js#L523)重复。
3. 比较 [`Easing`](https://reactnative.dev/docs/easing) 在 `0`、刚大于 `0`、刚小于 `1` 和 `1` 的结果。[`step0` 与 `step1`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/Easing.js#L67)分别在正值和至少一时切换。[贝塞尔](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/bezier.js#L51)将两个 x 控制点限制在 `[0, 1]`。保留属性限幅前过冲。分开检查[除零](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedDivision.js#L48)和模数为零。JS 除法节点给出诊断并返回 `0`。[`diffClamp`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/nodes/AnimatedDiffClamp.js#L55)依赖前次采样。仅凭最终输入无法重现。

<a id="rn78"></a>

## RN78 · 事件与组合

- 比较[滚动驱动位移](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/PressabilityWithNativeDrivers.js#L53)与直接手势。[原生事件绑定](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedEvent.js#L61)要求首个参数的 `nativeEvent` 内有映射。单列监听器时序。解绑、重挂载和替换引用后复查。响应者第二个参数不能替代该原生路径。
- 中断[组合示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/ComposingExample.js#L47)。[顺序执行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedImplementation.js#L347)遇未完成结果停止。并行默认停止兄弟项，除非 `stopTogether=false`。错开执行按索引延迟启动。[循环](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedImplementation.js#L505)默认为 `-1` 和 `resetBeforeIteration=true`。用有界时钟比较 `0`、`1` 和两次循环。取消时保留部分结果。


<a id="rn79"></a>

## RN79 · 布局完成通知可能早于末帧

[`LayoutAnimation`](https://reactnative.dev/docs/layoutanimation)作用于下次布局。先查[禁用路径与回调时序](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/LayoutAnimation/LayoutAnimation.js#L60)，再看[预设](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/LayoutAnimation/LayoutAnimation.js#L133)。缓入缓出请求 `300` ms，线性 `500`，弹簧 `700` 且更新阻尼 `0.4`。[Fabric 解析](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/animations/conversions.h#L167)时记录整体时长及各阶段。[非空阶段对象](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/animations/conversions.h#L64)需类型，创建与删除还需属性。更新跳过属性解析。比较省略、空对象、缺失类型及错误属性。即使 JS 定时器之后触发也保留[解析失败](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/animations/LayoutAnimationKeyFrameManager.cpp#L118)。

[改变父项示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Layout/LayoutAnimationExample.js#L166)整体请求 `300` ms，创建和删除为 `1000`。[回退定时器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/LayoutAnimation/LayoutAnimation.js#L83)从配置起请求 `317` ms。先观察更换父项是否实际创建或删除宿主节点。记录配置时刻、挂载变动、失败、首次完成来源、开始后 `300` 和 `317` 时进度及至 `1000` ms 的剩余变化。定时器触发不能证明原生完成。
