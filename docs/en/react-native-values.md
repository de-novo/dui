English | [简体中文](../zh-CN/react-native-values.md) | [한국어](../ko/react-native-values.md)

# React Native prop values and defaults

[UI map](react-native-ui.md) · [Owner and branch](react-native-props.md#inputs) · [Omission scenarios](react-native-value-cases.md)

To decide whether a modal appears on first render, look up `Modal` → `visible` → `NP0163`. The declaration permits a boolean and explicit absence values. The class supplies `true`. A separate native declaration names `false`. Trace the value reaching that host before choosing an initial state. [RN11](react-native-value-cases.md#modal) follows dismissal as well.

<a id="domains"></a>

## Read a value without losing its context

Use the [pinned inputs](react-native-entry.md#inputs) for `0.89.1`. Start with [positions](../evidence/react-native/0.89.1/props/positions.tsv) and [edits](../evidence/react-native/0.89.1/props/edits.tsv) to find the retained owner. The 592 declarations include 4 displaced throughout the selected public branches. Only compare values in the same branch.

| Evidence | Rows | Question |
| --- | --- | --- |
| [`records`](../evidence/react-native/0.89.1/values/records.tsv) | 592 | Which outer alternatives remain after following simple aliases? |
| [`options`](../evidence/react-native/0.89.1/values/options.tsv) | 2,308 | What is the kind, value, alias path and source of each alternative? |
| [`hints`](../evidence/react-native/0.89.1/values/hints.tsv) | 592 | Does the adjacent comment identify a default, context, platform or deprecation? |
| [`sites`](../evidence/react-native/0.89.1/values/sites.tsv) | 75 | Where can an assignment or short circuit change a value or its use? |
| [`native`](../evidence/react-native/0.89.1/values/native.tsv) | 38 | What does the native spec declare at the next boundary? |

1. Read Flow syntax from [`owners`](../evidence/react-native/0.89.1/props/owners.tsv). Unwrap read-only and exact wrappers, nullable markers and unions. Follow local or imported aliases with no supplied type arguments, at most 12 alias hops, stopping at revisits. Keep parameterized references and indexed lookups opaque. Track the declaration separately from the alias endpoint. These are syntax findings. Only the project's official toolchain can establish type facts.
2. In `options`, `branch` numbers the outer alternatives within one declaration. Both boolean values share a branch when expanded from one boolean. A vertical bar separates path steps or multiple values. `choices` counts explicit scalar alternatives, including expanded booleans. Keep strings distinct from numbers such as `tabIndex` values `0` and `-1`. A dash means no entry.
3. Excluding null and undefined, `finite` covers 188 declarations with 731 choices. `mixed` adds 53 named choices across 4 declarations. `accessibilityRole` also has a string path, `size` and `decelerationRate` have numeric paths and `dataDetectorTypes` has a collection path. `shape` retains 399 declarations including 163 callback occurrences. `empty` identifies `Image.children`. An optional key can still be absent.
4. The [direct markers](react-native-props.md#inputs) and alias expansion answer different questions. After following aliases, `null` occurs 536 times across 513 declarations and `undefined` occurs 512 times across 511. Keep presence, both explicit values, `false`, zero and an empty string as distinct probes wherever admitted. Do not expand arbitrary numbers into a finite list or convert a missing value to zero.

<a id="defaults"></a>

## Reconcile four kinds of evidence

**Comments.** Take only a preceding comment separated by whitespace. Of 452 comments, 96 contain `@default`, 59 others contain the whole word `default` or `defaults` ignoring case. Of the 155 matches, 121 name a direct candidate. The rest concern conditions, inheritance, platform, derivation, renderer slots, related props, context or one of the choices. A missing marker on 437 declarations leaves the fallback open. The 141 platform hints include inline qualifiers. In `NP0348` and `NP0349`, `horizontal` is a condition on iOS.

**JavaScript.** Scan 35 distinct first files for the 32 [components](../evidence/react-native/0.89.1/entry/modules.tsv), plus the list package's `VirtualizedList`, `VirtualizedSectionList`, `VirtualizedListProps` and the press helper `Pressability`. Keep simple bindings and class defaults, plus logical expressions whose left identifier or final noncomputed member matches a retained field name. `selectedBy` records module selection, `nameMatches` lists same-entry declaration candidates. The 75 sites comprise 15 bindings, 2 class defaults, 48 nullish and 10 falsy checks. Binding defaults apply on `undefined`. Nullish checks also accept `null`. Falsy checks can replace zero or an empty string.

**Use.** Follow the enclosing branch before accepting a match. A resolved image width, the diagnostic for `refreshing` and the union of momentum listeners have different purposes. A computed key, a renamed local, a conditional statement or a native setter can supply other values outside this scan. [Scenarios](react-native-value-cases.md) follow these paths separately.

**Native spec.** Check direct `WithDefault` annotations on Flow object fields in the pinned library files. There are 38 fields across 11 components, including 5 registry-bound `AndroidTextInput` entries. `array-element` records the scalar type argument on an array. An empty string is marked `(empty)`. Keep the spec even if the wrapper supplies a different value. Installation, generated code, native managers, mounted defaults, paint and events remain `unverified`.
