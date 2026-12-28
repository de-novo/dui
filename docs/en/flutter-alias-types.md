English | [简体中文](../zh-CN/flutter-alias-types.md) | [한국어](../ko/flutter-alias-types.md)

# Flutter alias types and value resolution

[Overview](flutter-sample-values.md) · [520 samples](flutter-sample-index.md) · [Replay](flutter-sample-controls.md) · [Alias lookup](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

**A converter alias reuses a rule.** Resolve the actual receiver's SDK value before attributing the defining sample to that receiver. Of 2,251 aliases, 533 change only outer nullability and 236 have other differences. The [lookup](flutter-alias-index.md) includes every spelling, including aliases skipped by a [sample test](flutter-fixture-style.md).

## Resolve the declared value

1. At the [SDK pin](flutter-declarations.md), take the 2,568 linked spellings and 49 without a direct write. Across the 482 selected receiver declarations, join each SDK member by owner token, selected declaration token and read or write direction. Keep static members on their owner. This resolves 2,617 paths to 2,603 declaration positions. There are 366 definitions. The 2,251 aliases name 202 of those definitions as `as` targets.
2. Use the official Dart 3.14.4 analyzer 14.8.0 session and the receiver's interface member type after substitution. Read the result type for 2,207 instance fields, 404 explicit getters and five static members. For `rendering.RenderTransform.transform` use the setter's one `Matrix4` argument. It has no read result in this selection. Compare to `widgets.Transform.transform` at the value position.
3. Let `A` be the alias value type and `D` the defining value type. Compare analyzer type equality first. Ask `TypeSystem.isSubtypeOf` in both directions, then repeat with `promoteToNonNull` on each side. Keep inner generic arguments, library identity and original outer nullability. No expression, constructor or application is executed.

| Code | Type relationship in this snapshot | Follow-up |
| --- | --- | --- |
| E | `A = D` | Check unit, default, state, read versus write and destination. |
| N+ | `A` excludes null, `D` allows null. Their non-null types coincide. | A null example from the definition needs another input on the alias side. |
| N– | `A` allows null, `D` excludes null. Their non-null types coincide. | Trace whether null defers to a theme, inherits or suppresses the write. |
| S | `A` is a strict subtype of `D` after excluding the previous cases. | A sample of a broader shape or alignment can be outside the alias domain. |
| S? | Only after removing null is `A` a strict subtype of `D`. | Six `EdgeInsets?`, two `EdgeInsetsDirectional?` and two `ColorFilter?` paths. Retain direction or filter behavior. |
| X | Neither direction after promotion | Identify the source of the effective value separately. |

## Compare the sample test population

Count aliases once per code. In the last columns count one candidate for each eligible alias and sample row pair. The [target and companion guard](flutter-fixture-style.md) removes some combinations. These counts predict inputs to a check, with no test result inferred.

| Code | Aliases | Eligible | Without | Pairs | Skipped pairs |
| --- | --- | --- | --- | --- | --- |
| E | 1,482 | 1,462 | 20 | 5,069 | 33 |
| N+ | 218 | 210 | 8 | 600 | 20 |
| N– | 315 | 313 | 2 | 883 | 8 |
| S | 54 | 54 | 0 | 388 | 0 |
| S? | 10 | 10 | 0 | 50 | 0 |
| X | 172 | 171 | 1 | 501 | 4 |
| All | 2,251 | 2,220 | 31 | 7,491 | 65 |

## Resolve the 172 remaining pairs

Only `material.ScrollbarThemeData.thickness` among the 172 has no eligible sample comparison. A runnable comparison can still start from a value already resolved by another layer. Use a separate control for each type of dependency.

| Alias → definition | Aliases | Candidate pairs | Minimum independent comparison |
| --- | --- | --- | --- |
| `WidgetStateProperty` → value | 111 | 401 | [Resolve](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L891) for the exact states, then suppress or fall back if the result is null. Compare default, hovered, focused, disabled and combined states. |
| Value → `WidgetStateProperty` | 29 | 30 | Preserve a supplied color or size. Check which state or part consumes it. A single value cannot establish state coverage. |
| `Animation` → value | 14 | 34 | Check a fixed frame, progress, reversal and a second frame. In [SlideTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L190) keep the child's size and direction. |
| `double` → `TextScaler` | 10 | 10 | Compare actual [scaled sizes](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L45) at more than one input size. |
| `BoxShadow` → `List<BoxShadow>` | 3 | 3 | Check omitted, null, empty and singleton. Then use two overlapping shadows to check list order. |
| `ImageFilterConfig` → `ImageFilter` | 2 | 2 | Capture the [resolution context](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image_filter_config.dart#L129) and resulting filter before comparison. |
| `NavigationRailLabelType` → `NavigationDestinationLabelBehavior` | 2 | 2 | Compare symbol names and selected state independently. See the counterexample below. |
| `dart:ui.TextStyle` → `painting.TextStyle` | 1 | 19 | Keep the [engine text style](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1741) and [framework text style](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L468) distinct. Compare effective runs and paragraph metrics. |

## Two misleading similarities

Among 7,491 eligible candidate comparisons, 317 use an enum on the alias side. Matching the stored value against members of that exact enum finds 315 names. The other two use [SM895](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L23864), a [bar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L342) value `alwaysHide`, for `material.NavigationRail.labelType` and `material.NavigationRailThemeData.labelType`. The [rail](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1082) accepts `none`, `selected` or `all`. The [converter](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/rules/input/native.v1.json#L12719) accepts both hiding names for this rule. That can make a comparison agree even when the supplied token belongs to the other enum.

With the rail collapsed, start with `none` and `alwaysHide` on their own receivers. Next compare `selected` with `onlyShowSelected` before and after changing selection. Compare `all` with `alwaysShow` separately. Include explicit and inherited [rail values](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L480). Check layout, label opacity, tooltip and semantics independently. Check the [extended constraint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L121) before opening the rail.

The displayed pair `TextStyle` and `TextStyle?` occurs under two different relations. `widgets.AnimatedDefaultTextStyle.style` uses the framework type and differs from `widgets.Text.style` only in nullability. [RenderErrorBox.textStyle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/error.dart#L127) uses the engine type. The same printed pair accounts for both `N+` and `X`, so there are 174 displayed type pairs and 175 pairs when the relation is included.
