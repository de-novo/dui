English | [简体中文](../zh-CN/flutter-icons.md) | [한국어](../ko/flutter-icons.md)

# Flutter icon identity, fonts and variants

[Fonts](flutter-fonts.md) · [Animated paths](flutter-animated-icons.md) · [Packages](flutter-packages.md) · [Scenarios](flutter-resource-scenarios.md)

Preserve the written name even when two names paint alike. A name selects a constant, a platform getter or a drawing. A font and a code point can select a glyph. None of these establishes inclusion in the selected build or pixel fidelity.

## Scope and identity checks


With the [official analyzer](flutter-declarations.md) evaluate public static constants from [`Icons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L167), [`CupertinoIcons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/icons.dart#L63) and [`AnimatedIcons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons_data.dart#L27). Compare Flutter 3.50.4 at `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` with `material_ui` 1.5.0 and `cupertino_ui` 1.1.1. All 10,163 names and the compared fields agree across these two sets of libraries. They include 10,147 `IconData` values, 2 Cupertino string constants and 14 animated constants. Check family, package, fallback, integer code point and direction flag on `IconData`, and check animated samples [separately](flutter-animated-icons.md). The 20 adaptive getters are additional.

| Measure | [Material](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-material-icons.v1.json) | [Cupertino](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/cupertino-icons.v1.json) |
| --- | --- | --- |
| Family | `MaterialIcons` | `packages/cupertino_icons/CupertinoIcons` |
| Names · distinct code points · distinct glyph IDs | 8,825 · 8,622 · 8,622 | 1,322 · 1,234 · 1,214 |
| Mirrored names · names outside the basic multilingual plane | 303 · 2,254 | 4 · 0 |
| Code points with aliases · names in those groups · largest group | 203 · 406 · 2 | 84 · 172 · 4 |
| Full font `cmap` · outside the constants · absent required points | 8,667 · 45 · 0 | 1,274 · 40 · 0 |
| `maxp.numGlyphs` including glyph 0 | 8,661 | 1,257 |
| Name, code point or RTL mismatches with the table | 0 | 0 |

The [dui tables](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L137) cite `31362466d292b7be3d21fdc77555391dcde00c32`. All 16 recorded source hashes including animated data agree with files at the Flutter pin. Expand every nonempty style column back to a constant name and compare both directions. Keep `class_` distinct from `class`. For 2,235 Material base keys the filled, outlined, rounded and sharp counts are 2,231, 2,194, 2,200 and 2,200. The remaining 115 slots are absent combinations. Never generate a missing name by completing the product.

For Cupertino, `share` and `square_arrow_up` share `U+F4CA`. [`share_up`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/icons.dart#L423) uses `U+F220`. Both points reach glyph 941 in this font. In Material, 2,230 distinct points exceed `U+FFFF`. Compare Unicode scalars, retain the exact font digest and never reuse a glyph index in another file.

## Independent file check


Use the [Material archive pin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/bin/internal/material_fonts.version) and the [Cupertino lock](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L229) for [`cupertino_icons` 1.0.9](https://pub.dev/packages/cupertino_icons/versions/1.0.9). Record SHA-256 before and after extracting the full faces. No font is included here.

| Input | SHA-256 |
| --- | --- |
| `fonts.zip` | `e56fa8e9bb4589fde964be3de451f3e5b251e4a1eafb1dc98d94add034dd5a86` |
| `MaterialIcons-Regular.otf` | `d9865b671a09d683d13a863089d8825e0f61a37696ce5d7d448bc8023aa62453` |
| `cupertino_icons-1.0.9.tar.gz` | `41e005c33bd814be4d3096aff55b1908d419fde52ca656c8c47719ec745873cd` |
| `CupertinoIcons.ttf` | `67c44fe9183b002e79dde7f6977e2988661c9a3e4a3c5fce968787efdbed823c` |

Read the Unicode [`cmap`](https://learn.microsoft.com/en-us/typography/opentype/spec/cmap) subtables of formats 4 and 12 present in each face. Exclude glyph 0, require agreement on overlaps and check each index against [`maxp`](https://learn.microsoft.com/en-us/typography/opentype/spec/maxp). The resulting sets of points agree with an independent `fc-query` charset reading for both files. Outlines, runtime font selection, embedded subsets and rendering remain unverified.

## Platform choices and style


For each row, compare the base and suffixes `_outlined`, `_rounded`, `_sharp` on all three columns. All 20 [SDK getters](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L20) agree with the [proof table expansion](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L43) for both branches. The getter reads `defaultTargetPlatform`. Record the actual target independently of the theme platform. The [verdict script](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/content-verdicts.mjs#L141) supplies `apple: false`. Its result does not verify both branches.

| `Icons.adaptive` | Android · Fuchsia · Linux · Windows | iOS · macOS |
| --- | --- | --- |
| `arrow_back` | `arrow_back` | `arrow_back_ios` |
| `arrow_forward` | `arrow_forward` | `arrow_forward_ios` |
| `flip_camera` | `flip_camera_android` | `flip_camera_ios` |
| `more` | `more_vert` | `more_horiz` |
| `share` | `share` | `ios_share` |

| Stage | Read and verify |
| --- | --- |
| [`Icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L76) · [theme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme.dart#L64) | Record explicit overrides first. The [theme fallback](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme_data.dart#L50) supplies size 24, fill 0, weight 400, grade 0, optical size 48, black, opacity 1, no shadows, text scaling off. Assert fill in `[0,1]` and weight and optical size above 0 when supplied. `fontWeight` and `weight` are separate inputs. |
| [Scale](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L267) · [ink](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L293) · [axes](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L307) | With scaling enabled, scale the chosen size through the local text scaler. A null icon retains a labelled square. For glyphs apply theme opacity to the color, with foreground paint for explicit blend mode. The generic variation constructor carries `FILL`, `wght`, `GRAD` and `opsz`. Recheck tag and face ranges. |
| [Direction](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L333) · [proof](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L35) | A matching glyph in RTL reflects horizontally about the center. Retain the outer semantics label and exclusion of the glyph. The proof tries the bare Cupertino family before the package family. Check a collision against the SDK package-qualified request. |
| [Model](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L1085) · [reader](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/crates/dui-native-map/src/content/widgets/values/styles.rs#L163) · [paint](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol/glyph.rs#L37) | Separate the named proof table from the Rust custom glyph reader. Compare `symbol` identity, character, family sequence and attached bytes. Check the file branch before installed fonts. The [axis check](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol/glyph.rs#L57) clamps present axes and can reject a missing axis on a variable face. Missing glyph, missing font and empty outline are distinct. |

## Build subset decision


1. The [tool](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L95) requires a font manifest, the tree shaking flag set to `true` and a non-debug mode. [Font input](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L188) must exist, have at least 12 bytes and match a supported MIME type. Check [subset or copy](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L156) per file.
2. Compare [recorded uses](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L106) with package-qualified font families and code points. A missing recording, [nonconstant use](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L381) and a [multiple-file icon family](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L305) have failure paths. A [missing family](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L141) is logged separately.
3. For an included but unused [known family](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L277), the tool can keep 57415 for `MaterialIcons` or 62418 for `packages/cupertino_icons/CupertinoIcons`. Presence of that point alone does not establish an app reference. Verify selected build files with the same code point check, independent of any developer-installed font.
