[English](../en/flutter-locales.md) | 简体中文 | [한국어](../ko/flutter-locales.md)

# Flutter 区域设置解析与变化

[清单](flutter-audit.md) · [包](flutter-packages.md) · [环境](flutter-environment.md) · [宿主限制](flutter-host.md)

以 [dui 666d8ca5f](https://github.com/de-novo/dui/tree/666d8ca5f78fd3f6394fa20776b462552d1977df) 和 [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) 为准，同一应用区域设置下不同子树的文本、数字、方向和几何仍可能不同。分别记录有序请求、应用与子树选项、各类型已载入的提供者、有效格式数据和帧。源码可预测分支，具体应用的显示结果需要独立观测。

| 问题 | 证据 |
| --- | --- |
| 哪个类提供值？ | [120 行区域标记、父类、方向和 ARB 文件](flutter-locale-index.md) |
| 使用哪些键和参数？ | [232 个库键和替换核对](flutter-messages.md) |
| 有哪些应用输入？ | [生成选项与 Compass](flutter-app-locale.md) |
| 可以看见或选择哪些值？ | [122 个格式输入](flutter-formats.md) · [日历和时间约束](flutter-calendars.md) |
| 如何核对变化？ | [区域设置场景](flutter-locale-scenarios.md) · [独立采集](flutter-observations.md) |

## 从平台到偏好列表

| 来源 | 输入与边界 |
| --- | --- |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/localization/LocalizationPlugin.java#L142) · [通道](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/LocalizationChannel.java#L91) | 按配置顺序传递每项的语言、国家、文字和变体。[iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterEngine.mm#L1623) 从偏好语言出发，经 `NSLocale` 读取对应字段。分开记录初始列表和更新。 |
| [`PlatformDispatcher`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1083) · [`WidgetsBinding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1025) | 每项读取 4 个字符串，空地区和文字转为 null，忽略变体。只有有序列表变化才会触发此通知。空列表时 [`locale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1001) 为 `und`，`locales` 仍为空。 |
| [`Locale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2911) · [`fromSubtags`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2935) | 短构造函数断言语言非空且不设文字。命名构造函数默认为 `und`，断言拒绝空串。保留子标签大小写。避免从任意输入拆分或推断文字。 |
| [78](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2970) + [6](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3089) | 语言与地区别名在 getter 生效，如 `iw → he` 和 `BU → MM`。[相等判断](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3106) 比较语言与文字，空国家等同 null。[字符串形式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3132) 分别使用 `_` 和 `-`。保留原始拼写作为来源。 |
| [`computePlatformResolvedLocale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1037) | 另有独立平台调用，以三项一组传递，结果可空。[Android 解析器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/localization/LocalizationPlugin.java#L73) 从 API 26 起使用语言范围，之前有单独比较路径。先确认实际调用再归因于应用。 |

## 选择次序与更新路径

[WidgetsApp](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L358) 默认 `en_US` 并[断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L419)支持列表非空。[LocalizationsResolver](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L780) 通过平台列表初始化解析结果。显式[应用区域设置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L814)在读取时按单一偏好解析。平台变化仍更新缓存结果。支持序列相同时仅[替换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L795)回调会存下新回调，此操作本身不会重算平台缓存。应在平台事件或序列变化后复查。

| 步骤 | 固定 SDK 规则 |
| --- | --- |
| [1](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L885) | 先调用 `localeListResolutionCallback`，再把首项或 null 传给 `localeResolutionCallback`。非 null 的返回值立即生效。记录委托能否支持它。null 则继续。 |
| [2](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L155) | 无偏好时默认选首个支持项。相同组合以先登记者为准。语言、文字、地区完全匹配则返回请求项。 |
| [3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L191) | 给定相应字段时先匹配语言加文字，再匹配语言加国家。两者优先于暂存的纯语言匹配。 |
| [4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L209) | 首项仅语言命中时，只有下一项同语言才暂存一轮，否则立即返回。在较后位置首次仅语言命中也会暂存一轮，即使下一语言不同。下一轮只有更强匹配可以胜出。 |
| [5](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L229) | 记下首个仅国家匹配。结束时按暂存语言、国家、支持列表首项取值。两份列表都要保持顺序。 |

## 提供者、载入与重建

| 路径 | 观测差异 |
| --- | --- |
| [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L938) · [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L531) · [Widgets](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L823) | 应用委托优先。Material 追加默认 Material 和 Cupertino，Cupertino 追加自身默认委托。Widgets 也追加默认项。默认 [M](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_localizations.dart#L726)、[C](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L362) 接受英语，默认 [W](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L252) 接受任何区域设置。独立导入见[包路径](flutter-app-locale.md)。 |
| [`override`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L520) · [`_loadAll`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L50) | 覆盖委托排在继承列表前面，可替换区域设置。各资源类型只加载首个支持的委托。前项不支持时可继续选取。其他位置有该语言也不能弥补兼容提供者缺失。 |
| [`load`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L681) · [首次构建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L729) | 同步完成时立即设置资源。异步时推迟首帧并等整组完成。首次解析前构建收缩框。后续载入期间可保留旧范围。完成时检查 `mounted`，此处没有请求序号比较。分别验证逆序完成、错误与销毁。 |
| [重载](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L656) · [通知](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L362) | 区域设置、列表长度或对应委托运行类型改变以及 `shouldReload` 为真都会触发载入。资源映射不相等时通知依赖者。全局委托按区域设置缓存。区分新实例、实际载入与依赖重建。 |
| [语义](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L732) · [应用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1840) | 应用层此处语义子树的区域设置为 null。嵌套容器用组件区域设置，继承范围读已载入值，方向来自 Widgets 资源。重载时三者可不同。另查[分发器设置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L646)。 |

## 对 dui 的影响

[单元](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-core/src/model/capture/cell.rs#L78)与[缓存](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-core/src/model/cache.rs#L46)能记录区域字符串。[排版验证工具](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-native-map/src/flutter/typography.rs#L7)仅取语言查文字表，默认 `englishLike`。[字体开关](https://github.com/de-novo/dui/blob/666d8ca5f78fd3f6394fa20776b462552d1977df/crates/dui-native-map/src/flutter/font_settings.rs#L67)控制字体特性。这些证据无法确认提供者优先级或运行时选择。

建议比较键包括范围、资源类型和版本、加载阶段、方向、日期与数字数据版本、时区、时制偏好、文字缩放策略和字体集合。分别保存最终标签、提示、值和有序文本段。更新前后对照同一节点的逻辑内边距、图标、遍历、命中范围、换行、溢出和语义。提供者或来源缺失时记为未知。未观测的比较记为 `unverified`。确实无法绘制的项目带原因记为 `unrenderable`。此处未修改模型。

对照[公开算法](https://api.flutter.dev/flutter/widgets/basicLocaleListResolution.html)、[范围 API](https://api.flutter.dev/flutter/widgets/Localizations-class.html)与固定的[匹配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/app_test.dart#L708)、[解析器更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/localizations_test.dart#L109)、[语义](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/localizations_test.dart#L189)测试源码。测试源码说明意图。未运行组件测试。
