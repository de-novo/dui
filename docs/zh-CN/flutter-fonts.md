[English](../en/flutter-fonts.md) | 简体中文 | [한국어](../ko/flutter-fonts.md)

# Flutter 字体选择与文字布局依据

[资源](flutter-assets.md) · [文字](flutter-text.md) · [缩放](flutter-scaling.md) · [图标](flutter-icons.md) · [场景](flutter-resource-scenarios.md)

换行结果不同时，依次比较请求的样式、打包的字体文件、注册的字体族、所选字形与测量结果。每步明确缺失的证据。源码基准为 Flutter 3.50.4 的 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`。

## 字体族名称的来源

| 阶段 | 规则与对照 |
| --- | --- |
| [应用](https://docs.flutter.dev/cookbook/design/fonts) · [校验器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L730) | 保留 `family` 与 `fonts` 条目顺序。每项如含 `asset`，值必须为字符串。可选的 `weight` 取 100、200、300、400、500、600、700、800、900 之一，`style` 取 `normal`、`italic` 之一。另记省略。单凭校验通过无法确认文件存在或样式与元数据匹配。 |
| [包](https://docs.flutter.dev/cookbook/design/package-fonts) · [工具](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L995) | 依赖包 `p` 自行声明的字体族 `A` 会得到 `packages/p/A`。资源路径也加前缀，已有 `packages` 前缀且文件检查表明它并非包内路径时保留原路径。应用可为包资源自行声明名称。检查生成的条目。[主应用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L861) 的 `uses-material-design` 还控制 Material 图标字体的包含。 |
| [`TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L509) · [`fontFamilyFallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L604) | 给出 `package: 'p'` 时主字体族和每个回退项均加前缀。保留顺序和重名。该构造器在提供包但省略主名称时也会生成字面值 `packages/p/null`。已限定的回退名称可能再次加前缀。先与解析后的条目核对再判断匹配。 |
| [`FontManifest.json`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L653) · [注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/font_collection.cc#L99) | 启用资源字体后，该引擎路径注册字体族和资源键。注册时不传入清单的字重或倾斜样式。[提供器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/asset_manager_font_provider.cc#L93) 从字体获取样式，从流中[加载](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/asset_manager_font_provider.cc#L123)，以 `matchStyleCSS3` [匹配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/asset_manager_font_provider.cc#L136)。检查把常规字体文件声明为粗体时的实际匹配。 |

## 传入段落的字重与轴


[`FontWeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L65) 的断言允许 1 到 1000 的整数，包括 450。已弃用的 `index` 会丢失精度，应保留 `value`。一般 [`FontVariation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1039) 校验标签长度 4 和取值 `[-32768, 32768)`。命名构造器各有独立断言。

| 构造器 | 轴 | 断言 |
| --- | --- | --- |
| [`italic`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1066) | `ital` | `[0, 1]` |
| [`opticalSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1095) | `opsz` | `> 0` |
| [`slant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1113) | `slnt` | `(-90, 90)` |
| [`width`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1129) | `wdth` | `>= 0` |
| [`weight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1147) | `wght` | `[1, 1000]` |

[段落默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/skia/paragraph_builder_skia.cc#L102) 将字重同时作为样式和轴传入。行内区段由引擎[按序解码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/paragraph_builder.cc#L357)，[每个标签保留最后的坐标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/font_features.cc#L36)。单独请求[样式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/skia/paragraph_builder_skia.cc#L157)，[只在缺少字重轴时补充坐标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/skia/paragraph_builder_skia.cc#L190)。若 `fontWeight` 为 450，`wght` 依次为 600、700，应对照样式 450 和轴 700。有效坐标仍可能超出字体范围或对应不存在的轴。单独记录所选字体和实际字形前进宽度。

## 注册和回退

| 来源 | 需保留的证据 |
| --- | --- |
| [`FontLoader`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/font_loader.dart#L36) · [`load`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/font_loader.dart#L58) | 依次等待文件前就将实例标记为已使用。之后的 `addFont` 和重复的 `load` 报告 `StateError`。后续异步结果失败时，前一文件可能已注册。分别保留字节哈希、请求别名、失败与时点。[原生注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/font_collection.cc#L164) 清除字体族缓存。[`fontsChange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3818) 通知[监听器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/binding.dart#L183)。调用完成后仍需另查字形。 |
| [管理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/font_collection.cc#L61) · [集合](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/font_collection.cc#L91) | 引擎依次列出可用的动态、资源、测试和默认管理器。检查实际安装的管理器、字体族请求顺序、文字系统、区域设置和字形覆盖。仅凭管理器顺序无法确定各个字形的选择。 |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/platform_android.cc#L18) · [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/platform_mac.mm#L33) | Android 引擎默认列表为 `sans-serif`。Apple 路径检查版本 9，取大小 14 的系统字体族，旧版本分支使用 `Helvetica`。[显示字体注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/platform_mac.mm#L100) 独立进行。对照设备和宿主度量前，也应记录 [Material 排版](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L219) 或 [Cupertino 文字](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L21)。 |
| [`flutter_tester`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L118) · [引擎](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/common/engine.cc#L182) | 运行器启用测试字体，关闭自动加载资源字体。[测试注册](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/font_collection.cc#L131) 会关闭普通回退。[选项帮助](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/common/switch_defs.h#L194) 提到 Ahem。启用 `EMBED_TEST_FONT_DATA` 时，[字体族顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/runtime/test_font_data.cc#L1642) 为 `FlutterTest`、`Ahem`、`Cough`。请求到达该[测试管理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/txt/src/txt/test_font_manager.cc#L23) 时，未知族映射到首个名称 `FlutterTest`。需检查实际二进制文件和所选字体。 |
| [dui 宿主](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/flutter-host/test/host_test.dart#L101) | 样例请求 Roboto 常规、中等、粗体，两个 Cupertino 别名的可选 `SFNS.ttf`，以及 `MaterialIcons` 和 `packages/cupertino_icons/CupertinoIcons`。无法据此确定其他应用加载的字节或设备回退。保留[独立证据](flutter-host-evidence.md)，共享产物中排除受分发限制的字体。 |

## 转换与验证


在 [dui 字体族读取器](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/crates/dui-native-map/src/flutter/text_style.rs#L131) 处，将含重复项的组合列表与已限定的名称对照。分别检查[轴转换](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/crates/dui-native-map/src/flutter/font_settings.rs#L120) 和 [GPUI 字体族处理](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/page_fonts/aliases.rs#L60)。每个观测到的文字段保留字体标识、字体索引、轴、语言与回退。公开手段只能取得行度量时，所选字体仍未确认。比较加载字体、切换主题和调整缩放前后的前进宽度、换行、基线、光标、选区和像素。即使原因未知，也保留已确认的布局差异。
