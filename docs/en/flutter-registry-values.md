English | [简体中文](../zh-CN/flutter-registry-values.md) | [한국어](../ko/flutter-registry-values.md)

# Flutter input types at the receiver

[Trace all spelling-only pairs](flutter-origin-spelling.md) · [Evidence](flutter-origin-fields.md)

[Registered inputs](flutter-registry.md) · [Table guide](flutter-registry-fields.md) · [Read and write](flutter-registry-access.md) · [Field paths](flutter-registry-storage.md) · [Model writes](flutter-registry-writes.md) · [Comparison plan](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) · [`reads`](../evidence/flutter/3.50.4/registry/reads.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv)

Join by `input` and `fr`. The left side is the formal type. The right side is the receiver's substituted getter result, or the setter argument for `fr2921`. A registered constructor name match uses the owning type and the public parameter name. It includes positional parameters. No name match alone proves the value is accepted, stored or converted.

| `match` | Same spelling | Other names | Meaning |
| --- | --- | --- | --- |
| `storage` | 3,923 | 1,271 | A dependency ends at the selected field. Inspect its [steps](flutter-registry-storage.md). |
| `read` | 580 | 1,540 | A getter reads a reachable field. `999` reference sites in `461` getter bodies yield `2,420` joins, including `4` delayed ones. Check the actual instance and branch. |
| `name` | 49 | 0 | Only the spelling matched this check. Check the factory target, derived read or a separate control. |

The union gives `7,363` comparisons across `5,314` positions and `3,524` keys. The remaining `216` keys include `81` linked, `1` bundle and `134` unconverted. Examine them at the actual source, including static members and engine results. `owners` compares the registered owner with the constructor owner. `self` means the same type, `base` its supertype, `child` a subtype and `other` no recorded relationship in either direction. Nested objects and siblings can reach the same field.

## Read both type directions

Read the `9` digits in `bits` from the left. Preserve analyzer type equality, subtype in each direction, [strict assignability](https://pub.dev/documentation/analyzer/latest/dart_element_type_system/TypeSystem/isAssignableTo.html) in each direction, subtype after non-null promotion in each direction, and whether null is assignable to the left and to the right. For each pair the forward direction comes first. The pinned analyzer produced these records.

`same` covers `5,324`, `leftNull` and `rightNull` cover `425` and `47`. The latter two agree in both subtype directions after promotion. `narrow` covers `7`, `wide` covers `22`, `narrowNN` covers `7` after promotion alone. `neither` covers `1,531`. A string embedded in a larger constructed object can produce that result even when the outer expression is valid. In `sides` compare alias to definition, or the secondary writer to its primary reader. The alias [type classes](flutter-alias-types.md) use the same direction.

## Twelve same-name comparisons need another step

Of `4,552` spelling matches, `4,198` have equal types. Another `342` agree after outer null removal. The following `12` change the value domain further.

| Input | Receiver | Read and compare |
| --- | --- | --- |
| `sdk00351.1` · `sdk00351.3` | `fr0259` · `fr0261` | [`Color.from`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L153) takes floating alpha and green. The old [integer channels](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221) multiply by `255`, round and clamp. Probe `0.5` and expect `128` on those channels. Keep color space and floating components too. |
| `sdk00357.3` · `sdk00362.2` | `fr0260` | [`Color.fromARGB` and `Color.fromRGBO`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L178) take integer `g`. Check `255` and `256` against the low byte divided by `255`. Preserve normalized `g` separately from `green`. |
| `sdk11077.36` · `sdk11794.19` · `sdk11925.2` · `sdk27473.20` | [`fr0946`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L425) · [`fr1072`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L397) · [`fr1084`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L55) · [`fr2408`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L277) | Pass `null`, `InputDecorationTheme` and `InputDecorationThemeData` to the `Object?` slot. Compare the optional data getter. Use a foreign object as an assertion control and check the later cast separately. |
| `sdk27075.5` · `sdk27075.43` | [`fr2345`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L389) · [`fr2307`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L535) | `ThemeData` extracts data from the corresponding wrapper, accepts data directly and rejects a different object with `ArgumentError`. Test null defaults independently. Check the registered bundle type after extraction. |
| `sdk39833.4` · `sdk39866.4` | `fr3236` | [`FadeInImage.memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L227) and [`FadeInImage.assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L325) take a string. Follow the image provider and optional resizing. Compare cache dimensions and loading failure with local evidence. Keep `element` as the registration reason. |
