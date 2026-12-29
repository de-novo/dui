English | [简体中文](../zh-CN/flutter-registry-access.md) | [한국어](../ko/flutter-registry-access.md)

# Flutter registered readers and writers

[Registered inputs](flutter-registry.md) · [Table guide](flutter-registry-fields.md) · [Field paths](flutter-registry-storage.md) · [Type changes](flutter-registry-values.md) · [Model writes](flutter-registry-writes.md) · [Comparison plan](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) · [`style`](../evidence/flutter/3.50.4/registry/style.tsv)

Use the [exported interface](flutter-access-paths.md), library and owner token at the SDK pin. Drop the `Flutter/` prefix once. For an instance name prefer read, otherwise write. Check static members on their declaring type. Ignore constructors in this selection. Preserve the second side whenever available.

## One receiver can have two sides

| Source | Read | Write | Check |
| --- | --- | --- | --- |
| `reader` | 3,683 | 286 | Follow `target` to the [published declaration](flutter-records.md). When the setter is implicit both sides can share a field. |
| `internal` | 55 | 26 | The owner is public. Its base member comes from one of `7` hidden types. Resolve `31` distinct sites with [internal targets](flutter-access-bases.md). |
| `formal` | 1 | 0 | `fr2680` uses the representation [`BaselineOffset.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985). `sdk29852` locates the extension type. Read the `double?` value at the representation. |
| Total | 3,739 | 312 | `3,428` read only, `311` both and `1` write only. `4,051` sides reach `3,943` distinct targets. |

The `3,740` selected sides correspond to `3,678` declaration sites. Of the `311` double-sided keys, `24` share the declaration and `287` have distinct targets. All `4,040` instance sides match the interface signatures in [receiver lookup](flutter-implementations.md). The `11` static sides stay outside dispatch. `195` instance rows use `typeOnly`. They require a separate concrete receiver. Keep `abstract`, `deprecated`, `protected` and `testing` flags even when the name is registered.

## When a write changes the readback domain

Compare the writer argument to the getter result after receiver substitution. For `309` of the `311` paired keys the analyzer reports equal value types. The other `2` permit null only on the write side. Both have a non-null result after reading. Track the supplied intent and the later result separately.

| Key | Input | Result and control |
| --- | --- | --- |
| `fr2756` | [`RenderEditable.cursorHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1098) · `sdk30147` → `sdk30146` | Write `null` then `12` then `null`. A changed stored value requests layout. Compare `preferredLineHeight` with the explicit height after changing the font. Repeat the last null to check the equality return. |
| `fr2914` | [`RenderTable.rowDecorations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L537) · `sdk32787` → `sdk32786` | Write a list with a null row, then clear it. Compare the earlier immutable view with a fresh read of the empty list. Check disposal of existing painters and a later paint independently. Review `eachRow` at position `318`. |
| `fr2921` | [`RenderTransform.transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617) · `sdk31448.1` | Only the `Matrix4` setter is public under this name. Compare a translated matrix and identity. Capture transformed paint and hit coordinates. The alias `fr3699` is a different reader. |

## Name collisions and silent omissions

At `fr2583` through `fr2586`, `LinearBorder.bottom`, `end`, `start` and `top` have both a constructor and a read. The read type is `LinearBorderEdge?`. For `CircularProgressIndicator` and `LinearProgressIndicator`, `color` and `valueColor` supply the `4` missing `api` names among these sides. Retain the [base reads](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L100) and check the animation before declaring a color winner.
