English | [简体中文](../zh-CN/flutter-sample-values.md) | [한국어](../ko/flutter-sample-values.md)

# Flutter sample inputs and SDK values

[520 samples](flutter-sample-index.md) · [Replay](flutter-sample-controls.md) · [Alias types](flutter-alias-types.md) · [Alias lookup](flutter-alias-index.md)

[dui `7082ef944`](https://github.com/de-novo/dui/tree/7082ef944dca12718ddb514effdbc495b482eb09) · [Flutter `3.50.4`](flutter-declarations.md)

**Start a replay with the SDK declaration.** The stored input is a converter fact. It can contain an encoded object, observed value or negative control. Of 520 [style rows](flutter-fixture-style.md), four use a number for a two-valued enum, two supply fractional values at integer positions and three more exceed an explicit numeric limit. Keep all nine examples. None of their stored outputs establishes a valid SDK invocation.

Follow the [row lookup](flutter-sample-index.md) to a declaration and the original value. Use [paired controls](flutter-sample-controls.md) for alpha, paint order, flex, perspective, visibility and state. For another receiver check its [resolved type](flutter-alias-types.md) before reusing the sample. All results here are static. There is no change to registered coverage.

## Partition the stored values

Read the global `SM` index at the [fixture pin](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json). Use the [selected SDK member](flutter-declarations.md) with its receiver, before any alias substitution. Look at the JSON value first, then the resolved value type. A JSON integer token can represent a whole number in a `double` field. Do not infer a Dart variable's type from the JSON.

| Code | Rows | Top-level form | What remains to check |
| --- | --- | --- | --- |
| D | 134 | `double` or `double?` with 93 integral and 41 fractional numeric tokens | Range, finite value, unit, default, other arguments and assertion mode. |
| I | 9 | Integer token for `int` or `int?` | Bounds and dependencies such as line counts and item counts. |
| I! | 1 | [SM1001](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26283) · `OpacityLayer.alpha` | A fractional value reaches an integer position. Check units before scaling. |
| E! | 4 | `SliverPaintOrder` | Numeric `3` lacks an SDK enum selection. Check paint and hit order separately. |
| N | 6 | [SM864](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22702) · [SM912](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24235) · [SM988](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25861) · [SM1134](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29568) · [SM1244](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32097) · [SM1282](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33303) | Resolve the object, sampled state, current animation or scaling strategy first. |
| B | 54 | `bool` or `bool?` with a Boolean | Keep omitted, null, false and true apart. |
| V | 1 | [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) · `ValueNotifier<bool>` | Record the notifier and the moment its value was read. |
| E | 70 | Exact enum member name | 54 distinct type and value pairs across 48 enums. The symbol identity alone leaves the effect open. |
| T | 3 | [SM924](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24460) · [SM975](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25627) · [SM983](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L25767) | Check grapheme length, ellipsis handling or font availability. |
| ∞ | 6 | The string `infinity` for a nullable double | Decode the sentinel, then check parent bounds. Never store an infinite final box size. |
| K | 6 | [SM861](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22647) · [SM902](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L23991) · [SM903](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24014) · [SM996](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26070) · [SM1105](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29012) · [SM1247](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L32145) | Resolve a named alignment, location, locale or selection control to the corresponding object. |
| L | 24 | Array | Check colors and color space, matrix order, per-index width, decoration, fallback fonts and shadow order. |
| O | 202 | Object | Preserve nested paths and supplied fields. Check `flex` at [SM1121](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29292) and the compound visibility values at [SM1292](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33521) and [SM1293](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L33542). |

## Connect a member to a constructor

Match the library, receiver class and member spelling against [constructor parameter names](flutter-arguments.md) on that class, including named constructors. For each parameter follow the recorded initializing or super parameter chain to its final field. Compare the declaration token with the selected SDK member. The numerator in the index counts exact field matches. The denominator counts all matching parameter positions. Other initialization, factories, getters, validation and inheritance can matter even with no such link.

| Link | Inputs | Rows | Check |
| --- | --- | --- | --- |
| All matching positions | 304 | 467 | Check supplied values, conditions and defaults per constructor. |
| Some positions | 4 | 4 | `AlertDialog.scrollable`, `InputDecoration.floatingLabelAlignment`, `Positioned.bottom`, `Positioned.top` |
| Name only | 37 | 42 | Inspect getters, forwarding bodies or private storage. |
| No matching position | 7 | 7 | [SM806](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21455) – [SM812](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21541) · `Paint`, `Path` |

For the four mixed paths, keep `AlertDialog.adaptive`, `InputDecoration.collapsed` and `Positioned.directional` separate from the directly linked constructors. The name match finds positions for 513 rows. In 511 the displayed parameter type agrees with the displayed member value type at all matched positions. The exceptions at [SM1008](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L26401) and [SM1106](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29018) both involve `showCursor`. The two different defaults are in the [controls](flutter-sample-controls.md).

## Numeric limits and conditions

For each matched parameter token, collect [constructor assertions](flutter-checks.md) that reference it. Count each location once per row. The full lookup reaches 109 distinct sites through 132 rows with 89 input spellings. For numeric `D` and `I` alone, 77 of 143 rows reach 82 distinct sites, 108 row and site pairs in total. The other 66 have no assertion in this particular join. Look for setters, called code and parent constraints separately.

| Code | Row and site pairs | For a supplied number |
| --- | --- | --- |
| P | 49 | `x > 0` |
| Z | 26 | `x ≥ 0` |
| U | 8 | `perspective ≤ 0.01` |
| M | 1 | `magnificationScale ≠ 0` |
| O | 1 | `0 ≤ opacity ≤ 1` |
| H | 1 | `height` must equal itself. This excludes `NaN`. |
| C | 22 | Depends on other parameters. Hold them fixed and try the competing combination. |

There are 67 rows with an individual numeric check and 15 with a joint condition. Five have both. In the 86 individual comparisons the only failures by arithmetic are four upper-bound comparisons across three perspective rows. Both `ListWheelScrollView` constructors contribute a site. These are comparisons to source conditions, with no assertion or release build executed.

| Rows | Hold fixed or change separately |
| --- | --- |
| [SM783](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L21060) | `minSize`, `minimumSize` |
| [SM835](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22069) · [SM836](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22093) · [SM837](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L22117) | `radius`, `minRadius`, `maxRadius` |
| [SM922](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L24432) | `minLines`, `maxLines`, `expands` |
| [SM1140](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L29685) | `itemExtent`, `prototypeItem`, `itemExtentBuilder` |
| [SM1183](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30464) – [SM1186](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30533) | `top`, `bottom`, `height` · `left`, `right`, `width` |
| [SM1198](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30817) – [SM1201](https://github.com/de-novo/dui/blob/7082ef944dca12718ddb514effdbc495b482eb09/fixtures/native-styles/samples.json#L30886) | `minThumbLength`, `minOverscrollLength` |
