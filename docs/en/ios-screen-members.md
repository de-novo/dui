English | [简体中文](../zh-CN/ios-screen-members.md) | [한국어](../ko/ios-screen-members.md)

# iOS · Which declaration can change the screen?

[iOS screens](ios-ui.md) · [Owner review](ios-owner-evidence.md) · [Input differences](ios-member-inputs.md) · [29 scenarios](ios-member-scenarios.md) · [Hosts](ios-host.md)

**Check the overload before dropping a screen.** The group page for [`List`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29), `IMS1570`, lists macOS for its required selection. The optional single-selection binding [`Binding<SelectionValue?>?`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29-1pisz) and multiple-selection binding [`Binding<Set<SelectionValue>>?`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29-4sffx) each list iOS 13.0. Record the exact declaration selected by the app before comparing [selection and reuse](ios-member-scenarios.md#im08).

## The 11,486 paths checked

At [`c584e2e65`](https://github.com/de-novo/dui/commit/c584e2e65c8828d0fdf323bfd58c409648545622) keep only `review=screen` from the [16,251 paths](ios-owner-evidence.md). On 2026-12-29 KST every selected path had an individual Apple DocC response with a matching topic and a declaration. The other 4,765 retain their earlier classifications. This is a dated analysis for [#2618](https://github.com/de-novo/dui/issues/2618). No project build, live window, model conversion, GPUI drawing or device comparison was run.

| Topic table | Paths | iOS version | iOS without version | Other platforms only | No platform list | Later than owner |
| --- | --- | --- | --- | --- | --- | --- |
| [`SwiftUI`](../evidence/ios/members/swiftui.tsv) | 3,377 | 3,167 | 0 | 210 | 0 | 719 |
| [`UIKit`](../evidence/ios/members/uikit.tsv) | 7,736 | 6,926 | 758 | 44 | 8 | 1,258 |
| [`QuartzCore`](../evidence/ios/members/quartzcore.tsv) | 373 | 353 | 9 | 11 | 0 | 27 |
| Total | 11,486 | 10,446 | 767 | 265 | 8 | 2,004 |

The last column overlaps the version count. Compare numeric introductions only. The dates match on 7,452 paths, follow the owner on 2,004 and precede it on 0. Another 990 have a date only on the member, 323 only on the owner and 717 on neither. An owner entry comes from the earlier lookup and can be an enclosing type or section. Verify availability against the actual SDK, deployment target and call site.

The [23 probes](ios-visual-index.md) overlap. Keep 10,465 paths with 1 probe, 945 with 2 and 76 with 3. For example, 187 carry just `control` and `text`. These tags help choose the next comparison. Follow an indirect or device-specific input only when its effect reaches a visible element, accessibility, execution or the next action.

## Read a declaration in its own language

| Forms | Swift | Objective-C | Argument table | Positions | Explicit defaults |
| --- | --- | --- | --- | --- | --- |
| [`swiftui-forms.tsv`](../evidence/ios/members/swiftui-forms.tsv) | 3,378 | 0 | [`swiftui-arguments.tsv`](../evidence/ios/members/swiftui-arguments.tsv) | 3,235 | 640 |
| [`uikit-forms.tsv`](../evidence/ios/members/uikit-forms.tsv) | 6,730 | 6,375 | [`uikit-arguments.tsv`](../evidence/ios/members/uikit-arguments.tsv) | 8,408 | 292 |
| [`quartzcore-forms.tsv`](../evidence/ios/members/quartzcore-forms.tsv) | 367 | 335 | [`quartzcore-arguments.tsv`](../evidence/ios/members/quartzcore-arguments.tsv) | 342 | 3 |
| Total | 10,475 | 6,710 | — | 11,985 | 935 |

The 11,486 base external identifiers are distinct. Of these, 292 identify overload groups. A topic can supply more than one declaration in the same language. Keep each platform-specific declaration and count an alternate language only if its declaration tokens are tagged for that language. The [1,347 exclusions](../evidence/ios/members/variants.tsv) requested `occ` but still showed `swift`.

| Record | Why the distinction affects a screen |
| --- | --- |
| `IMS0123` · [`Angle`](https://developer.apple.com/documentation/swiftui/angle/init%28_:%29) | The enclosing type lists 13.0. This `Angle2D` initializer lists visionOS. A reference override does not add an Objective-C initializer. |
| `IMS0927` · [`isActivityFullscreen`](https://developer.apple.com/documentation/swiftui/environmentvalues/isactivityfullscreen) | The page lists iOS 16.1. Separate the Swift form that includes iOS from the other form for Mac Catalyst and macOS. Compare the actual activity presentation only with its matching form. |
| `IMU1531` · [`extraDark`](https://developer.apple.com/documentation/uikit/uiblureffect/style/extradark) | The platform metadata lists tvOS. An Objective-C declaration also names iOS. Require target evidence before expecting this blur style. |
| `IMU5266` · [`currentMode`](https://developer.apple.com/documentation/uikit/uiscreen/currentmode) | Swift and Objective-C each show a writable form including iOS and a read-only form for tvOS. Keep the selected form when checking a requested mode change. |

Across 17,185 forms, iOS is named in both the effective metadata and the declaration on 16,861, only in the declaration on 53, only in metadata on 7 and in neither on 264. Treat each difference as a check on the selected form. Some pages legitimately divide platforms between forms. See [platform evidence](../evidence/ios/members/platforms.tsv).

## Separate an overload from a second address

[`declarations.tsv`](../evidence/ios/members/declarations.tsv) · [`targets.tsv`](../evidence/ios/members/targets.tsv) · [`target-forms.tsv`](../evidence/ios/members/target-forms.tsv) · [`target-arguments.tsv`](../evidence/ios/members/target-arguments.tsv)

Follow the `otherDeclarations` entries on 301 primary topics. Their 788 occurrences lead to 771 different paths, including 3 already in the primary set. These are `IMS1908`, `IMS1909` and `IMS1910` for [progress indicators](ios-member-inputs.md). Follow the same-name links again until no new paths appear. Keep a path in its original tier even if another link reaches it.

The first pass adds 768 paths, the second 285 and the third 0. The target table contains those 1,053 paths plus 9 primary paths reached directly or on return. It retains 1,062 Swift declarations, 2,940 parameter positions, 87 excluded language variants and 12 dated deprecations. Of the 19,002 declaration links, 18,214 originate on the additional paths. The reference dictionary contains every link. The 117 additional same-name references appear in the separate reference table. Links between siblings can run in both directions. Count a path once.

| Table | Reading rule |
| --- | --- |
| [`declarations.tsv`](../evidence/ios/members/declarations.tsv) | Follow `table`, `formRow` and `position` on the referring declaration to `toID`. `condition` flags an attached conformance. `sameDisplay` compares the referring token text with the displayed alternative. A shared label can still have different constraints. |
| [`targets.tsv`](../evidence/ios/members/targets.tsv) | Keep the original IDs for previously known targets. `IMX` addresses additional declarations. Read the target’s own response and language forms. `exactLabel` compares at least one incoming display with a declaration on the target page. Use the page when the display differs. |
| [`groups.tsv`](../evidence/ios/members/groups.tsv) · [`group-links.tsv`](../evidence/ios/members/group-links.tsv) | For each of 292 groups, keep the direct and reachable records separate. Compare the external identifier after removing only `::OverloadGroup`, title, displayed declaration and recorded iOS version fields. A full match identifies the representative under these tests. `relatedIOS` counts linked paths with both iOS markers before merging duplicates. |
| [`reference-only.tsv`](../evidence/ios/members/reference-only.tsv) | For the same parent and topic name, compare references after stripping a terminal overload suffix. Keep a reference without a declaration link separate. Check the source identifier before combining any records. |

Each group has 1 matching representative under these criteria. Of the 292, 6 are already in the primary table and 286 occur on added paths. Another 6 links have matching displayed text but different identifier stems. Keep these separate. Of 11 groups whose primary platform list omits iOS, 9 reach a form naming iOS in both places. The other 2 remain outside this iOS selection.

For [`DragGesture`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29), the group and [`IMS0710`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29-8ffe5) show the same 17.0 form. The [`CoordinateSpace`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29-3804h) variant records 13.0 and deprecation at 27.3. Both show a minimum distance of 10. Use the exact coordinate-space type when selecting [IM10](ios-member-scenarios.md#im10). Keep the deployment decision open until the project compiler resolves it.

**Check a reused cell’s source.** Among 110 additional same-name references from the primary paths, 5 point to [earlier registrations](../evidence/ios/members/registrations.tsv) classified as `legacy`. For example, [`IMU1955`](https://developer.apple.com/documentation/uikit/uicollectionview/register%28_:forcellwithreuseidentifier:%29-3vaho) takes a class and [`IMR0001`](https://developer.apple.com/documentation/uikit/uicollectionview/register%28_:forcellwithreuseidentifier:%29-6z6t4) a `UINib`. The earlier navigation marker does not supply a deprecation date on these 5 responses. Check the actual registration, reuse identifier, instantiated cell and visible content before comparing [IM28](ios-member-scenarios.md#im28). Do not add these older references to the 11,486.

## Reproduce the lookup

[`dui.tsv`](../evidence/ios/members/dui.tsv) · [`notes.tsv`](../evidence/ios/members/notes.tsv) · [`variants.tsv`](../evidence/ios/members/variants.tsv) · [`platforms.tsv`](../evidence/ios/members/platforms.tsv)

| Step | How to locate the evidence |
| --- | --- |
| 1 · [Apple DocC](https://developer.apple.com/tutorials/data/documentation/swiftui/list/init%28selection:content:%29.json) | Join `https://developer.apple.com/tutorials/data/documentation/`, the literal `topic` and `.json`. Compare the response bytes with `sha256`. For the readable page use `https://developer.apple.com/documentation/` and the same topic. An updated response needs a fresh comparison. The date refers to this review. It cannot identify an installed SDK. |
| 2 · `ownerRow` · `indexRow` | Rows start at 1 for each header. Follow the same module in [owners](ios-owner-evidence.md) and [navigation](ios-visual-index.md). `swiftIndex` and `occIndex` keep navigation kinds. Set `memberEntry` from the member’s iOS platform row. `listed` has no introduction, `other` has only other platforms and `no-platforms` has no platform list. A dash marks a missing field or an inapplicable reference. |
| 3 · `firstForm` · `forms` | Read the indicated run of rows in the module’s form table. `base` uses the primary sections. For `patch1` apply the first language override to platform metadata and primary sections before reading the declaration. Section, declaration, argument and token positions start at 1. Read `selector` as identifier tokens, `outerKeywords` as selected keywords and `names` as distinct type identifiers. Reopen the declaration for constraints, order, nesting and optionality. |
| 4 · `firstArgument` · `arguments` | Read the argument table named by the form’s module. `formRow` points back. Swift uses `externalParam` plus internal-only `subscript(_:)` positions. Objective-C uses `internalParam`. Keep nested callback positions separate from selector arguments. `inParameterList` compares the displayed name with parameter headings. A difference can reflect language or editorial naming. |
| 5 · `notes.tsv` | For the base response search the English abstract at 0 and primary sections from 1. Look for default or initial value, boundary words, absence, conditions and units. Follow each clue back to the original discussion. The counts overlap. A mention can refer to another property. A blank search never establishes a default or an unrestricted domain. |

Of 3,948 topics with a text clue, 1,448 mention defaults, 626 boundaries, 1,015 absence or zero, 2,305 conditions and 750 units. For example, [`CALayer.mask`](https://developer.apple.com/documentation/quartzcore/calayer/mask) describes a default of `nil` and a required layer relationship in section 2. Its property declaration has no argument assignment. Compare the [alpha and ownership case](ios-member-scenarios.md#im16).

Keep [earlier open questions](ios-owner-evidence.md) visible. In particular, an update note about gesture velocity does not resolve an individual missing response for `IS22`. No lookup here changes the [support matrix](support-matrix.md), implementation order or [release gate](roadmap.md#release-gate).
