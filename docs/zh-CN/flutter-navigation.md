[English](../en/flutter-navigation.md) | 简体中文 | [한국어](../ko/flutter-navigation.md)

# Flutter 导航与页面状态

[静态边](flutter-routes.md)是源码候选。确定可见目标需记录传入请求、所选栈、页面和路由身份、决策和完成时间、可见浮层项、当前帧及返回结果。使用 [Flutter 3.50.4](flutter-builds.md)、[导航指南](https://docs.flutter.dev/ui/navigation)和应用实际解析的包版本。[场景](flutter-route-scenarios.md)尚未验证。

## 框架路由

| 阶段 | 固定版本行为 | 独立观测 |
| --- | --- | --- |
| [启动](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1433) | 标准 WidgetsApp 导航器的平台默认路由不是 `/` 时优先于 `initialRoute`。自定义初始路由生成和路由器配置走不同路径。 | 保留平台请求、应用入口与所选路由。仅重建应用外壳未必重放初始选择。 |
| [初始栈](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L3010) | 默认生成 `/a/b` 时依次尝试 `/`、`/a`、`/a/b`。中间缺口可移除。末端路由缺失会丢弃临时栈并尝试默认路由。 | 分开记录尝试与保留的路由。对照有无中间定义时的返回目标。 |
| [命名路由](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1552) | 对于 `/`，非空 `home` 优先。否则在 `routes` 中按完整名称查找，再尝试 `onGenerateRoute`。不允许空值时 [Navigator](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L4674) 可调用 `onUnknownRoute`。[无效首页组合](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L376)属于断言情形。 | 保留参数与返回路由类型。命名映射键可不以斜杠开头。键中的冒号不会自动代表参数。 |
| [Router](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L770) | 路由信息经过解析器与代理。已被取代的解析结果可被丢弃。初始、恢复与新配置有各自的入口方法。 | 记录意图顺序、完成顺序和提交状态。单独检查先前请求已进入代理时产生的副作用。 |
| [页面](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L4146) | [页面兼容性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L763)使用运行时类型与键。页面差异计算还考虑关联的无页面路由。观测[移除通知](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L3291)。 | 记录过渡前、中、后的页面设置和路由实例。另查面板、对话框的归属及状态保留。 |
| [返回](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L5572) | `maybePop` 可处理请求而不移除路由。核查 [PopScope](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pop_scope.dart#L89)、[分派优先级](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1147)、局部历史和选中导航器。 | 区分已处理、实际出栈、已交付结果与退出中仍可见。观测[路由通知](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2433)、焦点和语义。宿主返回请求无法验证平台手势。 |

## 单独版本管理的 go_router 包

这里以 [18.2.1](https://pub.dev/packages/go_router/versions/18.2.1) 为参照。[Compass 清单](flutter-compass.md)指定另一个主版本。两个版本的 `lib/` 下分别有 24 与 23 个 Dart 文件，均与对应官方源码版本逐字节相符。[变更记录](https://pub.dev/packages/go_router/changelog)显示，17.0.0 起外壳导航默认通知根观察者，18.0.0 起使用拆分的 UI 包。应用前核实实际锁文件和应用覆盖项。

| 元数据 | Dart | Flutter | 修订 | SHA-256 |
| --- | --- | --- | --- | --- |
| [18.2.1](https://pub.dev/api/packages/go_router/versions/18.2.1) | `^3.12.0` | `>=3.44.0` | [b5ff0f19a9](https://github.com/flutter/packages/tree/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router) | `e6a22be350fee0b36b17cbb9f786fec804d314b9187149353877a575ef25ef2c` |
| [16.3.0](https://pub.dev/api/packages/go_router/versions/16.3.0) | `^3.7.0` | `>=3.29.0` | [9ec29b6d23](https://github.com/flutter/packages/tree/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router) | `d8f590a69729f719177ea68eb1e598295e8dbc41bbc247fed78b2c8a25660d7c` |

## 解析请求后观测过渡

| 操作 | 参照行为与核查 |
| --- | --- |
| [初始位置](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/router.dart#L656) | `overridePlatformDefaultLocation` 默认为假。显式指定位置且平台默认 URI 为 `/` 时使用该位置。其他平台 URI 可能优先。覆盖需要显式初始位置。核查归一化后与重定向后的 URI。 |
| [匹配](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L358) | 核查 [URI 归一化](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L244)、按顺序首个成功的顶层匹配、嵌套分支、默认真值的[大小写敏感性](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L287)与[参数限制](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/path_utils.dart#L114)。[名称构造](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L284)会编码路径参数。保留重复查询、片段、额外数据与页面键。 |
| [守卫](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/parser.dart#L108) | `onEnter` 可以拦截。允许后依次考虑顶层与路由重定向。[默认限制](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/router.dart#L59)是 5。分开记录循环和[超限](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L605)错误。检查异步[退出否决](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/delegate.dart#L284)及依赖变化后的重新求值。 |
| [栈](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/parser.dart#L256) | `go` 选择新匹配列表。`push` 追加命令式匹配。`pushReplacement` 移除原匹配，通常使用新键追加。`replace` 通常复用其键。若移除后基础列表为空，两种替换均返回新匹配列表。核查各分支实际页面身份及状态保留。 |
| [外壳](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L983) | 记录分支导航器、父键、活动索引、历史、已挂载的非活动页面与恢复范围。[`goBranch`](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L1599)可恢复已保存的匹配列表或前往分支初始位置。分别验证分支及[根观察者](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L512)的通知。 |

分开稳定的源码页面引用、每次运行的栈实例与观测到的过渡。记录前后页面键、输入事件或重定向、响应顺序和结果。即使路径相同，取消、拦截或路由复用也需各自证据。不得用观测到的目的地静默补齐源码中缺失的边。
