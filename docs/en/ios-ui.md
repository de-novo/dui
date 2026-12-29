English | [简体中文](../zh-CN/ios-ui.md) | [한국어](../ko/ios-ui.md)

# iOS screen analysis

[Inventory](platform-inventory.md) · [Builds and hosts](ios-host.md) · [Model inputs](ios-inputs.md) · [Control gaps](ios-controls.md) · [Apple API review](ios-apple.md) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [Real screen trials](ios-projects.md) · [Demo candidates](ios-demos.md) · [Member evidence](ios-screen-members.md)

For [#2242](https://github.com/de-novo/dui/issues/2242), start with the **visible controller or scene instance**. An indexed screen may never appear. One declaration can appear in multiple windows, under different navigation paths or with different saved values. Keep SwiftUI and UIKit results separate through [both viewers](roadmap.md#visual-priority). All proposed application comparisons remain unverified.

## Which screen did the command find?

Review at [`e459c3639101df18b54a97f4bad30e7fda2a26e2`](https://github.com/de-novo/dui/commit/e459c3639101df18b54a97f4bad30e7fda2a26e2) on 2026-12-29. [Source digests](../evidence/ios/entry/dui.tsv) pin the files below. These are source and test expectations. No Apple build or capture ran here.

| Step | What to inspect | When a screen is missing |
| --- | --- | --- |
| [`dui map PATH`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map.rs#L26-L74) | String `host`, `path` or `surface` bypasses this native selector. Within `appRoot` the JavaScript package match and `pubspec.yaml` precede Swift. | Record the chosen root and adapter before looking for a Swift route in a mixed project. |
| [Xcode](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map/swift.rs#L25-L160) | First sorted `.xcworkspace`, else first sorted `.xcodeproj`, else `Package.swift`. Use `dui.json` → `scheme` or the sole listed scheme. | Missing macOS or Xcode, ambiguous schemes or an absent index can leave limitations and zero declarations. Preserve build errors. |
| [SwiftUI](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L86-L117) | Match indexed symbols and argument labels in Swift sources. [10 rules](../evidence/ios/entry/rules.tsv) cover roots, tabs, destinations, presentations and hosted content. `NavigationSplitView` is a transparent wrapper here. | [Conditional targets](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L180-L355) retain branch text. Traversal can follow project declarations. A quiet stack root can omit a diagnostic. Absence of a warning cannot prove completeness. |
| [UIKit](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L368-L420) | A separate index pass adds project definitions related to `UIViewController`. Both endpoints must exist to emit a resolved edge. `UIHostingController(rootView:)` can identify the hosted screen. | Check the selected scene, storyboard identifier, containment and currently presented controller separately. A source edge cannot settle reachability, dismissal or focus. |

## A small regression check

The [fixture assertions](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/check-swift-map.mts#L53-L132) expect [14 declarations](../evidence/ios/entry/declarations.tsv), [10 resolved and 2 unresolved relations](../evidence/ios/entry/relations.tsv), 2 limitations and 0 captures. `assertionLine` locates the test. `file` and `line` point into [SwiftUIMapFixture](../../fixtures/swiftui-map/Sources/SwiftUIMapFixture). `-` denotes an absent field.

| Case | Candidate | Missing observation |
| --- | --- | --- |
| `IS01` | `HomeView` → `WelcomeView` / `LoginView`, `signedIn` / `!(signedIn)` | Record which branch opened after the action and what was visible after dismissal. |
| `IS02` | `HomeView.swift:23` → `AnyView`, `:51` → `FactoryView.make` | Keep `type-erased-destination` and `opaque-destination` separate. Neither has a resolved target. |
| `IU01` | `LegacyViewController` → `HostedView` | Find the call to `showHosted()` in a real interaction. The example declares the method without proving a call. |

For a real project, the [existing workflow](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/.github/workflows/swift-map.yml#L44-L89) pins `home-assistant/iOS` at `5c5ad97555a58f818bbd557021b8d18d8225950e` with `App-Debug`. It requires at least 200 declarations including `OnboardingWelcomeView` with 0 attempted captures before a separate [simulator test](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L29). Its historical Xcode 26 expectation stays separate from the new SDK review.
