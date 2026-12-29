[English](../en/flutter-fixtures.md) | 简体中文 | [한국어](../ko/flutter-fixtures.md)

# Flutter 输入的样例证据

[按界面影响选择对照](flutter-screen-effects.md) · [规则和上下文](flutter-screen-fields.md)

[间接匹配](flutter-fixture-joins.md) · [写入与别名](flutter-fixture-style.md) · [474 条路径](flutter-fixture-cases.md) · [待查 431 项](flutter-fixture-followup.md)

[dui `407ff46a8`](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528) · [Flutter `3.50.4`](flutter-audit.md)

**从表中查找可审查的样例。** 对照[未直接转换的 905 条路径](flutter-declarations.md)与样式、内容和周围条件案例。461 条在 `proves` 中列名，另有 13 条仅作为结构化输入出现，431 条需要其他起点。这里审查的是存档样例，未运行转换器、应用或测试。

## 记录范围

扫描[样式](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles)、[内容](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content)和[周围条件](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings)目录下的 83 个 JSON 文件。选出含 Flutter 平台或输入前缀的八个文件。文件代码后的序号从一开始。`SM` 采用原始混合平台的行号 `782–1301`。这些定位符不新增[场景 ID](flutter-scenario-index.md)。

| ID | 文件 | 案例 | 指针 | 标签 | 去重 | `unconverted` |
| --- | --- | --- | --- | --- | --- | --- |
| SC | [`native-surroundings/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json) | 316 | 352 | 352 | 344 | 298 |
| SE | [`native-surroundings/flutter-edit-scroll.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json) | 15 | 18 | 18 | 18 | 0 |
| SF | [`native-surroundings/flutter-font-settings.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-font-settings.json) | 166 | 166 | 166 | 166 | 0 |
| SP | [`native-surroundings/flutter-text-paint.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-text-paint.json) | 3 | 3 | 3 | 3 | 0 |
| CC | [`native-content/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json) | 274 | 515 | 520 | 476 | 163 |
| CW | [`native-content/flutter-words.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter-words.json) | 43 | 120 | 120 | 120 | 0 |
| ST | [`native-styles/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json) | 15 | 0 | 0 | 0 | 0 |
| SM | [`native-styles/samples.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json) | 520 | 0 | 0 | 0 | 0 |
| — | 合计 | 1,352 | 1,174 | 1,179 | 1,126 | 461 |

存档 JSON 中 `1,174` 个位置均可解析。周围条件从案例根开始，内容从 `widget` 开始。按 `/` 拆分，案例内数组下标从零开始。空路径选中整个组件。[CC6](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L29) 和 [CC61](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L304) 中有两个位置的标签列表为空。五个位置各有两个名称，一个位置有三个名称。先按位置计标签，再按完整写法去重。六个非空文件标签集互不相交。

## 区分证据

| 符号 | 此版本中的含义 |
| --- | --- |
| M | 同一案例既有命名标签又有输入写法。核查确切参数、实例与输出。 |
| D | 两者均有，但只在不同案例出现。不可合并为一次观测。 |
| P | 精确输入搜索仅有标签。核查嵌套值、所有者、其他构造或派生效果。 |
| I | 仅有输入。依赖项可参与处理而没有专门断言。 |
| A | 两者均无，但按当前前提可进入[别名对照](flutter-fixture-style.md)。 |
| – | 均无上述线索。检查其他测试代码、生成组合、SDK 调用方及原版证据。 |

## 核对样式登记表

| 集合 | M | D | P | I | A | – | 合计 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `linked` | 238 | 0 | 0 | 346 | 1,947 | 37 | 2,568 |
| `bundles` | 0 | 0 | 0 | 17 | 0 | 201 | 218 |
| `noWrites` | 3 | 0 | 0 | 4 | 42 | 0 | 49 |
| `unconverted` | 393 | 3 | 65 | 13 | 0 | 431 | 905 |
| 总计 | 634 | 3 | 65 | 380 | 1,989 | 669 | 3,740 |

按[原因](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native-inputs/flutter.v1.json#L6233)拆分 `905` 个未转换写法如下。`218` 条[独立规则路径](flutter-migration.md)包括在内。上面的 `218` 条[组合路径](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native-inputs/flutter.v1.json#L5521)与其互不重叠。

| 集合 | M | D | P | I | A | – | 合计 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `surroundings` | 259 | 0 | 32 | 0 | 0 | 0 | 291 |
| `element` | 102 | 3 | 26 | 0 | 0 | 0 | 131 |
| `context` | 29 | 0 | 7 | 0 | 0 | 51 | 87 |
| `component` | 1 | 0 | 0 | 1 | 0 | 118 | 120 |
| `not-visual` | 1 | 0 | 0 | 12 | 0 | 262 | 275 |
| `resource` | 1 | 0 | 0 | 0 | 0 | 0 | 1 |

## 复现输入搜索

1. 构造 [3,740 个写法的集合](flutter-model.md)。移除样式 ID 的前缀 `Flutter/` 后精确比较。名称取 `proves` 中的字符串或各个数组成员。保留类型标签等外部名称。1,126 个名称中 702 个在登记集内，424 个在外。
2. 取样式事实或样本的 `input` 以及样本 `with` 中的名称。周围条件取每个 `facts` 或 `around` 元组首项。在元组值、样式值和内容 `widget` 内递归遍历对象与数组。保留显式 `api` 字符串，将字符串 `type` 与其 `arguments` 对象的每个直接键用点连接。保留命名构造写法。
3. 此输入搜索排除 `proves`、预期输出、偶合字符串、无类型键及生成器补充的输入。先对案例与路径对去重，再按案例连接标签。1,739 个输入写法中 1,017 个在登记集内，722 个在外。外部名称仍可影响画面。
4. 对余下名称检查[别名条件](flutter-fixture-style.md)，其余保留到[后续源码检查](flutter-fixture-followup.md)。表中排除测试代码直接编写的输入、动效轨迹、控件测量与[宿主存档](flutter-host-evidence.md)。这些证据回答不同问题。

## 验证工具可判定的范围

| 来源 | 对照 | 局限 |
| --- | --- | --- |
| [`CC` · `CW`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.test.mjs#L11) | 将转换内容与 `gives` 比较。[转换器](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L22)的样式回调返回空结果。[指针测试](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.test.mjs#L37)检查位置存在及末尾名称非空。 | [整个组件](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L65)检查控件可表达位置或子内容。[字段对照](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L79)还需替换或移除字段后有可表达的差异。先核查未解结果。 |
| [`SC` · `SE` · `SF` · `SP`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings.test.mjs#L10) | [重新计算](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings-proofs.mjs#L37)样式、部位、状态或绘制命令，对照 `gives`。[移除](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings-proofs.mjs#L66)所指位置后须有变化。 | 逐项移除周围依赖，缺失应产生未解结果。仅命令变化不能验证像素。 |
| [`ST`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert.test.mjs#L499) · [`SM`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L348) | 对照有序属性与值及未解数，或选择样本部位。[Rust 测试](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-core/tests/native_style_fixtures.rs#L55)检查存档模型值。 | 独立验证来源胜出值、单位、状态、输出和实际 CLI 接入。重放前核查[省略的辅助输入](flutter-fixture-style.md)。 |
