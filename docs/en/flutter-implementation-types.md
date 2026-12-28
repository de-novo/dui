English | [简体中文](../zh-CN/flutter-implementation-types.md) | [한국어](../ko/flutter-implementation-types.md)

# Flutter parameter identity, defaults and narrowing

[Find a body](flutter-implementations.md) · [Table guide](flutter-implementation-fields.md) · [Parameter changes](flutter-implementation-types.md) · [Missing reads](flutter-implementation-unread.md) · [External overrides](flutter-implementation-samples.md) · [Body checks](flutter-implementation-effects.md) · [Receiver cases](flutter-implementation-cases.md) · [Transfers](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Start with `fromMember` and `toMember` in the [comparison files](flutter-implementations.md). Follow [named and positional parameter rules](https://dart.dev/language/functions) even when the printed signatures look alike. Look up each actual ordinal in `parameters`. For a generated setter, `site` identifies the field. A declaration in a dependency may have no local formal key.

## Pair by label or position

| `pairing` | Rows | Evidence |
| --- | --- | --- |
| `aligned` | 9,660 | Same name and ordinal for `8,090` positional and `1,570` named slots. |
| `renamed` | 126 | Match by position. In `ic01115`, `Simulation.x` uses `time` and the selected method uses `timeInSeconds`. |
| `moved` | 68 | Match by name. In `ic00776`, `oldLayer` moves from `3` to `4` and `backdropId` from `4` to `3`. |
| `added` | 152 | All optional. The target adds `119` named and `33` positional arguments. Check omission on the selected target before using a default. |
| `noTarget` | 1 | `ic01601` compares `Diagnosticable.toString` to `Object.toString` on three abstract owners. Keep `minLevel` unresolved there. No concrete receiver in this scan lost that slot. |

## Omission and null are separate

The `9,854` matched slots have two flags each in `nulls` and `covariant`. Read the source first and the target second. `literalNull` uses strict assignment from the Dart null type. `83` pairs accept null only on the target. `42` accept it only on the source. Of those `42`, the source types are `Object?` in `39` cases, `Size?` in `2` and `RenderObject?` in `1`. A nullable parameter can also reject null in its body.

| `omission` | Pairs | Read the selected declaration |
| --- | --- | --- |
| `fixed` · `relaxed` | 8,715 · 22 | Required on both, or required only on the source. Of the latter `5` gain an explicit default. The caller's interface still governs whether omission is legal. |
| `implied` · `sameSource` | 902 · 188 | Both optional. Neither gives an explicit default, or both have matching spelling and recorded constant facts. |
| `becameExplicit` · `becameImplicit` | 23 · 2 | An optional slot gains or loses an explicit default. Inspect `ic07087` for [clamping](flutter-implementation-cases.md), and `ic01611` or `ic01612` for the omitted minimum diagnostic level. |
| `different` · `sameRoot` | 1 · 1 | `ic01609` changes `DiagnosticLevel.info` to `DiagnosticLevel.debug`. `ic00909` adds a library prefix but keeps the same `ClipOp.intersect` constant. |

## Compare with the Dart analyzer

`via` records direct override, supertype receiver, concrete lookup or type-only lookup. These may overlap. `functionChecks` asks whether the target function type is a subtype of the source, then the reverse. Of `12,171` directed pairs, `10,168` pass both tests, `1,404` pass only the first, `593` pass only the second and `6` pass neither. This is a [function type comparison](https://dart.dev/language/type-system). [Covariant overrides](https://dart.dev/language/extend) require a separate argument check.

| Neither direction | Narrow and broad changes to inspect |
| --- | --- |
| `ic11086` | `AndroidViewController._sendCreateMessage` changes required `Size?` to `Size` and `Future<void>` to `Future<bool>`. |
| `ic11433` · `ic11755` | `InheritedModel.updateShouldNotifyDependent` takes a more specific model and a broader `Set<Object>` in `WindowScope` and `MediaQuery`. |
| `ic04805` | `RenderObject.describeSemanticsClip` narrows `RenderObject?` to `RenderObject` and `Rect?` to `Rect`. |
| `ic12087` · `ic12088` | Sliver child movement and removal narrow the child to `RenderBox` and widen slot arguments from `int` to `Object`. |

`positions.original` records four answers in order. Compare the source parameter type to the target and back using subtyping. Repeat both directions using strict assignment. For `48` generic pairs with `127` paired parameters, repeat under shared method parameters from each side using the analyzer's function type instantiation. Both substitutions agree. Of `38` initially incomparable positions, `35` become equivalent and `3` broaden. In `checked` the totals are `9,144` bidirectional, `603` narrower and `107` broader. Two bidirectional `Future.whenComplete` pairs even have different printed types. Keep the analyzer identity and [actual invocation](flutter-handoff-cases.md) separate.
