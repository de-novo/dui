English | [简体中文](../zh-CN/flutter-expressive.md) | [한국어](../ko/flutter-expressive.md)

# Flutter package contrast and expressive buttons

[Package pins](flutter-packages.md) · [Compatibility transfer](flutter-compatibility.md) · [Changed declarations](flutter-package-deltas.md) · [Comparison cases](flutter-package-scenarios.md)

All tables in this document describe the source of [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml#L3). Keep the matched import and lock as part of the evidence. Color and size are candidate values. The final widget, state, parent and device have not been observed.

## Theme construction and contrast

| Input | Condition and consequence |
| --- | --- |
| [`contrastLevel`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L494) | Omission selects [standard](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L234) `0.0`. Debug checks `−1.0…1.0` with `precisionErrorTolerance`. Without a seed the additional [check](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3054) compares exactly to `0.0 0.5 1.0`. Probe just inside and outside each bound separately. |
| [`colorSchemeSeed`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L524) | The seed excludes simultaneous scheme, primary swatch and primary color by assertion. A present seed selects the [generated scheme](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L531) with effective brightness and contrast. Keep seed, algorithm and dependencies. The fixed palettes below apply only to the unseeded default branch. |
| [`colorScheme`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L516) | Check explicit brightness agreement. When a scheme is already present, the default selection at [this assignment](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L538) preserves it. The earlier debug check still rejects custom levels without a seed. Compare with the [test source](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L155). |
| [`useMaterial3`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L492) | Defaults to true. With no seed, no scheme and this flag true, [brightness and level](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3043) select a fixed table. With the flag false and no seed this assignment path is skipped. Keep app high-contrast theme selection and system color overrides separate. |

## Palette by role

Eight-digit ARGB. `L D` indicate light or dark, `M H` medium or high contrast. Each column has 48 literal colors plus [`surfaceTint`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/color_scheme.dart#L1165) from `primary`. The 98 standard results agree with the [bundled light and dark tables](flutter-palette.md) even though the source of the tint changed. The 196 additional cells derive from independent package presets.

| Role | [`L`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L10) | [`D`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L62) | [`LM`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L114) | [`LH`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L167) | [`DM`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L220) | [`DH`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L273) |
| --- | --- | --- | --- | --- | --- | --- |
| `primary` | `FF6750A4` | `FFD0BCFF` | `FF4F378B` | `FF381E72` | `FFEADDFF` | `FFF6EDFF` |
| `onPrimary` | `FFFFFFFF` | `FF381E72` | `FFFFFFFF` | `FFFFFFFF` | `FF21005D` | `FF000000` |
| `primaryContainer` | `FFEADDFF` | `FF4F378B` | `FF6750A4` | `FF4F378B` | `FF9A82DB` | `FFD0BCFF` |
| `onPrimaryContainer` | `FF4F378B` | `FFEADDFF` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `primaryFixed` | `FFEADDFF` | `FFEADDFF` | `FF6750A4` | `FF4F378B` | `FFEADDFF` | `FFEADDFF` |
| `primaryFixedDim` | `FFD0BCFF` | `FFD0BCFF` | `FF4F378B` | `FF381E72` | `FFD0BCFF` | `FFD0BCFF` |
| `onPrimaryFixed` | `FF21005D` | `FF21005D` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `onPrimaryFixedVariant` | `FF4F378B` | `FF4F378B` | `FFFFFFFF` | `FFFFFFFF` | `FF381E72` | `FF000000` |
| `secondary` | `FF625B71` | `FFCCC2DC` | `FF4A4458` | `FF332D41` | `FFE8DEF8` | `FFF6EDFF` |
| `onSecondary` | `FFFFFFFF` | `FF332D41` | `FFFFFFFF` | `FFFFFFFF` | `FF1D192B` | `FF000000` |
| `secondaryContainer` | `FFE8DEF8` | `FF4A4458` | `FF625B71` | `FF4A4458` | `FF958DA5` | `FFCCC2DC` |
| `onSecondaryContainer` | `FF4A4458` | `FFE8DEF8` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `secondaryFixed` | `FFE8DEF8` | `FFE8DEF8` | `FF625B71` | `FF4A4458` | `FFE8DEF8` | `FFE8DEF8` |
| `secondaryFixedDim` | `FFCCC2DC` | `FFCCC2DC` | `FF4A4458` | `FF332D41` | `FFCCC2DC` | `FFCCC2DC` |
| `onSecondaryFixed` | `FF1D192B` | `FF1D192B` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `onSecondaryFixedVariant` | `FF4A4458` | `FF4A4458` | `FFFFFFFF` | `FFFFFFFF` | `FF332D41` | `FF000000` |
| `tertiary` | `FF7D5260` | `FFEFB8C8` | `FF633B48` | `FF492532` | `FFFFD8E4` | `FFFFECF1` |
| `onTertiary` | `FFFFFFFF` | `FF492532` | `FFFFFFFF` | `FFFFFFFF` | `FF31111D` | `FF000000` |
| `tertiaryContainer` | `FFFFD8E4` | `FF633B48` | `FF7D5260` | `FF633B48` | `FFB58392` | `FFEFB8C8` |
| `onTertiaryContainer` | `FF633B48` | `FFFFD8E4` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `tertiaryFixed` | `FFFFD8E4` | `FFFFD8E4` | `FF7D5260` | `FF633B48` | `FFFFD8E4` | `FFFFD8E4` |
| `tertiaryFixedDim` | `FFEFB8C8` | `FFEFB8C8` | `FF633B48` | `FF492532` | `FFEFB8C8` | `FFEFB8C8` |
| `onTertiaryFixed` | `FF31111D` | `FF31111D` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `onTertiaryFixedVariant` | `FF633B48` | `FF633B48` | `FFFFFFFF` | `FFFFFFFF` | `FF492532` | `FF000000` |
| `error` | `FFB3261E` | `FFF2B8B5` | `FF8C1D18` | `FF601410` | `FFF9DEDC` | `FFFCEEEE` |
| `onError` | `FFFFFFFF` | `FF601410` | `FFFFFFFF` | `FFFFFFFF` | `FF410E0B` | `FF000000` |
| `errorContainer` | `FFF9DEDC` | `FF8C1D18` | `FFB3261E` | `FF8C1D18` | `FFE46962` | `FFF2B8B5` |
| `onErrorContainer` | `FF8C1D18` | `FFF9DEDC` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `surface` | `FFFEF7FF` | `FF141218` | `FFFEF7FF` | `FFFEF7FF` | `FF141218` | `FF141218` |
| `onSurface` | `FF1D1B20` | `FFE6E0E9` | `FF000000` | `FF000000` | `FFFFFFFF` | `FFFFFFFF` |
| `surfaceDim` | `FFDED8E1` | `FF141218` | `FFDED8E1` | `FFDED8E1` | `FF141218` | `FF141218` |
| `surfaceBright` | `FFFEF7FF` | `FF3B383E` | `FFFEF7FF` | `FFFEF7FF` | `FF3B383E` | `FF3B383E` |
| `surfaceContainerLowest` | `FFFFFFFF` | `FF0F0D13` | `FFFFFFFF` | `FFFFFFFF` | `FF0F0D13` | `FF0F0D13` |
| `surfaceContainerLow` | `FFF7F2FA` | `FF1D1B20` | `FFF7F2FA` | `FFF7F2FA` | `FF1D1B20` | `FF1D1B20` |
| `surfaceContainer` | `FFF3EDF7` | `FF211F26` | `FFF3EDF7` | `FFF3EDF7` | `FF211F26` | `FF211F26` |
| `surfaceContainerHigh` | `FFECE6F0` | `FF2B2930` | `FFECE6F0` | `FFECE6F0` | `FF2B2930` | `FF2B2930` |
| `surfaceContainerHighest` | `FFE6E0E9` | `FF36343B` | `FFE6E0E9` | `FFE6E0E9` | `FF36343B` | `FF36343B` |
| `onSurfaceVariant` | `FF49454F` | `FFCAC4D0` | `FF322F37` | `FF000000` | `FFE7E0EC` | `FFFFFFFF` |
| `outline` | `FF79747E` | `FF938F99` | `FF49454F` | `FF322F37` | `FFAEA9B4` | `FFF5EEFA` |
| `outlineVariant` | `FFCAC4D0` | `FF49454F` | `FF79747E` | `FF49454F` | `FF938F99` | `FFCAC4D0` |
| `shadow` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `scrim` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `inverseSurface` | `FF322F35` | `FFE6E0E9` | `FF322F35` | `FF322F35` | `FFE6E0E9` | `FFE6E0E9` |
| `onInverseSurface` | `FFF5EFF7` | `FF322F35` | `FFFFFFFF` | `FFFFFFFF` | `FF1D1B20` | `FF000000` |
| `inversePrimary` | `FFD0BCFF` | `FF6750A4` | `FFD0BCFF` | `FFD0BCFF` | `FF4F378B` | `FF381E72` |
| `surfaceTint` | `FF6750A4` | `FFD0BCFF` | `FF4F378B` | `FF381E72` | `FFEADDFF` | `FFF6EDFF` |
| `background` | `FFFEF7FF` | `FF141218` | `FFFEF7FF` | `FFFEF7FF` | `FF141218` | `FF141218` |
| `onBackground` | `FF1D1B20` | `FFE6E0E9` | `FF000000` | `FF000000` | `FFFFFFFF` | `FFFFFFFF` |
| `surfaceVariant` | `FFE7E0EC` | `FF49454F` | `FFE7E0EC` | `FFE7E0EC` | `FF49454F` | `FF49454F` |

## Button inputs and precedence

The [Material branch](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L766) uses [`StyleVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L200) from the icon button theme or `material3`. Only `material3Expressive` reaches the generated sizes below. [Style merging](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L793) starts with an explicit style when supplied. For each selector the [fallback](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L1116) is the icon button theme style, then generated default. Verify explicit shape, padding, constraints, density, icon size and state property winners before comparing geometry.

| Input | Values | Default |
| --- | --- | --- |
| [`sizeVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L39) | `xSmall`, `small`, `medium`, `large`, `xLarge` | `small` |
| [`iconButtonWidth`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L57) | `narrow`, `standard`, `wide` | `standard` |
| [`shapeVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L69) | `round`, `square` | `round` |

## Dimensions and shapes

All 4 implementations have identical numeric minima, padding, icon sizes and corner radii across 15 size and width pairs. Read the table in logical pixels. Padding shows start and top. End equals start and bottom equals top. These are independent of the final layout box and hit target. The [default style](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L267) requests standard density and a padded tap target.

| Type | Padding | Minimum | Icon | Shape |
| --- | --- | --- | --- | --- |
| `standard` | [98](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L98) | [142](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L142) | [174](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L174) | [183](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L183) |
| `filled` | [123](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L123) | [167](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L167) | [199](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L199) | [208](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L208) |
| `filledTonal` | [123](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L123) | [167](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L167) | [199](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L199) | [208](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L208) |
| `outlined` | [109](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L109) | [153](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L153) | [185](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L185) | [194](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L194) |

| Size | Width | Minimum | Start / top | Icon | Square radius | Pressed radius |
| --- | --- | --- | --- | --- | --- | --- |
| `xSmall` | `narrow` | 28 × 32 | 4 / 6 | 20 | 12 | 8 |
| `xSmall` | `standard` | 32 × 32 | 6 / 6 | 20 | 12 | 8 |
| `xSmall` | `wide` | 40 × 32 | 10 / 6 | 20 | 12 | 8 |
| `small` | `narrow` | 32 × 40 | 4 / 8 | 24 | 12 | 8 |
| `small` | `standard` | 40 × 40 | 8 / 8 | 24 | 12 | 8 |
| `small` | `wide` | 52 × 40 | 14 / 8 | 24 | 12 | 8 |
| `medium` | `narrow` | 48 × 56 | 12 / 16 | 24 | 16 | 12 |
| `medium` | `standard` | 56 × 56 | 16 / 16 | 24 | 16 | 12 |
| `medium` | `wide` | 72 × 56 | 24 / 16 | 24 | 16 | 12 |
| `large` | `narrow` | 64 × 96 | 16 / 32 | 32 | 28 | 16 |
| `large` | `standard` | 96 × 96 | 32 / 32 | 32 | 28 | 16 |
| `large` | `wide` | 128 × 96 | 48 / 32 | 32 | 28 | 16 |
| `xLarge` | `narrow` | 104 × 136 | 32 / 48 | 40 | 28 | 16 |
| `xLarge` | `standard` | 136 × 136 | 48 / 48 | 40 | 28 | 16 |
| `xLarge` | `wide` | 184 × 136 | 72 / 48 | 40 | 28 | 16 |

For each axis the icon size plus both padding values equals the listed minimum. A pressed state [wins for shape](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L185). Otherwise [selected toggle](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L204) swaps the choice between stadium and rounded rectangle. A resting `round` uses a stadium and `square` uses the square radius above. [`isSelected`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L990) distinguishes a plain button from a toggle. A supplied [selected icon](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L799) also changes the child.

## State colors and interpolation

Pairs are background / foreground. `T` means transparent. Disabled foreground uses `onSurface` at alpha `0.38`. `D` means `onSurface` at alpha `0.1`. Preserve disabled and selected as separate state bits.

| Variant | `null` | `false` | `true` | Disabled background, ordinary / selected |
| --- | --- | --- | --- | --- |
| [`standard`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L44) | `T` / `onSurfaceVariant` | `T` / `onSurfaceVariant` | `T` / `primary` | `T` / `T` |
| [`filled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L44) | `primary` / `onPrimary` | `surfaceContainer` / `onSurfaceVariant` | `primary` / `onPrimary` | `D` / `D` |
| [`filledTonal`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L44) | `secondaryContainer` / `onSecondaryContainer` | `secondaryContainer` / `onSecondaryContainer` | `secondary` / `onSecondary` | `D` / `D` |
| [`outlined`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L44) | `T` / `onSurfaceVariant` | `T` / `onSurfaceVariant` | `inverseSurface` / `onInverseSurface` | `T` / `D` |

In the [overlay branch](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L74), inspect pressed, hovered and focused in order, with alpha `0.1 0.08 0.1` on the corresponding enabled foreground role. Test mixed state sets before claiming an overlay was drawn. [Outlined sides](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L272) return null for a selected toggle, otherwise `outlineVariant` with widths `1 1 1 2 3` in increasing size order.

The [style fields](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L830) and [theme variant](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button_theme.dart#L62) step at `t = 0.5`. Sample just below, exactly at and above the threshold. Keep the resulting shape animation, ink, text scaler, focus highlight and input area as separate comparisons. The [published tests](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_test.dart#L3608) and [midpoint checks](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_test.dart#L4294) are source references only.
