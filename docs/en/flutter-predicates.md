English | [简体中文](../zh-CN/flutter-predicates.md) | [한국어](../ko/flutter-predicates.md)

# Flutter constructor condition lookup

[All SDK checks and non-constructor failures](flutter-guards.md)

[Scope and families](flutter-checks.md) · [Argument lookup](flutter-input-paths.md) · [Worked examples](flutter-guard-cases.md) · [Throws](flutter-throws.md) · [Other targets](flutter-predicate-targets.md)

[dui `5a20e454c`](https://github.com/de-novo/dui/tree/5a20e454c22275e0b3a0af574a71961f485670fc) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

For a proposed input, determine whether the call is well typed, whether the local test passes, and whether the result reaches the relevant branch. Then check the effect, conversion and drawing independently. These controls were derived from the SDK source. No application, engine, simulator or emulator ran for this study.

## Find a specific decision

1. From an [input position](flutter-input-paths.md) search for its key in the [path table](../evidence/flutter/3.50.4/constructor-links.tsv). From a constructor name or source location start with the [site table](../evidence/flutter/3.50.4/constructor-sites.tsv). Use the whole ID. One input can reach several checks.
2. Look up `FC` in the [condition table](../evidence/flutter/3.50.4/constructor-predicates.tsv). Open its chapter below. Check the other sites for that same owner. Use [`FT`](flutter-throws.md) for explicit throws and [`FH`](flutter-predicate-targets.md) for constructors reached outside the snapshot. These references extend the [scenario index](flutter-scenario-index.md) without changing its original counts.
3. Preserve declaration, type, omission and nullability when deriving a case. Compare with assertions enabled for an ordinary nonconstant call. [Dart assertions](https://dart.dev/language/error-handling#assert) can be disabled and their expressions skipped. Account separately for constant evaluation, the [build mode](https://docs.flutter.dev/testing/build-modes) and calls to helpers or platform code. An ordinary throw can occur with assertions disabled.

| Chapter | Families | Forms | Sites |
| --- | --- | --- | --- |
| [Zero and sign](flutter-predicate-zero.md) | `positive`, `nonnegative` | 144 | 319 |
| [Limits and finiteness](flutter-predicate-bounds.md) | `bound`, `finite` | 75 | 108 |
| [Relations and indices](flutter-predicate-pairs.md) | `relation`, `index` | 57 | 77 |
| [Counts and shape](flutter-predicate-collection.md) | `count`, `geometry` | 43 | 67 |
| [Time and text](flutter-predicate-time.md) | `date`, `text` | 51 | 62 |
| [Exclusive inputs](flutter-predicate-exclusive.md) | `choice` | 71 | 106 |
| [Dependencies](flutter-predicate-required.md) | `needs` | 59 | 89 |
| [Mode and type](flutter-predicate-modes.md) | `mode` | 55 | 98 |
| [State and diagnostics](flutter-predicate-lifecycle.md) | `lifetime`, `debug`, `helper` | 59 | 72 |
| Σ | — | 614 | 998 |

## Follow both paths for one input

In `docs/evidence/flutter/3.50.4`, the following lookup uses only the published text files.

```sh
awk -F '\t' '$1 == "sdk11727.18" {print $5, $7, $8}' constructor-links.tsv
```

```text
local FC210 u237:1856C8
forward FH12 u237:1083C8
```

`DropdownButtonFormField.itemHeight` checks the value at construction and forwards it to a later builder. Compare null, 47 and 48 logical pixels. With assertions enabled, 47 fails the first check. A valid height may reach the second only if the builder runs. Record the item count, retained selection and actual geometry independently.

## Reading the cases

| Mark | Meaning |
| --- | --- |
| `x,y,z,w` · `A,B,C` | Inputs in displayed order. Capital letters are distinct example values of the appropriate type. For collections, the examples can name keys, values, counts or the projections specified under inputs. |
| `P` · `Ø` · `T` · `F` · `p` | Non-null, null, true, false and count of non-null inputs. A bit string follows input order. For a predicate a boolean denotes its return. Omission is always a separate decision. |
| `∨` · `∧` · `¬` · `⇒` · `⇔` | Or, and, negation, implication and equivalence. Logical summaries give the local success requirement when evaluation completes. Use source order for short-circuiting and exceptions. |
| `/` · `↑` · `∅` | Separate examples, an exception while evaluating and no ordinary result on that side. An impossible state, unsupported value or helper failure may be a control only at the inner boundary. |
| `local` · `source` · `derived` · `set` | A local condition, a pinned source value, a derived input or a set of jointly excluded options. Use the resolved type before using a numeric example. |
| `branch` · `nested` · `helper` · `throw` | Check the surrounding branch, enclosing assertion, called validator or explicit throw. A non-null callback alone does not prove invocation. |
| `state` · `effect` | Check lifecycle state or an assertion whose normal return is always true. Contrast the side effect with assertions disabled. |

The reading label highlights one issue per condition. Recheck simultaneous constraints, earlier branches and [value sources](flutter-input-defaults.md). A passing row has no implication for the rest of a constructor. A rejected value describes a local comparison and can be stopped earlier. `FC574`, for example, requires finite time only when a [spring transition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L59) computes it. Other branches can use infinities.

## Reconcile the tables

The SDK and analyzer pin are above. Group constructor assertions by identical condition display. Compare the referenced formal names, order and resolved types within each group. 5 groups differ only in declaration order and 5 have type differences, including nullability or a generic argument. The same display can also resolve different symbols. Always join by site.

- `control` joins the first table to `chapter`, `family`, `reading`, `first` owner, `sites` count, `siteIDs` and the controls. `members` lists the options for the theme exclusions. Use the file named `flutter-<chapter>.md`.
- `siteID` identifies one occurrence. `owner` and `location` use the [source keys](flutter-record-fields.md). `phase` distinguishes initializer, statement, nested assertion, closure and throws inside or outside assertions. `depth` counts nested functions. `enclosing` names the assertion for a public throw inside one. Input lists cover assertions only.
- Each `input` and `siteID` pair keeps one witness. Of 1,919 pairs across 1,518 positions, 1,497 use local formal references, 304 use forwarding and 118 require expression dependencies. Prefer a local reference, then a shortest path without expression edges, then a shortest remaining path. `endpoint` is the receiving formal at its original declaration type. `path` lists each of the `steps` as relation, source site and next formal. A reference inside a closure is conditional.

A site without a joined parameter may still inspect fields, context or derived values. A constructor without a local site may forward inputs. [Missing evidence](flutter-next.md) remains open until the relevant source path, host observation, model, drawing and independent comparison are all checked.
