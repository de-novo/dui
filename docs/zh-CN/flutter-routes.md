[English](../en/flutter-routes.md) | 简体中文 | [한국어](../ko/flutter-routes.md)

# CLI 中的 Flutter 页面发现

[dui 3a188eb84](https://github.com/de-novo/dui/tree/3a188eb840edd3159299aa6eff0036d3184ee8a9) 的原生映射回答**从源码可识别哪些页面和导航调用**。它不会确定当前路由、构建 Flutter 组件树、运行应用或绘制单元格。本次没有运行产品工具，仅追踪源代码与测试预期。参阅[运行时导航](flutter-navigation.md)、[Compass](flutter-compass.md)及[负例](flutter-route-scenarios.md)。

## 入口及证据层级

| 阶段 | 当前行为 | 影响 |
| --- | --- | --- |
| [分派](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/screen_map.rs#L29) | 无显式目标时，[项目检测](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map.rs#L26)遵循 `appRoot`。遇到字符串 `host`、`path` 或 `surface` 会跳过此路径。更早的检测可优先匹配。存在 `pubspec.yaml` 时先于 Swift 选择 Dart。 | 记录所选根与适配器。仅靠采集标记无法让该分支进行原生渲染。 |
| [工具](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map.rs#L160) | [清单](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/pubspec.yaml#L6)与[锁文件](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/pubspec.lock#L19)使用 Dart ≥ 3.13.0、< 4.0.0 和 analyzer 14.7.0。工具缓存身份包含 `dart --version` 输出以及内嵌清单、锁文件和脚本。 | [准备](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map.rs#L200)先按锁文件离线解析，失败后取消离线模式重试。记录实际工具来源与缓存状态。这无法证明网络隔离或使用了应用的 Flutter SDK。 |
| [输入](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L29) | 要求包名及直接 Flutter SDK 依赖。递归枚举并排序 `lib/` 的 Dart 文件，不跟随链接。 | 清单无效可使发现失败。目录缺失、文件排除、单元解析失败和语法错误具有不同结果。扫描外文件不会列入清单。 |
| [解析](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L56) | 若至文件系统根均无包配置，内存覆盖仅提供项目包。[单元过滤](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L84)排除语法错误。 | 仍可能存在其他诊断。区分已解析符号、基于导入的猜测及未解析类型。即使自定义路由有效，未识别根调用也会记录限制。 |

## 识别的名称与输入

| 类别 | 本版名称 | 选择规则 |
| --- | --- | --- |
| [App](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L270) | `WidgetsApp`, `CupertinoApp`, `MaterialApp` | `home` → `/`，`routes` → 映射项。识别 `.router`，无法枚举任意代理。 |
| [Router](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L263) | `GoRouter`, `GoRoute`, `ShellRoute`, `StatefulShellRoute`, `StatefulShellBranch` | `routes`、`branches`、`StatefulShellRoute.indexedStack`。动态 `GoRouter.routingConfig` 会标记限制。 |
| [运行时](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L208) | `MaterialPageRoute`, `CupertinoPageRoute`, `PageRouteBuilder`, `Navigator.pages` | 为识别到的形式记录限制。 |
| [路由器路径](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L244) | `go`, `push`, `pushReplacement`, `replace` | 首个位置参数。 |
| [路由器名称](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L250) | `goNamed`, `pushNamed`, `pushReplacementNamed`, `replaceNamed` | 首个位置参数中的名称。 |
| [Navigator](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L256) | `pushNamed`, `pushReplacementNamed`, `popAndPushNamed`, `pushNamedAndRemoveUntil` | `Navigator` 取第二个位置参数，`Navigator.of` 取第一个。两者均按路径匹配。 |

[调用识别](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L278)处理最多一个前缀的指定构造函数、调用及命名形式。已解析的路由库须属于 `package:go_router/`。[已解析的工具包类](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L375)也可能来自具有 SDK 超类型的外部包，可能包含无关同名包装类。库未解析时按[显式导入](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L333)、前缀、`show` 和 `hide` 回退，包括拆分的 UI 包。再导出及别名需独立核查。

[根扫描](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L203)建立声明索引而不证明入口可达性。[首页检查](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L413)只检查参数表达式是否存在。显式 `home: null` 也可提供 AST 节点。仅有 `routerConfig` 的应用可能被识别却没有页面或缺根警告。同一项目内无关的路由表也可能提供候选。

## 构造候选

| 步骤 | 规则与影响 |
| --- | --- |
| [集合](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L465) | GoRouter 使用列表字面量，命名路由使用映射形态的字面量。追踪索引内 `final` 或 `const` 初值及展开，防止循环并记录[条件两侧](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L508)。计算项、循环及未支持声明可能保留为限制。 |
| [路径](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L521) | 映射键须为以 `/` 开头的常量字符串。GoRoute 在父路径下拼接常量段，删除空段，以 `:` 开头的段标为动态。仅普通或页面构建器产生页面。外壳贡献后代。纯重定向路由可能消失且不生成边。 |
| [构建器](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L602) | 追踪函数返回、标识符与项目类构造。遍历[子类引用](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L651)与直接 [State 关联](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L162)。无法普遍证明组件继承、实际回调可达性、虚调用或实例创建。 |
| [调用位置](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L998) | 扫描构建器及可达类声明。每个页面每个类访问一次。路径汇合时可能只保留一条 `via`。[接收者检查](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L680)依赖导入、`context` 等名称、类型和特定语法。其他文件的辅助函数、接收者别名、再导出或同名方法可能导致归因错误。 |

| 目标 | 规则与影响 |
| --- | --- |
| [值](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L743) | 路径目标可追踪条件表达式、求值字符串、简单拼接或插值、已索引初始值及单一返回表达式的辅助函数。无通用实参替换。[名称目标](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L825)求值较窄，缺少辅助函数步骤。 |
| [字面量](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L954) | 删除查询与片段，要求绝对路径并合并空段。优先精确匹配，否则路由段以 `:` 开头时接受任意段。公共候选集可能混合不同路由器、名称与导航器。直接[名称匹配](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L995)比较可能默认为路径的页面名。 |
| [模式](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L932) | 未知替换须占据整个段，路径至少含一个静态段。动态段需有声明的占位符。该分支中的静态段须字面一致。混合段将成为未解析目标的动态证据。 |
| [判定](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L1071) | 唯一匹配产生 `navigate` 候选。区分 `dynamic-target`、`unknown-target` 与 `ambiguous-target`。未识别的方法可能在两个列表中均缺失。[条件访问](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L1248)追踪 if 与三元分支。调用及条件显示可能分别截断至 160 与 80 个代码单元。 |

## 身份与信息丢失

1. [Dart 页面身份](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L438)包括路径、名称、文件、行号、可选条件与动态标志。重复记录可能合并组件集合并保留首个构建器。[Dart 页面引用](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/bin/discover.dart#L572)只带前四项。行变动可能改变身份。同一行的声明需列号或源码范围才能独立核查。
2. [原生页面 ID](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui-core/src/model/capture/screen.rs#L57)包括完整序列化来源。[端点查询](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map.rs#L234)为[四字段键](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L23)保留首个 ID。同一行的不同条件节点因而可共享边查询键。连同节点数核查出边与候选 ID。
3. [Rust 解析](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L198)要求两端均存在、证据使用项目相对路径且调用和目标非空。可能产生 `unresolved-endpoint` 或 `invalid-evidence`。[预先报告的失败](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L276)可能因路径无效或原因为空被丢弃。[未解析键](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L116)不含条件、候选或 `via`。对照去重前的原始报告。
4. [分组](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L306)对每个有序端点对产生一条 `linksTo` 边，保留不同证据，`origin` 为 `syntax`，`provenance` 为 `extracted`。选择器显示首要记录，需保留完整证据列表。[存档计数](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map.rs#L247)还包含预览节点。此路径的 `graph.json` 和 `report.json` 均含空 `cells`。没有单元格证据无法确认渲染资格。

既有断言覆盖[六条声明路径](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/test/discover_test.dart#L73)、[五对导航](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/test/discover_test.dart#L203)、[未解析原因](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/test/discover_test.dart#L219)、[拆分包身份](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/adapters/native-map/flutter/test/discover_test.dart#L287)和[关系分组](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L388)。已确认测试意图，当前通过状态仍未验证。
