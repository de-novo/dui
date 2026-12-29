[English](../en/react-native-starter.md) | 简体中文 | [한국어](../ko/react-native-starter.md)

# React Native 的 iOS 和 Android 起始界面

[UI 地图](react-native-ui.md) · [发布输入](react-native-companions.md) · [起始界面](react-native-starter.md) · [弹出菜单](react-native-popup.md)

通过 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L62) 或 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L72) 打开 `rntester://example/NewAppScreenExample`。[唯一示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewAppScreen/NewAppScreenExample.js#L21)无名。[模块视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L79)内有示例的外层 `ScrollView` 和包中的[内层滚动视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L65)。先测两者，再归因滚动、裁切与留白。

<a id="inputs"></a>

## 输入、资源与样式持有者

| 输入 | 源码结果与待查项 |
| --- | --- |
| [`templateFileName`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L49) | 默认为 `App.tsx`。在[提示区上限 `320`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L170)内核对行内字重、标点、表情回退和换行。 |
| [`safeAreaInsets`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L51) | 四项均默认 `0`。顶部及物理左右应用在[外层视图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L58)，底部应用在滚动视图样式。另查父级边距。 |
| [外观](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L46) | 仅 `dark` 选择深色调色板。对比 [`6` 对颜色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L16)。[文字样式](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L64)在主题颜色之后，可能覆盖。 |
| [版本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L123) | [JS 版本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Core/ReactNativeVersion.js#L28)为 `0.89.1`。[引擎行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L131)取决于 `HermesInternal`。行存在时仍可能缺少版本值。记录实际文字。 |

[样式位置](../evidence/react-native/0.89.1/companion/styles.tsv)包括起始界面 `11` 组的 `47` 个字段、`10` 个行内选择与 `2` 个主题文字分支。其余 `4` 个菜单容器字段与 `3` 个开发回退字段属于[弹出菜单](react-native-popup.md)。总共 `66` 条记录使用 `31` 个声明路径，关联 `33` 个不同的目标候选。调色板列横线表示该行未选取调色板成员。条件表达式按输入和分支记录。

<a id="rn121"></a>

## RN121 · 核对宽度边界

对比[窗口宽度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L55) `599`、`600` 和 `601`。[卡片宽度上限](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L103)在 `600` 及以下为 `360`，超过时为 `240`。与[应用外壳高度测试](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111)区分。[换行容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L184)请求间隔 `12`、最大宽度 `800`。若用满卡宽 `240`，不计外围留白，两张需 `492`，三张需 `744`。在实测内部宽度等于各边界和上下各一单位处，记录实际列数、间距和顺序。这些仅是条件算术检查。

<a id="rn122"></a>

## RN122 · 随主题切换图像

[两个源图像](../evidence/react-native/0.89.1/companion/assets.tsv)均为 `600 × 600`。FFmpeg 和 ImageMagick 独立解码各图的 RGBA 字节一致。两图透明度平面完全相同，各有全透明 `251579`、半透明 `11485`、不透明 `96936` 像素。颜色字节不同。按[当前资源](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L68)和[请求高度 `80`、比例 `1`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L156)追到缩放和采样。滚动中切换主题，要求资源和调色板一起更新。轮廓相同无法发现旧颜色。

<a id="rn123"></a>

## RN123 · 嵌套滚动与大字

先记录未修改示例。独立组件测试使用混合文字长文件名和不对称边距。在默认和放大文字下检查外层视口、内层滚动范围、内容偏移、最后可达卡片、换行及焦点显露。用 RTL 重试。禁止给两层滚动视图擅自套用相同边距。比较垂直偏移前记录引擎行是否存在。

<a id="rn124"></a>

## RN124 · 按下、取消与操作隔离

[按顺序排列的目标](../evidence/react-native/0.89.1/companion/links.tsv)有 `12` 项。按源码位置、标题、说明与目标配对。[渲染循环](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L93)以位置为键。检查首尾卡片的子项不透明度 `0.6`、[底色](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L163)、释放和拖动取消。[外层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L249)默认可访问。两端核对真实名称、角色、焦点顺序与激活行为。仅有 URL 目标不能证明会朗读为链接。

按压完成后[请求开发服务器操作](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L27)，向 `open-url` 发送 `POST`。记录目标意图与被阻止或不可用结果。默认路径禁止发请求、启动服务、打开浏览器或编造导航。开发服务失败时分析中应保留最后确认的界面。
