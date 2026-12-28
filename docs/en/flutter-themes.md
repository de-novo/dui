English | [简体中文](../zh-CN/flutter-themes.md) | [한국어](../ko/flutter-themes.md)

# Flutter theme resolution

[Mobile platform selection and theme overrides](flutter-mobile-scope.md) · [Adaptive controls](flutter-adaptive.md)

[Input index](flutter-theme-index.md) · [Roles and typography](flutter-palette.md) · [Named colors](flutter-swatches.md) · [Media](flutter-environment.md) · [Comparisons](flutter-environment-scenarios.md)

Use the [pinned bundled SDK](flutter-declarations.md) and keep [separate package versions](flutter-packages.md) distinct. Reconstruct each decision from the original caller and the closest inherited data at that element. A theme fact can change layout, drawing, behavior and accessibility together. Preserve per-part state resolution from the [control review](flutter-state.md).

## Material app selection

[`MaterialApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L998) treats a null theme mode as `system`. Evaluate mode and platform brightness, then high contrast. Take the first supplied theme in order. No case synthesizes a missing dark or high-contrast theme. Record the actual theme brightness for the overlay request. That request alone cannot verify system chrome.

| Mode | Platform | High contrast | Order |
| --- | --- | --- | --- |
| `light` | `light` | `false` | `theme` → `ThemeData()` |
| `light` | `light` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `light` | `dark` | `false` | `theme` → `ThemeData()` |
| `light` | `dark` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `dark` | `light` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `dark` | `light` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |
| `dark` | `dark` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `dark` | `dark` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |
| `system` | `light` | `false` | `theme` → `ThemeData()` |
| `system` | `light` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `system` | `dark` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `system` | `dark` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |

There are 12 rows and 16 presence combinations for the four optional themes. For a full static decision table, 192 selections split as follows. Each branch count includes cases with unused themes supplied. Test an explicit null mode as an additional equivalence check.

| `highContrastDarkTheme` | `darkTheme` | `highContrastTheme` | `theme` | `ThemeData()` |
| --- | --- | --- | --- | --- |
| 24 | 36 | 30 | 51 | 51 |

The [selection and cursor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1020) defaults use the chosen primary with opacity 0.40 and the primary itself. Overrides come from the text selection theme. Compare the [nested selection scope](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L144) and the actual editable widget. The app builder receives a context below the theme.

## Material factory and overlays

[`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L265) accepts 90 optional inputs. Keep unknown caller expressions separate from null and distinguish direct defaults from assignments in the factory. The following groups follow the source sections.

| Section | Inputs | Names |
| --- | --- | --- |
| General | 13 | `adaptations`, `applyElevationOverlayColor`, `cupertinoOverrideTheme`, `extensions`, `inputDecorationTheme`, `materialTapTargetSize`, `pageTransitionsTheme`, `platform`, `scrollbarTheme`, `splashFactory`, `useMaterial3`, `useSystemColors`, `visualDensity` |
| Color | 20 | `colorScheme`, `brightness`, `colorSchemeSeed`, `canvasColor`, `cardColor`, `disabledColor`, `dividerColor`, `focusColor`, `highlightColor`, `hintColor`, `hoverColor`, `primaryColor`, `primaryColorDark`, `primaryColorLight`, `primarySwatch`, `scaffoldBackgroundColor`, `secondaryHeaderColor`, `shadowColor`, `splashColor`, `unselectedWidgetColor` |
| Text and icons | 8 | `fontFamily`, `fontFamilyFallback`, `package`, `iconTheme`, `primaryIconTheme`, `primaryTextTheme`, `textTheme`, `typography` |
| Component themes | 46 | `actionIconTheme`, `appBarTheme`, `badgeTheme`, `bannerTheme`, `bottomAppBarTheme`, `bottomNavigationBarTheme`, `bottomSheetTheme`, `buttonTheme`, `cardTheme`, `carouselViewTheme`, `checkboxTheme`, `chipTheme`, `dataTableTheme`, `datePickerTheme`, `dialogTheme`, `dividerTheme`, `drawerTheme`, `dropdownMenuTheme`, `elevatedButtonTheme`, `expansionTileTheme`, `filledButtonTheme`, `floatingActionButtonTheme`, `iconButtonTheme`, `listTileTheme`, `menuBarTheme`, `menuButtonTheme`, `menuTheme`, `navigationBarTheme`, `navigationDrawerTheme`, `navigationRailTheme`, `outlinedButtonTheme`, `popupMenuTheme`, `progressIndicatorTheme`, `radioTheme`, `searchBarTheme`, `searchViewTheme`, `segmentedButtonTheme`, `sliderTheme`, `snackBarTheme`, `switchTheme`, `tabBarTheme`, `textButtonTheme`, `textSelectionTheme`, `timePickerTheme`, `toggleButtonsTheme`, `tooltipTheme` |
| Deprecated inputs | 3 | `buttonBarTheme`, `dialogBackgroundColor`, `indicatorColor` |

