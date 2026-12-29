English | [简体中文](../zh-CN/ios-inputs.md) | [한국어](../ko/ios-inputs.md)

# From an iOS input to a model property

[iOS UI](ios-ui.md) · [Controls and panels](ios-controls.md) · [File hashes](../evidence/ios/catalog/dui.tsv)

**Start with a changed pixel, label or action.** For a hidden UIKit view, check its parent before following the style record. `UIKit.UIView.isHidden` can route to `display` in a row or column, and to `visibility` in a frame. Compare the sibling positions, focus and hit regions. A single Boolean leaves the result ambiguous.

## Reconcile the catalog

At [`708d5a14e574435f72e179472fb6dfd16d65799d`](https://github.com/de-novo/dui/commit/708d5a14e574435f72e179472fb6dfd16d65799d), all 2,530 unique iOS [style keys](../evidence/ios/catalog/paths.tsv) reconcile with the generated property and input indexes. Count each full key once. Each row has one primary role. The last columns of this summary overlap those roles. SDK declarations and control arguments have their own identities.

| Module | Keys | Definition | Alias | Bundle | Reason | With property | Separate rule |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `SwiftUI` | 388 | 37 | 53 | 0 | 298 | 90 | 4 |
| `SwiftUICore` | 513 | 151 | 87 | 0 | 275 | 238 | 19 |
| `UIKit` | 1,468 | 255 | 295 | 102 | 816 | 549 | 12 |
| `QuartzCore` | 161 | 87 | 1 | 0 | 73 | 88 | 0 |
| Total | 2,530 | 530 | 436 | 102 | 1,462 | 965 | 35 |

Of 1,068 registrations, 529 definitions and 436 aliases have destinations. The remaining definition, `UIKit.UIStackView.isLayoutMarginsRelativeArrangement`, has an empty write list for both Boolean values. Measure arranged subviews with nonzero margins before concluding there is no visual effect. The 102 bundles group other inputs. Resolve each supplied member and state separately.

### Why a key needs more evidence

| Reason | Keys | Next observation |
| --- | --- | --- |
| `not-visual` | 442 | Reopen if the next action, focus, accessible name or resulting screen depends on it. |
| `context` | 356 | Resolve caller state, inheritance and the selected branch, including `SwiftUICore.View.disabled(_:)`. |
| `no-recipe` | 333 | Keep the winning style and its source. Test whether a versioned concept or only a conversion rule is missing. |
| `component` / `element` | 154 / 77 | Follow the enclosing value or selected child, then check order and identity. |
| `resource` / `surroundings` | 69 / 22 | Resolve the resource and its traits or the affected ancestor. |
| `layout-result` / `measure-code` / `runtime-state` | 3 / 2 / 2 | Collect measured output, app callback result or live state such as `UIKit.UILabel.isEnabled`. |
| `shorthand` / `device` | 1 / 1 | Expand the shorthand under its original conditions or pin the actual device. |

All 35 separate rules already have a reason. For example, `UIKit.UILabel.isEnabled` selects `disabledText`. Keep that branch when testing a disabled label against a disabled button.

## Reproduce the join

1. Use `source` and the 0-based JSON `pointer` in `paths.tsv`. `native` means `rules/input/native.v1.json`. For `apple` and `apple-states` use the matching file under `rules/input/native-inputs/`. Preserve `on`, `part` and `state` when following an alias. `-` marks an absent field.

2. Inspect [909 write branches](../evidence/ios/catalog/writes.tsv) by definition, order and selector. [Destination rules](https://github.com/de-novo/dui/blob/708d5a14e574435f72e179472fb6dfd16d65799d/tools/check/src/matrix/sources.rs#L81-L100) skip null branches, retain inherited fields and include extra and mirrored writes. A list of possible properties is a union over conditions. Observe which branch actually applied.

3. Split `properties` on commas and deduplicate by input and property. Expect 1,972 pairs and [240 distinct properties](../evidence/ios/catalog/properties.tsv). Of the 965 linked inputs, 351 reach multiple properties. `UIKit.UIView.alpha` points to `opacity`. `SwiftUICore.View.opacity(_:)` also records `opacityCompositing`. Test overlapping children at partial opacity to reveal grouping.

The [matrix](../../rules/support-matrix.v1.json) records geometry effects for 122 properties, iOS host comparison fields for 67 and a positive unequal count for 2, `symbolRenderingMode` and `textLetterpress`. For 15 properties the GPUI supported count is 0. These are shared property totals. A host count can come from another input. A missing comparison, a mismatched drawing and an unsupported value need different follow-up. No app case gained a verdict.
