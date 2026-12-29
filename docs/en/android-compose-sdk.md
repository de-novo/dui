English | [简体中文](../zh-CN/android-compose-sdk.md) | [한국어](../ko/android-compose-sdk.md)

# Compose UI · release and owner checks

[Screens](android-ui.md) · [Model inputs](android-inputs.md) · [Control bindings](android-controls.md) · [Host limits](android-host.md) · [Catalog](platform-inventory.md) · [Compose scenarios](android-compose.md) · [Overloads](android-compose-overloads.md) · [Value sources](android-compose-values.md)

Of the 1,481 registered Compose paths at [`38533d85c18ac2305fbf0c62f16a935dd6992317`](https://github.com/de-novo/dui/commit/38533d85c18ac2305fbf0c62f16a935dd6992317), 1,387 have a candidate in the stable Android artifacts, 80 only in the comparison prereleases and 14 lack an owner or member match. Begin with the application’s actual dependency graph. A property destination can exist even when the selected release has no corresponding API. All application observations, conversions and rendering checks remain unverified here.

## Pick the right artifact

[`dui.tsv`](../evidence/android/compose/dui.tsv) · [`metadata.tsv`](../evidence/android/compose/metadata.tsv) · [`modules.tsv`](../evidence/android/compose/modules.tsv) · [`sources.tsv`](../evidence/android/compose/sources.tsv)

2026-12-29 · The [repository pins](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/reference/pins.json) cover 14 Android libraries from [Compose 1.13.1](https://developer.android.com/jetpack/androidx/releases/compose) and [Material 3 1.5.0](https://developer.android.com/jetpack/androidx/releases/compose-material3). Record the module, classifier, version, SHA-256 for the AAR, `classes.jar` and source JAR, and the app’s Kotlin and Compose compiler versions separately. The 5 Google Maven metadata snapshots distinguish stable from latest. Recheck the feed for a different build.

| `set` | Modules | What the comparison can establish |
| --- | --- | --- |
| `stable` | 15 | Inspect the pinned Android artifacts first. The source archive index retains 1,668 Kotlin files under `androidx/compose`. One inspection helper in a different package falls outside the scan. |
| `alpha01` | 11 | 10 overlapping [host pins](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/android-host/compose.txt) at `1.14.0-alpha01` and one separate `1.6.0-alpha01` Material 3 comparison. A host dependency and a host observation carry different evidence. |
| `alpha02` · `alpha03` | 8 + 8 | Compare `animation`, `foundation`, `foundation-layout`, `ui`, `ui-graphics`, `ui-text`, `ui-unit` and `material3` only. The corresponding release lines are 1.14.0 and 1.6.0. Missing modules carry no conclusion. |

## Read a path in both directions

[`routes.tsv`](../evidence/android/compose/routes.tsv) · [`abi.tsv`](../evidence/android/compose/abi.tsv) · [`controls.tsv`](../evidence/android/compose/controls.tsv)

Match `key` to the [registered path](../evidence/android/model/compose/paths.tsv) after removing `Compose/`. Follow each `members` ID into `abi.tsv` and each `sources` ID into `sources.tsv`. A source hint gives the file ID and 1-based line of a token or parameter. A token can occur at a use, import or annotation. Verify the surrounding declaration, overload, visibility, receiver and the caller’s selected variant. A dash means missing or inapplicable.

| `firstSet` | Paths | With a destination | Without | Example to check |
| --- | --- | --- | --- | --- |
| `stable` | 1,387 | 829 | 558 | `PaddingKt.padding` · `ButtonElevation.pressedElevation` |
| `alpha01` | 46 | 18 | 28 | `BackgroundAnnotation.alpha` · `DirectionalLight.color` |
| `alpha02` | 14 | 10 | 4 | `InteractiveScrollbarKt.interactiveScrollbar` |
| `alpha03` | 20 | 5 | 15 | `BackdropBlurKt.backdropBlur` · `Particle.alpha` · `SpotLight.penumbra` |
| – | 14 | 11 | 3 | `FocusRing.width` · `IndicatorOutline` |
| Total | 1,481 | 873 | 608 | 362 paths have multiple candidate signatures. |

The first set means the first observed candidate in this comparison. It does not date the API’s introduction. The 1,981 path-to-member links preserve the binary owner, method or field, name, descriptor and JVM flags. A single binary name can serve several style parts or parameters. A setter and a getter also remain separate.

| Stable match | Count | Reason to inspect the source |
| --- | --- | --- |
| `member` · `mangled` | 300 + 158 | Try the literal owner and name. Keep exact and [mangled](https://kotlinlang.org/docs/inline-classes.html) overloads. `MenuDefaults.selectableItemColors` would otherwise lead only to the synthetic method. |
| `accessor` · `capitalized` | 772 + 97 | Match the property portion of `get`, `is` and `set` names. Preserve case alternatives and value-class suffixes. Check direction and units. |
| `receiver` · `jvm-name` | 6 + 8 | Check the first descriptor parameter for `DpRect`, `TrackedRange` and `AbstractComposeView`. Retain the generic key. Follow explicit [`JvmName`](https://kotlinlang.org/docs/java-to-kotlin-interop.html) on the deprecated boxed text properties. |
| `factory` | 28 | Compare 20 elevation leads with public factory arguments and 8 drawer colors with `NavigationDrawerItemDefaults.colors`. The factory can take `defaultElevation` while the registered name ends in `elevation`. Recheck the actual interaction and calculated value. |
| `parameter` | 18 | 8 arguments on `nonInteractiveScrollbar` and 10 endpoints for `ToggleFloatingActionButtonDefaults` functions. Follow the receiver, state and progress. Aliases alone cannot resolve intermediate frames. |

In `sourceHints`, `:` marks matching declaration text, `=` a named parameter, `@` a JVM name annotation and `~` a weaker token occurrence. `+` joins multiple lines. For example, `CS0601:54+89+117+144` narrows the overloads of `padding`. `CS1667:334+465` still needs the receiver. Use line 465 for `DpRect.width`. Neither a source hint nor a signature proves a call occurred.

## Before treating a name as a control

Join `binding` to [control kinds](../evidence/android/model/compose/controls.tsv). Of 176 names, 130 have candidates in Material 3 alone, 43 in both Material families, 2 in Foundation and 1 remains unresolved. There are 380 links and 92 names with multiple candidates. Resolve package, binary owner or scope, receiver and descriptor. `withComposer` counts descriptors containing the Compose runtime `Composer` parameter. Scope builders can declare an item without taking one.

| Example | Source check | What could go wrong |
| --- | --- | --- |
| `Switch` | `CS0670:93` · `CS0794:92` | Resolve the imported Material family and `thumbContent` before comparing slot content, touch bounds or defaults. |
| `DropdownMenuItemChecked` · `DropdownMenuItemSelected` | `CS0765` · 463, 548–555, 705, 790–797 | Hidden overloads of `DropdownMenuItem` carry these JVM names. Look for `CheckableDropdownMenuItem` and `SelectableDropdownMenuItem` in the source. Verify checked versus selected semantics and callback shape. |
| `SplitButtonDefaults` | `CS0791` · 437–440, 476–479, 510, 551 | `leadingButtonShapes` and `trailingButtonShapes` are hidden compatibility entries. Check `leadingButtonShapesFor` and `trailingButtonShapesFor` with actual button height. Keep the original input when the caller is unknown. |
| `ButtonElevation` · `NavigationDrawerItemColors` | `CS0732` · 1435–1441, 1677–1684 · `CS0770` · 1170–1198, 1218–1227 | Private elevation fields and functions that depend on selection require the factory, actual interaction source and observed state. Preserve selected label, icon, badge and container independently. |

For the stable paths, 2 lead only to synthetic members and 38 further paths only to deprecated members. For controls the corresponding counts are 2 and 4. `mixed` keeps alternatives with different flags to check. `LazyLayoutPinnedItemList.size`, `FontListFontFamily.size` and `Matrix.scale-impl` have binary leads but no same-token hint in the associated source files. Check delegation or lowered names before using them.

## Version conflicts and open names

[`version-checks.tsv`](../evidence/android/compose/version-checks.tsv)

An [existing motion note](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/rules/input/motion-inputs.v1.json#L48) groups particles, texture atlas text and a scroll-field fling under `1.14.0-alpha01`. In the examined Android libraries, the first 2 have no matching public owners through `alpha02`. In `1.14.0-alpha03` there are 13 public owners in `foundation.particles` and 1 `TextureAtlasTextKt`. `ScrollFieldDefaults.flingBehavior` appears in Material 3 `1.6.0-alpha03`. Keep the open disposition and the version discrepancy. No rules were changed.

The 14 unresolved inputs are all under `androidx.compose.material3`. Preserve the complete spelling from the table. Search the caller or an authoritative declaration before treating any as an alias.

| Count | Keys or owner | Next evidence |
| --- | --- | --- |
| 8 | `DividerColor` · `IndicatorColor` · `IndicatorOutline` · `IndicatorThickness` · `LabelAlignment` · `WavyIndicatorStroke` · `WavyIndicatorWavelength` · `WavyTrackStroke` | Find the owner, slot and units. A token in an internal table can share the same spelling. |
| 3 | `FocusRing.color` · `inset` · `width` | Find the focused node and actual stroke, clip and offset. |
| 2 | `SearchBarWidth.Companion.Bounded` · `adaptive` | Capture the actual width constraints. An isolated converter fixture cannot establish library availability. |
| 1 | `FloatingNavigationBarItemDefaults.colors` | The control `FloatingNavigationBarItem` is also unresolved. Record both gaps separately. Do not borrow a short navigation bar’s evidence. |

## Reverse check from visible behavior

[`reverse.tsv`](../evidence/android/compose/reverse.tsv) · [`review.tsv`](../evidence/android/compose/review.tsv) · [`selectors.tsv`](../evidence/android/compose/selectors.tsv) · [`binding-probes.tsv`](../evidence/android/compose/binding-probes.tsv) · [`probes.tsv`](../evidence/android/compose/probes.tsv)

The reverse pass starts with stable public JVM methods in the pinned classes. Exclude synthetic methods, `invoke` and compiler helpers. Select uppercase names taking `Composer` and returning void, or methods taking `Modifier` first and returning `Modifier`. Strip the value-class suffix for name comparison. Retain the full descriptor. A scope extension whose modifier comes later, a state factory, an internal method and a generated wrapper all require separate attention. This is a bounded search for omissions.

| First clue | `composable` | `modifier` | How to read it |
| --- | --- | --- | --- |
| `route` | 355 | 148 | A member already linked to a path or binding. In the first column, 298 link only to a binding, 48 only to an input and 9 to both. |
| `other-rule` | 38 | 24 | A content or motion key is a lead. Check the rule section and owner. Examples include `BasicText` and `AnimatedContent`. |
| `pattern` | 84 | 54 | Compare qualified owner and method stem with 506 selector entries. Follow rule name and zero-based index. A match can itself point to an open disposition. |
| `same-name` | 3 | 54 | Another owner with the same name has a route. For `weight` check which parent supplies the scope. Keep the original owner. |
| `open` | 100 | 158 | Check the real input first. These include `Canvas`, `AndroidView`, `clickable` and `semantics`. The 258 rows include 8 inspection or test leads. Internal and helper names can survive the filter. |
| Total | 580 | 438 | 1,018 distinct member signatures. Use the probe column for trial selection. Its group is an analytical assignment. |

## Independent checks and limits

For each stable AAR, verify the digest, read `classes.jar` and inspect public classes under `androidx/compose/`. A JVM [class file](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html) pass found 6,859 classes and 4,805 public owners. Their 35,351 methods and 3,784 fields total 39,135 binary members, including 6,056 synthetic entries and 580 bridge methods. The markers overlap. Only the selected 2,789 stable and prerelease records are itemized in the ABI table.

Independently compare the [repository reader](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/reference/KotlinInventory.java#L100-L119) and the project’s official Kotlin [metadata](https://kotlinlang.org/docs/metadata-jvm.html) for owner visibility, type, generic bounds, receivers, opt-in requirements and hidden members. The binary pass used archive inspection only. The compiler, app and host were not run. Before any support decision, connect the same invocation and inputs to a measured screen, its versioned model, both GPUI outputs, an independent Android comparison and a repeatable regression case.
