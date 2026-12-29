[English](../en/flutter-handoff-operands.md) | 简体中文 | [한국어](../ko/flutter-handoff-operands.md)

# Flutter 比较覆盖与其他操作数

[值路径](flutter-handoffs.md) · [匹配规则](flutter-handoff-fields.md) · [缺失关联](flutter-handoff-limits.md) · [其他操作数](flutter-handoff-operands.md) · [变更追踪](flutter-handoff-cases.md) · [原计数](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

布尔值可先经实参、赋值或局部初始化式再到控制语句。在 [`hs01516`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2214) 处文本高度参与局部布尔值的计算。分别保留空值检查与哨兵值比较。空值跳过第二次比较。此处空值和哨兵值均不覆盖高度。

## 读取同一位置的多个角色

[`01`](../evidence/flutter/3.50.4/handoffs/operands-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/operands-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/operands-03.tsv) · [`04`](../evidence/flutter/3.50.4/handoffs/operands-04.tsv) · [`05`](../evidence/flutter/3.50.4/handoffs/operands-05.tsv) 文件在 `38,475` 个不同对象区间上记录 `43,713` 个角色。`site` 至 `stop` 定位操作，`first` 至 `end` 为其中对象或实际接收者的位置。`type` 记录可解析的对象类型。`13,919` 行也有先前的 [`expression`](flutter-branch-fields.md)。`atom` 指向原比较。`assertion` 标记断言中的 `7,996` 行。

| `family` | `kind` | 行 | 断言外是否作为补充目标 |
| --- | --- | --- | --- |
| `compare` | `eq` · `ne` · `lt` · `gt` · `le` · `ge` | 19,846 | 是。对象为完整比较。 |
| `logical` | `andRight` · `orRight` · `not` | 4,882 · 2,984 · 2,811 | 是。记录短路求值是否跳过右侧。 |
| `argument` | `boolArg` | 4,988 | 是。另查接收形参。 |
| `nullAware` | `spread` · `mapValue` · `cascade` · `cascadeRead` · `cascadeCall` | 12 · 12 · 9 · 10 · 8 | 是。本次扫描无相应 `mapKey` 或 `cascadeIndex`。 |
| `otherValue` | `nullRight` · `assignRight` | 5,856 · 460 | 否。回退表达式在空值检查后提供值。 |
| `call` | `call` | 1,835 | 否。这些是函数表达式调用目标。[调用路径](flutter-handoff-fields.md)独立使用标识符及接收者证据。 |

`formal` 在布尔实参或函数表达式调用有可解析目标时记录它。`refs` 计入相同所有者下的嵌套表达式引用，排除仅模式引用。`inputs` 逐个列出去重后的直接公开形参位置。嵌套操作数可重复引用。无直接位置时仍可能通过存储传递。

## 核对二元比较

六种运算符在[断言与失败操作数](flutter-guards.md)或[分支操作数](flutter-branches.md)中有 `18,984` 处不同匹配。加入 [`comparisons.tsv`](../evidence/flutter/3.50.4/handoffs/comparisons.tsv) 的 `862` 处后，与固定单元中排除元数据和注释后的 `19,846` 个此类二元表达式相符。此统计排除运算符实现、隐式比较与[关系模式](flutter-branch-open.md)。

| 运算符 | 全部 | 新增 |
| --- | --- | --- |
| `eq` | 8,850 | 330 |
| `ne` | 7,186 | 320 |
| `lt` | 1,196 | 59 |
| `gt` | 1,111 | 106 |
| `le` | 568 | 12 |
| `ge` | 935 | 35 |

结合 `first` 与 `second` 各列读取类型、表达式形态、值或绑定、起止点。`dispatch` 标明可确定的运算符目标。新增位置中，`256` 处为其他相等性检查，`224` 处检查空值，`187` 处比较两个非常量数字，`1` 处使用布尔常量，`194` 处有单一数值阈值。比较零和哨兵值时保留操作数类型。

## 独立数值核验

按 `tag` 关联 [`numbers.tsv`](../evidence/flutter/3.50.4/handoffs/numbers.tsv)。从变量所在 `side` 朝 `limit` 读取 `relation`。依序对齐 `samples` 和 `results`。`T` 与 `F` 为数值结果。`x` 表示无穷大外侧无相邻值。整数取前一值、等值和后一值。浮点取最近可表示相邻值，另加正负无穷、负零与 `NaN`。

| 集合 | `int` | `double` | 结果 | 相邻 | 缺失 |
| --- | --- | --- | --- | --- | --- |
| [检查](flutter-guard-fields.md) | 529 | 754 | 6,848 | 2,547 | 17 |
| [分支](flutter-branch-fields.md) | 708 | 1,005 | 9,135 | 3,402 | 24 |
| 新增 | 108 | 86 | 919 | 381 | 7 |
| 合计 | 1,345 | 1,845 | 16,902 | 6,330 | 48 |

`ca53208` 含两个值域，因此 `3,189` 个位置共 `3,190` 行。独立 Dart 计算核对了新增的 `919` 个结果和 `381` 个相邻值。例如 [`hs00038`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/channel_buffers.dart#L570) 对 `0,1,2` 得到 `FTF`。输入仍需满足先前守卫。`hs01516` 中负零等于零，`NaN` 不等于零。另验调用 API 是否允许各样本。
