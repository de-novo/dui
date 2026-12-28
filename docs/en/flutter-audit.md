English | [简体中文](../zh-CN/flutter-audit.md) | [한국어](../ko/flutter-audit.md)

# Flutter mobile audit

[Find any widget by name](flutter-widget-lookup.md) · [Trace an input](flutter-widget-counts.md) · [Lookup cases](flutter-widget-comparisons.md)

[Remaining declarations and extra reference checks](flutter-effect-checks.md) · [Comparison cases](flutter-effect-scenarios.md)

[Mobile platform selection](flutter-mobile-scope.md) · [Adaptive controls](flutter-adaptive.md) · [Mobile comparisons](flutter-adaptive-scenarios.md)

[Project case](flutter-search.md) · [Official test checks](flutter-search-tests.md) · [Geometry and colors](flutter-search-layout.md) · [Button mapping](flutter-search-model.md) · [Project scenarios](flutter-search-scenarios.md)

[Declaration consumers](flutter-consumers.md) · [Field reads](flutter-field-uses.md) · [Dispatch](flutter-dispatch.md) · [Effect checks](flutter-use-gaps.md) · [Consumer scenarios](flutter-use-scenarios.md)

[Standalone package changes](flutter-package-deltas.md) · [Compatibility themes](flutter-compatibility.md) · [Expressive controls](flutter-expressive.md) · [Control effects](flutter-package-effects.md) · [Package cases](flutter-package-scenarios.md)

[Locale resolution](flutter-locales.md), [message keys](flutter-messages.md), [format data](flutter-formats.md), [pickers](flutter-calendars.md) and [locale cases](flutter-locale-scenarios.md) connect language choice to text, layout, semantics and input.

[Interaction trace](flutter-interaction.md) links mobile pointer, keyboard and focus decisions to [scenarios](flutter-interaction-scenarios.md).

[Mobile editing](flutter-editing.md) follows controllers, IME connections, forms, selection and undo through [editing scenarios](flutter-edit-scenarios.md).

[Argument lookup](flutter-arguments.md) · [Enums](flutter-enums.md) · [Construction](flutter-construction.md) · [Argument cases](flutter-argument-cases.md)

[Mobile boundaries](flutter-native-arguments.md) · [Channels](flutter-channels.md) · [Plugins](flutter-plugins.md) · [Platform views](flutter-platform-views.md) · [Textures](flutter-textures.md) · [Native scenarios](flutter-native-scenarios.md)

[Assets](flutter-assets.md) · [Images](flutter-images.md) · [Fonts](flutter-fonts.md) · [Icons](flutter-icons.md) · [Animated paths](flutter-animated-icons.md) · [Shaders](flutter-shaders.md) · [Compass data](flutter-compass-assets.md) · [Resource scenarios](flutter-resource-scenarios.md)

[Element identity](flutter-identity.md) · [State owners](flutter-state-index.md) · [App lifecycle](flutter-lifecycle.md) · [Restoration](flutter-restoration.md) · [Restoration index](flutter-restoration-index.md) · [U01–U36](flutter-lifecycle-scenarios.md)

[Themes](flutter-themes.md) · [Theme index](flutter-theme-index.md) · [Color and type](flutter-palette.md) · [Named colors](flutter-swatches.md) · [Media](flutter-environment.md) · [Text scaling](flutter-scaling.md) · [Environment scenarios](flutter-environment-scenarios.md)

[Constructor checks](flutter-checks.md) · [Boundary and exception cases](flutter-guard-cases.md) · [Callable analysis](flutter-callables.md) · [Signature lookup](flutter-signatures.md) · [Callback scenarios](flutter-callback-scenarios.md)

[CLI routes](flutter-routes.md) · [Navigation](flutter-navigation.md) · [Compass](flutter-compass.md) · [Route scenarios](flutter-route-scenarios.md)

[Builds](flutter-builds.md) · [Host limits](flutter-host.md) · [Frame facts](flutter-observations.md) · [Archived evidence](flutter-host-evidence.md) · [Host scenarios](flutter-host-scenarios.md)

[Common model](flutter-model.md) · [Conversion](flutter-conversion.md) · [Rust decisions](flutter-migration.md) · [Evidence traces](flutter-traces.md)

[Declaration roles](flutter-roles.md) · [Source areas](flutter-areas.md) · [Style candidates and missing paths](flutter-style-gaps.md)

[Painting and resources](flutter-paint.md) and [motion](flutter-motion.md) cover P01–P20 and M01–M20.

[Layout](flutter-layout.md) · [Scrolling](flutter-scroll.md) · [Text metrics](flutter-text.md)

[Accessibility contracts](flutter-semantics.md) · [Input checks](flutter-input.md)

[Widget catalog](flutter-widget-catalog.md) · [371 widgets beyond controls](flutter-widget-scenarios.md)

[Binding audit](flutter-bindings.md) · [State and theme](flutter-state.md) · [Transition checks](flutter-transitions.md)

[Value domains](flutter-values.md) and [boundary cases](flutter-boundaries.md) cover omission, argument flow, conditions and failures.

[Package and locale differences](flutter-packages.md) cover the independent UI packages and language delegates.

The [declaration review](flutter-declarations.md) resolves every matrix path and corrects the source-spelling counts below. Using caller names leaves 8,416 constructor arguments without a direct receiver path.

The [mobile scenarios](flutter-scenarios.md) are proposed comparisons. No app ran in this audit. [Qualification](roadmap.md#release-gate) remains open.

## Reproduce the snapshot

At [6dd2b414b](https://github.com/de-novo/dui/tree/6dd2b414bf0272cd2ef32cde6dbe7e5d4cd81f2a), follow the [inventory guide](platform-inventory.md) and [pins](../../scripts/platforms/reference/pins.json). Keep SDK files local.

- [Flutter 3.50.4](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib) · 695 Dart
- [dart:ui](https://storage.googleapis.com/flutter_infra_release/flutter/9cd60c2018612c4602571f959abc20236181c996/sky_engine.zip) · 19 Dart
- Dart 3.14.4 · analyzer 14.8.0 · [flutter.dart](../../scripts/platforms/reference/flutter.dart)
- `flutter-sdk.jsonl` SHA-256 `7409e3fd3364680afad1df3777be4add59d7bb9a31996489d27ced0a05e4f926`

The digest matched. Group by source identity, then by path. A field and its constructor parameter can share a path. The reader includes 80 web records for reproducibility. The remaining 47,584 include shared and desktop APIs. Public mobile coverage remains unknown.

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

Of 23,623 callable arguments, 10,130 are required, 3,130 declare defaults, 2,059 forward to super without a local default and 8,304 are other optional arguments. Only 1,734 defaults have literal values recorded by the reader. Inspect the remaining 1,396 expressions at their source. Preserve 224 enums and 910 values separately from constants.

## Follow a path

Union Flutter keys in [the matrix](../../rules/support-matrix.v1.json) across `modelProperties[].sourceInputs` and `inputConverters.native`. Strip `Flutter/` for exact matching. Of 3,740 paths, 3,660 match a declaration beyond parameters, 51 match only a parameter and 29 need another owner or an extension. Check inheritance independently.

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

Of 12,968 constructor arguments, 3,016 match a destination by owner and name, 886 have a reason, 366 have another registration and 8,700 lack a direct path. All 84 arguments of `Semantics.new` forward to super. Absence from the style table leaves behavior and accessibility open. Keep `completeStyleCount` null.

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
