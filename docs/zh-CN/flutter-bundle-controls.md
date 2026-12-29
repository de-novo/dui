[English](../en/flutter-bundle-controls.md) | 简体中文 | [한국어](../ko/flutter-bundle-controls.md)

# Flutter 绘制前的选择

[结果](flutter-bundles.md) · [界面案例](flutter-bundle-cases.md) · [其他 UI 输入](flutter-bundle-extra.md) · [表格说明](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

沿同一画面从[组件输入](flutter-widget-runs.md)追踪到[输出](flutter-model.md)。此处说明固定版本的现有映射和证据工具。单独检查[产品接入](flutter-migration.md)。以下阶段均不能证明交付的 CLI 选择或绘制了某值。

## 哪个对象可提供字段

[`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) · [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) · [`receivers`](../evidence/flutter/3.50.4/bundles/receivers.tsv) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv)

| `action` | 起点 | 所需证据 |
| --- | --- | --- |
| `direct` | 109 | 声明类型相同。有效字段仍可能未出现在所给记录中。 |
| `present` | 72 | 要求非空值。合并前比较省略与显式空值。 |
| `subtype` | 2 | `MenuBarThemeData` 提供 `MenuThemeData` 成员。保留实际菜单栏接收者。 |
| `guard` | 23 | `18 Decoration` 与 `5 SliverGridDelegate` 声明在假设 `BoxDecoration` 或固定列数前需有具体类型证据。 |
| `cross` | 6 | 把 `InputDecorationThemeData` 投向 `InputDecoration` 时，所需 `39` 项各有 `28` 项相同、`6` 项仅目标可空、`5` 项缺失。对实际字段[应用默认值](flutter-bundle-cases.md)。 |
| `data` | 2 | `fr0251` 和 `fr1953` 需要主题的 `data`。先检查原始对象。 |
| `resolve` | 3 | `fr0092`、`fr1610`、`fr1630` 需要状态解析。导航结果可为空。 |
| `value` | 1 | `fr3156` 先读取该帧 `Animation.value`，再检查装饰类型。 |

直接投影缺少 `241` 个成员查询。显式解包后减至 `207` 个。`165` 个具体接收者比较中，`64` 个类型相同、`90` 个较窄、`11` 个无关。`2,332` 个成员检查有 `2,000` 个相同、`158` 个仅目标可空、`115` 个较窄、`58` 个缺失及 `1` 个不兼容（`fb152`）。这些是可选项统计。应用还可能提供自己的子类型。

## 控件与实参选择

1. [控件选择](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/controls.mjs#L135)调用[类型适配器](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/flutter.mts#L99)。检查种类、准确接收者、实参、图标、标签与装饰移除。[滑块](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/sliders.rs#L135)区分单滑块与区间。[Cupertino 按钮](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/cupertino.rs#L14)单独选择尺寸与颜色。
2. [Material 接收者](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L44)限制可用的按钮、纸片或字段主题。先查最近的完整主题，再查[各状态所选值](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L390)。同层后项可替换前项。分开追踪标签合并、选择纸片专用次标签、图标颜色提升和类型化边框。状态未激活时也保留外层对象错误。
3. 在[转换工具](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/scripts/platforms/convert.mjs#L136)中先检查展开前的周边事实。[输入处理](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/inputs.mts#L123)依次解析、构造和展开。[状态常量处理](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/inputs/named.rs#L24)识别 `WidgetStatePropertyAll`、`MaterialStatePropertyAll` 及两种 `.all` 形式。检查成员何时成为独立事实。该操作本身无法运行任意解析器。
4. [展开](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/inputs/bundles.rs#L115)从深度 `0` 开始。匹配组合且值为无单位对象时，在深度不超过 `8` 时下探。依次取传入 `on`、局部目标、定义目标和首次 `inner`。非空部位与状态分别用 `/` 连接。表格从无外部限定的条件开始。父级错误优先于子项错误。
5. 这里跳过带 `value: null` 的包装成员。`118` 个不同末端定义均未要求 `nullResets` 或 `groupUnresolved`。比较成员缺省、裸空值、缺少 `value` 的对象与有效包装中的显式空值。保留先前验证错误。[分组](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/resolution/targets.rs#L16)按部位和状态精确匹配。显式输入仅覆盖相同输入与目标的样式值。检查斜线边界处的上级部位。

## 路径汇合时

[`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) · [`controls`](../evidence/flutter/3.50.4/bundles/controls.tsv) · [`states`](../evidence/flutter/3.50.4/bundles/states.tsv) · [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv)

固定根、部位与状态后，`168` 组重复末端输入，`304` 组重复定义。每条路径内按属性去重共 `47,760` 个候选。其中 `10,107` 个落入 `4,647` 个重复组，涉及 `180` 个根的 `3,544` 条路径。先查实际值、顺序、状态、组件、层次与范围，再判断是否竞争写入。

[状态属性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L168)需记录实际集合。`2,575` 条路径以状态属性结束，`200` 条需在中途解析。组合内登记的 `78` 个状态属性返回值均可为空。分别记录结果与后备值。没有状态标签的路径也可能在按下时改变。

[部位查询](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/content/parts/mod.rs#L204)优先查已登记输入，未知时使用部位名称。特定状态键可替代基础查询。保持合成部位和状态相同，以外层路径核对获得 `423` 条候选路径、`75` 条规则。单独提供末端输入则为 `1,419` 条路径、`185` 条规则。并集在 `37` 种控件中使用 `201` 个键。检查实际到达的路径以及整体样式、部位、项、目标与状态是否保留。两项实验有重叠。

以[控件状态](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-core/src/source_model/control.rs#L85)和[状态过滤](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/content/parts/state.rs#L42)核对词汇。`8,550` 条为空，`564` 条可识别且无短暂状态，`184` 条含短暂状态，`2,320` 条含其他词。后一组中 `2,216` 条含 `dark`。核对状态前先选环境。按字段复合条件检查 `focusedError`，滚动后检查 `scrolledUnder`，布局后检查大小或溢出条件。`collapsed` 映为 `!expanded` 或 `dragged` 映为 `pressed` 时保留原词。过滤可能提前终止、等待短暂状态或保留未定部位。
