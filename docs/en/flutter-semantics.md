English | [简体中文](../zh-CN/flutter-semantics.md) | [한국어](../ko/flutter-semantics.md)

# Flutter accessibility contracts

A visible title, a semantic label and a spoken announcement can differ. Track three identities per view and frame. Keep the source declaration, the mounted subtree and the exposed semantics node with its own parents and children. Record merges, splits and removed nodes. Reconcile with [widget cases W32–W41](flutter-widget-scenarios.md) and [input checks](flutter-input.md). No accessibility service ran in this analysis.

## Constructor surface

Using the [Flutter 3.50.4 baseline](flutter-audit.md) at [2339f351f](https://github.com/de-novo/dui/tree/2339f351fb600c0e64310644f3f2028d1c2e40ad), compare the 84 arguments of [`Semantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7816) with 84 of [`SliverSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4427). The latter replaces the optional `child` with required `sliver`. Both have 4 switches defaulting to `false` and `validationResult` defaulting to `SemanticsValidationResult.none`. All other optional arguments default to `null`.

| Σ | Argument | Check |
| --- | --- | --- |
| 2 | `key`, `child` | Track widget identity and nested content. A key alone cannot identify a merged node. |
| 4 | `container`, `explicitChildNodes`, `excludeSemantics`, `blockUserActions` | The 4 switches govern node creation, child boundaries, descendant semantics and blocked user actions separately. |
| 8 | `enabled`, `checked`, `mixed`, `selected`, `toggled`, `expanded`, `isRequired`, `inMutuallyExclusiveGroup` | Distinguish absent from explicit false. Track checked, mixed, toggled and selected independently. |
| 9 | `button`, `slider`, `keyboardKey`, `image`, `link`, `linkUrl`, `header`, `headingLevel`, `role` | Preserve flags and the role together. A URI requires the link flag. A supplied heading level is 1–6. |
| 7 | `textField`, `readOnly`, `obscured`, `multiline`, `inputType`, `maxValueLength`, `currentValueLength` | Distinguish field traits, keyboard hints and length reports. Redact sensitive values. |
| 5 | `focusable`, `focused`, `accessibilityFocusBlockType`, `hidden`, `hitTestBehavior` | Compare focus eligibility, actual focus, assistive focus exclusion, hidden state and semantics hit policy. |
| 3 | `scopesRoute`, `namesRoute`, `liveRegion` | Capture route boundaries, route name source and live updates during navigation. |
| 6 | `identifier`, `traversalParentIdentifier`, `traversalChildIdentifier`, `sortKey`, `tagForChildren`, `controlsNodes` | Keep test identifier, traversal relationships, sort group, child tag and controlled node identifiers distinct. |
| 10 | `label`, `attributedLabel`, `value`, `attributedValue`, `increasedValue`, `attributedIncreasedValue`, `decreasedValue`, `attributedDecreasedValue`, `hint`, `attributedHint` | For each of the 5 pairs, supply at most one form. Preserve ranges and locale or spelling attributes. |
| 5 | `tooltip`, `onTapHint`, `onLongPressHint`, `textDirection`, `localeForSubtree` | Compare action-specific hints with tooltip, effective direction and locale. |
| 3 | `validationResult`, `minValue`, `maxValue` | Retain validation state and the original minimum and maximum strings before role-specific interpretation. |
| 17 | `onTap`, `onLongPress`, `onScrollLeft`, `onScrollRight`, `onScrollUp`, `onScrollDown`, `onIncrease`, `onDecrease`, `onCopy`, `onCut`, `onPaste`, `onDismiss`, `onDidGainAccessibilityFocus`, `onDidLoseAccessibilityFocus`, `onFocus`, `onExpand`, `onCollapse` | 17 callbacks take no arguments. Keep delivery and the subsequent state change separate. |
| 5 | `onMoveCursorForwardByCharacter`, `onMoveCursorBackwardByCharacter`, `onSetSelection`, `onSetText`, `customSemanticsActions` | The cursor callbacks take an extend-selection boolean. The others accept a selection, a string and a map of named custom actions to callbacks. |

[`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1721) takes 78 arguments. It shares 75 labels with the default widget, combines the 2 action hints in `hintOverrides` and adds `onMoveCursorForwardByWord` and `onMoveCursorBackwardByWord`. Of the 78, only `validationResult` has a non-null default. Both [box](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7904) and [sliver](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515) `fromProperties` constructors take 8 arguments. Use `key`, optional `child` even for the sliver, the 4 switches, `localeForSubtree` and required `properties`. Keep the sliver render contract.

### Conditional checks

- The [7 property assertions](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1806) cover the 5 text pairs, heading range and link dependency. The [35 data arguments](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1105) describe a later stage. The data permits heading level 0 for absent, and nonempty tooltip or attributed text requires direction there.
- [Render annotations](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4949) require explicit child nodes for a route scope and assert against simultaneous true checked and toggled values. [Mixed](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6530) is applied after checked. Capture both supplied values and the resulting enum. A false mixed flag alone does not set the checked value.
- The [focus setters](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6584) distinguish missing, eligible but unfocused, and focused. The [annotation order](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5008) applies `focusable` before `focused`. Observe the final flag even with conflicting declarations.

## Resolved role checks

All 34 [roles](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L361) are grouped by the [framework checks](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L162) inside an [assertion during node update](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4216). These conditions describe that debug path. They do not establish release validation or what a device announces.

| Σ | `SemanticsRole` | Debug condition |
| --- | --- | --- |
| 7 | `none`, `dialog`, `alertDialog`, `tabPanel`, `list`, `form`, `loadingSpinner` | No additional check for this role. Run the general checks. |
| 2 | `tab`, `tabBar` | Require a nonempty bar of tabs and an explicit selection state on each tab. A tab needs a tap action unless disabled or user actions are blocked. |
| 4 | `table`, `row`, `cell`, `columnHeader` | Table children are rows. Rows require a table parent and cell or column header children. A cell or header accepts a row or cell parent. |
| 1 | `radioGroup` | Count at most one true checked member marked mutually exclusive. Exclude nested groups. |
| 5 | `menu`, `menuBar`, `menuItem`, `menuItemCheckbox`, `menuItemRadio` | A menu or bar needs children. Items need a menu or bar ancestor. Checkbox and radio items need a checked state. |
| 1 | `listItem` | Direct parent must be a list. |
| 2 | `alert`, `status` | Do not combine with the live-region flag in this check. |
| 3 | `complementary`, `contentInfo`, `main` | No landmark ancestor. If the role repeats, check for a nonempty label. Test actual label uniqueness independently. |
| 2 | `navigation`, `region` | Repeated navigation landmarks need a label. Regions always need one. |
| 2 | `progressBar`, `slider` | Supply a value and ordered minimum and maximum strings. Check both endpoints, out-of-range values, 0% and 100%. Probe malformed numbers and non-finite values separately. |
| 5 | `dragHandle`, `spinButton`, `comboBox`, `tooltip`, `hotKey` | The pinned debug dispatcher returns a missing-check error for these roles. Preserve the failure even if a platform bridge recognizes the role. |

Use a negative case with a percent sign inside a number. [Progress](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L215) checks for a trailing percent sign. [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L268) removes percent signs before parsing and checks for their presence. Preserve raw input, parse result and diagnostic. Do not treat either debug parser as a general value grammar.

The [general checks](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L616) reject simultaneous expand and collapse when expansion is known. Test an expand action on an expanded node and a collapse action on a collapsed node. Also reject a keyboard-focusable node whose accessibility focus is blocked.

## Flags, actions and engine update

The [31 flag constants](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L594) and [24 structured fields](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1223) are different representations. Compare presence and value together. Capture the structured form first.

| Σ | Field | Values | Default |
| --- | --- | --- | --- |
| 1 | `isChecked` | `none`, `isTrue`, `isFalse`, `mixed` | `CheckedState.none` |
| 6 | `isSelected`, `isEnabled`, `isToggled`, `isExpanded`, `isRequired`, `isFocused` | `none`, `isTrue`, `isFalse` | `Tristate.none` |
| 17 | `isButton`, `isTextField`, `isInMutuallyExclusiveGroup`, `isHeader`, `isObscured`, `scopesRoute`, `namesRoute`, `isHidden`, `isImage`, `isLiveRegion`, `hasImplicitScrolling`, `isMultiline`, `isReadOnly`, `isLink`, `isSlider`, `isKeyboardKey`, `isAccessibilityFocusBlocked` | `false`, `true` | `false` |
| + | `validationResult` | `none`, `valid`, `invalid` | `SemanticsValidationResult.none` |
| + | `inputType` | `none`, `text`, `url`, `phone`, `search`, `email` | `null` |
| + | `hitTestBehavior` | `defer`, `opaque`, `transparent` | `null` |
| + | `accessibilityFocusBlockType` | `none`, `blockSubtree`, `blockNode` | `null` |

`+` rows are additional widget arguments with widget defaults. For example, a missing hit policy at the widget can become `defer` in the update. Check the [26 action constants](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L14) by input route.

| Σ | `SemanticsAction` | Comparison |
| --- | --- | --- |
| 6 | `tap`, `longPress`, `dismiss`, `focus`, `expand`, `collapse` | Compare action offered, handler and resulting state for enabled, disabled and blocked nodes. |
| 2 | `increase`, `decrease` | Compare value, announced next value, boundary behavior and actual accepted result. |
| 4 | `scrollLeft`, `scrollRight`, `scrollUp`, `scrollDown` | Repeat with reversed axis and nested scrollers. Verify which position changes. |
| 5 | `copy`, `cut`, `paste`, `setText`, `setSelection` | Record actual selection and redacted content after synthetic clipboard or text input. |
| 2 | `moveCursorForwardByCharacter`, `moveCursorBackwardByCharacter` | Test both extend-selection values, grapheme clusters and reversed selections. |
| 2 | `didGainAccessibilityFocus`, `didLoseAccessibilityFocus` | Track assistive focus apart from keyboard focus. The [blocked action mask](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L157) preserves only these 2 when present. |
| 1 | `customAction` | Compare custom ID, label, hint, overridden action and invoked callback. |
| 2 | `moveCursorForwardByWord`, `moveCursorBackwardByWord` | Check the [properties path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5158) and [editable renderer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1396). |
| 2 | `scrollToOffset`, `showOnScreen` | Inspect the [offset handler](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5693) and [default reveal route](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5327) beyond property callbacks. |

[`updateNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1942) has 43 arguments. Of these, 38 are required, including nullable values. Omitted `headingLevel`, `linkUrl`, `role`, `validationResult` and `hitTestBehavior` default to `0`, `''`, `none`, `none` and `defer` respectively. Keep traversal and hit-test child orders, transforms, scrolling, selection endpoints, platform view, custom actions and locale with the node. These are engine boundary fields. Public framework readback can expose only part of the update.

## What DUI can currently distinguish

- Across [12,968 constructor arguments](flutter-values.md), a case-insensitive `semantic` substring finds 195 occurrences, 37 labels, 141 constructors and 127 distinct owner-label paths. None of those paths is in the 3,740 receiver spellings. The search misses generic names like `label`, `enabled` and `onTap`. It measures a naming boundary only.
- The [content rules](../../rules/input/content.v1.json) have null entries for `widgets.Image.semanticLabel` and `widgets.Text.semanticsLabel`. A visual mapper can keep visible image and text while a semantic override differs. `widgets.RawTooltip.semanticsTooltip` also has a [separate disposition](../../rules/input/content/tooltips.v1.json). Preserve the alternate label, exclusion and source relation independently.
- [10 element roles](../../crates/dui-core/src/source_model/role.rs), [4 interaction predicates](../../crates/dui-core/src/source_model/condition.rs) and [11 control states](../../crates/dui-core/src/source_model/control.rs) describe different dimensions. An absent control state is known false. An unobserved semantic state cannot be encoded as false. A role used for geometry cannot establish a spoken role. Generic [props](../../crates/dui-core/src/source_model/tree.rs) alone cannot prove the post-merge tree or action delivery.

For a future model decision, preserve a distinct accessible tree with source links, ordered edges, optional flags, action capabilities and observation provenance. Retain unknowns separately. Verify an exposed node can map to multiple visual parts and that a decorative child can map to none. This is a gap analysis. No schema change is proposed as already available.
