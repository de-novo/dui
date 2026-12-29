[English](../en/flutter-fixture-style.md) | 简体中文 | [한국어](../ko/flutter-fixture-style.md)

# Flutter 样式样本及别名对照

要在 SDK 中重放，先查[520 行样本值](flutter-sample-values.md)、[对照步骤](flutter-sample-controls.md)和[全部 2,251 个别名的值类型](flutter-alias-types.md)。

[范围与计数](flutter-fixtures.md) · [间接匹配](flutter-fixture-joins.md) · [474 条路径](flutter-fixture-cases.md) · [待查 431 项](flutter-fixture-followup.md)

[dui `407ff46a8`](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528) · [Flutter `3.50.4`](flutter-audit.md)

先用[转换登记表](flutter-conversion.md)确定可能的写入。样本描述一种输入组合。归因之前需核对生成器补充的输入，并与仅移除一个输入的对照组比较。以下静态核对存档输入和验证工具条件，没有新的执行或渲染结果。

## 核对 520 个样式行

[样式样本](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json)中 Flutter 的 520 行有 352 个不同输入。另有 520 条[宿主判定记录](flutter-model.md)，须分开处理。[清单读取器](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/tools/check/src/inventory/evidence.rs#L208)在 `unresolved` 为正时跳过整行。保留 `kind` 为字符串且不同于 `unresolved` 的属性及全局从一开始的案例编号。[联合查询](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/tools/check/src/inventory/evidence.rs#L282)输入与属性。

| 行 | 存档输出 | 查询结果 |
| --- | --- | --- |
| 508 | 非空且 `unresolved = 0` | 866 处、665 个不同输入属性对、343 个输入、198 个属性。 |
| 6 | 为空且 `unresolved = 0` | 均属于无直接写入的定义，没有属性可索引。 |
| 3 | [SM1018](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26775) · [SM1144](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29739) · [SM1153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29875) | `magnification = 1.5`，每行 `lensMagnification` 一项已解一项未解。查询时两者均省略。 |
| 3 | [SM1021](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26825) · [SM1147](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29789) · [SM1156](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29925) | `perspective = 1.5`，每行样式为空且一项未解。另行检查有效范围。 |

将余下属性与[登记的 8,474 对](flutter-model.md)比较。先匹配主输入，再匹配 `with` 中记录的输入，余下单独调查。622 个直接匹配只描述这个文件，其他测试及生成别名可涉及更多组合。此处文件中见到的 198 个属性名称没有 `fillLayers` 和 `scrollbarInsetStart`。

| 首个匹配来源 | 出现次数 | 不同组合 |
| --- | --- | --- |
| 主输入 | 792 | 622 |
| `with` | 68 | 37 |
| 其他 | 6 | 6 |
| 总计 | 866 | 665 |

## 重建其余六对的条件

[辅助输入](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L305)在主输入之前进入[生成事实](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L330)。[存储行](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L356)只在 `with` 中保留 `others`。涉及的九个 Flutter 样本都没有 `with`。重放时按[输入定义](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json)补全缺失前提。

| 行 | 主输入 | 生成的上下文 | 附加属性 |
| --- | --- | --- | --- |
| [SM884](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L23511) | `material.Material.surfaceTintColor` | `Material.color` = `255/255/255/255`, `Material.elevation` = `2 dp` | `elevationLight`, `elevation` |
| [SM963](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L25358) | `painting.BoxDecoration.shape` | `SizedBox.width` = `40 dp`, `SizedBox.height` = `40 dp` | `width`, `height` |
| [SM993](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26012) | `painting.TextStyle.height` | `TextStyle.leadingDistribution` | `leadingDistribution` |
| [SM1249](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L32173) | `widgets.Text.overflow` | `Text.maxLines` | `maxLines` |

[SM795](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L21286)、[SM1018](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26775)、[SM1144](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29739) 和 [SM1153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29875) 还要保留 `useMagnifier`，[SM984](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L25781) 保留设为 `Inter` 的 `fontFamily`。对照组只移除主输入，保留方向、单位、目标、父节点、顺序及辅助输入。选择后比较值。另查样式样例中的方向缺失（[ST2](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L64)）、保持尺寸的可见节点（[ST8](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L544)）及零宽实线边（[ST15](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L726)）。方向缺失、有意空样式与部分转换应分别判定。

未解的透视行使用的值超出[渲染对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L168)、[滚动视图](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L604)与[视口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L1032)构造断言范围。将它们保留为负例。启用断言时，将 `0`、[默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L193) `0.003`、`0.01` 和 `1.5` 与 `0 < perspective ≤ 0.01` 对照。另记发布模式行为。在有效透视和固定项尺寸下，设 `magnification = 1.5`，比较 `useMagnifier` 关闭与开启。先检查两次写入，再判定胜出值。

## 无直接写入的定义及组合

六个定义及其 43 个别名没有直接写入项。将所选值与链接定义的完整 `noEffect` 列表对照。其中三条路径还标有周围条件。选择控件及图标缩放见 [SE1](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L4)、[SC78](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L81) 和 [SC79](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L82)。

| 定义 | 别名 | `noEffect` | 案例 | 存储值 |
| --- | --- | --- | --- | --- |
| [`widgets.DecoratedBox.position`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L14859) | 4 | 1 | [SM1080](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L28489) | `background` |
| [`widgets.EditableText.selectionControls`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15081) | 0 | 8 | [SM1105](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29012) | `materialTextSelectionControls` |
| [`widgets.Flex.textBaseline`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15265) | 8 | 1 | [SM1119](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29259) | `alphabetic` |
| [`widgets.Icon.applyTextScaling`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15367) | 1 | 1 | [SM1124](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29366) | `false` |
| [`widgets.Image.repeat`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15506) | 3 | 1 | [SM1135](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29582) | `noRepeat` |
| [`widgets.ScrollView.clipBehavior`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L16294) | 27 | 3 | [SM1212](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31225) | `hardEdge` |

63 组的 218 个组合输入中，有 13 组的 17 个出现在内容参数里。218 个输入均未被 `proves` 命名。从每条路径提供的首个案例跟踪对象内实际读取的字段及[有效主题](flutter-themes.md)。

| 输入 | 组 | 首例 |
| --- | --- | --- |
| `cupertino.CupertinoApp.theme` | `cupertino.CupertinoThemeData` | [CC139](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L694) |
| `cupertino.CupertinoTheme.data` | `cupertino.CupertinoThemeData` | [CC141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L704) |
| `material.BottomNavigationBarTheme.data` | `material.BottomNavigationBarThemeData` | [CC160](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L799) |
| `material.CheckboxTheme.data` | `material.CheckboxThemeData` | [CC89](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L444) |
| `material.InputDecorationTheme.data` | `material.InputDecoration` | [CC102](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L509) |
| `material.ListTileTheme.data` | `material.ListTileThemeData` | [CC97](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L484) |
| `material.MaterialApp.darkTheme` | `material.ThemeData` | [CC153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L764) |
| `material.MaterialApp.theme` | `material.ThemeData` | [CC137](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L684) |
| `material.ProgressIndicatorTheme.data` | `material.ProgressIndicatorThemeData` | [CC115](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L574) |
| `material.RadioTheme.data` | `material.RadioThemeData` | [CC91](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L454) |
| `material.SliderTheme.data` | `material.SliderThemeData` | [CC107](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L534) |
| `material.SwitchTheme.data` | `material.SwitchThemeData` | [CC94](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L469) |
| `material.TextField.decoration` | `material.InputDecoration` | [CC52](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L259) |
| `material.Theme.data` | `material.ThemeData` | [CC95](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L474) |
| `material.ThemeData.cupertinoOverrideTheme` | `cupertino.NoDefaultCupertinoThemeData` | [CC140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L699) |
| `material.ThemeData.snackBarTheme` | `material.SnackBarThemeData` | [CC117](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L584) |
| `widgets.MediaQuery.data` | `widgets.MediaQueryData` | [CC263](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L1314) |

## 别名对照条件

[别名测试](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L42)查找每个 `as` 定义的样本，使用 `direction = ltr`、已有父节点、存档值及 `with` 输入。2,251 个别名中 2,245 个有定义样本。7,556 个组合中，[目标和状态条件](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L58)排除带 `with` 的 25 个别名的 65 个组合。余下 7,491 个候选对照涉及 2,220 个别名，其中 2,177 个有目标，43 个无写入。这 2,220 个中有 1,989 个在八个文件里既无标签也无精确输入。

[检查](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L62)所选目标、状态和样式。`selectedText` 比较会移除选区高亮条件。测试阈值 `> 1500` 按各平台合计。没有对照的 31 个别名中，六个没有样本，25 个受条件限制而失去全部样本。这 25 个中六个在这些文件内另有显式输入。

| 别名 | `as` | 跳过行 | 输入 |
| --- | --- | --- | --- |
| `cupertino.CupertinoScrollbar.thicknessWhileDragging` | `widgets.RawScrollbar.thickness` | 4 | — |
| `material.CarouselView.itemExtent` | `widgets.ListView.itemExtent` | 2 | [SC154](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L157) |
| `material.MaterialGap.size` | `widgets.ListView.itemExtent` | 2 | — |
| `material.ReorderableListView.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `material.Scrollbar.thickness` | `widgets.RawScrollbar.thickness` | 4 | [SE14](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L17) |
| `material.ScrollbarThemeData.minThumbLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `material.ScrollbarThemeData.thickness` | `widgets.RawScrollbar.thickness` | 4 | — |
| `material.StepStyle.gradient` | `painting.BoxDecoration.gradient` | 0 | — |
| `material.TabBarView.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | — |
| `painting.ShapeDecoration.gradient` | `painting.BoxDecoration.gradient` | 0 | — |
| `rendering.RenderSliverFillViewport.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverFillViewport.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | — |
| `rendering.RenderSliverFixedExtentBoxAdaptor.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverFixedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverPersistentHeader.maxExtent` | `widgets.ListView.itemExtent` | 2 | [SC89](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L92) |
| `rendering.RenderSliverVariedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio` | `rendering.SliverGridDelegateWithFixedCrossAxisCount.childAspectRatio` | 1 | — |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent` | `rendering.SliverGridDelegateWithFixedCrossAxisCount.mainAxisExtent` | 2 | — |
| `widgets.IconThemeData.fill` | `widgets.Icon.fill` | 0 | — |
| `widgets.IconThemeData.grade` | `widgets.Icon.grade` | 0 | — |
| `widgets.IconThemeData.opticalSize` | `widgets.Icon.opticalSize` | 0 | — |
| `widgets.IconThemeData.weight` | `widgets.Icon.weight` | 0 | — |
| `widgets.RawScrollbar.minOverscrollLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ReorderableList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `widgets.ScrollbarPainter.minLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ScrollbarPainter.minOverscrollLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ScrollbarPainter.thickness` | `widgets.RawScrollbar.thickness` | 4 | [SE15](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L18) |
| `widgets.SliverFillViewport.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | [SC86](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L89) |
| `widgets.SliverFixedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `widgets.SliverPersistentHeaderDelegate.maxExtent` | `widgets.ListView.itemExtent` | 2 | [SC90](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L93) |
| `widgets.SliverReorderableList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |

## 独立移除对照

[Rust 示例](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/main.rs#L21)使用生成事实。为在不运行时估计候选数，假设存档样本与当前生成器的主输入及重复次数相同。取每个生成行的最后一个事实，以及[复合输入](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L29)中 Flutter 的 14 行共 31 个位置。为每个[有目标的输入](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/inputs.rs#L28)收集该写法以及别名定义 ID 的模板。仅在指定位置[替换](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/inputs.rs#L152)为待测写法。

| 分组 | 路径 | 样本模板 | 复合模板 | 合计 |
| --- | --- | --- | --- | --- |
| 定义 | 360 | 514 | 24 | 538 |
| 别名 | 2,208 | 7,513 | 85 | 7,598 |
| 总计 | 2,568 | 8,027 | 109 | 8,136 |
| 其中 `–` | 37 | 49 | 18 | 67 |

依此假设，2,568 条连接路径各有至少一个候选。无[样例线索](flutter-fixtures.md)的 37 条包括 12 个定义、六个缺样本别名和 19 个被别名条件排除的路径。前 18 条需复合模板，其余 19 条可用 49 个样本模板进行移除对照。此 Flutter 目标集合中没有组合、无写入或未转换路径。

| 路径 | 模板来源 | 数量 |
| --- | --- | --- |
| `cupertino.CupertinoScrollbar.thicknessWhileDragging` | [SM1205](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31019) · [SM1206](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31042) · [SM1207](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31065) · [SM1208](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31088) | 4 |
| `material.MaterialGap.size` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `material.ReorderableListView.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `material.ScrollbarThemeData.minThumbLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `material.ScrollbarThemeData.thickness` | [SM1205](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31019) · [SM1206](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31042) · [SM1207](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31065) · [SM1208](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31088) | 4 |
| `material.StepStyle.gradient` | [`33`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L33) | 1 |
| `material.TabBarView.viewportFraction` | [SM1179](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30325) · [SM1180](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30347) | 2 |
| `painting.DecorationImage.alignment` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.colorFilter` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.fit` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.image` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.invertColors` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.opacity` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.repeat` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.scale` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.ShapeDecoration.gradient` | [`33`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L33) | 1 |
| `rendering.RenderSliverFillViewport.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverFillViewport.viewportFraction` | [SM1179](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30325) · [SM1180](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30347) | 2 |
| `rendering.RenderSliverFixedExtentBoxAdaptor.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverFixedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverVariedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio` | [SM1028](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26924) | 1 |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent` | [SM1033](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L27193) · [SM1034](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L27216) | 2 |
| `widgets.Icon.fill` | [`37`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L37) | 1 |
| `widgets.Icon.grade` | [`38`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L38) | 1 |
| `widgets.Icon.opticalSize` | [`39`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L39) | 1 |
| `widgets.Icon.weight` | [`40`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L40) | 1 |
| `widgets.IconThemeData.fill` | [`37`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L37) | 1 |
| `widgets.IconThemeData.grade` | [`38`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L38) | 1 |
| `widgets.IconThemeData.opticalSize` | [`39`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L39) | 1 |
| `widgets.IconThemeData.weight` | [`40`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L40) | 1 |
| `widgets.RawScrollbar.minOverscrollLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.ReorderableList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `widgets.ScrollbarPainter.minLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.ScrollbarPainter.minOverscrollLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.SliverFixedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `widgets.SliverReorderableList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |

按属性、部位、状态及条件[对照](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/output.rs#L46)胜出值。[排除](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/output.rs#L63)完整输入结果有缺口、未登记属性、未变的胜出值及已识别常量默认值。常规输入只需[一个被接受的变化](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/main.rs#L75)即可完成判定。要判定属性及状态支持需分别记录对照。计数无法验证 8,474 对，也未运行[应用路径](flutter-traces.md)。
