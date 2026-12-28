English | [简体中文](../zh-CN/flutter-access-bases.md) | [한국어](../ko/flutter-access-bases.md)

# Flutter inherited and external definitions

[Lookup](flutter-access-paths.md) · [Joining rules](flutter-access-rules.md) · [Inherited definitions](flutter-access-bases.md) · [Cases](flutter-access-cases.md) · [API index](flutter-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

A type can export a public member whose defining owner is private. Some SDK owners also inherit from a dependency. Follow `target` to its declaration first and retain the public receiver. Count each original body reference once per target, independently of the number of paths to that target.

## Private declaring types

[Internal targets](../evidence/flutter/3.50.4/internal-targets.tsv) connect 446 paths on exported receivers to 168 declarations on 40 private types. These include 72 methods, 46 fields, 40 getters and 10 setters. 99 declarations have 939 matched SDK body references. A missing reference does not preclude overriding, application use or an external call.

| `family` | IDs | Paths | Body | Independent check |
| --- | --- | --- | --- | --- |
| `compose` | 7 | 13 | 3 | Action buttons, menu child, element creation and update |
| `collection` | 25 | 50 | 38 | Inserted and removed items, separators and scroll configuration |
| `life` | 3 | 14 | 12 | Callback registration, removal and layer disposal |
| `route` | 6 | 6 | 0 | Sheet transition direction, previous route and duration |
| `host` | 17 | 33 | 19 | Native view arguments, hit behavior and dispatch |
| `diagnostic` | 8 | 46 | 13 | Keep formatted diagnostic text separate from app content |
| `geometry` | 39 | 78 | 690 | Finite bounds, scaled radii and derived rectangles |
| `clip` | 23 | 91 | 63 | Shape, clip updates, sliver overlap and hit region |
| `paint` | 6 | 12 | 24 | Elevation, surface color and shadow color |
| `pointer` | 6 | 31 | 25 | Tap sequence state, callback registration and response |
| `eventCopy` | 15 | 15 | 0 | Compare each copied pointer event subtype and changed fields |
| `restore` | 7 | 45 | 12 | Primitive round trip, change signal and default after restore |
| `semantics` | 6 | 12 | 40 | Subtree boundary, inherited locale and suppressed actions |
| Σ | 168 | 446 | 939 | — |

## Dependencies and Dart libraries

[External targets](../evidence/flutter/3.50.4/external-targets.tsv) use `x` IDs. [Source units](../evidence/flutter/3.50.4/external-sources.tsv) use `d` locations for the analyzer token. Of the 471 IDs, 461 are export or member targets and 10 are additional declaring owners. Of these IDs, 180 have 13,136 matched SDK body operations. They include uses on other receivers. `sdkPaths` counts paths starting at SDK owners and `paths` also includes dependency owners.

| `family` | IDs | Paths | Body | Independent check |
| --- | --- | --- | --- | --- |
| `matrix` | 138 | 137 | 474 | Transform order, inverse and point mapping |
| `characters` | 88 | 85 | 48 | Grapheme selection, offsets and composed input |
| `memory` | 79 | 91 | 262 | Element width, buffer extent, offset and byte order |
| `sequence` | 66 | 421 | 4389 | Item order, lazy iteration and mutation before reuse |
| `async` | 52 | 50 | 11 | Stream completion and response data. Use only supplied inputs |
| `notify` | 24 | 347 | 1141 | Value equality, notification timing and listener removal |
| `metadata` | 14 | 1 | 0 | Annotation scope and analyzer diagnostics |
| `object` | 10 | 8410 | 6811 | Identity, equality and type. Require a separate visible consumer |
| Σ | 471 | 9542 | 13136 | — |

Recheck the [Dart revision](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/DEPS) against [the SDK tree](https://github.com/dart-lang/sdk/tree/d3a238dfe09ec01d7a421364e6bca21e8d677ad3/sdk/lib). All 9 Dart files in the source list matched the local SDK and the corresponding analysis inputs. For hosted packages, the archives matched the [workspace lock](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock), then all 85 Dart files under `lib/` matched the analysis inputs byte for byte. Check the app lock separately.

| Archive | Files | SHA-256 |
| --- | --- | --- |
| [`characters 1.4.1`](https://pub.dev/api/archives/characters-1.4.1.tar.gz) | 7 | `faf38497bda5ead2a8c7615f4f7939df04333478bf32e4173fcb06d428b5716b` |
| [`listen 1.0.1`](https://pub.dev/api/archives/listen-1.0.1.tar.gz) | 2 | `47501a08016a43fcad79252439d723f50f14f88fa7bfd8a177e0a417e5c9e1f2` |
| [`meta 1.19.0`](https://pub.dev/api/archives/meta-1.19.0.tar.gz) | 3 | `307249ce4ff29d58a18e97f6345f539382eb9c9c29ecda628900f31de0443dd9` |
| [`vector_math 2.4.3`](https://pub.dev/api/archives/vector_math-2.4.3.tar.gz) | 73 | `92b9910f66ed1057fd4da7b040ae7c74cafacf885bdc81be496928d5049b032d` |

## Read a sample correctly

For internal declarations use [the reference rules](flutter-record-fields.md). For dependencies, match the analyzer's base token at the same file and offset, and require a compatible element kind. Map a field to the getter or setter side of that operation. Keep only body references, dropping assertion, type, argument label, positional supply, initialization and implicit constructor records. No generated member inherits an owner's body count. `sample` is a single site, `bodyRefs` counts operations, and `family` names the review topic for the owner.

Keep [extension resolution](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/widgets.dart#L15), [notification exports](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/foundation.dart#L14), [matrix exports](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/rendering.dart#L36) and [typed data](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L8) separate. Re-exporting a class does not import the entire dependency's private namespace.
