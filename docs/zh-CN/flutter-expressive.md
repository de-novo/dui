[English](../en/flutter-expressive.md) | 简体中文 | [한국어](../ko/flutter-expressive.md)

# Flutter 独立包对比度与表现型按钮

[包版本](flutter-packages.md) · [兼容传递](flutter-compatibility.md) · [变化声明](flutter-package-deltas.md) · [对照场景](flutter-package-scenarios.md)

本页表格依据 [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml#L3) 源码。保留匹配的导入和锁文件。颜色、大小均为候选值。尚未观测实际组件、状态、父节点和设备。

## 主题构建与对比度

| 输入 | 条件和结果 |
| --- | --- |
| [`contrastLevel`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L494) | 省略时用[标准](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L234) `0.0`。调试时考虑 `precisionErrorTolerance` 校验 `−1.0…1.0`。无种子时额外[检查](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3054)要求精确等于 `0.0 0.5 1.0`。分别检查每个边界内外。 |
| [`colorSchemeSeed`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L524) | 断言限制种子与显式方案、主色板、主色并用。有种子时用有效亮度和对比度[生成方案](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L531)。保留种子、算法与依赖。下列固定色板仅适用于无种子的默认分支。 |
| [`colorScheme`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L516) | 核对显式亮度一致性。已有方案时，[默认选择处](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L538)保留该方案。无种子的自定义对比度仍会被前述调试检查拒绝。对照[测试源码](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L155)。 |
| [`useMaterial3`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L492) | 默认开启。无种子、无方案且开关为真时，按[亮度与级别](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3043)选固定表。开关为假且无种子时跳过这次赋值。另查应用高对比主题选择和系统颜色覆盖。 |

## 各角色色板

八位 ARGB。`L D` 表示浅色、深色，`M H` 为中等、高对比。每列有 48 个颜色字面量和源于 `primary` 的 [`surfaceTint`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/color_scheme.dart#L1165)。色调来源变化后，98 个标准结果仍与[内置浅色和深色表](flutter-palette.md)相同。额外 196 格来自独立包预设。

| 角色 | [`L`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L10) | [`D`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L62) | [`LM`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L114) | [`LH`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L167) | [`DM`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L220) | [`DH`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L273) |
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

## 按钮输入与优先级

[Material 分支](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L766)使用图标按钮主题的 [`StyleVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L200) 或 `material3`。仅 `material3Expressive` 到达下列生成尺寸。存在显式样式时，[样式合并](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L793)从该样式出发。每个选择项的[回退次序](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L1116)是图标按钮主题样式、生成默认值。比较几何前核实显式形状、内边距、约束、密度、图标大小与最终状态属性。

| 输入 | 值 | 默认值 |
| --- | --- | --- |
| [`sizeVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L39) | `xSmall`, `small`, `medium`, `large`, `xLarge` | `small` |
| [`iconButtonWidth`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L57) | `narrow`, `standard`, `wide` | `standard` |
| [`shapeVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L69) | `round`, `square` | `round` |

## 尺寸和形状

4 种实现的 15 对大小与宽度组合具有相同的最小尺寸、内边距、图标大小和圆角半径。单位为逻辑像素。内边距列给出起始和上方，末端等于起始，下方等于上方。最终布局框和命中范围另算。[默认样式](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L267)请求标准密度和带内边距的触控目标。

| 类型 | 内边距 | 最小 | 图标 | 形状 |
| --- | --- | --- | --- | --- |
| `standard` | [98](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L98) | [142](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L142) | [174](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L174) | [183](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L183) |
| `filled` | [123](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L123) | [167](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L167) | [199](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L199) | [208](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L208) |
| `filledTonal` | [123](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L123) | [167](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L167) | [199](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L199) | [208](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L208) |
| `outlined` | [109](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L109) | [153](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L153) | [185](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L185) | [194](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L194) |

| 大小 | 宽度 | 最小尺寸 | 起始 / 上方 | 图标 | 方形半径 | 按下半径 |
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

每个轴上图标大小加两侧内边距等于所列最小尺寸。[按压形状](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L185)优先。否则，[切换按钮选中](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L204)时对调胶囊形和圆角矩形。静止时 `round` 为胶囊形，`square` 采用上表方形半径。[`isSelected`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L990) 区分普通与切换按钮。若传入[选中图标](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L799)，子节点也会改变。

## 状态色与插值

每对是背景与前景。`T` 表示透明。禁用前景用 `onSurface`，透明通道为 `0.38`。`D` 表示透明通道为 `0.1` 的 `onSurface`。分别保留禁用与选中状态位。

| 变体 | `null` | `false` | `true` | 禁用背景，普通 / 选中 |
| --- | --- | --- | --- | --- |
| [`standard`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L44) | `T` / `onSurfaceVariant` | `T` / `onSurfaceVariant` | `T` / `primary` | `T` / `T` |
| [`filled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L44) | `primary` / `onPrimary` | `surfaceContainer` / `onSurfaceVariant` | `primary` / `onPrimary` | `D` / `D` |
| [`filledTonal`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L44) | `secondaryContainer` / `onSecondaryContainer` | `secondaryContainer` / `onSecondaryContainer` | `secondary` / `onSecondary` | `D` / `D` |
| [`outlined`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L44) | `T` / `onSurfaceVariant` | `T` / `onSurfaceVariant` | `inverseSurface` / `onInverseSurface` | `T` / `D` |

[覆盖色分支](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L74)按按下、悬停、焦点顺序检查，在对应的启用前景角色上使用透明通道 `0.1 0.08 0.1`。先检查组合状态再判断实际绘制。[描边](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L272)在切换按钮已选时为 null，否则用 `outlineVariant`，按大小递增对应宽度 `1 1 1 2 3`。

[样式字段](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L830)与[主题变体](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button_theme.dart#L62)在 `t = 0.5` 时切换。在阈值前、正好相等和之后采样。形状动画、墨水效果、文字缩放、焦点高亮和输入范围另行比较。[发布的测试](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_test.dart#L3608)与[中点检查](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_test.dart#L4294)仅作源码依据。
