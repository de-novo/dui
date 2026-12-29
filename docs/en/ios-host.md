English | [简体中文](../zh-CN/ios-host.md) | [한국어](../ko/ios-host.md)

# iOS builds and observation limits

[Screen discovery](ios-ui.md) · [Apple references](../evidence/ios/entry/apple.tsv) · [Project references](../evidence/ios/entry/dui.tsv)

**Keep the default result static.** Record where a candidate came from. For a concrete instance require a fresh build identity, window, environment, inputs, action sequence and frame. Neither an app package nor a detached drawing proves what a person could tap.

## Recover the right revision

On 2026-12-29 the [published Xcode 27.3 build 27C47](https://developer.apple.com/news/releases/release-20261214h) lists [Swift 6.4 and iOS SDK 27.3](https://developer.apple.com/documentation/xcode-release-notes/xcode-27_3-release-notes). The repository [pins](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/reference/pins.json) 8 iOS SDK 26.5 public graphs for `arm64-apple-ios26.5-simulator` without synthesized members. [Discovery dependencies](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Package.swift) include `swift-syntax` 603.0.2 and `indexstore-db` from Swift 6.3.3. Recheck those tools and symbol identities against the project compiler. The 26.5 graphs were unavailable here. Do not carry counts or availability into 27.3.

The 33 Apple inputs record SHA-256 of the 2026-12-29 responses. `iOSIntro` and `iOSDeprecated` copy available DocC metadata. `-` means the response has no such field. A documentation change can alter a digest independently of an SDK change.

| Input | Retain | Failure test |
| --- | --- | --- |
| [`xcodebuild`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map/swift.rs#L25-L160) | Scheme, configuration, destination, SDK, compiler, flags, dependency locks, source revision and [build settings](https://developer.apple.com/documentation/xcode/build-settings-reference). The mapper requests `generic/platform=iOS Simulator` with signing off and indexing on. Building does not boot a simulator. | Build failure can leave a partial index. The derived directory key uses the app path. Change scheme or delete a route and compare a clean index before accepting a saved edit. |
| [`.app`](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/BundleTypes/BundleTypes.html) | Match bundle identifier, executable slice and UUID, processed `Info.plist`, embedded frameworks, [asset catalogs](https://developer.apple.com/documentation/xcode/managing-assets-with-asset-catalogs), localizations, compiled storyboards and nibs. Retain archive and matching `dSYM` identity where available. | Device, simulator and Catalyst products can select different resources and branches. An exported `.ipa` may lack the project index. Keep unknown source edges open. |
| [SwiftUI](https://developer.apple.com/documentation/swiftui/windowgroup) | Start with `App.body` and the selected scene, window, document or restored path. Trace instance identity, dependencies, binding values, active tab, presentations and the content after updates. | Open a second window with a different selection. Verify that an action changes only the intended instance unless state is shared. |
| [UIKit](https://developer.apple.com/documentation/uikit/specifying-the-scenes-your-app-supports) | Check actual session configuration, connected window, [storyboard start](https://developer.apple.com/documentation/uikit/uistoryboard/instantiateinitialviewcontroller%28%29) or programmatic [root](https://developer.apple.com/documentation/uikit/uiwindow/rootviewcontroller), visible child, overlay and key window. Include legacy window setup where applicable. | Restore a presented controller over a tab. Check that the covered tab does not acquire focus or receive the tap. |

## What can be observed without a simulator?

| Path | Evidence boundary |
| --- | --- |
| [`sourcePreviews`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/source-preview/swift/SwiftUI.swift) | A selected component can execute against substitute primitives. Its switches describe that preview. The original app window, SDK controls and lifecycle still need observation. |
| [`ImageRenderer`](https://developer.apple.com/documentation/swiftui/imagerenderer) | For a compatible SwiftUI target, pin the proposal, scale, environment and fonts. The output can show a subset of SwiftUI drawing. Layer-composited controls, media or embedded views can yield placeholders. Compare a [hosted view](https://developer.apple.com/documentation/swiftui/uihostingcontroller) separately. |
| [Mac Catalyst](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/main.swift#L1-L25) | The iPad idiom reference draws selected cases offscreen in light, dark, active and inactive conditions. [Capture](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/Capture.swift#L38-L86) uses an unattached window. Inspect public geometry after layout, actual traits and resolved styles on a compatible target. A window without a scene cannot establish phone focus, keyboard or status bar behavior. |
| `targetEnvironment(simulator)` | The [other build](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/main.swift#L1-L25) still uses a simulator runtime even without booting a device. Keep its phone trait overrides, scale and layer drawing separate from Catalyst. The [switch tint comparison](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/.github/pr-evidence/uikit-switch-tint/README.md) concerns one specific look. |
| [`dui map attach`](supported-frameworks.md) | A recorded image stays unverified. [XCUI normalization](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui-core/src/ios.rs#L69-L226) consumes supplied accessibility data. Pair [snapshots](https://developer.apple.com/documentation/xcuiautomation/xcuielementsnapshot) with screenshots and the actual action trace. Neither contains the full layout or state graph. |
| [`render-ios`](render-ios.md) | Optional simulator verification starts with the model. Counting `rules/render/ios.json` gives 24 supported and 1,590 unsupported cells among 1,614. This count measures a different direction from reading an app. |

## Conditions before replacing the preview

Apply [#1495](https://github.com/de-novo/dui/issues/1495) to the full process tree. Replay twice with fixed time and seed, then vary one input. Prove that all network access is blocked. Exercise memory exhaustion, time limit, cancellation, a late frame from the previous edit and a failed rebuild. Preserve the labelled fallback with a reason. Each condition and the association between a live view and its source remain unverified.

The [Flutter tester](flutter-host.md) pumps a selected test entry. [React Native](react-native-host.md) has internal test infrastructure. Neither establishes an equivalent Apple host. Check local tool use and redistribution rights separately before packaging any SDK component.
