English | [简体中文](../zh-CN/flutter-widget-counts.md) | [한국어](../ko/flutter-widget-counts.md)

# Flutter widget counts and worked lookups

[Compare one input and trace its receiving fields](flutter-widget-roles.md)

[Widget lookup](flutter-widget-lookup.md) · [Counts and examples](flutter-widget-counts.md) · [Forwarded inputs](flutter-widget-paths.md) · [Name exceptions](flutter-widget-exceptions.md) · [Comparisons](flutter-widget-comparisons.md)

Use the [public widget list](flutter-widget-catalog.md) and the [original control keys](flutter-bindings.md) at [dui `c30958aa1`](https://github.com/de-novo/dui/tree/c30958aa1a0b253dc868b5c3e009c7767ab17cb0). Resolve identities against [the SDK snapshot](flutter-declarations.md). All `544` exported concrete widget classes occur once in the lookup. Check [standalone packages](flutter-packages.md), [mobile applicability](flutter-mobile-scope.md) and the project's own subclasses separately.

## From a name to a check

- [`TextField`](flutter-widget-lookup.md#textfield) · Start at [C13](flutter-scenarios.md#case-c13). The [constructor](flutter-args-material-t-z.md#args-textfield) has `72` inputs and no required argument. It has `22` default expressions, `9` direct callbacks, `8` local checks and `20` exact style receiver names. For a controlled edit, follow [the state](flutter-state-index.md#state-textfield), [formatting](flutter-formatting.md) and [the accessible result](flutter-effect-scenarios.md).
- [`SearchAnchor`](flutter-widget-lookup.md#searchanchor) · The [two constructors](flutter-args-material-s.md#args-searchanchor) account for `76` positions. Both require `suggestionsBuilder`. The unnamed constructor also requires `builder`. Keep [C15](flutter-scenarios.md#case-c15) for the field and [C16](flutter-scenarios.md#case-c16) for the open view. The two appearance keys select views of the same owner.
- [`CupertinoDatePicker`](flutter-widget-lookup.md#cupertinodatepicker) · The [required callback](flutter-args-cupertino.md#args-cupertinodatepicker) does not determine the mode. Inspect [three state types](flutter-state-index.md#state-cupertinodatepicker) across four creation sites. Recheck locale, allowed range, selected components and accepted value in [C37](flutter-scenarios.md#case-c37).
- [`SelectableRegionSelectionStatusScope`](flutter-widget-lookup.md#selectableregionselectionstatusscope) · The only class in this set with no public constructor. Follow [the lookup methods](flutter-args-widgets-q-s.md#args-selectableregionselectionstatusscope) under the producer. A zero position count gives no conclusion about selection behavior.

## Reconcile the sets

Group by resolved class identity after exports. Count public explicit constructors by their declaring owner. Record factory redirection separately. `C` and `W` split the same widget total by scenario family. `+` is outside it. A control key means an exact class-table or constructor-table spelling for that constructor, after normalizing `new`.

| Set | Owners | Index | Stateful | Constructors | Factories | Control keys | Inputs | Checks |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 297 | 109 | 117 | 368 | 7 | 12 | 2907 | 210 |
| material | 189 | 47 | 74 | 240 | 3 | 156 | 3657 | 262 |
| cupertino | 58 | 47 | 38 | 81 | 0 | 60 | 904 | 103 |
| Σ | 544 | 203 | 229 | 689 | 10 | 228 | 7468 | 575 |
| C | 173 | 87 | 97 | 239 | 4 | 228 | 3971 | 356 |
| W | 371 | 116 | 132 | 450 | 6 | 0 | 3497 | 219 |
| + | 7 | 0 | 0 | 7 | 0 | 7 | 58 | 4 |

The `186` control keys in the class table resolve to `180` owners. There are `179` class names, `5` constructor spellings and `2` appearances. The `173` concrete widget owners map to `80` of the `82` control cases. [C55](flutter-scenarios.md#case-c55) and [C64](flutter-scenarios.md#case-c64) cover descriptors. The other `371` widget owners have `55` cases. Check the [`11` unmatched constructors](flutter-bindings.md) within the control owners. An unbound class may have style paths or independent evidence.

## Omission and checks

| Set | Required | Local | Super | Target | No expression | Callbacks | Enums |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 463 | 722 | 112 | 4 | 1606 | 412 | 363 |
| material | 316 | 592 | 9 | 6 | 2734 | 380 | 265 |
| cupertino | 112 | 283 | 0 | 0 | 509 | 104 | 72 |
| Σ | 891 | 1597 | 121 | 10 | 4849 | 896 | 700 |
| C | 286 | 828 | 4 | 6 | 2847 | 397 | 330 |
| W | 605 | 769 | 117 | 4 | 2002 | 499 | 370 |
| + | 10 | 18 | 0 | 0 | 30 | 3 | 7 |

- The `891` required inputs include `114` nullable types. Check presence and nullability independently. For optional inputs, `1,728` have a default expression. The `4,849` others include `3,551` local omissions, `1,217` forwarded to a super formal without a default and `81` redirected without a target default. Preserve the caller's accepted type, particularly the [three non-nullable labels](flutter-values.md) with a nullable factory target.
- Direct function types give `896` positions on `233` owners and [`191` resolved signatures](flutter-signatures.md). Keep callbacks inside collections and returned callbacks separate. `700` positions use a direct [enum](flutter-enums.md). Their roles can overlap state, layout and behavior.
- Count `569` assertions and `6` explicit throws. Every throw in this slice sits inside an assertion, in [`GestureDetector`](flutter-args-widgets-e-k.md#args-gesturedetector), [`SliverList`](flutter-args-widgets-q-s.md#args-sliverlist) or [`Table`](flutter-args-widgets-t-z.md#args-table). Follow [the local check rules](flutter-checks.md). A zero still leaves inherited conditions, helper calls and platform errors open.

## Constructor positions and style paths

| Set | Name | Super | Direct | Expression | Other field | Other use | No reference |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 718 | 91 | 25 | 62 | 1999 | 11 | 1 |
| material | 1664 | 45 | 67 | 19 | 1854 | 7 | 1 |
| cupertino | 301 | 4 | 16 | 8 | 575 | 0 | 0 |
| Σ | 2683 | 140 | 108 | 89 | 4428 | 18 | 2 |
| C | 1801 | 40 | 68 | 17 | 2037 | 7 | 1 |
| W | 882 | 100 | 40 | 72 | 2391 | 11 | 1 |
| + | 27 | 0 | 0 | 0 | 31 | 0 | 0 |

Apply [the ordered field checks](flutter-values.md). For an exact name concatenate the defining library, receiver class and caller label, omitting the constructor name. Use the class declaration identity to exclude homonyms. The `7,468` positions collapse to `5,702` distinct spellings. Keep constructor names in each observation to recover different defaults and dependencies.

| Set | Linked | Bundle | `noWrites` | Unconverted | Total |
| --- | --- | --- | --- | --- | --- |
| Exact positions | 2141 | 141 | 46 | 355 | 2683 |
| All receiver paths on these classes | 1542 | 116 | 30 | 273 | 1961 |

- In the first row, the `2,683` positions match `1,948` spellings. Of those positions, `2,551` reach their same-named field and `132` match a getter. In the second row `363` widget classes have `1,961` receiver paths including `13` without same-name arguments. See [both directions](flutter-widget-exceptions.md).
- For `4,785` remaining positions without an exact name, follow [`337` through a registered field](flutter-widget-paths.md). For `4,428` reaching other fields, classify state, content, event, identity and other roles at the consumer. These include `872` direct function types. Inspect [the final `20`](flutter-widget-exceptions.md) with no recorded field. A count of inputs without a matching style path is not a count of missing styles.

No application was executed. Use the [independent comparison plan](flutter-host-scenarios.md) and [model checks](flutter-traces.md) for any claim about behavior, rendering or support.
