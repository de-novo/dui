[English](../en/flutter-record-fields.md) | 简体中文 | [한국어](../ko/flutter-record-fields.md)

# Flutter 源码记录字段

[全部声明表](flutter-records.md) · [清单判定](flutter-roles.md) · [未定效果](flutter-use-gaps.md)

[dui `4c1b3ecc1`](https://github.com/de-novo/dui/tree/4c1b3ecc1c96b51a2786585e7e941bec8e514c62) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

从[原始读取结果](flutter-audit.md)出发，连接[制表符分隔文件](flutter-records.md)。源码位置从一开始。例如 `u339:646C16` 表示单元 `u339` 的第 `646` 行、第 `16` 列。声明可从文档注释或注解开始。引用位置是消费文件中的标记。横线表示本次对照无记录。

[源文件](../evidence/flutter/3.50.4/sources.tsv)在各集合内按原始路径排序。`u` 覆盖 714 个 SDK 单元，`e` 覆盖 581 个官方示例单元，`t` 覆盖 998 个官方测试单元。每项有固定 Flutter 提交中的路径、行数、源码字节的 SHA-256 和源码链接。将 `bin/cache/pkg/sky_engine/lib/ui/` 定位到 `engine/src/flutter/lib/ui/`。

| 字段 | 含义 |
| --- | --- |
| `id` · `path` · `form` · `site` | 本版按 `id` 连接。通过源文件表与行列恢复原始标识。`form` 省略公共前缀 `dart-`。 |
| `parent` | 形参指向声明构造，成员指向声明类型。沿两步区分同一所有者下的构造。 |
| `exported` · `mobile` | [导出证据](flutter-index.md)及[文件可达性](flutter-mobile-scope.md)分别标记。在使用处重查可见性与平台分支。 |
| `area` · `inventory` · `reason` · `review` | 依次为[源码区域](flutter-areas.md)、保留的[读取判定及原因](flutter-roles.md)以及解析类型对应的有序审查项。已证明效果另记。 |
| `type` | 可调用项记录分析器显示签名，取值器记结果，设值器记输入，字段和形参记值类型。类记录声明种类，别名记录读取到的目标类型。顺序、必填参数、默认值及约束见[形参位置](flutter-arguments.md)。 |
| `trace` · `field` | 按[参数审查](flutter-values.md)追踪。另沿初始化形式和父构造参数传递链查找。终点字段在 9,712 例中为另一读取 ID，在 200 例中为读取范围外的源码位置。2,486 例中此链无字段。核查其他初始化及[转发](flutter-field-uses.md)。 |
| `registration` · `receivers` | 选中此声明的现有[样式判定](flutter-declarations.md)及接收者写法。多对一时单独检查原始接收者。保留[别名](flutter-alias-types.md)。 |

## 引用证据

按[引用分析](flutter-consumers.md)核对标记、元素种类及形参所有者。逐条计记录的引用。`first` 按表格顺序取首个非空类别，与文件内出现顺序无关。前四类还在相应单数列记录首个操作和位置。保留固定读取器的[诊断限制](flutter-declarations.md)。

| `first` | 计数字段 | 操作 | 引用数 | 首类 | `unclassified` 首类 |
| --- | --- | --- | --- | --- | --- |
| `read` | `reads` | 读取、调用、运算或构造 | 164,099 | 17,636 | 12,109 |
| `write` | `writes` | 写入或模式写入 | 2,712 | 517 | 417 |
| `supply` | `supplies` | 参数标签、位置输入或初始化 | 118,744 | 4,980 | 1,100 |
| `guard` | `guards` | 断言引用 | 11,537 | 915 | 196 |
| `type` | `types` | 正文中的类型使用或类型声明目标 | 88,259 | 1,760 | 0 |
| `declared` | `declarations` | 其他声明上下文 | 52,031 | 688 | 9 |
| `absent` | — | 此 SDK 引用集中未匹配 | 0 | 21,168 | 6,867 |
| 总计 | — | — | 437,382 | 47,664 | 20,698 |

`example` 和 `test` 对形参记录外部传参，其他目标记录正文操作。3,874 与 16,940 个标识形成的集合有重合，并集为 17,430 个，其中有原始 20,698 个中的 8,011 个。不能据此判断断言是否检查该值。另查[外部使用](flutter-sample-uses.md)、[重写候选](flutter-dispatch.md)和[其他调用方](flutter-effect-checks.md)。

原始判定独立于其他证据。20,698 个中有 2,112 个带登记接收者写法。同一批 20,698 个中，20,145 个声明或所有者已导出，417 个在可达文件内但无该导出，136 个在所选移动导入之外。保留所有行直至有针对源码的判定说明边界。

## 从仓库根目录复核

首条命令应输出 `47664 20698`，第二条应返回 `material.Switch.value` 的两个参数行和一个字段行。

```sh
awk -F '\t' 'FNR > 1 {n += 1; m += ($9 == "unclassified")} END {print n, m}' docs/evidence/flutter/3.50.4/declarations/*.tsv
grep -F 'material.Switch.value' docs/evidence/flutter/3.50.4/declarations/material-12.tsv
```
