[English](../en/react-native-system.md) | 简体中文 | [한국어](../ko/react-native-system.md)

# React Native 请求系统界面

[UI 地图](react-native-ui.md) · [输入](react-native-actions.md#fields) · [触摸与窗口](react-native-gesture.md) · [动画](react-native-motion.md) · [系统界面](react-native-system.md)

分别记录应用 UI、请求、实际显示的系统窗口及所有者响应。[`Modal`](react-native-value-cases.md) 可有声明子项。命令式警告框或选择器可能没有对应应用子项。不得虚构对话框树或推断外部操作完成。采用脱敏样例和独立提供的观测。所有案例为 `unverified`。

<a id="rn80"></a>

## RN80 · 警告框按钮次序与关闭

对照[公开 API](https://reactnative.dev/docs/alert)与[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Alert/AlertExample.js#L59)。保留标题、消息、按钮次序、角色、启用状态、显示文本、回调和关闭前后焦点。不得假定实际按钮顺序与源码数组相同。

- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L112)缺少对话框模块时提前返回。`cancelable` 默认为 `false`。省略按钮时提供 `OK`。空数组无 JS 按钮。最多保留前 `3` 个，最后为肯定、上一个为否定、再前为中立。肯定标签缺失或为空时回退 `OK`。比较 `1` 到 `4` 个。检查[前台、待显示与已保存状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/dialog/DialogModule.kt#L53)、[点击与关闭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/dialog/DialogModule.kt#L77)及缺少活动。待显示对话框与立即呈现路径不同。
- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L101)通过默认提示样式处理普通警告框。[按钮键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L192)保留原索引。取消、破坏性和首选键各取最后一次赋值。末尾的空标签按钮可能省略。过滤后检查[原生默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L89)与[首选操作](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L186)。

<a id="rn81"></a>

## RN81 · 提示框内输入

使用 [iOS 示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Alert/AlertExample.js#L256)。[提示框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L175)默认 `plain-text`。以合成空数据比较 `default`、`secure-text` 和 `login-password`。检查字段数、遮蔽显示、默认文本位置、键盘、焦点、取消与[回调形状](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L161)。原生双字段结果采用对象，而 [JS 按钮声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L27)描述可选字符串。仅保留形状和遮蔽状态。Android 分支不呈现此提示框。

[原生字段创建](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L110)为普通及遮蔽单字段设置默认值。双字段的首个接收默认值与键盘类型，第二个遮蔽输入。没有剩余按钮时普通警告框提供本地化确认，输入型还提供取消。

<a id="rn82"></a>

## RN82 · 锚定操作表与禁用选项

- 固定 [`ActionSheetIOS` 示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ActionSheetIOS/ActionSheetIOSExample.js#L185)的[选项](https://reactnative.dev/docs/actionsheetios)次序。比较破坏性索引或列表、取消、禁用索引及[处理后的色调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ActionSheetIOS/ActionSheetIOS.js#L91)。检查首末有效索引。禁用索引等于选项数会触发[原生提前返回](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L186)。取消与破坏性重合时先判断[破坏性分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L154)。分别检查样式、实际启用与回调次数。
- 对比手机与[平板锚定](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L52)。检查锚点移动或缺失、无呈现者、应用扩展、[关闭最近操作表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L219)及无表时关闭。未观测回调保留未解。

<a id="rn83"></a>

## RN83 · 分享表与完成

使用[消息](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Share/ShareExample.js#L22)、仅 URL、两者都有、空字符串与两者都无。[入口检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Share/Share.js#L81)要求 `message` 和 `url` 至少一项为字符串。空字符串可通过。区分[公开结果](https://reactnative.dev/docs/share)与接收者看到的内容。

- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Share/Share.js#L98)转发 `title` 和 `message`，另传 `dialogTitle`。仅 URL 能通过入口检查，却不会在[选择器意图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/share/ShareModule.kt#L37)中提供 URL 正文。模块启动选择器后以 `sharedAction` 完成。启动失败可拒绝。无法确定接收者选择或投递情况。
- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Share/Share.js#L134)传递消息、URL、主题、处理后色调、数字锚点和排除项。比较[无可用项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L255)、准备错误、[完成错误、成功或取消](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L285)。JS 回调将成功标记为假映射到 `dismissedAction`。有活动类型且无错误而活动未完成时不会进入该原生成功回调。不得从无响应推断关闭。

<a id="rn84"></a>

## RN84 · 说明、授权请求及所属 UI

[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PermissionsAndroid/PermissionsExample.js#L32)可在得到结果后改变可见状态。区分应用说明、[Android 系统决策](https://developer.android.com/training/permissions/requesting)与所有者状态。[参考文档](https://reactnative.dev/docs/permissionsandroid)还描述了 API `23` 以下设备。固定版本的[框架最低要求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/gradle/libs.versions.toml#L3)为 `24`。此目标排除该历史分支。

- [说明框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/PermissionsAndroid/PermissionsAndroid.js#L250)需要传入说明、系统建议显示和对话框模块。对话框操作回调不区分所按按钮就请求权限。分别检查取消、否定操作与显示失败。此分析不请求权限。
- [原生请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/permissions/PermissionsModule.kt#L69)可能立即返回 `granted`。未获授权时再次检查说明条件以区分 `denied` 和 `never_ask_again`。无活动可能拒绝。对比权限状态混合的[批量请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/permissions/PermissionsModule.kt#L107)与空请求。[非 Android 回退](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/PermissionsAndroid/PermissionsAndroid.js#L238)单项返回拒绝，批量返回[空映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/PermissionsAndroid/PermissionsAndroid.js#L287)。无法仅凭结果认定弹出系统窗口。

<a id="rn85"></a>

## RN85 · 临时文本

- 使用[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ToastAndroid/ToastAndroidExample.js#L23)、[`SHORT` 和 `LONG`](https://reactnative.dev/docs/toastandroid)、顶部、中间、底部与不对称偏移。[原生常量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/toast/ToastModule.kt#L23)选择系统时长和位置。[偏移](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/toast/ToastModule.kt#L47)转为整数。分别记录实际出现、消失、可见行和裁切。[iOS 回退](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ToastAndroid/ToastAndroidFallback.js#L13)发出警告并使用占位常量。
- 固定设备和目标级别。在 Android `11` 及以上、目标 API `30` 及以上，[位置与偏移](https://developer.android.com/reference/android/widget/Toast#setGravity%28int,int,int%29)无法移动文本提示。在 Android `12` 及以上、目标 API `31` 及以上，检查[应用图标与 `2` 行限制](https://developer.android.com/guide/topics/ui/notifiers/toasts)。改变字体缩放和可用宽度。位置请求本身不提供独立像素证据。
