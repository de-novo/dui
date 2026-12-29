English | [简体中文](../zh-CN/android-sdk.md) | [한국어](../ko/android-sdk.md)

# Android Views and XML · SDK inventory

[Screens](android-ui.md) · [View trials](android-views.md) · [Model inputs](android-inputs.md) · [Control bindings](android-controls.md) · [Attribute owners](android-attribute-owners.md) · [Programmatic calls](android-view-calls.md)

At [`1232aca5cf56483d1d358603b933c987cc89561f`](https://github.com/de-novo/dui/commit/1232aca5cf56483d1d358603b933c987cc89561f), 660 of 1,567 public [`R.attr`](https://developer.android.com/reference/android/R.attr) fields have an exact input path. Of the other 907, 438 have clues in separate rules. Start by checking the owner on the actual screen. Even a perfect name match can mean something else in a different parent or resource. All proposed screen checks remain unverified.

## Reproduce the comparison

Review date 2026-12-29. Get the [pinned Google archives](../evidence/android/entry/archives.tsv) for platform `37.2-r2` and sources `37.2-r1`. Check each SHA-256 before using `unzip -p` to read individual entries. All line numbers are 1-based. Inspect `android.jar` public declarations, constant values and JVM descriptors without executing stubs. An independent check can use `javap -public -constants -s -classpath android.jar 'android.R$attr'` with a JDK. Only archive and class data were read here.

[`sources.tsv`](../evidence/android/sdk/sources.tsv) · [`references.tsv`](../evidence/android/sdk/references.tsv) · [`dui.tsv`](../evidence/android/sdk/dui.tsv)

The tables identify 8 SDK files and 47 Java source files, 59 case references and 8 dui inputs. The source archive omits some platform files, including `ViewGroup.java`, `Configuration.java` and `WindowManager.java`. Use the public API, XML and observed parent or window values there. The absence of a file does not imply a missing class.

## Which names are public

[`attributes.tsv`](../evidence/android/sdk/attributes.tsv) · [`owners.tsv`](../evidence/android/sdk/owners.tsv) · [`options.tsv`](../evidence/android/sdk/options.tsv) · [`groups.tsv`](../evidence/android/sdk/groups.tsv)

| Comparison | Result | How to read it |
| --- | --- | --- |
| `public-final.xml` | 1,601 | Take explicit `public` entries with `type=attr` and their own IDs. Preserve the raw hex. All have an XML occurrence. |
| `android/R$attr` · `api-versions.xml` | 1,567 | Public integer fields and version records coincide. Every numeric ID agrees with XML. Leading zeros differ in 6 strings. Of 83 deprecations, 36 have paths and 47 do not. |
| `xml-only` | 34 | Explicit XML names without a released public field, including `embeddedViewTheme`. Keep them outside the public denominator. |
| `staging-final` · `staging` | 150 + 4 | Keep the group start ID separately. The finalized groups mention 130 distinct names. None of the 4 staging names is a public field here. Do not add group occurrences to explicit IDs. |
| `attrs.xml` · `attrs_manifest.xml` · `attrs_car.xml` | 1,911 + 608 + 0 | Join explicit names before counting. Of 2,519 occurrences, 428 **names** recur, 425 of them public. Keep the file, line, enclosing `declare-styleable` and local format. A dash can mean a reference or an unspecified field. |
| `enum` · `flag` | 829 + 363 | Join on `attr`, file and attribute line. There are 169 names with options. Public fields account for 829 and 357 options respectively. Keep symbolic aliases and overlapping masks. A flag can combine with others only if the consuming API permits it. |

The SDK adds 9 fields at `37.0` and 7 at `37.2`. Retain the minor version. Of these, inspect `shortLabel` in the input subtype, `actionModeLookUpDrawable` in the theme and `backgroundDimColor` on the window or theme when those surfaces appear. Only the last has a style path here. `R.attr.state` belongs to `AndroidManifestMemoryBudget`. Its foreground, perceptible and background values are 100, 200 and 300. It cannot tell whether a switch is checked.

## Reconcile rules by owner

[`patterns.tsv`](../evidence/android/sdk/patterns.tsv) · [`probes.tsv`](../evidence/android/sdk/probes.tsv)

Join `path` to [the 661 registrations](../evidence/android/model/views/paths.tsv). Of the 660 attribute paths, 427 have property destinations, 120 are bundles, 105 give reasons and 8 definitions or aliases lack a destination. The remaining registration, `android.widget.TextView.setMinimumFontMetrics`, is a method from API 35 with a destination. That accounts for all 428 paths with destinations.

For each of the other 907 names, keep every clue in `otherClues`. Count the first match in row order below once. A `screen` lead needs at least one owner linked to a trial. A `gated` lead has only manifest or device metadata in this review and returns when an actual screen depends on it. This scope is a review choice.

| `firstMatch` | `screen` | `gated` | How to reproduce |
| --- | --- | --- | --- |
| `literal` | 201 | 3 | Exact entry in `content`, `content/android-parts` or `motion-inputs`. Keep the table and zero-based row. `value` has several possible dispositions. |
| `token` | 115 | 0 | Exact `R.attr` token in the Android part of `native-surroundings` or `native-values/android`. It can occur inside a theme. |
| `name` | 28 | 0 | Shared or class argument, content type or kind key. Check the qualified class. `checked` on a menu item and a compound button can have different owners. |
| `pattern` | 76 | 15 | Case-sensitive full-name expansion of `*` in the entry tables. `state_*` can find `state_checked`. Resolve competing matches at their owners. |
| `no-hint` | 250 | 219 | No clue in this comparison. Start with label relations and action targets such as `labelFor` and `onClick`. Check source extraction, runtime events and semantics independently. |

The 246 entry records comprise 222 literals and 24 patterns. Each has at least one public name. A rule note, a wildcard or a similarly named setter alone cannot resolve a value. The 1,330 screen candidates include all 660 registered names. The other 237 public names are gated. Across probes a name can recur. Never add probe totals to estimate coverage.

## Classes, inheritance and overloads

[`classes.tsv`](../evidence/android/sdk/classes.tsv) · [`members.tsv`](../evidence/android/sdk/members.tsv)

| Scope | Count | Boundary |
| --- | --- | --- |
| `data/widgets.txt` | 37 W · 28 L · 10 P | All entries resolve. Follow the direct superclass chain in 6,536 class files. Count public descendants, including each root. |
| `View` | 83 | 65 listed, 18 additional, including 7 abstract classes. Of 76 concrete classes, 13 are deprecated. Construction, attachment and visibility are separate checks. |
| `ViewGroup.LayoutParams` | 16 | 10 listed and 6 additional. Resolve the child’s parameters under the actual parent. An activity window can supply another parameter class. |
| `binding` · `contentType` | 38 · 13 | Match the exact name, then the `android.widget.` prefix rule. Of 45 without direct control bindings, `ImageView` and `RadioGroup` have content types. `nearestBoundParent` is a search hint. Do not substitute a parent for a concrete class. |
| `members.tsv` | 3,778 | Public declarations on 99 types. Keep 430 fields, 378 constructors, 926 methods starting with `set` followed by an uppercase letter and 2,044 other methods. Preserve descriptors. `int32` decodes signed integer constants only. |
| `metadata` | 3,077 + 701 | Match class and field name or method name plus descriptor in the version file. Use the class level where a local entry omits it. For 701 ancestor matches, including 26 synthetic bridges, leave local availability open. Look through superclasses and interfaces. |

Removing `set` and lowercasing the next letter yields 407 potential matches to 295 field names. The 105 names without a registered path are already in the name inventory. Keep overload, unit, call order and resolved owner. `setTextSize` with and without an explicit unit is a useful counterexample. Public methods outside the chosen classes, custom views, AndroidX, Material and Compose require their own dependency evidence.
