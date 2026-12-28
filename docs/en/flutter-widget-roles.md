English | [简体中文](../zh-CN/flutter-widget-roles.md) | [한국어](../ko/flutter-widget-roles.md)

# Flutter widget inputs and comparison map

[Constructor-specific scenarios and direct SDK calls](flutter-widget-runs.md)

[Input map](flutter-widget-roles.md) · [State and events](flutter-widget-state.md) · [Style and layout](flutter-widget-paint.md) · [Content and context](flutter-widget-context.md) · [Owners](flutter-widget-lookup.md)

[dui `4030b7f3f`](https://github.com/de-novo/dui/tree/4030b7f3fc09b2b67aa53529f0a394f6e8d767af) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Start with the constructor, including the named variant. Choose one argument, find an example under `check`, then follow the receiver to the SDK and the current model. Every [public concrete widget](flutter-widget-counts.md) has a lookup. The [framework-created scope](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L1965) needs a separate path.

## From a call to a test

| File | Use |
| --- | --- |
| [`widget-forms.tsv`](../evidence/flutter/3.50.4/widget-forms.tsv) | Locate the call by `path`. Retain `id`, state owner and conditions. `cases` opens the original [control or widget scenario](flutter-widget-lookup.md). |
| [`widgets`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) · [`material`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) · [`cupertino`](../evidence/flutter/3.50.4/widget-inputs/cupertino.tsv) · [`companions`](../evidence/flutter/3.50.4/widget-inputs/companions.tsv) | Filter `input` by the ID plus a dot and the 1-based argument position. Join [input records](flutter-input-paths.md) by this key within `table`. The same name can have different meanings. |
| [`widget-receivers.tsv`](../evidence/flutter/3.50.4/widget-receivers.tsv) | Split `fields` on commas and find each `id`. Check a [body reference](flutter-decisions.md) before predicting a state or drawing. Look up registered effects separately in the [field review](flutter-field-review.md). |

## One switch, three decisions

Use `material.Switch.new`, `sdk26086`. Keep `Switch.adaptive` as a second call. Compare the same key, constraints, text direction and event sequence.

| Position | Check | Interpretation |
| --- | --- | --- |
| `sdk26086.2` | [`choice`](flutter-widget-state.md#check-choice) | [`value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L108) is required. Log the value supplied by the parent on each build. Compare it with [the previous input](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L753). |
| `sdk26086.3` | [`notifyValue`](flutter-widget-state.md#check-notifyvalue) | [`onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L109) is required and nullable. `sdk26146` has a [forwarding read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L638). Test the [null gate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786), [drag proposal](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L886) and [semantic value](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1076) separately on that branch. |
| `sdk26086.13` | [`resolve`](flutter-widget-paint.md#check-resolve) | `thumbColor` has a `linked` registration. Compare the resolved color with the model destination `controlThumbColor`. Require separate evidence for conversion, drawing and pixels. |

## Coverage and ambiguous names

| Set | Types | Calls | Inputs | Required | Conditions | Exact | Via fields |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 297 | 368 | 2907 | 463 | 386 | 718 | 888 |
| material | 189 | 240 | 3657 | 316 | 434 | 1664 | 1681 |
| cupertino | 58 | 81 | 904 | 112 | 125 | 301 | 329 |
| Σ | 544 | 689 | 7468 | 891 | 945 | 2683 | 2898 |
| companions | 7 | 7 | 58 | 10 | 5 | 27 | 26 |

Count a position once per column even with multiple receivers. `Σ` includes `544` widgets. The `7` companions have their own row. An abstract `SearchDelegate` requires a concrete subclass. In the combined `7,526` positions, `80` of `1,536` names lead to multiple comparisons. Filter first by the owner, call and position.

| Name | Inputs | Checks that can share this spelling |
| --- | --- | --- |
| `controller` | 70 | [`controller`](flutter-widget-state.md#check-controller) · [`edit`](flutter-widget-state.md#check-edit) · [`motion`](flutter-widget-state.md#check-motion) · [`platform`](flutter-widget-context.md#check-platform) · [`route`](flutter-widget-state.md#check-route) · [`scroll`](flutter-widget-paint.md#check-scroll) · [`selectText`](flutter-widget-state.md#check-selecttext) |
| `data` | 58 | [`content`](flutter-widget-context.md#check-content) · [`environment`](flutter-widget-context.md#check-environment) · [`payload`](flutter-widget-context.md#check-payload) · [`theme`](flutter-widget-paint.md#check-theme) |
| `decoration` | 24 | [`motion`](flutter-widget-state.md#check-motion) · [`paint`](flutter-widget-paint.md#check-paint) · [`resolve`](flutter-widget-paint.md#check-resolve) · [`style`](flutter-widget-paint.md#check-style) |
| `enabled` | 41 | [`access`](flutter-widget-context.md#check-access) · [`effect`](flutter-widget-paint.md#check-effect) · [`enabled`](flutter-widget-state.md#check-enabled) · [`motion`](flutter-widget-state.md#check-motion) · [`route`](flutter-widget-state.md#check-route) |
| `style` | 46 | [`motion`](flutter-widget-state.md#check-motion) · [`paint`](flutter-widget-paint.md#check-paint) · [`style`](flutter-widget-paint.md#check-style) · [`typography`](flutter-widget-paint.md#check-typography) |
| `value` | 34 | [`access`](flutter-widget-context.md#check-access) · [`choice`](flutter-widget-state.md#check-choice) · [`init`](flutter-widget-state.md#check-init) · [`listen`](flutter-widget-state.md#check-listen) · [`payload`](flutter-widget-context.md#check-payload) · [`range`](flutter-widget-state.md#check-range) |

| `axis` | Main | Also | `check` |
| --- | --- | --- | --- |
| `state` | 549 | 1578 | [`init`](flutter-widget-state.md#check-init) · [`state`](flutter-widget-state.md#check-state) · [`choice`](flutter-widget-state.md#check-choice) · [`enabled`](flutter-widget-state.md#check-enabled) · [`range`](flutter-widget-state.md#check-range) · [`date`](flutter-widget-state.md#check-date) · [`mode`](flutter-widget-state.md#check-mode) · [`controller`](flutter-widget-state.md#check-controller) · [`listen`](flutter-widget-state.md#check-listen) · [`validation`](flutter-widget-state.md#check-validation) · [`edit`](flutter-widget-state.md#check-edit) · [`retain`](flutter-widget-state.md#check-retain) · [`visible`](flutter-widget-state.md#check-visible) |
| `style` | 1357 | 625 | [`color`](flutter-widget-paint.md#check-color) · [`paint`](flutter-widget-paint.md#check-paint) · [`outline`](flutter-widget-paint.md#check-outline) · [`theme`](flutter-widget-paint.md#check-theme) · [`typography`](flutter-widget-paint.md#check-typography) · [`resolve`](flutter-widget-paint.md#check-resolve) · [`tone`](flutter-widget-paint.md#check-tone) · [`glyph`](flutter-widget-paint.md#check-glyph) · [`style`](flutter-widget-paint.md#check-style) · [`effect`](flutter-widget-paint.md#check-effect) |
| `layout` | 1440 | 1901 | [`box`](flutter-widget-paint.md#check-box) · [`space`](flutter-widget-paint.md#check-space) · [`place`](flutter-widget-paint.md#check-place) · [`arrange`](flutter-widget-paint.md#check-arrange) · [`layout`](flutter-widget-paint.md#check-layout) · [`scroll`](flutter-widget-paint.md#check-scroll) · [`clip`](flutter-widget-paint.md#check-clip) · [`fit`](flutter-widget-paint.md#check-fit) · [`transform`](flutter-widget-paint.md#check-transform) · [`writing`](flutter-widget-paint.md#check-writing) |
| `access` | 347 | 770 | [`access`](flutter-widget-context.md#check-access) · [`accessEvent`](flutter-widget-context.md#check-accessevent) · [`tip`](flutter-widget-context.md#check-tip) |
| `behavior` | 1683 | 828 | [`touch`](flutter-widget-state.md#check-touch) · [`gesture`](flutter-widget-state.md#check-gesture) · [`pointer`](flutter-widget-state.md#check-pointer) · [`activate`](flutter-widget-state.md#check-activate) · [`event`](flutter-widget-state.md#check-event) · [`focus`](flutter-widget-state.md#check-focus) · [`notification`](flutter-widget-state.md#check-notification) · [`notifyValue`](flutter-widget-state.md#check-notifyvalue) · [`notifyEdit`](flutter-widget-state.md#check-notifyedit) · [`selectText`](flutter-widget-state.md#check-selecttext) · [`undo`](flutter-widget-state.md#check-undo) · [`shortcut`](flutter-widget-state.md#check-shortcut) · [`refresh`](flutter-widget-state.md#check-refresh) · [`confirm`](flutter-widget-state.md#check-confirm) · [`ime`](flutter-widget-state.md#check-ime) · [`physics`](flutter-widget-state.md#check-physics) · [`timing`](flutter-widget-state.md#check-timing) · [`motion`](flutter-widget-state.md#check-motion) · [`barrier`](flutter-widget-state.md#check-barrier) · [`route`](flutter-widget-state.md#check-route) |
| `content` | 1098 | 224 | [`slot`](flutter-widget-context.md#check-slot) · [`items`](flutter-widget-context.md#check-items) · [`part`](flutter-widget-context.md#check-part) · [`builder`](flutter-widget-context.md#check-builder) · [`payload`](flutter-widget-context.md#check-payload) · [`content`](flutter-widget-context.md#check-content) · [`source`](flutter-widget-context.md#check-source) · [`delivery`](flutter-widget-context.md#check-delivery) · [`decode`](flutter-widget-context.md#check-decode) |
| `platform` | 211 | 175 | [`platform`](flutter-widget-context.md#check-platform) · [`locale`](flutter-widget-context.md#check-locale) · [`system`](flutter-widget-context.md#check-system) · [`environment`](flutter-widget-context.md#check-environment) · [`scale`](flutter-widget-context.md#check-scale) · [`privacy`](flutter-widget-context.md#check-privacy) |
| `structure` | 841 | 0 | [`key`](flutter-widget-context.md#check-key) · [`cache`](flutter-widget-context.md#check-cache) · [`diagnostic`](flutter-widget-context.md#check-diagnostic) · [`ignore`](flutter-widget-context.md#check-ignore) |

`axis` is the first thing to compare. `also` lists other things worth checking, so its counts overlap. `basis` records the selection by outer type (`type`), typed name (`name`), function use (`signature`) and any owner adjustment (`owner`). These are investigation choices. Check [declared types](flutter-input-defaults.md) and [model coverage](flutter-model.md) independently.

## Limits before running a comparison

| `entry` / `limit` | Decision |
| --- | --- |
| `scope` | `sdk45295` has no public constructor. Compare [`maybeOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3545) inside and outside the region. Compare a value change on one notifier with a [notifier replacement](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3552). |
| `ignored` | The SDK explicitly dismisses `7` inputs. See [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1389) and `useInheritedMediaQuery` on [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1217), [`CupertinoApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L435) and [`MaterialApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L774). Preserve other deprecated inputs until their effects are traced. |
| `ioFactory` / `ioBuild` | Under the [IO import](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L14), `HtmlElementView` stops at [`fromTagName`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart#L21) or [build](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart#L32). `PlatformSelectableRegionContextMenu` takes `child` but its [build throws](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62). Exclude the `12` positions from positive mobile drawing claims. |
| `android` / `ios` / `macos` / `surface` | Keep [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L70), [UIKit](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L313) and [AppKit](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L353) targets distinct. A [view request](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1239) or [texture ID](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L36) cannot certify a native surface. Keep AppKit outside phone comparisons. |

A dash means no entry in that column. It grants no permission to assume that the SDK call will run on this host. See [host limits](flutter-host.md). No app, test or rendering engine ran for this comparison.

## Recheck the joins

| Fields | How to read them |
| --- | --- |
| `id`, `classID`, `kind`, `entry` | The `697` rows are `696` calls plus the scope. Resolve identifiers in [records](flutter-records.md). `call` is an ordinary constructor, `factory` a factory. `outside` separates the companions. `controls` lists [binding keys](flutter-bindings.md). |
| `create`, `state`, `stateID`, `hooks` | Inspect the creation site, state type and recorded lifecycle hooks on `229` stateful widgets. Keep hooks missing from this list open to inheritance. |
| `args`, `required`, `functions`, `registered`, `reached` | Count positions per call. `functions` requires an outer function type. `signature` joins the [function shapes](flutter-signatures.md). `deprecated` tracks owner and constructor separately. `oldInputs` and `flags` flag `98` deprecated positions. |
| `type`, `literalNull`, `omission`, `defaultID` | Use the [input definitions](flutter-input-paths.md) to distinguish omission, explicit null and constant defaults. Check the target after forwarding. |
| `assertions`, `throws`, `conditions` | Calls contain `573` assertion sites and `6` throws within assertions. `conditions` contains `1,165` [links](../evidence/flutter/3.50.4/constructor-links.tsv) from `950` positions, as `control@siteID`. Match both keys. Check the entire call for unlinked throws. |
| `reach`, `exact`, `registration`, `receivers` | Use the [field classifications](flutter-field-uses.md). `2,710` positions match a registered name. `2,924` reach at least one registered field, including indirect paths. `133` exact names do not appear among their own reached registrations. Compare `sdk05347.4`, where `activeColor` leads to `activeTrackColor`. |
| `fields`, `inputs`, `source`, `table`, `registrations` | `7,506` positions have `7,986` links to `4,365` distinct receivers. Count incoming positions in `inputs`. `source` is a [unit and position](flutter-record-fields.md). Receiver `table` selects the [operation file](flutter-operation-fields.md), where `via` and `consumer` explain the sampled reference. |
| `use`, `site`, `action`, `phase`, `allContexts` | Check [reference and phase definitions](flutter-operation-fields.md). `4,115` fields have direct references, `3` have a possible base path, `29` lack either and `218` fall outside the original records. For `7,229` positions at least one field has a path. This includes diagnostic and conditional code. No execution count follows from it. |
