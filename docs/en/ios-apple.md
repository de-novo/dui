English | [简体中文](../zh-CN/ios-apple.md) | [한국어](../ko/ios-apple.md)

# iOS availability and missing inputs

[iOS UI](ios-ui.md) · [Apple versions](ios-host.md) · [SwiftUI trials](ios-swiftui.md) · [UIKit trials](ios-uikit.md) · [52 follow-ups](ios-input-relationships.md) · [iOS 27 conditions](ios-versioned-controls.md) · [Module indexes](ios-visual-index.md)

**Resolve the overload before deciding availability.** Apple’s [`scaleEffect(_:anchor:)` page](https://developer.apple.com/documentation/swiftui/view/scaleeffect%28_:anchor:%29) presents a `UnitPoint3D` signature for visionOS. A linked [`UnitPoint` form](https://developer.apple.com/documentation/swiftui/view/scaleeffect%28_:anchor:%29-8licv) lists iOS 13.0. Likewise, the [`Toggle` initializer](https://developer.apple.com/documentation/swiftui/toggle/init%28_:ison:%29) shows 16.0 while [another signature](https://developer.apple.com/documentation/swiftui/toggle/init%28_:ison:%29-2qurm) lists 13.0. Confirm the symbol, constraints and selected overload with the actual build.

## Start with the repository

The [2026-12-29 baseline](https://github.com/de-novo/dui/commit/8ced1633a02a37c3b3298572e94da63bbf2642fc) has [2,530 input keys](ios-inputs.md). The [availability table](../evidence/ios/apple/availability.tsv) retains each one. A candidate requires both a matching member title under a selected owner and iOS metadata on a linked topic. Use these counts to select a check. No SDK-wide completeness or runtime verdict follows.

| Pass | Result | Limit |
| --- | --- | --- |
| [Owners](../evidence/ios/apple/owners.tsv) · [first pass](../evidence/ios/apple/reverse.tsv) | 574 index pages and the synthetic `SwiftUI.Sheet` name. 2,008 keys have one topic, 14 multiple topics, 398 a nested owner and 110 no direct match. | Use the documented module URL for lookup. Preserve `SwiftUICore` on the original key. Never equate an extension and its receiver by name alone. |
| [Nested types](../evidence/ios/apple/nested.tsv) · [second pass](../evidence/ios/apple/catalog.tsv) | After checking nested owners and the deprecated modifier index, 2,388 have one topic and 17 several. 119 lack a title match and 6 lack an owner page. | Check `UIButton.Configuration` separately from `UIButton`. An unlisted member may come from a protocol. |
| [Supplementary indexes](../evidence/ios/apple/guides.tsv) · [topics](../evidence/ios/apple/symbols.tsv) | Legacy indexes and direct title lookups recover 73 more. Expanding 2,498 primary links gives 2,590 distinct topics, 2,584 listing iOS. | 2,478 keys have an iOS candidate. Of these, 64 have multiple iOS candidates and 105 list deprecation on every iOS candidate. Check deployment target and actual overload. |

The [52 unmatched keys](../evidence/ios/apple/review.tsv) have [indirect leads](../evidence/ios/apple/indirect.tsv). Check 47 possible protocol relationships, 3 gesture result fields and 2 spelling differences. The 17 with model destinations comprise 16 [shape paths](ios-swiftui.md#is23) and the [status bar input](ios-uikit.md#iu21). Keep their control flow and source identity open until independently confirmed.

## Start with Apple documentation

Sample direct symbol topics from [33 sections](../evidence/ios/apple/sections.tsv). Include 11 groups of `View` modifiers, 7 SwiftUI types, 9 UIKit view, controller and control types and 6 accessibility sections with direct topics. Include each listed alternative under `otherDeclarations`. [Membership](../evidence/ios/apple/members.tsv) preserves the relation. Deduplicate by `topic`, preferring the primary row. The same `textContentType(_:)` forms appear under several links.

| Scope | Primary | Unique | Lists iOS | Same style title on iOS | Introduced in iOS 27 |
| --- | --- | --- | --- | --- | --- |
| SwiftUI `View` | 774 | 1,038 | 907 | 227 | 100 |
| SwiftUI `Button`, `Image`, `ScrollView`, `Slider`, `Text`, `TextField`, `Toggle` | 135 | 202 | 201 | 31 | 0 |
| UIKit `UIView`, `UIViewController`, `UIControl`, `UIButton`, `UISwitch`, `UILabel`, `UITextField`, `UIStackView`, `UIScrollView` | 617 | 617 | 602 | 143 | 8 |
| UIKit `UIAccessibility*` | 131 | 131 | 131 | 0 | 0 |
| Total | 1,657 | 1,988 | 1,841 | 401 | 108 |

334 alternate topics include 3 already present as primary topics. Of the unique topics, 161 represent overload groups. Among iOS topics 84 lack an introduction version and 28 list a deprecation version. Compare the 401 same-title pages to 373 distinct style keys. Missing names can be [control arguments](ios-controls.md), accessibility, callback effects, resources or unvisited branches. Do not treat the difference as a defect count.

## Newer inputs to try first

The [108 iOS 27 entries](../evidence/ios/apple/delta.tsv) have no exact style title in this scope. They include 71 from 27.0, 17 from 27.1, 5 from 27.2 and 15 from 27.3. The [26.5 baseline](ios-host.md) cannot settle them. Each `trial` points to a starting condition. Check the individual declaration before extending any rule.

1. Compare [reserved regions](ios-uikit.md#iu20), [split arrangement](ios-swiftui.md#is18) and [bar placement](ios-swiftui.md#is19) before adjusting a child frame. Capture the actual window and the excluded regions, including nonrectangular boundaries if present.

2. Check [scroll and swipe competition](ios-swiftui.md#is20), selection and [system presentation](ios-swiftui.md#is21) against observed recipients. Defer unrelated services. Keep system content and the app’s response separate.

### Reading the evidence

Use [case sources](../evidence/ios/apple/cases.tsv) and [supplementary value references](../evidence/ios/apple/values.tsv). For a `topic` append its exact slug and `.json` to `https://developer.apple.com/tutorials/data/documentation/`. Hash the response with SHA-256. `-` means absent. `iOS=0` means no iOS metadata in that response. `types` and `labels` preserve type and external label tokens from the displayed declaration. They omit constraints and cannot select a type. Some metadata names can change independently of a platform release. All case outcomes remain unverified.
