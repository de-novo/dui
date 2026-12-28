English | [简体中文](../zh-CN/react-native-events.md) | [한국어](../ko/react-native-events.md)

# React Native compound props and events

[UI map](react-native-ui.md) · [Outer values](react-native-values.md#domains) · [Event scenarios](react-native-event-cases.md)

The text selection supplied by a parent can omit `end`. A reported selection requires both ends in its declaration. An edit event can omit the entire selection. For one field follow `NP0464` → `NE117`, `NP0456` → `NE100` → `NE099` and `NP0446` → `NE095`. Compare [the three paths](react-native-event-cases.md#edit) on the same host instance.

<a id="join"></a>

## From a field to its payload

| Table | Rows | How to read it |
| --- | --- | --- |
| [`index`](../evidence/react-native/0.89.1/parts/index.tsv) | 592 | Join `id` to the retained [owner](../evidence/react-native/0.89.1/props/positions.tsv). Compare the compact written form with outer kinds and direct structural groups. |
| [`calls`](../evidence/react-native/0.89.1/parts/calls.tsv) | 169 | Check argument count, input names, return shape and any record under `nativeEvent`. |
| [`routes`](../evidence/react-native/0.89.1/parts/routes.tsv) | 1,530 | Follow the same `id` and path. Multiple groups can share a path through a spread, inheritance or alternatives. |
| [`groups`](../evidence/react-native/0.89.1/parts/groups.tsv) | 283 | Find the unique source range of each group. Offsets count UTF-16 units from zero, excluding the end. |
| [`fields`](../evidence/react-native/0.89.1/parts/fields.tsv) | 693 | Read declared fields, methods, index signatures, spreads, bases, component inputs, enum cases and function parameters or results in source order within each relation. |
| [`boundaries`](../evidence/react-native/0.89.1/parts/boundaries.tsv) | 550 | Stop at a repeated alias or record an external, host, application, slot, style, color, animation, reference, async or open boundary. |

Use `($1)` for the first argument, `()` for a return, `[]` for one collection element and `<arg>` for an inspected type argument. `via` records aliases and `$T` marks a written type parameter followed to its supplied argument. Vertical bars separate alternatives or path steps. An ampersand marks an intersection. A dash means no entry. `named` marks a field without the optional key marker. A leading `?` marks a nullable value. Preserve the original source for grouping and precedence.

<a id="check"></a>

## Check the count and the selected branch

1. Follow the [pinned revision](react-native-entry.md#inputs) of the [Flow source](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L13). Of 592 declarations, 204 reach a structural group. The 283 distinct ranges contain 187 functions including nested methods, 88 records, 5 interfaces, 2 enums and 1 component signature. An array can reach a group through its element. An indexed lookup can refer directly to a scalar. See `NP0021` through `NP0024`.
2. The [outer scan](react-native-values.md#domains) found 163 callback occurrences. Follow 3 [direct event handlers](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CodegenTypes.js#L23), 2 [item renderers](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L52) and 1 [section renderer](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L64) through their written parameters. This gives 169 callback positions at 166 unique function ranges. Of these positions, 17 take no arguments, 143 take one and 9 take two. Only 146 names start with `on`. `onTintColor` and the two edge thresholds are values.
3. Read the declaration and the path together. There are 136 callbacks with structural first arguments. At 114 positions the first argument has a structural `nativeEvent` payload. [Modal](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L74) uses `DirectEventHandler<null>` for `onShow` and `onRequestClose`. They share a function range with `onOrientationChange`, which has a record. A missing payload group cannot establish whether an event fires.
4. At `NP0589` take the [native record](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualViewNativeComponent.js#L22) with `mode` omitted, then the [public additions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L46). The two enums both include `0`, `1` and `2` but describe different facts. At `NP0229` follow the [scroll prop inventory](react-native-props.md#inputs) for the supplied component props. Stop on repeated `NativeTouchEvent` and `SectionData` aliases at 86 and 6 paths. The table preserves finite evidence for recursive structures.

The tables follow explicit names, arguments and source ranges. No type checker, app, native host, screen reader or renderer ran. Keep missing fields, application item schemas, callbacks returning promises and reference identities unresolved until there is independent evidence.