| Source | Resolution and limits |
| --- | --- |
| [`platform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L398) · [`visualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3252) | Default target platform unless explicit. Android, iOS and Fuchsia default to padded targets and standard density. Linux, macOS and Windows default to shrink wrapping and compact density. Check each control for local overrides. |
| [`VisualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3188) · [`effectiveConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3330) | Each axis spans −4 through 4. Standard, comfortable and compact use 0, −1 and −2 per axis. [Multiply by 4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3307) logical pixels for the base adjustment. Add to the corresponding minimum and clamp to zero through its maximum. A control can apply a different adjustment. |
| [`useMaterial3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L413) · `splashFactory` | Defaults to true. When no factory is supplied, the default ink is sparkle on native Android and ripple on other targets under Material 3. With the flag off it is splash. A selected ink factory does not establish shader support. |
| [`brightness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L423) · `colorSchemeSeed` | Explicit brightness, scheme brightness, then light. Enabled assertions reject a mismatch. A nonnull seed excludes explicit scheme, primary swatch and primary color individually. A seed enters the generated-scheme branch even when Material 3 is off. |
| [`primaryColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L447) · [`fromSwatch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L476) | In the seed or Material 3 branch the legacy primary defaults to surface when dark and primary when light. Canvas, scaffold and card take surface when unset. Trace remaining legacy defaults before the final swatch fallback. Keep all three color origins. |
| [`applyElevationOverlayColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L458) · [`Material`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L512) · [`applyOverlay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevation_overlay.dart#L99) | This default tests the supplied brightness in the scheme branch. Compare explicit dark with a dark scheme alone. The Material 3 paint path uses surface tint here. The older overlay requires a positive elevation, enabled flag, dark theme and surface match ignoring alpha. |
| [`useSystemColors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L687) · [`platformProvidesSystemColors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1740) | False by default. Even when requested, the [override](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1829) returns the existing theme for the pinned native engine whose capability is false. Keep the environment capability separate from intent. |

## Inheritance, local changes and adaptation

| Step | What must survive conversion |
| --- | --- |
| [`Theme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L122) · [`InheritedTheme.capture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_theme.dart#L87) | Read the nearest Material scope, otherwise a Cupertino-derived theme, otherwise the fallback. Apply localization. When a route captures themes, preserve the nearest inherited theme per runtime type on that path, destination boundary and capture time. Check later refresh separately. |
| [`raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L700) · [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1484) | Distinguish a fully populated theme, a factory call and a copy. The copy lacks `useSystemColors`, `colorSchemeSeed`, `primarySwatch`, `fontFamily`, `fontFamilyFallback` and `package`. [Changing brightness](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1641) copies the scheme. Compare the previously resolved fields individually before assuming defaults have been recomputed. |
| [`extensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1819) · [`adaptationMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L897) | Key each input by its declared type key and retain iterable order. Test two entries sharing a key and reverse them. Preserve user-defined behavior as unresolved until independently observed. Compare the typed lookup [for extensions](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L993) and [for adaptations](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L895). |
| [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L593) · [`SwitchThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L930) | Observe the size and build paths independently. A custom adaptation can run at each. The [default](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1897) returns an empty switch theme on iOS and macOS and preserves the supplied theme elsewhere. Repeat with the ordinary Material constructor. |
| [`AnimatedTheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1056) · [`ThemeData.lerp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1938) | Animation style can override duration and curve or disable animation. The ordinary defaults are [200 ms](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L20) and [linear](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L249). Compare the transformed progress below, at and above 0.5. Platform, tap targets, ink and Material generation switch discretely. Density and [scheme colors](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1281) interpolate while scheme brightness switches. |
| [`ThemeExtension.lerp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1794) | Each starting key calls the starting extension with its ending counterpart or null. Destination-only keys are added directly. Test a shared key, removal and introduction. Keep an app-defined interpolation separate from built-in color interpolation. |

## Cupertino and mixed scopes

[`CupertinoApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L654) resolves its theme or a default one. The overlay brightness uses effective theme brightness with platform fallback. The app introduces a base interface level. Selection uses the primary color with opacity 0.2 and the cursor uses the primary itself. [`CupertinoTheme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L69) resolves the nearest data against the current context. [Brightness lookup](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L90) can consult media brightness when the theme leaves it unspecified.

[Defaults](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L22) cover all 8 [theme inputs](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L181). [`noDefault`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L275) preserves what was explicitly provided. Compare an unset input with an explicit value equal to the old effective default before changing the ancestor.

| Input | Initial source |
| --- | --- |
| `brightness` | `null` |
| `primaryColor` | `CupertinoColors.systemBlue` |
| `primaryContrastingColor` | `CupertinoColors.white` |
| `textTheme` | `CupertinoColors.label, CupertinoColors.inactiveGray, primaryColor` |
| `barBackgroundColor` | `F0F9F9F9 / F01D1D1D` |
| `scaffoldBackgroundColor` | `CupertinoColors.systemBackground` |
| `selectionHandleColor` | `CupertinoColors.systemBlue` |
| `applyThemeToAll` | `false` |

- [Material wrapping](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L156) prefers existing inherited Cupertino data. Otherwise [derive Cupertino data](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L2970) using explicit override values first. Track brightness, scheme primary and on-primary, scaffold background and selection handle independently. The inherited [icon theme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L124) is a separate scope.
- [Cupertino to Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3072) seeds from the Cupertino primary and supplies the primary and contrasting color to the scheme. Missing brightness falls back to light on this path. Test dark media with no explicit theme brightness.
- [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L680) selects the explicit active track first. Otherwise a widget flag, then the theme flag, controls primary use. The fallback is system green. Resolve the chosen [dynamic color](flutter-swatches.md) in its consumer context.

For [dui conversion](flutter-model.md), preserve the selected environment, owner, role, local override, state and animation sample before converting an effective value. A static getter does not prove a captured frame. Do not bake an unknown extension into the palette or use a generic tint to cover an unsupported effect.
