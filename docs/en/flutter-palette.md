English | [简体中文](../zh-CN/flutter-palette.md) | [한국어](../ko/flutter-palette.md)

# Flutter colors and typography by origin

[Theme resolution](flutter-themes.md) · [Input index](flutter-theme-index.md) · [Text metrics](flutter-text.md) · [Scenarios](flutter-environment-scenarios.md)

Follow the pinned Flutter 3.50.4 sources below for the bundled libraries. Check [package differences](flutter-packages.md) before applying these facts to separate packages. These are static defaults and derived values. Rendering, loaded fonts and platform colors remain unverified.

## Material color roles

The unnamed [`ColorScheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L160) needs brightness and 8 colors. For 41 other inputs follow the getter when omitted. The table covers all 49 color inputs, including deprecated roles. Values are eight-digit ARGB in base 16. The four named constructors each specify brightness and 10 colors. Follow getters for the remainder. The last two columns come from the complete [light](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3380) and [dark](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3434) Material 3 constants in `ThemeData`.

| Role | Unnamed fallback | [`light`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L424) | [`dark`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L512) | [`highContrastLight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L605) | [`highContrastDark`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L694) | `M3Light` | `M3Dark` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `primary` | Required | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FF6750A4` | `FFD0BCFF` |
| `onPrimary` | Required | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF381E72` |
| `primaryContainer` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L845) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFEADDFF` | `FF4F378B` |
| `onPrimaryContainer` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L855) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF4F378B` | `FFEADDFF` |
| `primaryFixed` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L861) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFEADDFF` | `FFEADDFF` |
| `primaryFixedDim` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L866) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFD0BCFF` | `FFD0BCFF` |
| `onPrimaryFixed` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L872) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF21005D` | `FF21005D` |
| `onPrimaryFixedVariant` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L878) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF4F378B` | `FF4F378B` |
| `secondary` | Required | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FF625B71` | `FFCCC2DC` |
| `onSecondary` | Required | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FFFFFFFF` | `FF332D41` |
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
| `error` | Required | `FFB00020` | `FFCF6679` | `FF790000` | `FF9B374D` | `FFB3261E` | `FFF2B8B5` |
| `onError` | Required | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF601410` |
| `errorContainer` | [`error`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L997) | `FFB00020` | `FFCF6679` | `FF790000` | `FF9B374D` | `FFF9DEDC` | `FF8C1D18` |
| `onErrorContainer` | [`onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1007) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF8C1D18` | `FFF9DEDC` |
| `surface` | Required | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF141218` |
| `onSurface` | Required | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF1D1B20` | `FFE6E0E9` |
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

A deprecated role can affect current ones. With `onBackground` explicitly different from `onSurface`, omitted `outline` and `outlineVariant` read `onBackground`. The getter of `surfaceVariant` falls back to `surface`. The [replacement guidance](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1024) points to `surfaceContainerHighest`. Keep migration advice separate from the getter in this edition.

## Calculated schemes

[`fromSwatch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L798) has 6 inputs. The initial swatch is blue and brightness light. Absent secondary uses the primary swatch in light mode and teal accent 200 in dark mode. The default surface is white or grey 800 and the default error is red 700. Foreground choices for primary and secondary use estimated brightness separately. Preserve direct overrides and the deprecated background input.

[`fromSeed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L268) has 53 inputs. Freeze the seed, brightness, [variant and contrast](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1976), [`material_color_utilities` 0.13.0](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml#L20) and per-role overrides. Contrast defaults to 0 and the assertion includes −1 and 1. Test −1.01 and 1.01 separately. Default brightness is light and variant `tonalSpot`. Probe every variant against both brightnesses at −1, 0 and 1 for a baseline of 54 combinations per seed. Generated colors remain unverified.

`tonalSpot`, `fidelity`, `content`, `monochrome`, `neutral`, `vibrant`, `expressive`, `rainbow`, `fruitSalad`

[`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L343) and [`surfaceTint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L415) both default to the generated primary. Override only `primary`. The generated tint still depends on the original scheme. In the unnamed constructor the tint getter reads the provided primary. Preserve origin even when colors initially match.

## Material text geometry

[`Typography()`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L95) redirects to 2018. The [`ThemeData` factory](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L505) normally selects 2021 for Material 3 and 2014 otherwise. In [2021](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L197), text colors depend on scheme surface and on-surface. The [platform choice](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L218) distinguishes Android and Fuchsia, iOS, Windows, macOS and Linux. Compare [Roboto](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L376) with [Cupertino display and text families](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L995), then follow user family, fallback, package and theme merges. Resolve actual font files separately.

[`Theme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L129) takes the script category from material localization with `englishLike` as fallback. [Localization](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1757) merges geometry with the base theme. Across the bundled localization file, 82 direct script-category declarations split into 58 `englishLike`, 8 `dense` and 16 `tall`. Other locale classes can inherit a category. Compare [English](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L8585), [Korean](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L26087), [Chinese](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L46301) and [Thai](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L42269) only after selecting a supported locale and delegate.

Each of the 135 entries below is size in logical pixels, requested numeric weight, letter spacing and height multiplier before text scaling. A dash is unspecified. All use `inherit = false`. The dense baseline is ideographic and the others alphabetic. The 2021 entries specify even leading distribution. Preserve those fields alongside the actual shaped baseline.

### 2014

| Role | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1384) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1624) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1846) |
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

| Role | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1499) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1737) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1958) |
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

| Role | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2096) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2114) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2132) |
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

## Cupertino text roles

The [text theme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L186) exposes 9 styles plus a primary color input. Read each explicit override first. In the defaults, [navigation actions](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L422) share the action style. The color below is the initial constant. [Context resolution](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L125) and [label or primary overrides](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L408) can change it. Keep paint objects and shadows separate. The metric columns follow the order above.

| Role | Family | Metrics | Initial color |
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
