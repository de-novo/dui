English | [简体中文](../zh-CN/ios-owner-evidence.md) | [한국어](../ko/ios-owner-evidence.md)

# iOS · What a parent page can prove

[Navigation index](ios-visual-index.md) · [SwiftUI](../evidence/ios/owners/swiftui.tsv) · [UIKit](../evidence/ios/owners/uikit.tsv) · [QuartzCore](../evidence/ios/owners/quartzcore.tsv) · [Sources](../evidence/ios/owners/sources.tsv) · [Alternatives](../evidence/ios/owners/alternatives.tsv) · [Member evidence](ios-screen-members.md)

**A parent’s version is unsafe for its members.** [`UIButton`](https://developer.apple.com/documentation/uikit/uibutton) lists iOS 2.0. Its [configuration properties](ios-control-inputs.md) list 15.0. The Objective-C constructor `buttonWithConfiguration:primaryAction:` is in the alternate topic list of the same owner. Recover the exact member, language and build target before testing the title, action or highlight.

## Reconcile 16,251 paths

Start with the paths without an earlier response in the [frozen index](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/docs/evidence/ios/navigation/indexes.tsv) on 2026-12-29. At [`9a4c69bcd`](https://github.com/de-novo/dui/tree/9a4c69bcd33d303fee9818c57b6e9e1d4e52cd01) preserve its original counts. Use 4,976 previous responses, another 51 from the [control review](ios-control-inputs.md) and 1,928 further owners, sections and nested pages. Two of the 1,930 selected pages were already in the control review. The set contains 6,955 distinct responses.

| `evidence` | SwiftUI | UIKit | QuartzCore | Total | Evidence limit |
| --- | --- | --- | --- | --- | --- |
| `response` | 776 | 1,124 | 78 | 1,978 | A response for the path itself. Read its own platform entries. |
| `main` | 4,256 | 2,177 | 43 | 6,476 | Only in primary topic lists among the checked section links. The primary language can itself be Objective-C. |
| `override` | 0 | 483 | 24 | 507 | Only in alternate topic lists. Check the language-specific selector. |
| `both` | 2 | 6,529 | 370 | 6,901 | Both lists point to the same path. Retain the language-specific occurrences. |
| `reference` | 61 | 29 | 2 | 92 | The path appears in a reference dictionary only. Follow it to the symbol or its selected implementation. |
| `index` | 265 | 32 | 0 | 297 | Navigation alone. No iOS or API verdict. |
| Total | 5,360 | 10,374 | 517 | 16,251 | Count each exact path once. |

Of the 1,978 responses, 1,447 give an iOS introduction, 162 list iOS without a version, 172 list only other platforms and 197 have no platform list. The 13,884 paths with section evidence and no direct response have 21,438 placements. Including placements on the paths with responses gives 24,459. An owner may refer to a member on a different type. Keep the actual receiver and overload open.

## Pick a concrete screen

Use `review` to choose an investigation. It records a decision about the next check. The same evidence can lead to different screens in different projects. Keep the [23 section probes](ios-visual-index.md) available for every row.

| `review` | Paths | First decision |
| --- | --- | --- |
| `receipt` | 1,978 | Read the actual role, platform and version. A section or protocol can lead to several controls. |
| `screen` | 11,486 | Inspect potential inputs first. Tie each to the project before counting a case. A caller setting state can affect a later layout pass, accessibility or the next event. |
| `legacy` | 770 | The owning placements carry deprecation markers. Confirm a real call, deployment and the replacement before comparing presentation. |
| `other-owner` · `other-host` | 590 · 289 | Check for an iOS extension or a shared target. An ancestor without iOS or a desktop, immersive or tooling section needs independent applicability evidence. |
| `conditional` · `keyboard-code` | 433 · 181 | Follow lifecycle, data transfer, storage or hardware only to a concrete effect. Record the actual command and target for a key. Do not build a catalog of device services. |
| `type-support` · `guide` | 293 · 231 | Resolve a type or macro with the official project toolchain. Trace a sample or article to an executable input before testing the visible result. |

Of the 297 paths found only in navigation, 265 concern other hosts or tools, 15 legacy items, 8 conditional device inputs, 8 guides and 1 type dependency. The `screen` queue has 3,377 SwiftUI, 7,736 UIKit and 373 QuartzCore paths. 70 have a reference without a section entry. Check individual documentation before using defaults, ranges or availability.

## Follow the alternatives to their end

Starting at the 6,955 responses, follow `otherDeclarations` to each new path until there are no new targets. The [1,871 links](../evidence/ios/owners/alternatives.tsv) lead to 585 distinct targets. The navigation index already contained 9, the earlier receipts added 386 and the next 2 passes added 189 and 1. Of these 190 additional targets, 179 list iOS.

For 189 of the 190, `sameForm` identifies a group whose external identifier ends in `::OverloadGroup`. The stem, displayed declaration, title, iOS introduction and deprecation match this member. Preserve both identities. The 12 additional paths showing iOS 27 match [already counted forms](ios-versioned-controls.md). Counting them as additional behaviors would double count the same displayed form.

| Source | Check one difference |
| --- | --- |
| [`IO1225`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29) → [`IX034`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29-3iqmu) → [`IX035`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29-8ofeu) | Use a custom layout in a parent with nonzero origin. The displayed group and the last link use a horizontal guide. The middle link uses a vertical guide. Both forms list 16.0. Vary only the explicit vertical position, then only the horizontal one. Compare parent placement on the affected axis and unchanged relative child positions. Contrast `nil` with an explicit 0, then remeasure with larger text. |
| [`IO4169ov4.1`](https://developer.apple.com/documentation/uikit/uibutton) | Start with an Objective-C button with a configuration and primary action. Replace its configuration, disable it, then restore. Compare the actual receiver, title, image, resolved tint, enabled state and action dispatch against the Swift case. Check that the two entry routes do not create duplicate visible controls. |
| [`IS22`](ios-input-relationships.md) · [Apple](https://developer.apple.com/documentation/updates/swiftui) | The [2023-06 gesture notes](../evidence/ios/owners/updates.tsv) confirm velocity information for magnify and rotate gestures. Exact member declarations, types, units and sampling remain open. Vary speed at constant distance. Compare final transform, cancellation and continuation separately. A matching position cannot verify velocity. |

## Recheck an entry

In [the source table](../evidence/ios/owners/sources.tsv), `IO` identifies a retained response, `platformEntry` gives its own iOS metadata and `nearestOwner` follows the nearest retained slash-delimited ancestor. `ownerEntry` belongs to that page. `listed` means an iOS entry with no introduction, `other` a platform list without iOS, `no-platforms` no list. `-` means the field has no value. `IX` identifies an additional alternative. For a response, append `topic` and `.json` to `https://developer.apple.com/tutorials/data/documentation/` and check SHA-256.

Read `sections` from the source ID, language (`s` Swift or `o` Objective-C), list (`m` primary or `v` replacement under `variantOverrides`), then the 1-based section and item numbers. For a `reference` check the named response’s references directly. These are static leads. [Execution, model conversion and the two renderers](mobile-comparison.md) need separate evidence. No app ran.
