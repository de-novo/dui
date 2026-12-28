English | [简体中文](../zh-CN/flutter-topics.md) | [한국어](../ko/flutter-topics.md)

# Flutter analysis by topic

To follow a class, start with [widget lookup](flutter-widget-lookup.md). For a method, constructor, setter or global function, start with [argument lookup](flutter-arguments.md). Use the defining library and the package lock to distinguish similar names. For an observed problem, find the step that first diverges in the [comparison record](flutter-evidence.md).

## Decisions, project and execution

| Topic | Documents |
| --- | --- |
| Start here | [Mobile audit](flutter-audit.md) · [Decisions for the next version](flutter-next.md) · [Comparison record](flutter-evidence.md) · [Scenario register](flutter-scenario-index.md) |
| One project | [Project case · Compass search](flutter-search.md) · [Project case · What the tests establish](flutter-search-tests.md) · [Project case · Search geometry and color](flutter-search-layout.md) · [Project case · Trace the submit control through dui](flutter-search-model.md) · [Project case · Search replay scenarios](flutter-search-scenarios.md) |
| Platform selection | [Mobile source scope and platform selection](flutter-mobile-scope.md) · [Platform switches on Android and iOS](flutter-platform-choices.md) · [Platform reads and writes outside switch selectors](flutter-platform-reads.md) · [Adaptive controls on Android and iOS](flutter-adaptive.md) · [Adaptive inputs and child calls](flutter-adaptive-inputs.md) · [Adaptive behavior scenarios](flutter-adaptive-scenarios.md) |
| Official host | [Mobile build evidence](flutter-builds.md) · [Execution without a mobile simulator](flutter-host.md) · [Facts at a sampled frame](flutter-observations.md) · [Reference hosts and stored comparisons](flutter-host-evidence.md) · [Host scenarios](flutter-host-scenarios.md) |
| Routes | [Screen discovery in the CLI](flutter-routes.md) · [Navigation and screen state](flutter-navigation.md) · [Compass source cross-check](flutter-compass.md) · [Route scenarios](flutter-route-scenarios.md) |
| Common model | [Inputs and the common model](flutter-model.md) · [Value conversion and Rust decisions](flutter-conversion.md) · [Conversion paths and product reach](flutter-migration.md) · [Evidence traces](flutter-traces.md) |
| Fixture evidence | [Fixture evidence by input](flutter-fixtures.md) · [Indirect matches and negative cases](flutter-fixture-joins.md) · [Style samples, aliases and controls](flutter-fixture-style.md) · [Case lookup for 474 paths](flutter-fixture-cases.md) · [SDK follow-up for 431 paths](flutter-fixture-followup.md) |
| SDK value checks | [Sample inputs and SDK values](flutter-sample-values.md) · [SDK lookup by style sample](flutter-sample-index.md) · [Controls for replaying style inputs](flutter-sample-controls.md) · [Alias types and value resolution](flutter-alias-types.md) · [Alias lookup by type relation](flutter-alias-index.md) |
| Source evidence | [SDK declaration lookup](flutter-records.md) · [Source record fields](flutter-record-fields.md) · [Declaration decisions](flutter-decisions.md) · [Operation evidence](flutter-operation-fields.md) · [Operation checks](flutter-operation-cases.md) · [Public access lookup](flutter-access-paths.md) · [Access rules](flutter-access-rules.md) · [Inherited and external definitions](flutter-access-bases.md) · [Access comparisons](flutter-access-cases.md) |

## Widgets and declarations

