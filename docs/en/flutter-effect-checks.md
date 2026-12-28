English | [简体中文](../zh-CN/flutter-effect-checks.md) | [한국어](../ko/flutter-effect-checks.md)

# Flutter declarations that need another effect check

[Additional callers](flutter-extra-callers.md) · [Accessor evidence](flutter-accessors.md) · [Cases](flutter-effect-scenarios.md) · [Original decisions](flutter-use-gaps.md)

Start with the source name and kind. For example, a caller can set `SemanticsConfiguration.onSetText` without reading its getter. Looking only for that getter would miss the registered action. Check each direction, the actual consumer and an independently observed result.

[dui `961398138`](https://github.com/de-novo/dui/tree/961398138e178300d1e9faeac68ddd5d4daed292) · [Flutter `3.50.4`](flutter-declarations.md) · [Mobile roots](flutter-mobile-scope.md) · [Reference method](flutter-consumers.md)

## Find a declaration

Every declaration in this follow-up has a source link, one primary question and independent evidence columns. Search its group by owner and member. For a write, look for `set` or a mutable field. For a read, look for `get` or the field. The last group only reconciles the original snapshot.

| Group | Total | N | G | Extra body | Other accessor used |
| --- | --- | --- | --- | --- | --- |
| [Engine and drawing](flutter-effect-engine.md) | 236 | 228 | 7 | 84 | 4 |
| [Gestures and semantics](flutter-effect-input.md) | 82 | 76 | 4 | 4 | 37 |
| [Material and Cupertino](flutter-effect-design.md) | 186 | 167 | 4 | 0 | 1 |
| [Widget tree and controls](flutter-effect-widgets.md) | 323 | 254 | 22 | 9 | 7 |
| [Painting and rendering](flutter-effect-render.md) | 251 | 200 | 48 | 4 | 31 |
| [Foundation, services and tools](flutter-effect-services.md) | 156 | 137 | 7 | 5 | 1 |
| [Outside the mobile roots](flutter-effect-other.md) | 41 | 40 | 1 | 0 | 5 |
| Total | 1275 | 1102 | 93 | 106 | 86 |

## Where the counts come from

Retain all `47,664` earlier inventory identities. This follow-up inspects `1,272` of them plus `3` related fields outside the reader. Rejoin by relative unit, declaration line, column and kind at the frozen revision. Do not merge a setter, getter, constructor argument or aliased member just because the spelling agrees.

| Set | Count | Extra | Opposite | Both | Neither | Selection |
| --- | --- | --- | --- | --- | --- | --- |
| `N` | 1102 | 97 | 80 | 2 | 927 | [`none`](flutter-use-gaps.md) · No earlier qualifying body operation, assertion, matched base operation or qualifying sample/test use. `1,092` lacked any matched framework reference, `7` had declaration references and `3` only structural ones as their highest group. |
| `G` | 93 | 5 | 2 | 0 | 86 | [`guard`](flutter-use-gaps.md) · Earlier framework references reach an assertion without a direct body operation. Retain the mode that activates it. |
| `S` | 21 | 2 | 4 | 1 | 16 | [Style check](flutter-style-gaps.md) · `18` without a matched framework body operation and `3` with only supporting reads. |
| `F` | 132 | 3 | 0 | 0 | 129 | [Constructor field check](flutter-field-review.md) · Reached from a constructor input, without an earlier direct framework body read. Can still accept writes. |
| `Σ` | 1275 | 106 | 86 | 3 | 1086 | Distinct |

The overlaps are `NF 51`, `GF 8` and `SF 14`. There are no triples. The intersection of the two evidence columns includes the setters for `Paint.imageFilter`, `PlatformDispatcher.onPlatformConfigurationChanged` and `WidgetsBinding.windowingOwner`. The `1,086` in neither column can still have computation, inherited behavior, debug checks, object operations or application-specific callers. None is excluded on that basis.

## Read the columns

| Column | Rule |
| --- | --- |
| Source and kind | The link opens the declaration. `field` and `top` denote fields and library variables. All `1,275` declaration locations in this slice have distinct file and line pairs. |
| Scope | Apply in order. `outside 41` outside the entry closure, `extra 3` outside the reader, `internal 93` without a reviewed export, `deprecated 42` exported with direct deprecation, `public 1,096` remaining exported items. These labels do not certify mobile support. |
| Opposite | An explicit opposite accessor in the same file on the same owner and name. Count its direct body references in the original framework scan. A dash means no such pair. Zero leaves the [accessor question](flutter-accessors.md) open. |
| Extra | [Additional sources](flutter-extra-callers.md) referencing this exact declaration. A positive number counts body operations and links one. `G only` and `D only` denote assertion or declaration context alone. A dash means no eligible reference in that set. |

## Operation inside the declaration

Reverse the framework reference lookup. Select the enclosing source declaration, then examine its outgoing references to the indexed declarations and formals. There are `5,251` direct body operations, `1,235` structural references, `546` body type references, `893` assertion references and `626` declaration references. These do not count unindexed locals or all core library operations.

Apply this order once. Link the first source position in the winning group. Several effects can coexist. The code selects a reference for review. Reachability, operand values, dynamic dispatch and frame changes require separate evidence.

| ID | Count | First match |
| --- | --- | --- |
| `W` | 58 | Matched body write |
| `I` | 328 | Invocation or calling through a function value |
| `C` | 38 | Construction or constructor delegation |
| `R` | 463 | Other matched body operation such as a read or operator |
| `G` | 34 | An assertion reference remains. Inspect its enclosing mode. |
| `A` | 136 | Abstract declaration. Find a concrete implementation. |
| `X` | 19 | External declaration. Identify the actual binding. |
| `F` | 155 | Field or library storage. Inspect assignment, initializer and later reads. |
| `U` | 44 | No preceding match. Inspect literals, empty bodies, unindexed calls, forwarders and exceptions. |

The group headings identify `36` first questions by the member's role. For example, an equality helper prompts a cache or update check and a semantics getter prompts a comparison with the final node. This preserves the [original inventory](flutter-roles.md) and its separate alias, style and open decisions. A question is not a claim of support.
