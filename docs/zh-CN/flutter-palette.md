[English](../en/flutter-palette.md) | 简体中文 | [한국어](../ko/flutter-palette.md)

# Flutter 颜色和字体的来源

[主题解析](flutter-themes.md) · [输入索引](flutter-theme-index.md) · [文本度量](flutter-text.md) · [场景](flutter-environment-scenarios.md)

内置库采用以下固定 Flutter 3.50.4 源码。应用到独立包前先检查[包差异](flutter-packages.md)。这些是静态默认及推导值。渲染、加载字体及平台颜色均未验证。

## Material 颜色角色

未命名 [`ColorScheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L160) 需要亮度及 8 种颜色。其余 41 个输入省略时读取获取器。表中涵盖全部 49 个颜色输入，包括已弃用角色。取值为八位 16 进制 ARGB。四个命名构造函数分别指定亮度和 10 种颜色，其余跟踪获取器。末两列来自 `ThemeData` 的 Material 3 完整[浅色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3380)与[深色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3434)常量。

| 角色 | 未命名回退值 | [`light`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L424) | [`dark`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L512) | [`highContrastLight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L605) | [`highContrastDark`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L694) | `M3Light` | `M3Dark` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `primary` | 必填 | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FF6750A4` | `FFD0BCFF` |
| `onPrimary` | 必填 | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF381E72` |
| `primaryContainer` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L845) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFEADDFF` | `FF4F378B` |
| `onPrimaryContainer` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L855) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF4F378B` | `FFEADDFF` |
| `primaryFixed` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L861) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFEADDFF` | `FFEADDFF` |
| `primaryFixedDim` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L866) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFD0BCFF` | `FFD0BCFF` |
| `onPrimaryFixed` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L872) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF21005D` | `FF21005D` |
| `onPrimaryFixedVariant` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L878) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF4F378B` | `FF4F378B` |
| `secondary` | 必填 | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FF625B71` | `FFCCC2DC` |
| `onSecondary` | 必填 | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FFFFFFFF` | `FF332D41` |
| `secondaryContainer` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L894) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFE8DEF8` | `FF4A4458` |
| `onSecondaryContainer` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L904) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF4A4458` | `FFE8DEF8` |
| `secondaryFixed` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L910) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFE8DEF8` | `FFE8DEF8` |
| `secondaryFixedDim` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L915) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFCCC2DC` | `FFCCC2DC` |
| `onSecondaryFixed` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L921) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF1D192B` | `FF1D192B` |
| `onSecondaryFixedVariant` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L927) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF4A4458` | `FF4A4458` |
| `tertiary` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L934) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FF7D5260` | `FFEFB8C8` |
| `onTertiary` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L943) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FFFFFFFF` | `FF492532` |
| `tertiaryContainer` | [`tertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L948) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFFFD8E4` | `FF633B48` |
| `onTertiaryContainer` | [`onTertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L958) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF633B48` | `FFFFD8E4` |
| `tertiaryFixed` | [`tertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L964) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFFFD8E4` | `FFFFD8E4` |
| `tertiaryFixedDim` | [`tertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L969) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFEFB8C8` | `FFEFB8C8` |
| `onTertiaryFixed` | [`onTertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L975) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF31111D` | `FF31111D` |
| `onTertiaryFixedVariant` | [`onTertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L981) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF633B48` | `FF633B48` |
| `error` | 必填 | `FFB00020` | `FFCF6679` | `FF790000` | `FF9B374D` | `FFB3261E` | `FFF2B8B5` |
| `onError` | 必填 | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF601410` |
| `errorContainer` | [`error`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L997) | `FFB00020` | `FFCF6679` | `FF790000` | `FF9B374D` | `FFF9DEDC` | `FF8C1D18` |
| `onErrorContainer` | [`onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1007) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF8C1D18` | `FFF9DEDC` |
| `surface` | 必填 | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF141218` |
| `onSurface` | 必填 | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF1D1B20` | `FFE6E0E9` |
| `surfaceDim` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1032) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFDED8E1` | `FF141218` |
| `surfaceBright` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1037) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF3B383E` |
| `surfaceContainerLowest` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1043) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF0F0D13` |
| `surfaceContainerLow` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1049) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFF7F2FA` | `FF1D1B20` |
| `surfaceContainer` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1061) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFF3EDF7` | `FF211F26` |
| `surfaceContainerHigh` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1067) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFECE6F0` | `FF2B2930` |
| `surfaceContainerHighest` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1073) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFE6E0E9` | `FF36343B` |
| `onSurfaceVariant` | [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1083) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF49454F` | `FFCAC4D0` |
| `outline` | [`onBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1088) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF79747E` | `FF938F99` |
| `outlineVariant` | [`onBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1094) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FFCAC4D0` | `FF49454F` |
| `shadow` | [`FF000000`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1099) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `scrim` | [`FF000000`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1104) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `inverseSurface` | [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1111) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF322F35` | `FFE6E0E9` |
| `onInverseSurface` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1121) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFF5EFF7` | `FF322F35` |
| `inversePrimary` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1127) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFD0BCFF` | `FF6750A4` |
| `surfaceTint` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1133) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FF6750A4` | `FFD0BCFF` |
| `background` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1142) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF141218` |
| `onBackground` | [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1155) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF1D1B20` | `FFE6E0E9` |
| `surfaceVariant` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1027) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFE7E0EC` | `FF49454F` |

