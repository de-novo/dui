[English](../en/flutter-field-uses.md) | 简体中文 | [한국어](../ko/flutter-field-uses.md)

# Flutter 构造输入与字段读取

[使用方统计](flutter-consumers.md) · [注册路径](flutter-values.md) · [字段核查](flutter-field-review.md) · [外部调用方](flutter-sample-uses.md) · [场景](flutter-use-scenarios.md)

逐项跟踪 2,132 个显式公开构造器上 12,968 个形参的标识、实际写入字段及其读取声明。原 12,398 行漏掉 570 个字段形参。单独保留[参数补充资料](flutter-arguments.md)。未注册、未找到读取和省略传参成因不同。

## 追踪值

1. 从显式形参开始，字段形参跟踪到分析器字段，父类形参跟踪到对应形参，重定向工厂按名称或位置跟踪。加入直接传递参数本身的字段初始化和构造调用。相同形参不重复访问。这是直接集合。
2. 加入值的一部分或嵌套调用中引用参数的表达式。分别保留直接与扩展集合。扩展集合含 7,454 个字段上的 13,767 个不同参数字段对。分支或回调可能使值未到达任何字段。
3. 读取指除写入以外的 `B` 引用。复核时依次检查包含该引用的 SDK 声明名称末段。该筛选用于可重复查找复核对象，无法排除复制、比较或诊断的影响。

| 分组 | 末名或前缀 | 仅含所列读取的字段 |
| --- | --- | --- |
| `equality` | `==`, `hashCode`, `compareTo` | 3 |
| `copy` | `copyWith`, `copyWithDefaults`, `merge`, `applyDefaults`, `lerp`, `lerpFrom`, `lerpTo`, `clone` | 5 |
| `diagnostics` | 前缀 `debug _debug toString describeForError` 或准确匹配 `toDiagnosticsNode` | 116 |
| 以上多组 | — | 30 |

扩展集合中 7,168 个字段有其他主体读取，154 个仅有上表读取。余下 132 个中，122 个无主体读取、断言引用或主体写入，9 个有断言引用，1 个有主体写入。[132 个字段](flutter-field-review.md)中有 122 个存在 §notread§ 输入，包含有断言的 9 个及写入的一个。其余 10 个的输入也可达有读取的字段。

## 每个输入的首个匹配路径

| ID | 检查 | 输入 |
| --- | --- | --- |
| `base` | 直接字段有其他主体读取 | 11604 |
| `derived` | 扩展后才有其他主体读取 | 627 |
| `helper` | 仅有上述分组读取，直接字段有依据 | 181 |
| `aux` | 仅扩展后有上述分组读取 | 14 |
| `notread` | 存在字段连接，但均无主体读取 | 153 |
| `body` | 无连接字段，形参本身有主体读取 | 335 |
| `via` | 无连接字段，接收传递的形参有主体读取 | 46 |
| `assert` | 沿形参路径仅有断言使用 | 3 |
| `other` | 无上述依据 | 5 |

| 分组 | Σ | `base` | `derived` | `helper` | `aux` | `notread` | `body` | `via` | `assert` | `other` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `alias` | 7763 | 7495 | 5 | 127 | 2 | 134 | 0 | 0 | 0 | 0 |
| `unclassified` | 4635 | 3548 | 622 | 47 | 12 | 17 | 335 | 46 | 3 | 5 |
| 原采集器 | 12398 | 11043 | 627 | 174 | 14 | 151 | 335 | 46 | 3 | 5 |
| 补充 | 570 | 561 | 0 | 7 | 0 | 2 | 0 | 0 | 0 | 0 |
| 全部 | 12968 | 11604 | 627 | 181 | 14 | 153 | 335 | 46 | 3 | 5 |

## 与注册交叉核对

以[八种注册结果](flutter-values.md)为行，以独立使用方检查为列。`name` 表示接收者拼写匹配，可同时存在派生字段、委托读取或无字段。`checked` 表示未到达字段但有检查，仍可能有其他形参读取。

| 分组 | Σ | `base` | `derived` | `helper` | `aux` | `notread` | `body` | `via` | `assert` | `other` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `name` | 4552 | 4370 | 116 | 16 | 0 | 23 | 23 | 4 | 0 | 0 |
| `declared` | 283 | 280 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 |
| `simple` | 199 | 199 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `derived` | 168 | 32 | 136 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `other-field` | 7404 | 6723 | 375 | 162 | 14 | 130 | 0 | 0 | 0 | 0 |
| `checked` | 34 | 0 | 0 | 0 | 0 | 0 | 31 | 0 | 3 | 0 |
| `other-use` | 323 | 0 | 0 | 0 | 0 | 0 | 281 | 42 | 0 | 0 |
| `no-ref` | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 5 |

§assert§ 和 §other§ 输入组可以逐项核对。构造器可能拒绝或忽略输入，也可能已弃用或当前环境不可用。先检查对应分支再判断相关性。

| ID | 构造器 | 参数 | `G` |
| --- | --- | --- | --- |
| `other` | [`foundation.BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L18) | [`length`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L21) | — |
| `other` | [`foundation.BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L23) | [`length`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L26) | — |
| `other` | [`foundation.BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L23) | [`value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L26) | — |
| `assert` | [`material.AppBarThemeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L389) | [`color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L393) | [414](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) |
| `other` | [`material.YearPicker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1380) | [`initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | — |
| `assert` | [`services.RestorationBucket.empty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L505) | [`debugOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L513) | [516](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L516) |
| `assert` | [`services.RestorationBucket.child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L556) | [`debugOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L567) | [574](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L574) |
| `other` | [`widgets.PlatformSelectableRegionContextMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L29) | [`child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L33) | — |

## 例外含义

| 所属项 | 检查 |
| --- | --- |
| [`BitField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/bitfield.dart#L24) | 保留有效的导入分支。[IO 实现](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13)绑定长度并在填充构造器中计算位值。另一分支的签名为独立标识。不能把它的读取缺失转移给 IO 分支。 |
| [`YearPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) | 已弃用参数不再提供选中月份。检查 `selectedDate`，区分年份选择、回调值和 `CalendarDatePicker` 初始化。 |
| [`PlatformSelectableRegionContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62) | 该 IO 实现在 `build` 抛出异常。即使传入子项也要保留条件可用性。 |
| [`AppBarThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) | 此处 `color` 参与断言，字段由 `backgroundColor` 初始化。[包装层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90)和 [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L496)显式回退到 `color`。分开记录三种操作。 |
| [`RestorationBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L515) | 两个构造器均在断言内写入调试所有者。恢复数据与调试专用赋值分开检查。 |
