English | [简体中文](../zh-CN/flutter-audit.md) | [한국어](../ko/flutter-audit.md)

# Flutter mobile audit

**Flutter stays on static discovery by default.** The official widget test host can mount selected Dart code without a mobile device. Process isolation and resource limits remain unverified for the standard runner. The shipped CLI discovers declared routes. The Flutter-to-GPUI comparison on a real app is still unverified.

[Next-version decisions](flutter-next.md) · [Widget lookup](flutter-widget-lookup.md) · [Scenario register](flutter-scenario-index.md) · [All topics](flutter-topics.md)

[First screen and next action](flutter-next.md#first-screen) · [Argument lookup](flutter-widget-roles.md#lookup) · [Other property sources](flutter-paint-evidence.md#other-starts) · [Save and recovery](flutter-replay-saves.md)

## Choose a starting point

| Question | Start here |
| --- | --- |
| Which value does a widget actually use? | [Name and constructor](flutter-widget-lookup.md) → [Arguments](flutter-arguments.md) → [Conditions](flutter-checks.md) → [Consumers](flutter-consumers.md) → [Readback](flutter-accessors.md) |
| What changes across Android and iOS? | [Platform selection](flutter-mobile-scope.md) · [Adaptive controls](flutter-adaptive.md) · [Input](flutter-interaction.md) · [Semantics](flutter-semantics.md) · [Native calls](flutter-channels.md) |
| Can the original be observed? | [Build artifacts](flutter-builds.md) · [Official host](flutter-host.md) · [Frame facts](flutter-observations.md) · [Previous evidence](flutter-host-evidence.md) |
| What can dui preserve and draw? | [Model destinations](flutter-model.md) · [Conversion](flutter-conversion.md) · [Rust and CLI](flutter-migration.md) · [Four traces](flutter-traces.md) |
| Which screen should be checked first? | [Compass search](flutter-search.md) · [Predicted layout and colors](flutter-search-layout.md) · [Replay](flutter-search-scenarios.md) · [Comparison record](flutter-evidence.md) |

## What the review establishes

At [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) the [UI index](flutter-widget-roles.md#lookup) reconciles all 697 entries and 7,526 positions in the reviewed widget and companion set. See the [supplemental comparisons](flutter-scenario-index.md#supplements) separately. Exact project applicability, unregistered inputs, runtime values, independent frames and the [full platform decision](https://github.com/de-novo/dui/issues/2048) remain open. No Flutter application, mobile build or widget test ran for this review.

| Unit | Finding | Limit |
| --- | --- | --- |
| [SDK identities](flutter-roles.md) | 47,664 records. The [selected mobile roots](flutter-mobile-scope.md) reach 47,463 in 699 files. | Imports do not prove a branch runs. The inventory still has 20,698 `unclassified` records. [Additional checks](flutter-effect-checks.md) retain the open questions. |
| [Widget owners](flutter-widget-counts.md) | 544 exported concrete types, 689 public constructors and 7,468 input positions. | Separate 7 other control owners. Public construction and mobile support each require their own check. |
| [Style candidates](flutter-style-gaps.md) · [Path review](flutter-missing-paths.md) | 1,672 selected declarations. Of 1,666 public candidates, 23 lack an exact path. | This selector leaves other inputs open. Keep `completeStyleCount` null. |
| [Style receiver paths](flutter-declarations.md) | 3,740 spellings resolve to 3,678 source targets. 905 carry an unconverted reason. | Preserve shared identities, getter and setter differences, context and unit. |
| [Fixture evidence](flutter-fixtures.md) · [Exceptions](flutter-fixture-joins.md) | Among those 905, 393 share a label and input spelling in one case, 81 have weaker matches and 431 need a different starting point. | Follow the receiver and effective value. Compare one change with a control. |
| [Sample values](flutter-sample-values.md) · [Alias types](flutter-alias-types.md) | Nine of 520 style samples need explicit numeric or enum controls. Of 2,251 aliases, 172 have no subtype relation even after null removal. | Resolve the actual member value and check the [original row](flutter-sample-index.md) before replay. |
| [Model properties](flutter-model.md) | 200 destinations. The recorded Flutter comparison overlaps 30, with positive evidence on 27. | Different fixtures and renderers cannot certify the current CLI. |
| [Planned comparisons](flutter-scenario-index.md) | 849 distinct IDs in 31 groups. | Applicability, combinations and results remain to be verified for [qualification](https://github.com/de-novo/dui/issues/2048). |

## Reproduce the snapshot

At [6dd2b414b](https://github.com/de-novo/dui/tree/6dd2b414bf0272cd2ef32cde6dbe7e5d4cd81f2a), follow the [inventory guide](platform-inventory.md) and [pins](../../scripts/platforms/reference/pins.json). Keep SDK files local.

- [Flutter 3.50.4](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib) · 695 Dart
- [dart:ui](https://storage.googleapis.com/flutter_infra_release/flutter/9cd60c2018612c4602571f959abc20236181c996/sky_engine.zip) · 19 Dart
- Dart 3.14.4 · analyzer 14.8.0 · [flutter.dart](../../scripts/platforms/reference/flutter.dart)
- `flutter-sdk.jsonl` SHA-256 `7409e3fd3364680afad1df3777be4add59d7bb9a31996489d27ced0a05e4f926`

The digest matched. Keep the original identities to reproduce this table. It includes 80 records from the `web` library. Subtracting just those 80 leaves 47,584 records, including shared, desktop and unselected alternatives. Use the [entry union](flutter-mobile-scope.md) for the mobile source comparison. Neither count establishes a public mobile denominator.

| Library | Declarations | Constructors | Arguments | Explicit-defaults | Matrix-paths |
|---|---|---|---|---|---|
| animation | 445 | 46 | 181 | 24 | 5 |
| cupertino | 3538 | 101 | 1312 | 317 | 253 |
| dart:ui | 1910 | 136 | 1026 | 165 | 140 |
| dart_plugin_registrant | 1 | 0 | 0 | 0 | 0 |
| foundation | 853 | 68 | 497 | 90 | 7 |
| gestures | 1307 | 85 | 771 | 90 | 13 |
| material | 19778 | 423 | 8250 | 831 | 2073 |
| painting | 1752 | 132 | 1400 | 212 | 183 |
| physics | 114 | 12 | 70 | 13 | 1 |
| rendering | 3435 | 208 | 2223 | 261 | 312 |
| scheduler | 105 | 4 | 42 | 6 | 0 |
| semantics | 697 | 21 | 213 | 14 | 0 |
| services | 2434 | 102 | 738 | 92 | 29 |
| widget_previews | 59 | 6 | 19 | 2 | 0 |
| widgets | 11156 | 787 | 6856 | 1013 | 724 |

Across the full snapshot, 47,664 identities give 37,785 paths. The 2,132 constructors carry 12,968 arguments. Of these, 570 names start with an underscore. The other 12,398 already have parameter records. Count them once.

Of 23,623 callable positions, 10,130 are required, 3,130 declare defaults, 2,059 forward to a super parameter without a local default and 8,304 are other optional arguments. The initial reader recorded 1,734 literal defaults. Use [the resolved tables](flutter-arguments.md) for all positions, including the other 1,396 expressions. [The enum lookup](flutter-enums.md) separates 224 owners and 910 public-spelling values from the private sentinel.

## Follow a path

Union Flutter keys in [the matrix](../../rules/support-matrix.v1.json) across `modelProperties[].sourceInputs` and `inputConverters.native`. Strip `Flutter/` for exact matching. The initial spelling pass found 3,660 matches beyond parameters, 51 parameter-only matches and 29 requiring another owner or an extension. The [resolved check](flutter-declarations.md) finds a source target for each of the 3,740 receiver spellings.

The same paths split into 2,568 linked, 218 bundles, 49 without writes and 905 unconverted. The 2,251 aliases overlap these groups. Trace the 200 distinct destinations independently.

| Reason | Paths | Inspect |
|---|---|---|
| surroundings | 291 | Inherited context |
| not-visual | 275 | Events, focus and semantics |
| element | 131 | Tree and lifetime |
| component | 120 | Part and composition |
| context | 87 | Units and prerequisites |
| resource | 1 | `RenderImage.image` |

For `TextField.cursorWidth`, compare omission with 6 and 10 logical pixels. The [recorded host](../../.github/pr-evidence/flutter-caret-proof/README.md) observed 2 on omission. Follow `caretWidth` on the same part and state. For `CircularProgressIndicator` and `LinearProgressIndicator`, keep four receiver paths for `color` and `valueColor` but trace both fields to `ProgressIndicator`. The current animation value can override the static color.

For [the 12,968 constructor positions](flutter-declarations.md), the historical source spellings give 3,016 destinations, 886 unconverted reasons, 366 other registrations and 8,700 without a path. Use the caller-facing names for the next check. The 539 corrected named formals change those counts to 3,122, 1,052, 378 and **8,416**. A name match still requires the [field and consumer](flutter-field-uses.md). All 84 parameters of `Semantics.new` forward to super. Check [actions and accessibility](flutter-semantics.md) independently.

## Mobile defaults and boundaries

The links point to the frozen framework. Treat an assertion as a debug check. Release behavior, resolved theme values and native accessibility require separate observations.

| Source | Rule and boundary |
|---|---|
| [Opacity](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart) | Required 0…1. At 0 the child can still receive taps. Check semantics separately. |
| [Visibility](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart) | Keeping size requires animation and state. Keeping focus requires state. Check hidden focus independently. |
| [Positioned](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart) | At most 2 of left, right and width. Apply the same rule vertically. |
| [Container](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart) | Color and decoration conflict. Clipping requires decoration. |
| [InteractiveViewer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart) | Default 0.8…2.5. Minimum must be finite and positive. Maximum must be at least the minimum. |
| [ToggleableStateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart) | Tri-state proposals cycle false → true → null → false when the parent accepts each change. |
| [SegmentedButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart) | At least 1 segment. Multiple and empty selections are disabled by default. |
| [RangeSlider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart) | Default 0…1. Ordered endpoints within bounds. Divisions absent or positive. |
| [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart) | Enabled resolves from the widget, then decoration, then true. Obscured text requires 1 line. Read-only defaults to false. |
| [DropdownButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart) | For nonempty items and non-null selection, require exactly 1 matching value. |
| [CupertinoDatePicker](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart) | Minute interval must be positive and divide 60. Initial minutes must align. Compare 15 and 7. |
| [NavigationBar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart) | At least 2 destinations. Index starts at 0 and must stay below the length. |
| [showDialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart) | Barrier tap dismisses by default. Compare the Cupertino default below. |
| [showCupertinoDialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart) | Barrier tap does not dismiss by default. Test explicit overrides and back separately. |
| [AndroidView / UiKitView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart) | Creation parameters need a codec. Capture view type, gesture owner and bounds. Keep unavailable native children unknown. |

For a host comparison keep widget, element, layout, paint, hit and semantics records separate. A widget test can exercise a selected scene. It leaves the production app entry, system keyboard, embedded native views and sandbox limits unconfirmed. See [host evaluation](https://github.com/de-novo/dui/issues/1495) and [integration](https://github.com/de-novo/dui/issues/2038).
