[English](../en/react-native-companions.md) | 简体中文 | [한국어](../ko/react-native-companions.md)

# RNTester 使用的 React Native UI 包

[UI 地图](react-native-ui.md) · [发布输入](react-native-companions.md) · [起始界面](react-native-starter.md) · [弹出菜单](react-native-popup.md)

[RNTester 依赖](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L29)与 [Metro 工作区](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/metro.config.js#L30)指向两个单独的 UI 包。对两个移动平台核查[起始界面](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewAppScreen/NewAppScreenExample.js#L15)，对 Android 核查[弹出菜单](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L17)。核心导出和[示例位置](react-native-catalog.md#totals)均不重复计数。两个模块已包含在 `3` 条平台注册记录中。

<a id="releases"></a>

## 比较发布文件和仓库

两个注册表清单记录 `0.89.1`、`MIT` 及 `gitHead` `83347d9dad0e9049beaa0ed77826832534af0bc2`。已按各自的 SHA-512 完整性值核对归档。下表 SHA-256 标识所读发布包。dui 对照版本为 `0559353dac40cbea4e3e523e52030ef95e282468`。未安装依赖。

| 注册表 | SHA-256 | 源码 | 发布 | 相同 |
| --- | --- | --- | --- | --- |
| [`@react-native/new-app-screen`](https://registry.npmjs.org/@react-native/new-app-screen/0.89.1) | `8c65f1888a93057a99568bfa0b20d9c57d39ea24f0e261686716f4a0b4e53f0c` | 9 | 9 | 9 |
| [`@react-native/popup-menu-android`](https://registry.npmjs.org/@react-native/popup-menu-android/0.89.1) | `e3acd729559cd030de05023ea782976a1868c7de7324e6a32c2284484284f470` | 31 | 29 | 28 |

查[文件比较表](../evidence/react-native/0.89.1/companion/files.tsv)。将包目录换为 `package/` 即为归档路径。存在时记录双方大小和字节哈希。菜单仅源码包含 [`index.d.ts`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/index.d.ts#L10)和[发布脚本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/scripts/prepublish-popup-menu-android.js#L39)。[Gradle 文件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/build.gradle.kts#L14)有 `4` 行不同。发布包将目录引用替换为编译 SDK `37`、工具 `37.0.0`、最低 SDK `24`。工程依赖变为 `com.facebook.react:react-android`。配对本地 RNTester 和已安装包前检查实际解析结果。

<a id="lookup"></a>

## 入口与类型证据

- [起始界面导出](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/package.json#L16)指向具名 [`NewAppScreen`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/index.js#L13)。[相邻声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/index.d.ts#L12)及[实现](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L39)都有文件名与安全边距。省略整个输入或给出未定义值时用默认值。残缺或为空的边距记录超出契约。
- [菜单入口](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/package.json#L10)重新导出[默认项与实例类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/index.js#L11)。已发布的[内部声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.d.ts#L16)使用可变数组、必填 `onDismiss`、可未定义的子节点，且 `(number) => void` 中参数 `number` 没有类型标注。[Android Flow 声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L33)使用只读数组、可选关闭回调、节点、目标可空的引用及数字选择值。声明文件以类声明结束，无显式导出。模块和回调类型只能由消费项目的官方编译器确认。

两个包均未证明默认宿主可执行。遵守[隔离及工具限制](react-native-host.md#limits)，记录注册、字体、资源及平台服务缺失。此组执行、无障碍及视觉结果都是 `unverified`。
