[English](../en/flutter-keyboard.md) | 简体中文 | [한국어](../ko/flutter-keyboard.md)

# Flutter 键盘配置与返回操作

[编辑](flutter-editing.md) · [自动填充](flutter-autofill.md) · [输入法](flutter-ime.md) · [场景](flutter-edit-scenarios.md)

## 从组件到通道消息

Flutter 3.50.4。比较[服务构造函数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L534)、[组件配置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5406)及[序列化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L818)。表中为组件覆盖之前服务层省略时的值。`∅` 表示无表达式。智能替换在遮蔽输入时默认关闭，其余默认开启。末列 `=` 表示[组连接](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L848)在顶层转发客户端值，`D` 表示此处使用服务默认值。

| 参数 | 服务默认值 | 消息键 | 组 |
| --- | --- | --- | --- |
| `viewId` | `∅` | `viewId` | `=` |
| `inputType` | `TextInputType.text` | `inputType` | `=` |
| `readOnly` | `false` | `readOnly` | `D` |
| `obscureText` | `false` | `obscureText` | `=` |
| `autocorrect` | `true` | `autocorrect` | `=` |
| `smartDashesType` | `∅` | `smartDashesType` | `=` |
| `smartQuotesType` | `∅` | `smartQuotesType` | `=` |
| `enableSuggestions` | `true` | `enableSuggestions` | `=` |
| `enableInteractiveSelection` | `true` | `enableInteractiveSelection` | `D` |
| `actionLabel` | `∅` | `actionLabel` | `=` |
| `inputAction` | `TextInputAction.done` | `inputAction` | `=` |
| `keyboardAppearance` | `Brightness.light` | `keyboardAppearance` | `=` |
| `textCapitalization` | `TextCapitalization.none` | `textCapitalization` | `=` |
| `autofillConfiguration` | `AutofillConfiguration.disabled` | `autofill` | `=` |
| `enableIMEPersonalizedLearning` | `true` | `enableIMEPersonalizedLearning` | `D` |
| `allowedMimeTypes` | `[]` | `contentCommitMimeTypes` | `D` |
| `enableDeltaModel` | `false` | `enableDeltaModel` | `D` |
| `hintLocales` | `[]` | `hintLocales` | `D` |
| `enableInlinePrediction` | `∅` | `enableInlinePrediction` | `D` |

组转发 19 个顶层字段中的 12 个。其余 7 个传入非默认值，与逐个序列化客户端配置的嵌套 `fields` 对照。禁用时省略顶层 `autofill`。智能破折号和引号使用索引字符串，区域提示使用语言标签。可空值[复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L747)时传空值通常保留原值。相等判断按列表内容比较 MIME 字符串，`hintLocales` 采用列表的相等运算符。

## 键盘类型

按[声明顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L229)关联[消息名称](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L246)、[Android 解码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/TextInputChannel.java#L750)、[Android 输入类型](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L254)与 [iOS 类型选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L106)。Android 使用类别或变体简称。iOS 为 `UIKeyboardType` 后缀。这些是请求值。实际按键、键盘与接受内容未确认。

| 索引 | `TextInputType` | 消息 | Android | iOS |
| --- | --- | --- | --- | --- |
| 0 | `text` | `text` | `TEXT` | `Default` |
| 1 | `multiline` | `multiline` | `MULTI_LINE` | `Default` |
| 2 | `number` | `number` | `NUMBER` | `NumberPad` |
| 3 | `phone` | `phone` | `PHONE` | `PhonePad` |
| 4 | `datetime` | `datetime` | `DATETIME` | `NumbersAndPunctuation` |
| 5 | `emailAddress` | `emailAddress` | `EMAIL_ADDRESS` | `EmailAddress` |
| 6 | `url` | `url` | `URI` | `URL` |
| 7 | `visiblePassword` | `visiblePassword` | `VISIBLE_PASSWORD` | `ASCIICapable` |
| 8 | `name` | `name` | `PERSON_NAME` | `NamePhonePad` |
| 9 | `streetAddress` | `address` | `POSTAL_ADDRESS` | `Default` |
| 10 | `none` | `none` | `NULL` | `off` |
| 11 | `webSearch` | `webSearch` | `URI` | `WebSearch` |
| 12 | `twitter` | `twitter` | `EMAIL_ADDRESS` | `Twitter` |

- [`numberWithOptions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L109) 的 `signed`、`decimal`、`password` 默认 false。交叉测试 8 种布尔组合，再查可空形式。Android 独立添加数字标志。iOS 先看符号，再看小数，最后为普通数字。安全输入另查。
- [Android 文本标志](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L291)随遮蔽、纠正、建议与大写处理变化。[编辑器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L338)还应用操作标签、区域提示与 API 26 个性化学习标志。[iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1082)配置安全输入、键盘外观、大写、选择、智能标点及纠正。在此版本下，iOS 17 及以上缺失或为空的行内预测标志选择关闭。
- [自定义控件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2654)能把平台请求改为 `none`。分别保留原始类型和实际消息类型。

## 返回操作与焦点

参见[平台列表](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2073)与[连接断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2132)。横线表示被实际移动 OS 检查排除。桌面宿主仅改变主题可能漏掉此断言。各列分别为 [Android 操作后缀](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/TextInputChannel.java#L529)、[iOS 返回键后缀](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L172)及[组件收到首列操作后的默认处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3788)。

| `TextInputAction` | `IME_ACTION` | `UIReturnKey` | 默认焦点意图 |
| --- | --- | --- | --- |
| `none` | `NONE` | — | 保留焦点 |
| `unspecified` | `UNSPECIFIED` | `Default` | 保留焦点 |
| `done` | `DONE` | `Done` | 移除焦点 |
| `go` | `GO` | `Go` | 移除焦点 |
| `search` | `SEARCH` | `Search` | 移除焦点 |
| `send` | `SEND` | `Send` | 移除焦点 |
| `next` | `NEXT` | `Next` | 请求下一个 |
| `previous` | `PREVIOUS` | — | 请求上一个 |
| `continueAction` | — | `Continue` | 保留焦点 |
| `join` | — | `Join` | 保留焦点 |
| `route` | — | `Route` | 保留焦点 |
| `emergencyCall` | — | `EmergencyCall` | 保留焦点 |
| `newline` | `NONE` | `Default` | 仅单行时移除焦点 |

- OS 断言关闭时，未映射操作落到 Android `UNSPECIFIED` 或 iOS `Default`。[Android 编辑器回调](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/InputConnectionAdaptor.java#L464)对 `NONE` 发送 `newline`。[iOS 默认返回](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1582)发送 `newline` 并允许换行。特定返回键可发送相应操作并阻止插入。记录实际接收的操作。
- [组件操作选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5427)默认取决于键盘类型。多行处理另查 `maxLines`。多行字段收到 `newline` 时跳过完成流程。其他进入[完成流程](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3964)的路径如提供 `onEditingComplete` 则调用，否则清除组合并应用表中焦点请求。若有 `onSubmitted`，随后以当前文本调用。有此回调和离开操作时，检查排定的[连接重启](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4211)及连接保持条件。
- [`receiveAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L231)提供原生转换后的操作。原按键需另有独立平台证据。测试触发本身无法确定已安装键盘的返回标签或操作。
