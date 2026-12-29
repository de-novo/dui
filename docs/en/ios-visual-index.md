English | [简体中文](../zh-CN/ios-visual-index.md) | [한국어](../ko/ios-visual-index.md)

# iOS · Find the screen behind an index entry

[iOS UI](ios-ui.md) · [Apple sample](ios-apple.md) · [Input keys](../evidence/ios/navigation/inputs.tsv) · [Sections](../evidence/ios/navigation/sections.tsv) · [Snapshots](../evidence/ios/navigation/indexes.tsv) · [Related paths](../evidence/ios/navigation/related.tsv) · [Owner evidence](ios-owner-evidence.md) · [29 scenarios](ios-member-scenarios.md)

**Find the control before counting paths.** [`toggleStyle(_:)`](https://developer.apple.com/documentation/swiftui/view/togglestyle%28_:%29) appears under controls, view fundamentals and styles. Follow the same path once. Change only the style, then change only the value. Check the [resulting role, appearance and action](ios-controls.md). In the other direction [an error alert](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:%29) leads to [another overload](ios-versioned-controls.md) missing from navigation. Preserve the selected symbol.

## Read the counts

Compare the Apple navigation snapshots with documentation at [`9a2f7fc37`](https://github.com/de-novo/dui/tree/9a2f7fc373d70b9c2b3950726f8190d3201a0b60) on 2026-12-29. Count the path in its own module, including guides, examples, types and members. A path can have different names in Swift and Objective-C. Different paths can still describe one imported symbol. The table counts paths. It cannot establish iOS applicability or product support.

| Module · Apple | Swift only | Objective-C only | Both | Unique | Earlier responses | Without those responses |
| --- | --- | --- | --- | --- | --- | --- |
| [SwiftUI](../evidence/ios/navigation/swiftui.tsv) · [S](https://developer.apple.com/tutorials/data/index/swiftui) | 7,226 | 0 | 0 | 7,226 | 1,866 | 5,360 |
| [UIKit](../evidence/ios/navigation/uikit.tsv) · [U](https://developer.apple.com/tutorials/data/index/uikit) | 2,130 | 1,366 | 9,319 | 12,815 | 2,441 | 10,374 |
| [QuartzCore](../evidence/ios/navigation/quartzcore.tsv) · [Q](https://developer.apple.com/tutorials/data/index/quartzcore) | 43 | 24 | 631 | 698 | 181 | 517 |
| Total | 9,399 | 1,390 | 9,950 | 20,739 | 4,488 | 16,251 |

Of 40,795 placements, 21,005 paths remain after deduplication. The extra 266 are 3 roots and 263 links outside the modules. In the 20,739, 4,158 paths repeat within an owning language index and 2,669 appear in multiple sections across the snapshots. The groups overlap. Section counts cannot be added. A deprecated marker occurs somewhere on 1,146 paths. Check its language and platform before deciding what changed.

Of the 4,488 earlier responses in those modules, 4,169 specify an iOS introduction, 155 list iOS without a version and 164 have no iOS entry. The 16,251 remaining paths need evidence at the appropriate level. A section page can lead to an eye-catching control, a tool or a different platform. Start with a reachable screen.

## Reconcile in both directions

| Start | Result and next check |
| --- | --- |
| [2,530](https://github.com/de-novo/dui/blob/9a2f7fc373d70b9c2b3950726f8190d3201a0b60/docs/evidence/ios/apple/availability.tsv) → [`inputs`](../evidence/ios/navigation/inputs.tsv) | 2,426 keys have a primary topic in these modules. 2 have an external link in the snapshots and 50 have primary topics only in other sources. Keep all alternatives under their own identities. The other 52 have [separate evidence](ios-input-relationships.md), including 2 unresolved velocity fields. |
| [1,988](../evidence/ios/apple/members.tsv) → [108](ios-versioned-controls.md) | All 1,657 primary placements in the old sample lead to indexed paths. 325 distinct sample topics are missing from navigation, all alternate forms. These include 19 of the 108 recent topics. Follow the primary link to the declaration group before excluding any form. |
| 4,976 → 21,479 | Across the prior response tables, 4,488 module paths and 14 external links match the index. Retain 386 additional SwiftUI alternatives and 88 prior topics outside these modules. The union adds only the 474 absent paths to 21,005. The 3 HTML references in [host evidence](../evidence/ios/entry/apple.tsv) remain separate. |

## Choose the first visible test

The 132 [section roots](../evidence/ios/navigation/sections.tsv) point to 23 starting checks. These are routing suggestions. Confirm the actual member, inherited or forwarded value, current view and first affected frame. Repeat with the same data, light and dark appearance, default and enlarged text. Record the before state, one action, the first change, interruption and a fresh reset.

### First frame and navigation

| `probe` | Hold the starting state fixed |
| --- | --- |
| `entry` | Cold launch versus restored scene. Confirm the window, top controller, active tab and first focusable item. |
| `identity` | Swap equal-looking siblings with different identities. Check which retains its state, label and hit target. |
| `present` | Open, partially dismiss, cancel and return. Identify presenter, overlay order, inaccessible background and restored focus. |
| `bridge` | Replace hosted content while keeping the parent. Compare child identity, proposed size, inset adjustment and event recipient. |
| `change` | Change one bound value, then restore the scene. Track the first changed label, action or order. Ignore storage with no UI consequence. |
| `environment` | Override appearance on a subtree, then remove the override. Compare inherited tint, contrast, text and unaffected siblings. |

### Controls and actions

| `probe` | Hold the starting state fixed |
| --- | --- |
| `control` | Compare a tap with direct assignment and a disabled tap. Separate checked, selected, pressed, enabled and the event count. |
| `collection` | Insert a row before the selection, scroll it out and return. Compare item identity, reused content, offset and focus. |
| `command` | Move an action into overflow, then disable it. Compare keyboard shortcut, visible menu state and invocation. |
| `gesture` | Press inside, cross a boundary, then cancel. Pin input kind and coordinate space. Check recognition, scroll competition and final transform. |
| `transfer` | Offer a matching item and then an invalid one. Separate preview, acceptance, row movement and cancellation. |
| `access` | Merge and hide descendants separately. Compare spoken label, value, actions, reading order and visual bounds with a screen reader. |
| `focus` | Remove the focused field while a sheet or keyboard is visible. Track next responder, focus ring and accessible cursor independently. |

### Layout and pixels

| `probe` | Hold the starting state fixed |
| --- | --- |
| `geometry` | Constrain a sibling, change priority and rotate. Check the proposed and allocated rectangles, safe area and final target. |
| `text` | Cross a wrap threshold with mixed scripts and marked text. Compare font fallback, baseline, selection, caret, truncation and scroll. |
| `paint` | Vary a single corner, mask or layer. Compare coverage, stroke, blending order, clipping and hit region on transparent content. |
| `motion` | Interrupt a transition and reverse it. Record model target, visible presentation and next hit result at matching instants. |
| `resource` | Keep the frame fixed and switch a resource between available, delayed and missing. Check fallback image, scale and intrinsic size. |
| `surface` | Compare the content rectangle, independent pixels and occlusion. Without backing content retain an explicit gap for the affected layer. |

### Scope checks

| `probe` | Hold the starting state fixed |
| --- | --- |
| `handoff` | Trigger only a visible handoff. Record app frame, external owner, cancel and return. A host that cannot show the system view leaves the middle unobserved. |
| `platform` | Check iOS deployment and the actual target first. Retain shared declarations only if they affect this target. |
| `legacy` | Identify the exact deprecated symbol and replacement in the actual project. Compare only paths selected by that build. |
| `context` | Follow a sample, article or tool to its runtime symbol. Keep authoring and unrelated services outside the visual workload. |

## Reproduce the lookup

Use the response URLs and SHA-256 values in [the snapshot table](../evidence/ios/navigation/indexes.tsv). Within each interface language, walk the tree in document order, parent before children. Skip `groupMarker`. Number the remaining items from 1. Remove only the `/documentation/` prefix. Keep selector punctuation, overload suffixes and tutorial paths. No case folding is necessary in these snapshots.

| Columns | Meaning |
| --- | --- |
| `positions` · `sections` | Uppercase tags identify Swift, lowercase Objective-C. The SwiftUI Objective-C tree is empty. Suffixes `d` and `x` record deprecated and external flags on an occurrence. `S2108`, `S3254` and `S4775` lead to the same toggle style path. The section is the first child below the module root. `outside` marks a root-level link outside the module set. |
| `swift` · `occ` · `via` | For module paths read the kind in the owning module only. Keep external placements in the position list. For other links take the referring index. `via` retains declaration groups. `-` means no value in that field. |
| `prior` | [O](../evidence/ios/apple/owners.tsv) · [N](../evidence/ios/apple/nested.tsv) · [G](../evidence/ios/apple/guides.tsv) · [Y](../evidence/ios/apple/symbols.tsv) · [M](../evidence/ios/apple/members.tsv) · [C](../evidence/ios/apple/cases.tsv) · [V](../evidence/ios/apple/values.tsv) · [I](../evidence/ios/apple/indirect.tsv) · [H](../evidence/ios/entry/apple.tsv) · [R](../evidence/ios/relationships/topics.tsv) · [D](../evidence/ios/versions/topics.tsv) |
| `iOSEntry` | Read the introduction in the earlier topic response. `listed` means no version, `no-entry` no iOS row. Do not infer support or absence from an index or from the operating system of the index reader. |

No application ran. Keep the [host](ios-host.md), [independent reference](ios-projects.md), [conversion](mobile-model.md) and each renderer separate. None of these numbers changes a support verdict.
