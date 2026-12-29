[English](../en/flutter-assets.md) | 简体中文 | [한국어](../ko/flutter-assets.md)

# Flutter 移动资源组装与查找

[构建证据](flutter-builds.md) · [图片](flutter-images.md) · [字体](flutter-fonts.md) · [着色器](flutter-shaders.md) · [Compass](flutter-compass-assets.md) · [场景](flutter-resource-scenarios.md)

[#1495](https://github.com/de-novo/dui/issues/1495) 和 [#2048](https://github.com/de-novo/dui/issues/2048) 采用 Flutter 3.50.4 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`。一并保留应用变体、包图与构建输入。声明键、清单条目、交付字节、解析后的提供者、解码帧与绘制结果各自需要证据。此次分析未构建应用包。

## 从声明到包含判定

| 判断 | 固定版本行为与对照 |
| --- | --- |
| [`pubspec.yaml`](https://docs.flutter.dev/tools/pubspec) · [`AssetsEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L828) | 字符串路径或含 `path` 的映射，`flavors`、`platforms`、`transformers` 可选。保留来源包、路径拼写、声明列表及有效集合。空过滤条件允许全部。将[校验](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L912) 与包含判定分开核查。 |
| [目录](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1244) · [变体](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1665) | 末尾斜线包含直接文件。符合要求的子密度目录可加入同名变体。普通嵌套目录需单独声明。只声明目录且缺少主文件时可能没有可枚举的直接文件。[显式文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L555) 可仅有变体。普通路径下主文件与变体都缺失则失败。 |
| [包](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L423) · [解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1464) | 核对已解析包配置及依赖种类。默认跳过仅用于开发的依赖。包条目添加 `packages/<package>/` 前缀。显式包路径可能经包库根目录解析。判断前检查应用本地是否存在相应文件。 |
| [产品风味与平台](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1594) · [测试目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L887) | 非空风味集合要求匹配选中风味。移动平台过滤检查系统名。`TargetPlatform.tester` 无论列表内容均通过平台检查。测试命令也请求开发资源。测试通过时依赖的文件可能不存在于目标应用。 |
| [重叠](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1362) · [着色器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1100) | 同一条目 URI 具有不同风味集合时可能在过滤前失败。着色器同时被声明为普通资源或落在资源目录前缀下时，在判断是否都被选中前就会校验失败。另行核对[钩子输出冲突](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L541)。 |

## 平台与风味对照


对存在且无声明冲突的单个普通文件应用源码条件。`*` 表示空过滤条件。除末行外各列采用相同包图。结果为转换及交付之前的候选。

| `flavors` | 选中 | `platforms` | 依赖 | Android | iOS | `tester` |
| --- | --- | --- | --- | --- | --- | --- |
| `*` | `∅` | `*` | `main` | 1 | 1 | 1 |
| `red` | `∅` | `*` | `main` | 0 | 0 | 0 |
| `red` | `blue` | `*` | `main` | 0 | 0 | 0 |
| `red` | `red` | `ios` | `main` | 0 | 1 | 1 |
| `red` | `red` | `android` | `main` | 1 | 0 | 1 |
| `*` | `red` | `linux` | `main` | 0 | 0 | 1 |
| `red` | `red` | `*` | `dev` | 0 | 0 | 1 |

1 表示可包含，0 表示排除。为各候选分别核对应用输出及[测试缓存](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L940)，包括缓存风味、SDK、依赖增删、转换字节及包版本。时间戳或现存输出不足以证明结果最新。

## 文件与转换

| 阶段 | 保留项 |
| --- | --- |
| [构建目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L137) · [转换链](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/asset_transformer.dart#L73) | 按顺序记录 [`package` 与 `args`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L1003)、构建模式及各次[转换](https://docs.flutter.dev/ui/assets/asset-transformation) 的输入输出摘要。普通文件可复制或转换，字体可取子集，着色器可先转换再编译。缺失输出保持未知。本次分析不执行项目转换器来补充事实。 |
| [`AssetsEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L978) · [`AssetBundleEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L165) | 存在一处可能影响变更检测的源码差异。前者在相等性中比较 URI、风味集合及平台集合，哈希还包含转换器。后者在配置相等性中比较有序转换器。名称相同时仍应保留转换顺序。特定重建是否复用旧输出未验证。 |
| [`AssetManifest.bin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L956) · [延迟组件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L924) | 工具合并普通及延迟变体列表，排序主条目路径，解码 URI 路径并以 `StandardMessageCodec` 编码映射。每项指向带 `asset` 和可选 `dpr` 的变体。单独记录已交付组件和文件。此处移动输入不使用[旧 JSON 清单](https://docs.flutter.dev/release/breaking-changes/asset-manifest-dot-json)。 |
| [`FontManifest.json`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L653) · [框架条目](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L626) | 声明字体文件有[单独存在性检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1160)。框架字体和着色器通过独立于主变体列表的路径进入包条目映射。另行核对字体族及实际文件路径。 |

## 查找与缓存

| 读取 | 保留证据 |
| --- | --- |
| [`DefaultAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7092) · [`rootBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L381) | 经上下文查找可选择继承的包或回到根。直接读根忽略子树的替换包。[网络包](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L146) 在禁用网络时需要另行提供字节。 |
| [`PlatformAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L326) · [`loadBuffer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L349) | 记录逻辑键和经 `flutter/assets` 发送的编码路径。移动缓冲加载可直接走 `ImmutableBuffer.fromAsset`，调试测试可能强制走通道。区分无响应、空文件及解码失败。 |
| [`AssetManifest`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L101) · [SDK 预期](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/asset_manifest_test.dart#L56) | 移动读取器解码二进制并按需逐键转换。键缺失返回空值。去除内容哈希后可匹配主项。已转换的键移至第二个映射。按成员关系比较 `listAssets` 并保留各变体列表顺序。 |
| [`loadString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L91) · [`CachingAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L191) | 移动端小于 51,200 字节时直接解码 UTF-8，达到或超过 51,200 时使用 `compute`。两个 Compass JSON 文件都超过此界限。字符串缓存默认为真。对照跳过缓存读取及显式移除。结构化数据和二进制解析使用按键区分的[独立缓存](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L262)。核对解析失败后的重试。 |

dui 应将所选包、逻辑键、包作用域、目标配置、变体路径、实际字节摘要、解码器及帧从源码连到结果。缺少依赖、延迟交付、转换或数据时保持未解析。身份、来源和可用性独立于[模型样式](flutter-model.md) 及[渲染结论](flutter-traces.md)。
