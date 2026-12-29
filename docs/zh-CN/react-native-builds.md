[English](../en/react-native-builds.md) | 简体中文 | [한국어](../ko/react-native-builds.md)

# React Native 移动端构建证据

[UI 地图](react-native-ui.md) · [Android](#android) · [iOS](#ios) · [源码映射](#join) · [观测限制](react-native-host.md)

以 [React Native `0.89.1`](react-native-entry.md#inputs) 及其[官方版本](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2)为准。同一文件名可存放 JS 或 Hermes 字节码。记录实际入口、命令、平台、调试配置、依赖锁、Metro 配置、引擎及产物摘要。包内的文件可标识执行输入，无法确定实际挂载的画面。本次未构建项目。

<a id="android"></a>

## Android 构建变体与生成文件

结合固定脚本阅读[插件概览](https://reactnative.dev/docs/react-native-gradle-plugin)。在所选模块的构建目录中，用实际变体名替换 `<variant>`。分别记录本地 [APK 或 AAB](https://developer.android.com/build/building-cmdline) 标识与特定设备安装包集合。

| 决策 | 本版证据 | 需区分的失败 |
| --- | --- | --- |
| [入口](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/utils/PathUtils.kt#L68) | 依次为 `ENTRY_FILE`、配置的 `entryFile`、存在的 `index.android.js` 和 `index.js`。 | 根目录或入口变化可能选中不同应用。确认任务所用配置。 |
| [可调试变体](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactExtension.kt#L105) | 默认为 `debug` 和 `debugOptimized`。[任务条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L51)比较名称时忽略大小写。 | 被排除的变体可能依赖 Metro。缺少内嵌 JS 无法证明不存在 UI。另查自定义变体。 |
| [包和资源](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L29) | `generated/assets/react/<variant>` 和 `generated/res/react/<variant>`。[任务](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L65)请求 `dev=false` 并[连接两个输出](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L90)。 | 检查密度和地区选择、缺失字体与候选图片。[`index.android.bundle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactExtension.kt#L76) 名称可配置。 |
| [按变体选择 Hermes](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L44) | [编译步骤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/BundleHermesCTask.kt#L98)用 `.hbc` 替换原包。默认[选项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactExtension.kt#L127)含 `-O` 和 `-output-source-map`。 | 有原始 Metro 结果时保留。不要仅据路径名按 JS 读取被替换的文件。 |
| [映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/BundleHermesCTask.kt#L126) | 在 `intermediates/sourcemaps/react/<variant>` 下查看 `.packager.map` 与 `.compiler.map`。有输出选项时，[合成](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/BundleHermesCTask.kt#L108)写到 `generated/sourcemaps/react/<variant>`。 | 无 Hermes 时打包器映射直接写到最终路径。移除编译器选项可能跳过合成。确认摘要和格式匹配。 |
| [代码生成](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactPlugin.kt#L196) | `generateCodegenSchemaFromJavaScript` 与 `generateCodegenArtifactsFromSchema` 使用 `generated/source/codegen`。检查 [`schema.json`、`java` 和 `jni`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/GenerateCodegenArtifactsTask.kt#L44)。 | 检查库自带生成文件与排除条件。命令模式无法确认管理器收到命令。 |


<a id="ios"></a>

## iOS 构建阶段和应用资源

记录方案、配置、目标 SDK、架构、依赖方式及[归档标识](https://developer.apple.com/documentation/xcode/distributing-your-app-for-beta-testing-and-releases)。检查所选应用资源。分别记录归档和导出包。不可仅据 `main.jsbundle` 存在推断实际加载脚本。

1. [打包条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L30)。`SKIP_BUNDLING` 优先退出。调试配置下，模拟器分支在没有 `FORCE_BUNDLING` 时跳过。真机分支可用 `DEV=true` 打包。调试分支外的其他非空配置使用 `DEV=false`。仅检查脚本条件，未使用模拟器或设备。
2. [入口](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L67)。已提供的 `ENTRY_FILE` 优先。否则检查首个参数，以及非空 `index.ios.js` 与 `index.js` 的回退选择。记录 [CLI 覆盖](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L113)、默认值为 `main` 的 [`BUNDLE_NAME`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L125)、目标平台及[包与资源位置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L182)。
3. [引擎与映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L195)。`USE_HERMES=false` 时复制包。编译路径在应用资源位置写入二进制。记录实际[编译器位置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L80)。非空 [`SOURCEMAP_FILE`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L145) 启用映射输出。使用 Hermes 时，[合成步骤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L209)可能删除中间映射。保留最终映射与编译器标识。
4. [资源](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/xcode/asset-catalog.sh#L25)。检查 `RCTUseAssetCatalog` 和符合条件的图片后再查找 [`RNAssets.bundle/Assets.car`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/xcode/asset-catalog.sh#L75)。独立确认散装资源的选择比例与标识。更改配置后残留的缓存可能导致错误通过。
5. [CocoaPods 路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react_native_pods.rb#L29)。适用时检查 `build/generated/ios/ReactCodegen` 和 `build/generated/ios/ReactAppDependencyProvider`。对照实际生成和链接结果、[代码生成声明](https://reactnative.dev/docs/the-new-architecture/using-codegen)及[注册的视图名](react-native-views.md#names)。另存自定义输出。

<a id="join"></a>

## 建立源码关联

按平台记录 [Metro 输出选项](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/community-cli-plugin/src/commands/bundle/buildBundle.js#L93)、[Hermes 模式](https://reactnative.dev/docs/hermes)、源码版本、依赖摘要及[映射合成](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/compose-source-maps.js#L14)。映射观测到的包内位置之前先确认[匹配的发布映射](https://reactnative.dev/docs/debugging-release-builds)。记录原路径、行列、缺失源及歧义。符号还原可定位代码。关联具体挂载实例还需观测到的表面、节点、状态和时间。

**RN49**。从已确认的发布产物和对应映射开始，只将映射替换为上次构建文件，然后移除映射。后两种情况均不得继承源码位置。恢复正确配对。用同一渲染函数得到的两行重复，检查为何位置无法单独标识数据行。保留脱敏标识和摘要，避免记录私有包内容。