| Topic | Documents |
| --- | --- |
| Widgets | [Find a Flutter widget](flutter-widget-lookup.md) · [Widget counts and worked lookups](flutter-widget-counts.md) · [Widget inputs that reach a different path](flutter-widget-paths.md) · [Registered fields reached through Flutter widget inputs](flutter-widget-fields.md) · [When a Flutter widget input and its receiver differ](flutter-widget-exceptions.md) · [Widget lookup scenarios](flutter-widget-comparisons.md) |
| Input checks | [Widget inputs and comparison map](flutter-widget-roles.md) · [State and interaction checks](flutter-widget-state.md) · [Style and layout checks](flutter-widget-paint.md) · [Content, accessibility and context checks](flutter-widget-context.md) · [Widget scenarios by constructor](flutter-widget-runs.md) · [Cupertino widget scenarios](flutter-widget-cupertino-runs.md) · [Material scenarios A–C](flutter-widget-material-a-c-runs.md) · [Material scenarios D–I](flutter-widget-material-d-i-runs.md) · [Material scenarios J–R](flutter-widget-material-j-r-runs.md) · [Material scenarios S](flutter-widget-material-s-runs.md) · [Material scenarios T–Z](flutter-widget-material-t-z-runs.md) |
| Controls | [Widget catalog and SDK coverage](flutter-widget-catalog.md) · [Control bindings and omissions](flutter-bindings.md) · [Mobile scenarios](flutter-scenarios.md) · [Transition checks](flutter-transitions.md) · [State, theme and text resolution](flutter-state.md) · [Widget cases beyond controls](flutter-widget-scenarios.md) |
| SDK scope | [Declarations and their owners](flutter-declarations.md) · [API index reconciliation](flutter-index.md) · [Declaration roles](flutter-roles.md) · [Source areas by observation](flutter-areas.md) · [Style candidates and missing paths](flutter-style-gaps.md) · [Style candidates · 23 paths without exact keys](flutter-missing-paths.md) · [Effects behind missing style paths](flutter-missing-effects.md) |
| Parameter rules | [Declaration and argument lookup](flutter-arguments.md) · [Member writes and checked reads](flutter-argument-access.md) · [Declaration scenarios](flutter-argument-cases.md) · [Enum domains and defaults](flutter-enums.md) · [Constructor gaps](flutter-construction.md) · [Input position lookup](flutter-input-paths.md) · [Omission, defaults and null](flutter-input-defaults.md) · [Value comparisons by position](flutter-input-probes.md) |
| Value domains | [Values, forwarding and validation](flutter-values.md) · [Boundary cases](flutter-boundaries.md) · [Callable parameters and outcomes](flutter-callables.md) · [Callback lookup](flutter-signatures.md) · [Callback scenarios](flutter-callback-scenarios.md) |

## From a declaration to an effect

| Topic | Documents |
| --- | --- |
| Predicates | [Constructor contracts](flutter-checks.md) · [Widget constructor checks](flutter-widget-checks.md) · [Engine and framework constructor checks](flutter-sdk-checks.md) · [Boundary and exception scenarios](flutter-guard-cases.md) · [Constructor condition lookup](flutter-predicates.md) · [Constructor exceptions](flutter-throws.md) · [Checks beyond public constructor records](flutter-predicate-targets.md) |
| Condition cases | [Zero and sign](flutter-predicate-zero.md) · [Limits and finiteness](flutter-predicate-bounds.md) · [Relations and indices](flutter-predicate-pairs.md) · [Counts and shape](flutter-predicate-collection.md) · [Time and text](flutter-predicate-time.md) · [Exclusive inputs](flutter-predicate-exclusive.md) · [Dependencies](flutter-predicate-required.md) · [Mode and type](flutter-predicate-modes.md) · [State and diagnostics](flutter-predicate-lifecycle.md) |
| Consumer paths | [Declaration consumers](flutter-consumers.md) · [Constructor inputs and field reads](flutter-field-uses.md) · [Overrides and receiver checks](flutter-dispatch.md) · [Input use in examples and tests](flutter-sample-uses.md) · [Fields with indirect or missing reads](flutter-field-review.md) · [Inputs that still need an effect check](flutter-use-gaps.md) · [Consumer verification scenarios](flutter-use-scenarios.md) |
| Additional evidence | [Declarations that need another effect check](flutter-effect-checks.md) · [More official callers of Flutter declarations](flutter-extra-callers.md) · [Getters, setters and measured effects](flutter-accessors.md) · [Effect and readback scenarios](flutter-effect-scenarios.md) |

## Drawing and state

| Topic | Documents |
| --- | --- |
| By source area | [Effect checks · Engine and drawing](flutter-effect-engine.md) · [Effect checks · Gestures and semantics](flutter-effect-input.md) · [Effect checks · Material and Cupertino](flutter-effect-design.md) · [Effect checks · Widget tree and controls](flutter-effect-widgets.md) · [Effect checks · Painting and rendering](flutter-effect-render.md) · [Effect checks · Foundation, services and tools](flutter-effect-services.md) · [Effect checks · Outside the mobile roots](flutter-effect-other.md) |
| Layout and paint | [Layout evidence](flutter-layout.md) · [Scrolling and sliver geometry](flutter-scroll.md) · [Text, fonts and line metrics](flutter-text.md) · [Paint, pictures and resources](flutter-paint.md) · [Motion and frame evidence](flutter-motion.md) |
| Theme and environment | [Theme resolution](flutter-themes.md) · [Theme input index](flutter-theme-index.md) · [Colors and typography by origin](flutter-palette.md) · [Named color comparisons](flutter-swatches.md) · [View and media inputs](flutter-environment.md) · [Text scaling and notification boundaries](flutter-scaling.md) · [Environment comparison scenarios](flutter-environment-scenarios.md) |
| State and lifecycle | [Element identity and state ownership](flutter-identity.md) · [State owner index](flutter-state-index.md) · [App lifecycle, frame delivery and reload](flutter-lifecycle.md) · [State restoration and persistence boundaries](flutter-restoration.md) · [Restoration declaration index](flutter-restoration-index.md) · [Identity, lifecycle and restoration scenarios](flutter-lifecycle-scenarios.md) |
| Resources | [Mobile asset assembly and lookup](flutter-assets.md) · [Image selection, decoding and cache evidence](flutter-images.md) · [Font selection and evidence for text layout](flutter-fonts.md) · [Icon identity, fonts and variants](flutter-icons.md) · [Animated icon paths](flutter-animated-icons.md) · [Fragment programs and filter evidence](flutter-shaders.md) · [Compass assets and repeat identity](flutter-compass-assets.md) · [Resource scenarios](flutter-resource-scenarios.md) |

