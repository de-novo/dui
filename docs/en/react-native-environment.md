English | [简体中文](../zh-CN/react-native-environment.md) | [한국어](../ko/react-native-environment.md)

# React Native UI inputs beyond components

[UI map](react-native-ui.md) · [Color and app state](react-native-appearance.md) · [Window and type size](react-native-metrics.md) · [Accessibility](react-native-accessibility.md) · [Examples](#examples)

Of the [`100` entry names](../evidence/react-native/0.89.1/entry/roots.tsv) in `0.89.1`, [`32` have component cases](react-native-views.md#cases). The [other `68`](../evidence/react-native/0.89.1/environment/roots.tsv) each have one review scope, the first module per platform where present and direct example bindings. These scopes prevent double counting. A source dependency can still affect many screens.

| Scope | Names | What to retain for a screen |
| --- | --- | --- |
| `environment` | 14 | Current and changed scheme, viewport, scale, direction, app state, system edge and accessibility preferences. Distinguish a hook subscription from a one-time read. |
| `motion` | 6 | Clock, driver, progress, interpolation, interruption and the last committed layout. |
| `interaction` | 4 | Keyboard geometry, responder ownership, press state and who consumed the back request. |
| `system` | 5 | Alert, sheet, toast, permission and share requests. Track visible app changes and independently observed OS surfaces separately. |
| `source` | 11 | [Entry, surface, native registration, commands](react-native-views.md) and incoming route. Follow only dependencies that reach the selected state. |
| `reuse` | 9 | Reuse [style and color processing](react-native-processing.md), [text](react-native-view-cases.md) and [image and virtualization cases](react-native-collection-cases.md). Do not create an extra visible node. |
| `excluded` | 17 | Tooling, event transport, data services and nonvisual effects. Keep supplied values only when the app displays or reacts to them. No service calls or developer overlays. |
| `compatibility` | 2 | [`Touchable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L430) is a compatibility value. [`InteractionManager`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L442) rejects access in development. Neither adds a current component. |

<a id="examples"></a>

## Direct bindings in the upstream mobile examples

From [RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L1) at [`83347d9dad0e9049beaa0ed77826832534af0bc2`](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester), inspect `273` files ending in `.js` below `packages/rn-tester/js/` after excluding `__tests__`. This includes `237` under `examples/`. [The binding index](../evidence/react-native/0.89.1/environment/uses.tsv) uses `tester/` for `packages/rn-tester/`. No example was run. The presence of a file does not establish that the selected app route includes it.

- `218` files contain `938` distinct root and file pairs from `react-native`. Count `831` named value imports, `96` bindings destructured from `require` and `11` from a local alias of it. Exclude type-only imports. `24` component names have `564` pairs. `39` other names have `374` pairs.
- `sites` has `4308` lexical matches of the local name followed by a line number. Keep opening tags including member tags, immediate noncomputed member accesses and direct call or construction. `8` bindings have none. For instance [`RootTagContext`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/TurboModule/SampleTurboModuleExample.js#L20) is passed as a value. Further aliasing, scopes, wrappers, internal imports and computed properties need independent resolution.
- Keep [internal test references](react-native-host-cases.md#inputs) separate. These counts provide study locations. They are unsuitable as device coverage or as the two future independent demonstrations in [#2247](https://github.com/de-novo/dui/issues/2247).
