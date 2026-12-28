English | [简体中文](../zh-CN/flutter-bundles.md) | [한국어](../ko/flutter-bundles.md)

# Flutter theme and style inputs

[Screen cases](flutter-bundle-cases.md) · [Selection rules](flutter-bundle-controls.md) · [Other UI inputs](flutter-bundle-extra.md) · [Table guide](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Which value reaches the screen?** Start with the visible difference. Locate one occurrence, part and frame. Select the applicable theme and state before comparing a property. The same property can be a candidate on many paths.

| Difference | Inspect first | Evidence |
| --- | --- | --- |
| Low contrast after a theme change | Check the selected root. In `18` of `64` effective cases the framework chooses a contrast theme outside the current app root selector. | [`FB01`](flutter-bundle-cases.md) · [`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) |
| Wrong field direction or gap in the outline | Theme defaults and decoration have different fields. Measure the floating label as it moves. | [`FB02–03`](flutter-bundle-cases.md) · [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) |
| Wrong glyph color or size | Separate the app bar icon, actions, icon theme and local flag. Record the scaler at the original size. | [`FB04–05`](flutter-bundle-cases.md) · [`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) |
| Wrong press or selection feedback | Compare the resolver result per state set, including a null that defers to another source. | [`FB06–08`](flutter-bundle-cases.md) · [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv) |
| Grid, corners or cover image wrong | Check the concrete delegate, decoration subtype and current animation value before reading a member. | [`FB09–10`](flutter-bundle-cases.md) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv) |
| Missing text, action, announcement or movement | Check content, context and interaction alongside style, including named arguments without a getter. | [`FA01–16`](flutter-bundle-extra.md) · [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) |

## How to read one result

Example `fp07451` in [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv) starts at `MaterialApp.theme` (`fr1478`), takes `ThemeData.inputDecorationTheme` (`fr2345`) and asks for `hintTextDirection` (`fr1292`) on `TextField/hint`. The [registry](flutter-registry.md) can target `writingDirection`. The second step `fe2468` has no such getter on `InputDecorationThemeData`. Require the actual decoration or resolved direction. A missing hint direction cannot become a theme value just because there is a writer.

## Coverage of nested inputs

[`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) · [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) · [`paths-01`](../evidence/flutter/3.50.4/bundles/paths-01.tsv) · [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv)

| Unit | Total | Partition |
| --- | --- | --- |
| Outer inputs | 218 | `85` groups project onto `63` types. Each outer input also starts a separate trace, even when reachable from another one. |
| Registered members | 788 | `85` nested, `622` with a write candidate, `1` without a direct write, `80` unconverted |
| Immediate steps | 3,145 | `461` nested and `2,684` terminal. After wrapper access, `2,902` same type, `36` wider nullable targets, `207` missing getters. |
| Paths by depth | 11,618 | `1 → 2,684` · `2 → 5,222` · `3 → 3,460` · `4 → 252` |
| Paths by output | 11,618 | `10,309 linked` · `125 noWrites` · `1,184 unconverted`. The `703` distinct terminals have `118` possible model properties in total. |
| Paths by member access | 11,618 | `10,279 same` · `240 rightNull` · `1,099 absent`. Missing steps affect `893 linked` and `206 unconverted` paths. Check concrete types on `899` and the decoration mapping on `200`. |

**Evidence limit.** These are possible routes through the pinned tables and SDK. No app ran. A declaration, a valid getter, an observed value, a converted winner, GPUI output and independent verification are separate observations. Keep downstream results `unverified`. See [selection](flutter-bundle-controls.md), [reproduction](flutter-bundle-fields.md) and [host limits](flutter-observations.md).