## Interaction, language and native integration

| Topic | Documents |
| --- | --- |
| Accessibility and touch | [Accessibility contracts](flutter-semantics.md) · [Input and assistive interaction tests](flutter-input.md) · [Mobile interaction trace](flutter-interaction.md) · [Mobile pointer packets](flutter-pointers.md) · [Detector and recognizer inventory](flutter-detectors.md) · [Gesture decisions and boundaries](flutter-recognition.md) · [Taps, dragging, dismissal and reordering](flutter-drag.md) · [Mobile interaction scenarios](flutter-interaction-scenarios.md) |
| Physical keyboard and focus | [Hardware key events](flutter-key-events.md) · [Logical key identities](flutter-logical-keys.md) · [Physical key identities](flutter-physical-keys.md) · [Mobile keyboard shortcuts](flutter-shortcuts.md) · [Focus and traversal](flutter-focus.md) |
| Editing | [Mobile editing](flutter-editing.md) · [Keyboard configuration and return actions](flutter-keyboard.md) · [Text input connections and deltas](flutter-ime.md) · [Editing actions and async results](flutter-edit-actions.md) · [Autofill hints and groups](flutter-autofill.md) · [Editing units, filters and limits](flutter-formatting.md) · [Form state and validation](flutter-forms.md) · [Editing evidence](flutter-edit-evidence.md) · [Editing scenarios](flutter-edit-scenarios.md) |
| Language and region | [Locale resolution and change](flutter-locales.md) · [Translation classes](flutter-locale-index.md) · [Message keys and substitutions](flutter-messages.md) · [Application messages](flutter-app-locale.md) · [Date, number and plural data](flutter-formats.md) · [Date and time controls](flutter-calendars.md) · [Locale and calendar scenarios](flutter-locale-scenarios.md) |
| Package changes | [Package and locale differences](flutter-packages.md) · [Compatibility themes and delegates](flutter-compatibility.md) · [Package contrast and expressive buttons](flutter-expressive.md) · [Package declaration changes](flutter-package-deltas.md) · [Consumers of changed package declarations](flutter-package-consumers.md) · [Package effects on controls](flutter-package-effects.md) · [Package verification scenarios](flutter-package-scenarios.md) |
| Native calls | [Mobile boundary argument index](flutter-native-arguments.md) · [System channel inventory](flutter-channel-index.md) · [Channel method comparisons](flutter-channel-methods.md) · [Mobile channel evidence](flutter-channels.md) · [Mobile plugin resolution and registration](flutter-plugins.md) · [Compass plugin paths and their visible effects](flutter-compass-plugins.md) |
| Embedded content | [Platform views and model boundaries](flutter-platform-views.md) · [View composition on Android](flutter-android-views.md) · [UIKit views inside Flutter](flutter-uikit-views.md) · [External texture evidence](flutter-textures.md) · [Native boundary scenarios](flutter-native-scenarios.md) |

## Argument tables by declaring library

| Topic | Documents |
| --- | --- |
| `material` | [`material A–C`](flutter-args-material-a-c.md) · [`material D–I`](flutter-args-material-d-i.md) · [`material J–R`](flutter-args-material-j-r.md) · [`material S`](flutter-args-material-s.md) · [`material T–Z`](flutter-args-material-t-z.md) |
| `widgets` | [`widgets A–D`](flutter-args-widgets-a-d.md) · [`widgets E–K`](flutter-args-widgets-e-k.md) · [`widgets L–P`](flutter-args-widgets-l-p.md) · [`widgets Q–S`](flutter-args-widgets-q-s.md) · [`widgets T–Z`](flutter-args-widgets-t-z.md) |
| `cupertino` · `dart:ui` | [`cupertino`](flutter-args-cupertino.md) · [`dart:ui`](flutter-args-dart-ui.md) |
| `painting` · `rendering` | [`painting`](flutter-args-painting.md) · [`rendering 1`](flutter-args-rendering-1.md) · [`rendering 2`](flutter-args-rendering-2.md) |
| Other argument tables | [`foundation`](flutter-args-foundation.md) · [`gestures`](flutter-args-gestures.md) · [`services`](flutter-args-services.md) · [`animation · physics · scheduler · semantics · web · widget_previews`](flutter-args-others.md) |
