[English](../en/flutter-access-bases.md) | 简体中文 | [한국어](../ko/flutter-access-bases.md)

# Flutter 继承及外部定义

[查找](flutter-access-paths.md) · [连接规则](flutter-access-rules.md) · [继承定义](flutter-access-bases.md) · [案例](flutter-access-cases.md) · [API 索引](flutter-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

公开成员的声明所有者可能为私有。部分 SDK 所有者还从依赖继承。先沿 `target` 查声明，保留公开接收者。按目标分别计正文引用，与目标访问路径数无关。

## 私有声明类型

[内部目标](../evidence/flutter/3.50.4/internal-targets.tsv)将导出接收者的 446 条路径关联到 40 个私有类型的 168 个声明。包含 72 个方法、46 个字段、40 个取值器及 10 个设值器。99 个声明有 939 个 SDK 正文引用。缺少引用不能排除重写、应用使用或外部调用。

| `family` | ID | 路径 | 正文 | 独立核查 |
| --- | --- | --- | --- | --- |
| `compose` | 7 | 13 | 3 | 动作按钮、菜单子项、元素创建与更新 |
| `collection` | 25 | 50 | 38 | 插入与删除项、分隔项和滚动配置 |
| `life` | 3 | 14 | 12 | 回调登记、移除和图层释放 |
| `route` | 6 | 6 | 0 | 面板转场方向、前路由及时长 |
| `host` | 17 | 33 | 19 | 原生视图参数、命中行为与分发 |
| `diagnostic` | 8 | 46 | 13 | 诊断格式与应用内容分开 |
| `geometry` | 39 | 78 | 690 | 有限边界、缩放半径与衍生矩形 |
| `clip` | 23 | 91 | 63 | 形状、裁剪更新、滚动片段交叠与命中区域 |
| `paint` | 6 | 12 | 24 | 高度、表面色与阴影色 |
| `pointer` | 6 | 31 | 25 | 连续点按状态、回调登记与响应 |
| `eventCopy` | 15 | 15 | 0 | 核对复制的指针事件子类及变化字段 |
| `restore` | 7 | 45 | 12 | 原始值往返、变更信号及恢复后默认值 |
| `semantics` | 6 | 12 | 40 | 子树边界、继承区域与被抑制动作 |
| Σ | 168 | 446 | 939 | — |

## 依赖及 Dart 库

[外部目标](../evidence/flutter/3.50.4/external-targets.tsv)用 `x` 标识，[源码单元](../evidence/flutter/3.50.4/external-sources.tsv)用 `d` 位置指向分析器标记。471 个 ID 中，461 个为导出或成员目标，10 个为额外声明所有者。180 个 ID 有 13,136 个 SDK 正文操作，其中包含其他接收者的使用。`sdkPaths` 仅计从 SDK 所有者开始的路径，`paths` 还包括依赖所有者。

| `family` | ID | 路径 | 正文 | 独立核查 |
| --- | --- | --- | --- | --- |
| `matrix` | 138 | 137 | 474 | 变换顺序、逆变换与点映射 |
| `characters` | 88 | 85 | 48 | 字素选择、偏移与组合输入 |
| `memory` | 79 | 91 | 262 | 元素宽度、缓冲范围、偏移和字节序 |
| `sequence` | 66 | 421 | 4389 | 项目顺序、惰性迭代和复用前变更 |
| `async` | 52 | 50 | 11 | 流完成与响应数据。仅用已提供输入 |
| `notify` | 24 | 347 | 1141 | 值相等性、通知时机及监听器移除 |
| `metadata` | 14 | 1 | 0 | 注解范围与分析器诊断 |
| `object` | 10 | 8410 | 6811 | 身份、相等性及类型。另查可见消费方 |
| Σ | 471 | 9542 | 13136 | — |

对照 [Dart 版本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/DEPS)和 [SDK 树](https://github.com/dart-lang/sdk/tree/d3a238dfe09ec01d7a421364e6bca21e8d677ad3/sdk/lib)。源码列表的 9 个 Dart 文件在本地 SDK 和分析输入间一致。托管包归档与[工作区锁文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock)一致，`lib/` 下 85 个 Dart 文件与分析输入逐字节一致。应用锁文件另查。

| 归档 | 文件 | SHA-256 |
| --- | --- | --- |
| [`characters 1.4.1`](https://pub.dev/api/archives/characters-1.4.1.tar.gz) | 7 | `faf38497bda5ead2a8c7615f4f7939df04333478bf32e4173fcb06d428b5716b` |
| [`listen 1.0.1`](https://pub.dev/api/archives/listen-1.0.1.tar.gz) | 2 | `47501a08016a43fcad79252439d723f50f14f88fa7bfd8a177e0a417e5c9e1f2` |
| [`meta 1.19.0`](https://pub.dev/api/archives/meta-1.19.0.tar.gz) | 3 | `307249ce4ff29d58a18e97f6345f539382eb9c9c29ecda628900f31de0443dd9` |
| [`vector_math 2.4.3`](https://pub.dev/api/archives/vector_math-2.4.3.tar.gz) | 73 | `92b9910f66ed1057fd4da7b040ae7c74cafacf885bdc81be496928d5049b032d` |

## 正确读取样本

内部声明按[引用规则](flutter-record-fields.md)。依赖按同一文件和偏移匹配分析器基础标记，并要求元素种类兼容。字段按操作映射到取值或设值侧。仅保留正文引用，排除断言、类型、参数标签、位置传参、初始化及隐式构造。生成成员不继承所有者的正文计数。`sample` 是单个位置，`bodyRefs` 计操作，`family` 指所有者审查主题。

区分[扩展解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/widgets.dart#L15)、[通知导出](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/foundation.dart#L14)、[矩阵导出](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/rendering.dart#L36)及[类型化数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L8)。重新导出类不会导入依赖的整个私有命名空间。
