[English](../en/flutter-implementations.md) | 简体中文 | [한국어](../ko/flutter-implementations.md)

# Flutter 按接收者查找实现

[定位实现](flutter-implementations.md) · [读表](flutter-implementation-fields.md) · [形参变化](flutter-implementation-types.md) · [未读取](flutter-implementation-unread.md) · [外部重写](flutter-implementation-samples.md) · [输入效果对照](flutter-implementation-effects.md) · [接收者用例](flutter-implementation-cases.md) · [值传递](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**先确定接收者，再应用形参规则。** 同一 `handleEvent` 接口接收一般命中测试项。对盒与条片，选中方法要求不同类型的测试项。这些是静态候选路径。实际观测事件还需确认接收者及命中结果。

| 接收者 | 查询 | 接口 | 选中声明 | 形参 2 |
| --- | --- | --- | --- | --- |
| `RenderFlex` [`sdk30254`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L365) | `lookups-07` | `im03749` [`sdk30908`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3975) | `im03748` [`sdk29892`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3138) | `ic04731` · `BoxHitTestEntry` |
| `RenderSliverList` [`sdk32418`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L15) | `lookups-10` | `im03749` [`sdk30908`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3975) | `im05148` [`sdk32228`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1886) | `ic04733` · `SliverHitTestEntry` |

将选定的 `im` 关联到 `members`。在 `positions` 的 `ic` 行中读取第二个形参。两行都标为 `narrower` 且标出协变。按[接收者用例](flutter-implementation-cases.md)验证事件传递。对缺少[值路径](flutter-handoffs.md)的输入，从 `unread` 追踪其他接收者或存储字段引用。

## 共享证据

| 集合 | 行 | 文件 | 用途 |
| --- | --- | --- | --- |
| `unread` | 2,176 | [`unread.tsv`](../evidence/flutter/3.50.4/implementations/unread.tsv) | 为每个无使用路径的输入归类。 |
| `alternatives` | 22,262 | [`01`](../evidence/flutter/3.50.4/implementations/alternatives-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/alternatives-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/alternatives-03.tsv) | 公开形参在其他实现上的对应，含以前已匹配输入。 |
| `storage` | 401 | [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv) | `30` 个构造位置的字段候选与所有已记录的上级使用。 |
| `samples` | 4,449 | [`samples.tsv`](../evidence/flutter/3.50.4/implementations/samples.tsv) | 示例及测试具体方法的形参位置。 |
| `owners` | 3,918 | [`owners.tsv`](../evidence/flutter/3.50.4/implementations/owners.tsv) | 含私有类型的 SDK 接口所有者。 |
| `lookups` | 138,948 | [`01`](../evidence/flutter/3.50.4/implementations/lookups-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/lookups-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/lookups-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/lookups-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/lookups-05.tsv) · [`06`](../evidence/flutter/3.50.4/implementations/lookups-06.tsv) · [`07`](../evidence/flutter/3.50.4/implementations/lookups-07.tsv) · [`08`](../evidence/flutter/3.50.4/implementations/lookups-08.tsv) · [`09`](../evidence/flutter/3.50.4/implementations/lookups-09.tsv) · [`10`](../evidence/flutter/3.50.4/implementations/lookups-10.tsv) · [`11`](../evidence/flutter/3.50.4/implementations/lookups-11.tsv) · [`12`](../evidence/flutter/3.50.4/implementations/lookups-12.tsv) · [`13`](../evidence/flutter/3.50.4/implementations/lookups-13.tsv) · [`14`](../evidence/flutter/3.50.4/implementations/lookups-14.tsv) · [`15`](../evidence/flutter/3.50.4/implementations/lookups-15.tsv) · [`16`](../evidence/flutter/3.50.4/implementations/lookups-16.tsv) | 接口、继承具体候选及分析器查询。 |
| `members` | 38,904 | [`01`](../evidence/flutter/3.50.4/implementations/members-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/members-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/members-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/members-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/members-05.tsv) | 声明、访问方向及类型替换后的签名。 |
| `parameters` | 22,351 | [`01`](../evidence/flutter/3.50.4/implementations/parameters-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/parameters-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/parameters-03.tsv) | 上述成员的形参位置，含生成的设置器。 |
| `overrides` | 10,142 | [`01`](../evidence/flutter/3.50.4/implementations/overrides-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/overrides-02.tsv) | 保留重复的直接重写证据。 |
| `routes` | 101,578 | [`01`](../evidence/flutter/3.50.4/implementations/routes-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/routes-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/routes-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/routes-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/routes-05.tsv) · [`06`](../evidence/flutter/3.50.4/implementations/routes-06.tsv) · [`07`](../evidence/flutter/3.50.4/implementations/routes-07.tsv) · [`08`](../evidence/flutter/3.50.4/implementations/routes-08.tsv) · [`09`](../evidence/flutter/3.50.4/implementations/routes-09.tsv) · [`10`](../evidence/flutter/3.50.4/implementations/routes-10.tsv) · [`11`](../evidence/flutter/3.50.4/implementations/routes-11.tsv) · [`12`](../evidence/flutter/3.50.4/implementations/routes-12.tsv) | 具体接收者对应的上级声明。 |
| `comparisons` | 12,171 | [`01`](../evidence/flutter/3.50.4/implementations/comparisons-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/comparisons-02.tsv) | 有方向的函数类型比较。 |
| `positions` | 10,007 | [`01`](../evidence/flutter/3.50.4/implementations/positions-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/positions-02.tsv) | 已配对、新增及未匹配形参。 |
| `more-targets` | 48 | [`more-targets.tsv`](../evidence/flutter/3.50.4/implementations/more-targets.tsv) | 额外外部标识。 |
| `more-sources` | 9 | [`more-sources.tsv`](../evidence/flutter/3.50.4/implementations/more-sources.tsv) | 额外 Dart 源文件。 |

## 可给出候选的查询

`3,918` 个所有者包括 `3,107` 个非抽象类、`303` 个枚举。`377` 个抽象类、`105` 个混入与 `26` 个扩展类型只保留为类型上下文，其 `18,514` 行标为 `typeOnly`。`3,410` 个具体类型共有 `120,434` 条实例查询，含私有所有者。下方两列按成员可见性拆分。

| `status` | 公开 | 私有 | 含义 |
| --- | --- | --- | --- |
| `local` | 22,614 | 8,945 | 相同成员记录与所有者。 |
| `inherited` | 63,623 | 24,690 | 同一成员记录来自不同所有者。 |
| `other` | 204 | 0 | 查询选中另一声明，核对形参与主体变化。 |
| `abstract` | 19 | 0 | 分析器返回抽象目标。检查[缺失方法处理](flutter-implementation-cases.md)。 |
| `noLookup` | 0 | 339 | 仅私有名称。`303` 项为枚举名称字段，`36` 项涉及其他所有者。保留未解析状态。 |
| 合计 | 86,460 | 33,974 | 另查[导出可见性](flutter-access-paths.md)。 |

`204` 处差异涉及 `181` 个所有者，其中方法 `189` 个、获取器 `11` 个、设置器 `4` 个。均选择继承的实现。`157` 处为 `handleEvent`，包括盒路径 `119` 处与条片路径 `38` 处。这些数字仅衡量查询身份。未确认实际执行路径、样式转换或绘制成功。
