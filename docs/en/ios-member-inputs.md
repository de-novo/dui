English | [简体中文](../zh-CN/ios-member-inputs.md) | [한국어](../ko/ios-member-inputs.md)

# iOS · Compare a project argument with a DUI rule

[iOS screens](ios-ui.md) · [Owner review](ios-owner-evidence.md) · [Member evidence](ios-screen-members.md) · [29 scenarios](ios-member-scenarios.md) · [Hosts](ios-host.md)

**A matched label can still lose a visible choice.** For `IC008`, the declared default permits changing opacity. The class plan consumes the key without scheduling an action. Compare the available actions as well as the selected color. All results below concern static inputs at the [pinned revision](../evidence/ios/members/dui.tsv). Runtime effects remain unverified.

## Trace a single input

[`swiftui.tsv`](../evidence/ios/members/swiftui.tsv) · [`swiftui-forms.tsv`](../evidence/ios/members/swiftui-forms.tsv) · [`swiftui-arguments.tsv`](../evidence/ios/members/swiftui-arguments.tsv) · [`controls.tsv`](../evidence/ios/members/controls.tsv) · [`control-forms.tsv`](../evidence/ios/members/control-forms.tsv)

1. Open [`ColorPicker`](https://developer.apple.com/documentation/swiftui/colorpicker/init%28_:selection:supportsopacity:%29) at `IMS0424`. SwiftUI topic row 425 points to form row 425 and argument rows 258–260. Position 3 is `supportsOpacity`, token 19. The displayed assignment is `true`. Record the exact title and binding types from the selected overload.

2. Follow [lead](../evidence/ios/control-inputs/leads.tsv) 120 to [key](../evidence/ios/control-inputs/keys.tsv) 280. The rule [`content.v1.json#L592`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L592) contains `null` for this key. The plan [`arguments.rs#L74`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/arguments.rs#L74-L94) removes the supplied name from the remainder. A null rule schedules no class action. Distinguish the rule’s null from an omitted argument, a supplied false and an explicit null in the input data.

3. Check `selection` separately at key 279. The rule sends the color to `accentColor`. This alone cannot identify a visible alpha control or the binding after cancellation. Use [IM07](ios-member-scenarios.md#im07) to trace the next action.

| Related case | What is established | First unresolved step |
| --- | --- | --- |
| [`IC006` · `IMS0232`](ios-member-scenarios.md#im18) · [`content.v1.json#L616`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L616) | The initializer pairs `request` and `scale` in rows 155–156. The class rule names `url` and restricts `scale` to 1. There is no `request` row for this control in the earlier key table. | Trace the resolved request and scale 2 independently. Check the membership test [`mod.rs#L233`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/widgets/values/mod.rs#L233-L239) and its failure signal [`mod.rs#L190`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/widgets/values/mod.rs#L190-L203) before attributing an image mismatch to drawing. |
| [`IC013` · `IMS0602`](ios-member-scenarios.md#im24) · [`content.v1.json#L594`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L594) | Argument row 453 records a collection default. The declaration supplies date and time components. Key 434 renames the argument to `mode`. | Follow the normalized key, selected date and actual calendar. Compare which fields are editable after a locale change. |
| [`IC028` · `IMS1570`](ios-member-scenarios.md#im08) | Key 938 leaves `selection` for a later step. The group form alone misses the two iOS choices. | Check optionality, selected identity and edit state before comparing a reused row. Record a missing route when no selection event was observed. |
| [`IC061` · `IMU1581`](ios-member-scenarios.md#im27) | The UIKit configuration property appears at lead 1,246 and key 2,163. A separate initializer can copy the action’s image. | After the state update check the effective image slot, indicator placement and enabled action. A loading indicator alone does not establish a disabled button. |

## Check in both directions

[`controls.tsv`](../evidence/ios/members/controls.tsv) · [`control-forms.tsv`](../evidence/ios/members/control-forms.tsv) · [`initializers.tsv`](../evidence/ios/members/initializers.tsv) · [`initializer-keys.tsv`](../evidence/ios/members/initializer-keys.tsv)

Start with the [1,584 earlier leads](../evidence/ios/control-inputs/leads.tsv). Exactly 669 refer to this review’s 302 individual topics across 70 controls and 256 control and argument pairs. The remaining 915 belong to other paths. Keep 554 initializer labels, 96 direct members, 12 inherited names and 7 configuration names. The same pair can have multiple possible declarations.

For 663 leads, the primary form and metadata both name iOS. The other 6 reach an iOS form through the linked declarations. All concern `IC028`. Of 1,023 linked matches, 309 repeat the group representative. Keep name matches provisional until the project selects the overload. They establish neither a resolved value nor a successful conversion.

| Lookup | Interpretation |
| --- | --- |
| `controls.tsv` | Use `leadRow`, `trialRow` and `keyRow` with the earlier [control tables](ios-control-inputs.md). Match the exact Swift label or identifier, including case. Follow `table`, `formRow` and `argumentRow` to the applicable form and argument. The older `read` category describes the static rule stage. |
| `control-forms.tsv` | Follow `firstLinked` for `linked` rows. A `target` table points to [linked forms](../evidence/ios/members/target-forms.tsv) and [linked arguments](../evidence/ios/members/target-arguments.tsv). `same-group` flags a matching representative. Keep its source but do not add another UI case. Count a linked iOS record only when both platform fields include iOS. |
| `initializers.tsv` | Reverse the lookup. Start from a direct Swift `init(` path under an exact [control surface](../evidence/ios/control-inputs/controls.tsv). Include related declarations and retain initializers without arguments. Keep a path already in the primary set there. Exclude inherited methods, factories, modifiers and Objective-C selectors from this narrower comparison. |
| `initializer-keys.tsv` | Read from `firstMatch` for the indicated argument count. Compare each label with the earlier [key table](../evidence/ios/control-inputs/keys.tsv). `unlisted` means no exact pair there. Check the call site, positional meaning, normalization and resulting control kind before deciding whether the model lacks an input. |

Across 69 controls there are 266 primary forms and 364 additional forms, including 109 matching representatives. The 630 forms include 10 with no parameters. Among 2,014 parameter positions, 1,592 match an earlier key. For 18 of those the pair is known through another declaration but the original lead misses this path. The 422 remaining positions correspond to [76 unlisted pairs](../evidence/ios/members/unlisted.tsv) across 39 controls and 45 labels. Of the 422, there are 73 positions on matching representatives. Use the pair table to avoid counting those twice.

## Which unlisted name to check first

Use `matchRows` in [the 76 pairs](../evidence/ios/members/unlisted.tsv) to open the matching rows of `initializer-keys.tsv`. All 76 have at least one declaration with both iOS markers. The following grouping proposes a first test for each pair. A listed example is a test pattern. Its receiver must come from the selected trial.

| Check | Pairs | Stop or continue |
| --- | --- | --- |
| `entry` | 29 | For `coder`, `nibName` and `bundle`, trace construction only if it selects different content or blocks the actual window. |
| `handoff` | 18 | For documents and paste actions compare offered types, visible system choices, cancellation and return. Keep external data out of the record. |
| `collection` | 8 | Compare item identity, children, row content and reuse after insertion. Keep a change in order distinct from a change in selection. |
| `appearance` · `edit` | 5 · 5 | Change formatting or text layout at fixed width. For editing, compare selection, step callbacks and spoken values before and after committing. |
| `navigation` · `content` | 4 · 3 | Compare the actual destination and layering after opening and returning. In `IC020`, `_` can stand for `title` or `actions`. Check the internal name. |
| `resource` · `command` | 2 · 2 | Resolve image request and transaction separately. Trace menu primary action and delegate dispatch only through a real interaction. |

## Count a parameter in the right place

[`uikit-forms.tsv`](../evidence/ios/members/uikit-forms.tsv) · [`uikit-arguments.tsv`](../evidence/ios/members/uikit-arguments.tsv) · [`quartzcore-arguments.tsv`](../evidence/ios/members/quartzcore-arguments.tsv)

**Unlabeled Swift arguments need the selected overload.** For `IC038` and `IMS1907`, the displayed title resource lists 16.0. The linked [`StringProtocol`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-3q5nf), [`LocalizedStringKey`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-6k5se) and [`Progress`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-l5vj) forms list 14.0. All show `_` as a label. With the same displayed title, change only the locale, then the progress value. Keep text resolution, the progress fraction and its spoken value separate.

**Separate a callback’s input from the method argument.** In UIKit form 3,805, [`colorWithDynamicProvider:`](https://developer.apple.com/documentation/uikit/uicolor/colorwithdynamicprovider:) takes `dynamicProvider` at token 12. The provider receives `traitCollection` at token 10. Argument rows 2,683–2,684 follow token order. The nested value can affect the resulting color. Compare the same provider in light and dark after resolving traits.

The primary tables have 7,912 Swift labels, 53 Swift subscript positions with only an internal name and 4,020 Objective-C parameter positions. In `scope`, separate 3,739 selector arguments, 132 function arguments and 149 nested parameters. A selector stays with the outer parameter after the type closes. Interpret `ordinal` as the position among the recorded markers, including nested ones. Confirm method arity with the project toolchain.

## Distinguish omission, absence and a value

| Declaration evidence | Primary positions | What to compare |
| --- | --- | --- |
| `none` | 11,050 | No displayed assignment at that position. Read the property, caller and environment before inferring a default. |
| `nil` | 299 | Contrast omission and explicit absence, then a concrete value such as 0 for [legend spacing](ios-member-scenarios.md#im29). |
| `name` · `number` · `bool` | 238 · 136 · 124 | Keep the spelling and unit. Compare an explicit default, an adjacent allowed value and a reversal. A default never establishes the full domain. |
| `empty-array` · `empty-string` · `empty-map` | 35 · 11 · 6 | Check empty content against a missing input and a nonempty value. Preserve the resulting action and accessible name. |
| `range` | 5 | The [gauge](https://developer.apple.com/documentation/swiftui/gauge/init%28value:in:label:%29) shows `0...1`. Compare both endpoints, 0.5 and a supplied range. Preserve the requested bounds when testing a value outside them. |
| `call` · `block` · `collection` | 43 · 31 · 7 | Reopen the tokens for a compound expression. The table keeps only its form. Resolve callbacks and computed values using the actual project. |

The sum of the explicit groups is 935. These are displayed assignments between parameter markers. See [discussion clues](ios-screen-members.md) for property defaults, units and conditions that appear only in prose.
