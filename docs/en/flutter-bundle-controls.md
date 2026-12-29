English | [简体中文](../zh-CN/flutter-bundle-controls.md) | [한국어](../ko/flutter-bundle-controls.md)

# Flutter selection before painting

[Results](flutter-bundles.md) · [Screen cases](flutter-bundle-cases.md) · [Other UI inputs](flutter-bundle-extra.md) · [Table guide](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Follow the same screen from [widget inputs](flutter-widget-runs.md) to [output](flutter-model.md). This describes existing mapping and evidence tools at the pinned revision. Check [product wiring](flutter-migration.md) separately. None of the following stages establishes that the shipped CLI chose or drew a value.

## Which object can supply the field?

[`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) · [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) · [`receivers`](../evidence/flutter/3.50.4/bundles/receivers.tsv) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv)

| `action` | Roots | Required evidence |
| --- | --- | --- |
| `direct` | 109 | Match the same declared type. A valid field can still be absent from the supplied record. |
| `present` | 72 | Require a non-null value. Compare omission with explicit null before merging. |
| `subtype` | 2 | `MenuBarThemeData` supplies `MenuThemeData` members. Preserve the actual menu bar receiver. |
| `guard` | 23 | `18 Decoration` and `5 SliverGridDelegate` declarations need concrete evidence before assuming `BoxDecoration` or fixed columns. |
| `cross` | 6 | For `InputDecorationThemeData` projected as `InputDecoration`, each has `28` identical, `6` target-nullable and `5` absent among `39` requested members. [Apply defaults](flutter-bundle-cases.md) to the actual field. |
| `data` | 2 | `fr0251` and `fr1953` need the theme's `data`. Check the original holder first. |
| `resolve` | 3 | `fr0092`, `fr1610` and `fr1630` require state resolution. For navigation, the result can be null. |
| `value` | 1 | `fr3156` requires `Animation.value` at the frame followed by a decoration type check. |

Projecting directly misses `241` member lookups. Explicit wrapper operations reduce this to `207`. For `165` concrete receiver comparisons, `64` match the projected type, `90` are narrower, `11` are unrelated. The `2,332` member checks have `2,000` identical, `158` nullable on the target only, `115` narrower, `58` absent and `1` incompatible (`fb152`). These figures describe alternatives. An app may provide its own subtype.

## Control and argument selection

1. [Control selection](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/controls.mjs#L135) calls the [typed adapter](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/flutter.mts#L99). Check kind, exact receiver, given arguments, icon, label and removed decoration. [Sliders](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/sliders.rs#L135) distinguish a single thumb and a range. [Cupertino buttons](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/cupertino.rs#L14) have separate size and color choices.
2. [Material receivers](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L44) restrict which button, chip or field theme can enter. Check the nearest whole theme, then the [per-state winners](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L390). A later candidate can replace an equal layer. Trace chip label merging, choice-only secondary labels, icon promotion and typed borders independently. Preserve holder errors even if a state is inactive.
3. In the [conversion tool](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/scripts/platforms/convert.mjs#L136), check surrounding facts before expansion. The [input pass](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/inputs.mts#L123) resolves, constructs and expands. [Constant state wrappers](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/inputs/named.rs#L24) recognize `WidgetStatePropertyAll`, `MaterialStatePropertyAll` and both `.all` forms. Inspect where a member became a separate fact. This operation by itself cannot run an arbitrary resolver.
4. [Expansion](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/inputs/bundles.rs#L115) starts at depth `0`. With a matching bundle, object value and no unit it descends while depth is at most `8`. Use the incoming `on`, local target, defining target and first `inner` in order. Join nonempty segments and states with `/`. The tables start without incoming qualifiers. A problem on the parent precedes one on the child.
5. A wrapped member with `value: null` is skipped here. None of the `118` distinct terminal definitions requests `nullResets` or `groupUnresolved`. Compare a missing member, bare null, wrapper without `value` and explicit null inside a valid wrapper. Retain any earlier validation failure. [Grouping](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/resolution/targets.rs#L16) uses exact part and state. An explicit input suppresses a styled counterpart only for that input and target. Check enclosing parts at slash boundaries.

## When paths converge

[`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) · [`controls`](../evidence/flutter/3.50.4/bundles/controls.tsv) · [`states`](../evidence/flutter/3.50.4/bundles/states.tsv) · [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv)

Holding root, part and state fixed, `168` groups repeat a terminal input and `304` repeat a definition. Counting each distinct possible property per path gives `47,760` candidates. Of these, `10,107` occur in `4,647` repeated groups across `3,544` paths from `180` roots. Check actual values, order, state, component, layer and scope before concluding two writes competed.

[State properties](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L168) need the actual set. `2,575` paths end with a state property and `200` require resolution inside the path. The `78` registered state properties inside bundles return nullable values. Keep the result and fallback separately. A path with no state label can still change on press.

The [part lookup](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/content/parts/mod.rs#L204) first checks a known input, then uses the part name when the input is unknown. A state-specific key can replace the base lookup. With the same composed part and state, testing the holder path gives `423` potential matches by path across `75` rules. Testing a separately supplied terminal gives `1,419` across `185` rules. The union uses `201` keys across `37` kinds. Check which path actually arrives and whether whole style, part, item, destination and state survived. These two experiments overlap.

[Control states](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-core/src/source_model/control.rs#L85) and the [state filter](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/content/parts/state.rs#L42) give a vocabulary check. `8,550` empty, `564` recognized without a transient state, `184` with one and `2,320` containing another term. Of the last group `2,216` include `dark`. Select the environment before testing state. Check `focusedError` as a combined field branch, `scrolledUnder` after scrolling, and size or overflow conditions after layout. Preserve the original words when `collapsed` maps to `!expanded` or `dragged` to `pressed`. Filtering can stop early, defer brief states or leave the part open.
