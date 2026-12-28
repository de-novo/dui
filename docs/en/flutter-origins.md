English | [简体中文](../zh-CN/flutter-origins.md) | [한국어](../ko/flutter-origins.md)

# Flutter values beyond constructor matches

[Tables](flutter-origin-fields.md) · [System and engine](flutter-origin-system.md) · [Object values](flutter-origin-objects.md) · [Geometry](flutter-origin-geometry.md) · [Changes over time](flutter-origin-session.md) · [Same names](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Where does the value come from?** For the `216` keys with no constructor match in the [registry](flutter-registry.md), concrete types connect `29` keys to public inputs. For the other `187` use the actual initializer, parent assignment, getter, environment or engine boundary recorded below. In a separate set of `49` name-only pairs, `33` share a field declaration between input and read paths. A common field can belong to different objects. It can also participate in a calculation.

## Choose an investigation

| Page | Keys | Cases | Observe first |
| --- | --- | --- | --- |
| [System and engine](flutter-origin-system.md) | 62 | `FO01–12` | View identity, dispatcher revision, image or paragraph identity, native access |
| [Object values](flutter-origin-objects.md) | 67 | `FO13–27` | Factory, type arguments, theme and overrides, assertion mode |
| [Geometry](flutter-origin-geometry.md) | 59 | `FO28–46` | Constraints, parent data, layout and paint phase |
| [Changes over time](flutter-origin-session.md) | 28 | `FO47–57` | Controller attachment, animation time, route and object lifetime |
| [Same names](flutter-origin-spelling.md) | 39 | `FO58–74` | Argument, setter and receiver, conditional read and transformation |

In [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) find the `fr` row. Use `scenario` to find the check. Each range includes both endpoints. These `74` checks extend the [widget cases](flutter-widget-runs.md) and [scenario register](flutter-scenario-index.md) without changing either count. The [table guide](flutter-origin-fields.md) gives the joins and limits.

## Keep the original conversion decision

| Earlier match | `linked` | `bundle` | `unconverted` | Keys | Possible field via a concrete receiver |
| --- | --- | --- | --- | --- | --- |
| `none` | 81 | 1 | 134 | 216 | 26 + 1 + 2 = 29 |
| `name` | 22 | 3 | 14 | 39 | 2 + 0 + 3 = 5 |

The [input definitions](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/input/native-inputs/flutter.v1.json), [writes](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/input/native.v1.json) and [matrix](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/support-matrix.v1.json) still give `183` distinct receiver and property pairs for the first group, spanning `78` possible properties. The second has `28` pairs spanning `19`. Each key keeps its location and part or state conditions. These counts include alternative destinations. They cannot predict the winner.

| Group | `not-visual` | `surroundings` | `context` | `element` | `component` | [Gap records](../evidence/flutter/3.50.4/registry/gaps.tsv) |
| --- | --- | --- | --- | --- | --- | --- |
| `none` | 70 | 42 | 10 | 9 | 3 | 134 |
| `name` | 3 | 3 | 3 | 0 | 5 | 14 |

Two unconverted keys in the first group have new field links. `fr0796` carries chip density and `fr3544` carries a scroll direction. Keep the element or direction context. `fr0787` has a nullable `IconThemeData` bundle on `icon`. Resolve an available value before considering its parts. A missing input remains missing.

## Trace two selection colors

| `fs` | `fr` | [Assignment](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L377) | [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) | [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) |
| --- | --- | --- | --- | --- |
| `fs05321` | `fr2770` | `selectionColor → _selectionPainter` | `hv076473, hv077256` | `hr140285, hr141791` |
| `fs05396` | `fr2769` | `promptRectColor → _autocorrectHighlightPainter` | `hv076477, hv077256` | `hr140365, hr141791` |

The same field declaration `u421:2851C10` appears twice. Bind each painter separately. A shared setter or getter target must never equate the two colors. Use [`FO69`](flutter-origin-spelling.md) to exchange the two supplied colors and [`FO25`](flutter-origin-objects.md) for the selection geometry.

These findings cover static declarations and source operations. No application, host, renderer or device ran. For a later comparison keep the independently observed value, model conversion, rendered output and verification outcome separate using the [evidence record](flutter-evidence.md). All new observations are pending.
