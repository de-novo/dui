English | [简体中文](../zh-CN/flutter-access-rules.md) | [한국어](../ko/flutter-access-rules.md)

# Flutter access rules

[Lookup](flutter-access-paths.md) · [Joining rules](flutter-access-rules.md) · [Inherited definitions](flutter-access-bases.md) · [Cases](flutter-access-cases.md) · [API index](flutter-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use the [pinned declaration sources](flutter-record-fields.md) and [independent index snapshot](flutter-index.md). Repeating the export and member scan with the [Dart wrapper control](flutter-operation-fields.md) preserved all original fields in order. The additional flags describe the analyzer's view of the declaration. Check any applicable restriction in the importing library before using a member.

## Join one export

| Fields | Rule |
| --- | --- |
| `exposure` · `kind` · `id` | Resolve the exact library and spelling under [Dart import rules](https://dart.dev/language/libraries), including prefix, show and hide. Bind the export to one element token. Keep the key in the edition in which it was measured. |
| `type` · `source` | Resolved type, function signature, alias target or extension receiver and defining source. The defining library may differ from the importing library. |
| `flags` · `classFlags` | Declaration flags and class modifiers or capabilities as reported by the analyzer. An abstract owner can expose a factory. Recheck the named constructor before classifying a call. |
| `indexName` · `indexLink` | `target` joins 6,385 export entries to an indexed declaration. `fieldWrite` joins 112 setters via their shared variable. `none` covers 73 dependency exposures. `separateWrite` retains 2 explicit setters without their own top-level match. |

Match `foundation.debugDefaultTargetPlatformOverride=` and `scheduler.timeDilation=` separately. A name alone also merges four pairs of SDK owners. Use the IDs below even when a short signature displays the same type name.

| Name | `dart:ui` | Framework |
| --- | --- | --- |
| `Gradient` | `sdk00655` · [`dart:ui.Gradient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5031) | `sdk28746` · [`painting.Gradient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L147) |
| `Image` | `sdk00496` · [`dart:ui.Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1950) | `sdk41024` · [`widgets.Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L249) |
| `StrutStyle` | `sdk01665` · [`dart:ui.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2272) | `sdk29341` · [`painting.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L13) |
| `TextStyle` | `sdk01621` · [`dart:ui.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1735) | `sdk29521` · [`painting.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L36) |

## Resolve an access path

| Fields | Rule |
| --- | --- |
| `owner` · `receiver` · `scope` · `access` | Together these are unique. `ctor` and `static` belong to the named class. `local` and `inherited` distinguish instance members. `extension` requires extension resolution. `new` selects a constructor. Keep `call`, `read` and `write` distinct. The equals suffix on a write distinguishes the setter. |
| `target` · `origin` · `declaration` | Target ID, declaring type ID and analyzer name. A field can supply both access sides. A private base can declare a public member. For generated forms, `target` refers to the owner and must be read with `source`. |
| `resolvedType` | The member signature with the receiver's type substitutions. Recheck nullability and optional arguments at the call. Keep a generic return distinct from the concrete receiver's read. |
| `indexName` | The selected documentation key. A property page can cover both sides. Preserve operators such as `unary-`, `-` and `[]=`. Repeated owner spellings in constructor keys are intentional. |

## Resolve the target before counting a gap

| `source` | SDK | Indexed | Outside index | Other owners |
| --- | --- | --- | --- | --- |
| `reader` | 62772 | 32840 | 29932 | 0 |
| `internal` | 446 | 390 | 56 | 0 |
| `implicit` | 434 | 168 | 266 | 2 |
| `values` | 221 | 221 | 0 | 0 |
| `formal` | 1 | 1 | 0 | 0 |
| `primary` | 1 | 1 | 0 | 0 |
| `dart` | 8439 | 261 | 8178 | 533 |
| `listen` | 317 | 6 | 311 | 30 |
| `characters` | 0 | 0 | 0 | 85 |
| `vector_math` | 0 | 0 | 0 | 137 |
| `meta` | 0 | 0 | 0 | 1 |
| Σ | 72631 | 33888 | 38743 | 788 |

`reader` points to an [original record](flutter-records.md). `internal` points to an [internal target](../evidence/flutter/3.50.4/internal-targets.tsv). `implicit` is a default constructor and `values` is the generated enum list. `primary` and `formal` denote the [extension type constructor and representation](flutter-index.md). Use the [external target list](../evidence/flutter/3.50.4/external-targets.tsv) for other sources.

The 35,967 selected index entries are 14 library keys, 2,943 distinct top-level targets and 33,010 distinct member keys. The last group binds 33,888 sides because 878 keys bind both sides. No selected entry remains unmatched. The comparison covers only these libraries at the recorded edition.

## Applicability checks

The member flags overlap and repeat on inherited paths. `protected` or `testing` affects 5,376 paths in the union. Names alone cannot establish whether external client code may call them. A dash does not waive other constraints.

| `flags` | Paths | Check |
| --- | --- | --- |
| `external` | 8200 | Underlying implementation and target platform |
| `protected` | 5246 | Subclass and invocation context |
| `abstract` | 1522 | Concrete implementation selected at runtime |
| `deprecated` | 406 | Version and replacement before relying on it |
| `testing` | 404 | [Test visibility](https://pub.dev/documentation/meta/1.19.0/meta/visibleForTesting-constant.html) and source location |
| `factory` | 178 | Redirects and actual constructed class |
| `overriding` | 125 | Override intent and calling context |
| `internal` | 4 | Package scope and feature gates |

The only 2 local instance paths outside the selected SDK index are the [read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1785) and [write](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1811) of `WidgetsBinding.windowingOwner`. Both are internal and check a windowing feature flag. A disabled flag reaches an error. Exclude them from ordinary mobile input counts.
