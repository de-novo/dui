English | [简体中文](../zh-CN/react-native-actions.md) | [한국어](../ko/react-native-actions.md)

# React Native actions and visible effects

[UI map](react-native-ui.md) · [Inputs](react-native-actions.md#fields) · [Touch and window](react-native-gesture.md) · [Motion](react-native-motion.md) · [OS surfaces](react-native-system.md)

For each action keep the source handler, supplied input, event target, owning surface and clock. Compare requested state, committed state and the observed frame. Where an OS window opens, record the application behind it separately. All cases are source-based proposals at [`0.89.1`](react-native-entry.md#inputs). No input was sent, no service was invoked and no animation ran.

<a id="fields"></a>

## Locate the declaration and its limits

| Index | Scope | Reading rule |
| --- | --- | --- |
| [Direct members](../evidence/react-native/0.89.1/actions/members.tsv) | `15` roots in [the environment index](react-native-environment.md). `10` interaction, `61` motion and `23` system entries. | Count direct implementation keys, including constants, and one `call` for each hook. Skip constructors, private helpers and nested instance members. Separate `mock` and OS fallback paths. |
| [Input and result records](../evidence/react-native/0.89.1/actions/inputs.tsv) | `36` named Flow records with `37` branches. `80` required fields, `121` optional and `9` references to spread records. | Follow `spread` by name before applying the branch override. Keep explicit `null` and `undefined` separate from omission. Boolean and literal choices describe the declaration. A callback, reference or collection still needs its actual content. |
| [Press signals](../evidence/react-native/0.89.1/actions/signals.tsv) | `8` state names by `7` signals. `22` changes, `7` unchanged, `20` invalid and `7` from the reserved error row. | Inspect guards and side effects separately. An unchanged state can still emit an event. A listed cell does not establish reachability. |
| [Native animation keys](../evidence/react-native/0.89.1/actions/native.tsv) | `79` style, `13` transform and `6` interpolation keys. | `requires` identifies a conditional declaration. Check [style paths and model candidates](react-native-styles.md) separately from driver choice and rendered behavior. |

[RNTester syntax sites](react-native-environment.md#examples) account for `484` direct references across `64` of `94` members. A member expression can read a constant. A matching tag can be nested in an inactive branch. The `30` entries without direct matches need other evidence. For example, a component can use [`usePressability` internally](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L356). These totals cannot establish support or how frequently an API is used in applications.