已弃用角色也可影响当前值。显式指定不同于 `onSurface` 的 `onBackground`，省略的 `outline` 和 `outlineVariant` 均读取 `onBackground`。`surfaceVariant` 获取器回退到 `surface`。[替换指引](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1024) 指向 `surfaceContainerHighest`。区分迁移指引和本版获取器。

## 计算型配色

[`fromSwatch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L798) 有 6 个输入。默认蓝色色样及浅色亮度。省略辅助色时，浅色用主色样，深色用青色强调 200。表面默认白色或灰色 800，错误默认红色 700。主色与辅助色的前景分别估算亮度。保留直接指定及弃用背景输入。

[`fromSeed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L268) 有 53 个输入。固定种子、亮度、[变体及对比度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1976)、[`material_color_utilities` 0.13.0](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml#L20) 和各角色覆盖值。对比度默认 0，断言含 −1 和 1。另测 −1.01 及 1.01。默认亮度为浅色，变体为 `tonalSpot`。对每种变体和两种亮度测试 −1、0、1，每个种子形成 54 个基准组合。生成颜色未验证。

`tonalSpot`, `fidelity`, `content`, `monochrome`, `neutral`, `vibrant`, `expressive`, `rainbow`, `fruitSalad`

[`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L343) 和 [`surfaceTint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L415) 均默认取生成的主色。仅覆盖 `primary` 时生成的色调仍依赖初始方案。未命名构造函数的色调获取器读取所提供的主色。即使初始颜色相同也应保留来源。

## Material 文本几何

[`Typography()`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L95) 重定向至 2018。[`ThemeData` 工厂](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L505) 通常为 Material 3 选择 2021，否则选择 2014。[2021](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L197) 的文字颜色依赖方案的表面色和表面前景色。[平台选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L218) 区分 Android 与 Fuchsia、iOS、Windows、macOS 及 Linux。比较 [Roboto](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L376) 和 [Cupertino 显示及正文字体](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L995)，再追踪用户字体、后备字体、包和主题合并。实际字体文件另行解析。

[`Theme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L129) 从 Material 本地化读取文字类别，回退为 `englishLike`。[本地化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1757) 将几何与基础主题合并。内置本地化文件中的 82 个直接类别声明包括 58 个 `englishLike`、8 个 `dense` 和 16 个 `tall`。其他语言环境类可继承类别。选定支持的语言环境和委托后比较[英语](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L8585)、[韩语](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L26087)、[中文](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L46301)与[泰语](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L42269)。

以下 135 项依次为文字缩放前的逻辑像素大小、请求的数字字重、字距和高度倍数。横线表示未指定。均为 `inherit = false`。密集类别用表意基线，其他为字母基线。2021 项指定均匀分配行距。与实际排版基线一起保留这些字段。

### 2014

| 角色 | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1384) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1624) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1846) |
| --- | --- | --- | --- |
| `displayLarge` | `112.0 / 100 / — / —` | `112.0 / 100 / — / —` | `112.0 / 400 / — / —` |
| `displayMedium` | `56.0 / 400 / — / —` | `56.0 / 400 / — / —` | `56.0 / 400 / — / —` |
| `displaySmall` | `45.0 / 400 / — / —` | `45.0 / 400 / — / —` | `45.0 / 400 / — / —` |
| `headlineLarge` | `40.0 / 400 / — / —` | `40.0 / 400 / — / —` | `40.0 / 400 / — / —` |
| `headlineMedium` | `34.0 / 400 / — / —` | `34.0 / 400 / — / —` | `34.0 / 400 / — / —` |
| `headlineSmall` | `24.0 / 400 / — / —` | `24.0 / 400 / — / —` | `24.0 / 400 / — / —` |
| `titleLarge` | `20.0 / 500 / — / —` | `21.0 / 500 / — / —` | `21.0 / 700 / — / —` |
| `titleMedium` | `16.0 / 400 / — / —` | `17.0 / 400 / — / —` | `17.0 / 400 / — / —` |
| `titleSmall` | `14.0 / 500 / 0.1 / —` | `15.0 / 500 / — / —` | `15.0 / 500 / — / —` |
| `bodyLarge` | `14.0 / 500 / — / —` | `15.0 / 500 / — / —` | `15.0 / 700 / — / —` |
| `bodyMedium` | `14.0 / 400 / — / —` | `15.0 / 400 / — / —` | `15.0 / 400 / — / —` |
| `bodySmall` | `12.0 / 400 / — / —` | `13.0 / 400 / — / —` | `13.0 / 400 / — / —` |
| `labelLarge` | `14.0 / 500 / — / —` | `15.0 / 500 / — / —` | `15.0 / 700 / — / —` |
| `labelMedium` | `12.0 / 400 / — / —` | `12.0 / 400 / — / —` | `12.0 / 400 / — / —` |
| `labelSmall` | `10.0 / 400 / 1.5 / —` | `11.0 / 400 / — / —` | `11.0 / 400 / — / —` |

### 2018

| 角色 | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1499) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1737) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1958) |
| --- | --- | --- | --- |
| `displayLarge` | `96.0 / 300 / -1.5 / —` | `96.0 / 100 / — / —` | `96.0 / 400 / — / —` |
| `displayMedium` | `60.0 / 300 / -0.5 / —` | `60.0 / 100 / — / —` | `60.0 / 400 / — / —` |
| `displaySmall` | `48.0 / 400 / 0.0 / —` | `48.0 / 400 / — / —` | `48.0 / 400 / — / —` |
| `headlineLarge` | `40.0 / 400 / 0.25 / —` | `40.0 / 400 / — / —` | `40.0 / 400 / — / —` |
| `headlineMedium` | `34.0 / 400 / 0.25 / —` | `34.0 / 400 / — / —` | `34.0 / 400 / — / —` |
| `headlineSmall` | `24.0 / 400 / 0.0 / —` | `24.0 / 400 / — / —` | `24.0 / 400 / — / —` |
| `titleLarge` | `20.0 / 500 / 0.15 / —` | `21.0 / 500 / — / —` | `21.0 / 700 / — / —` |
| `titleMedium` | `16.0 / 400 / 0.15 / —` | `17.0 / 400 / — / —` | `17.0 / 400 / — / —` |
| `titleSmall` | `14.0 / 500 / 0.1 / —` | `15.0 / 500 / — / —` | `15.0 / 500 / — / —` |
| `bodyLarge` | `16.0 / 400 / 0.5 / —` | `17.0 / 400 / — / —` | `17.0 / 700 / — / —` |
| `bodyMedium` | `14.0 / 400 / 0.25 / —` | `15.0 / 400 / — / —` | `15.0 / 400 / — / —` |
| `bodySmall` | `12.0 / 400 / 0.4 / —` | `13.0 / 400 / — / —` | `13.0 / 400 / — / —` |
| `labelLarge` | `14.0 / 500 / 1.25 / —` | `15.0 / 500 / — / —` | `15.0 / 700 / — / —` |
| `labelMedium` | `11.0 / 400 / 1.5 / —` | `12.0 / 400 / — / —` | `12.0 / 400 / — / —` |
| `labelSmall` | `10.0 / 400 / 1.5 / —` | `11.0 / 400 / — / —` | `11.0 / 400 / — / —` |

### 2021

| 角色 | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2096) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2114) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2132) |
| --- | --- | --- | --- |
| `displayLarge` | `57.0 / 400 / -0.25 / 1.12` | `57.0 / 400 / -0.25 / 1.12` | `57.0 / 400 / -0.25 / 1.12` |
| `displayMedium` | `45.0 / 400 / 0.0 / 1.16` | `45.0 / 400 / 0.0 / 1.16` | `45.0 / 400 / 0.0 / 1.16` |
| `displaySmall` | `36.0 / 400 / 0.0 / 1.22` | `36.0 / 400 / 0.0 / 1.22` | `36.0 / 400 / 0.0 / 1.22` |
| `headlineLarge` | `32.0 / 400 / 0.0 / 1.25` | `32.0 / 400 / 0.0 / 1.25` | `32.0 / 400 / 0.0 / 1.25` |
| `headlineMedium` | `28.0 / 400 / 0.0 / 1.29` | `28.0 / 400 / 0.0 / 1.29` | `28.0 / 400 / 0.0 / 1.29` |
| `headlineSmall` | `24.0 / 400 / 0.0 / 1.33` | `24.0 / 400 / 0.0 / 1.33` | `24.0 / 400 / 0.0 / 1.33` |
| `titleLarge` | `22.0 / 400 / 0.0 / 1.27` | `22.0 / 400 / 0.0 / 1.27` | `22.0 / 400 / 0.0 / 1.27` |
| `titleMedium` | `16.0 / 500 / 0.15 / 1.50` | `16.0 / 500 / 0.15 / 1.50` | `16.0 / 500 / 0.15 / 1.50` |
| `titleSmall` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` |
| `bodyLarge` | `16.0 / 400 / 0.5 / 1.50` | `16.0 / 400 / 0.5 / 1.50` | `16.0 / 400 / 0.5 / 1.50` |
| `bodyMedium` | `14.0 / 400 / 0.25 / 1.43` | `14.0 / 400 / 0.25 / 1.43` | `14.0 / 400 / 0.25 / 1.43` |
| `bodySmall` | `12.0 / 400 / 0.4 / 1.33` | `12.0 / 400 / 0.4 / 1.33` | `12.0 / 400 / 0.4 / 1.33` |
| `labelLarge` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` |
| `labelMedium` | `12.0 / 500 / 0.5 / 1.33` | `12.0 / 500 / 0.5 / 1.33` | `12.0 / 500 / 0.5 / 1.33` |
| `labelSmall` | `11.0 / 500 / 0.5 / 1.45` | `11.0 / 500 / 0.5 / 1.45` | `11.0 / 500 / 0.5 / 1.45` |

## Cupertino 文本角色

[文本主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L186) 提供 9 个样式及主色输入。优先读取显式覆盖。默认的[导航动作](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L422) 共享动作样式。下列颜色为初始常量。[上下文解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L125) 和[标签或主色覆盖](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L408) 可能改变颜色。单独保留绘制对象和阴影。度量顺序同上。

| 角色 | 字体 | 度量 | 初始色 |
| --- | --- | --- | --- |
| [`textStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L19) | `CupertinoSystemText` | `17.0 / — / -0.41 / —` | `CupertinoColors.label` |
| [`actionTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L34) | `CupertinoSystemText` | `17.0 / — / -0.41 / —` | `CupertinoColors.activeBlue` |
| [`actionSmallTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L49) | `CupertinoSystemText` | `15.0 / — / -0.23 / —` | `CupertinoColors.activeBlue` |
| [`tabLabelTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L63) | `CupertinoSystemText` | `10.0 / 500 / -0.24 / —` | `CupertinoColors.inactiveGray` |
| [`navTitleTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L72) | `CupertinoSystemText` | `17.0 / 600 / -0.41 / —` | `CupertinoColors.label` |
| [`navLargeTitleTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L81) | `CupertinoSystemDisplay` | `34.0 / 700 / 0.38 / —` | `CupertinoColors.label` |
| [`navActionTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L422) | `CupertinoSystemText` | `17.0 / — / -0.41 / —` | `CupertinoColors.activeBlue` |
| [`pickerTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L101) | `CupertinoSystemDisplay` | `21.0 / 400 / -0.6 / —` | `CupertinoColors.label` |
| [`dateTimePickerTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L116) | `CupertinoSystemDisplay` | `21 / 400 / 0.4 / —` | `CupertinoColors.label` |
