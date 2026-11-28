# Hosted macOS windows for five weak rows

SwiftUI `NSHostingView` in an attached `NSWindow`, and the AppKit controls the registry lowers those operations to. Capture is `NSView.cacheDisplay(in:to:)` of the owned content view, a blank-region composite of subviews that missed the parent cache, then premultiplied alpha flattened onto white. No screen capture. The scored crop is the owned content only.

`ImageRenderer` and the offscreen traversal in `experiments/style-wrapper-round2/macos/` are unchanged.

## Host

Apple M1 Pro, arm64. macOS 26.5.2 (25F84). Xcode 26.6 (17F113). Swift 6.3.3 (swiftlang-6.3.3.1.3). SDK MacOSX 26.5. Locale `ko_KR`. Preferred language `ko-KR`. Appearance `NSAppearanceNameDarkAqua`, left as the user had it. `NSScreen.main` is `{{0, 0}, {1728, 1117}}` at `backingScaleFactor` 2.

Logical viewports are 390×844 and 1440×920. Pixel sizes are 780×1688 and 2880×1840. Bitmap row 0 is the visual top (a navy bar at y=0 matched the top of the buffer). The process activation policy was `.accessory`. Probe windows were visible and were not key. `screenCapture` is false.

Every `ProbeWindow` was ordered out and closed. After that, `NSApp.windows` still held one invisible `TUINSWindow` (text input UI spawned by the field editor). `close()` leaves it in the array. It is not visible and it is not in any PNG. `windowsLeft` is 1. See `windowsLeftDetail` in [evidence/results.json](evidence/results.json).

A mismatch is a max RGB channel absolute difference above 20. Nonblank is any channel below 250 after the white flatten. Pass `b` is the repeat of pass `a`. The same decision, the same `deltaOver20`, and the same behavior numbers were measured at 390 and at 1440.

## Columns

| Column | sha256 |
| --- | --- |
| `macos-swiftui` | `5b25642745d2639dfd33b8d3a9edd6c5fe11b920efc69fbb08a4d1c90d909b25` |
| `appkit` | `67065f066288023955815978fbd82f26ff22785797701123d3f53c99f0918d9f` |

Plan sha256 `d46696795749e8fffcd2798a172f2672c51034292efd05f30f6d6bae5c6e6f20`. Results sha256 `8d8c18f95f6e51e10801e70e49bd61d65e29ac8a273458b7823fd4bdb1e05471`. Both are in [evidence/hashes.txt](evidence/hashes.txt).

## Inputs

SwiftUI reads `sourceDeclaration.values`. AppKit reads `registry.lower(...).fields`. Frames, bands, colors, fonts, and the inserted row stay in `fixed`. An independence case keeps the source value `Ada` and, after lowering, sets `plan.fields.value` to `Zed`.

| Width | Reference value | Reference sha256 | Matches positive | Candidate value | Candidate sha256 |
| --- | --- | --- | --- | --- | --- |
| 390 | `Ada!` | `428caa7a93e3bf0dcef7983b68922ed44cf19c46d33ae2c91f582fc08b5b5edf` | yes | `Zed!` | `9fd8a184247432e1ce97ea1681c75b6846d440b2eb4aa3655294f476d2a59002` |
| 1440 | `Ada!` | `279f39a579b746a7ffa79dc5b0db5883f3b1de085a6c414ac90e774d1ea7a3ee` | yes | `Zed!` | `1f7d92d665efc3ccee37d26e2ffbdd735ed37c539ffe0f9b69aa02ef7b39e3f0` |

Explicit sRGB fills are shifted the same way on both engines by the window bitmap (Color LCD written out as Display P3). Rust `#c4492c` is sampled as `(182, 81, 54)`. Navy `#1f4e79` is `(44, 77, 118)`. Green `#2f6f4e` is `(64, 110, 81)`. Each channel is within 20 of the authored sRGB value. Comparisons below use these sampled values.

## Rows

Behavior checks passed on every row. Every repeat `deltaOver20` is 0. Every PNG anchor matched `png-row-0`.

### `scroll.axis` — measured-match

Positive offset is y=36. The run starts at y=0 and moves. Negative offset is y=0. That run starts at y=36 and moves. Clip height is 36. Document height is 120. SwiftUI mechanism is `swiftui-scrollPosition` (the hosted `NSClipView` moved with the binding; the AppKit `scroll(to:)` fallback was not used). AppKit mechanism is `NSScrollView contentView.scroll(to:)`.

Viewport sample at the offset is `(182, 81, 54)` on both engines. The zero-offset sample is `(44, 77, 118)` on both. Four points below the frame is white on both. Crop `deltaOver20` is 0 (11520 nonblank pixels, max delta 0). Negative `deltaOver20` is 11520 on each engine.

Loss, quoted from the registry: SwiftUI “ScrollView axes and bounce are container behavior. Safe-area insets are not CSS overflow.” AppKit “NSScrollView has one document view. Scroller insets and elasticity are not CSS overflow.”

![scroll.axis at 390](evidence/plate-scroll.axis-390.png)

![scroll.axis at 1440](evidence/plate-scroll.axis-1440.png)

### `control.edit` — measured-behavior

Enabled: the field editor inserts `!` onto `Ada`. Both engines report value `Ada!`, focused true, `windowKey` false. Disabled: the value stays `Ada`, focused false, and the editor does not accept the character. Failed checks are empty. Crop `deltaOver20` is 2465, max delta 225 (SwiftUI nonblank 14760, AppKit 14352). The negative separates by 543 pixels on SwiftUI and 764 on AppKit.

The pixel gap is the field chrome. SwiftUI is a rounded dark field. AppKit is a square dark field. The glyphs `Ada!` and `Ada` are in both bitmaps. Focus is the field editor (`currentEditor() != nil` while enabled). The window was not key, so this run does not show a focus ring.

Loss: SwiftUI “TextField chrome, focus, and keyboard follow the environment. There is no user-agent appearance stylesheet.” AppKit “The field editor, bezel, and focus ring are control-size chrome. There is no user-agent stylesheet.”

![control.edit at 390](evidence/plate-control.edit-390.png)

![control.edit at 1440](evidence/plate-control.edit-1440.png)

### `control.action` — measured-match

Enabled: one in-process click. SwiftUI sends `mouseDown`/`mouseUp` through `window.sendEvent` to the `KeyViewProxy` nearest the button frame. The counter becomes 1. AppKit calls `NSButton.performClick` on a target whose selector increments the counter. The counter becomes 1. Disabled: the same click leaves the counter at 0 on both. The action field `submit` is recorded. It is not an AppKit selector.

The visible pixel is the counter swatch. Fired samples as `(182, 81, 54)`. Idle samples as the paper fill. Crop `deltaOver20` is 0 (4032 nonblank pixels, the swatch). Negative `deltaOver20` is 4032 on each engine. Opaque nonblank pixels inside the button frame are 0 on SwiftUI and 0 on AppKit. `cacheDisplay` and the layer render of `KeyViewProxy` are transparent there, and the AppKit bezel composites to the white window. The match is the swatch. The label “Go” is not in the bitmap.

Loss: SwiftUI “Button label, role, and button style are separate from the action closure. A disabled button still occupies its proposed size.” AppKit “Bezel style, image position, and content insets change the hit bounds. The action is a target and selector.”

![control.action at 390](evidence/plate-control.action-390.png)

![control.action at 1440](evidence/plate-control.action-1440.png)

### `list.items` — measured-behavior

Positive keys before the insert are `k1`, `k2`. The fixed insert `{key: k0, title: Zero, color: green}` goes in at index 0. After the insert both engines report `k0, k1, k2` with samples green `(64, 110, 81)`, navy `(44, 77, 118)`, rust `(182, 81, 54)`. The reversed-keys case reports `k0, k2, k1` with rust and navy swapped. AppKit `reused` is 0: three distinct row views, one reuse identifier, and this insert did not recycle a view. SwiftUI identity is the `ForEach` id.

Crop `deltaOver20` is 24440, max delta 211. The negative separates by 25168 pixels on SwiftUI and 22528 on AppKit. Row interiors follow the key order. The red plate is the inset: SwiftUI row rects sit at y=0, 22, 44. AppKit row rects sit at y=10, 32, 54. Separators and insets are the registry loss, and they are the pixel delta.

Loss: SwiftUI “List identity comes from ForEach identifiers. macOS selection, separators, and row insets are not HTML markers.” AppKit “Rows are reused through a data source. Row height and identifiers are not HTML list markers.”

![list.items at 390](evidence/plate-list.items-390.png)

![list.items at 1440](evidence/plate-list.items-1440.png)

### `navigation.destination` — measured-behavior

The registered read is `NavigationSplitView`, lowered to split items. The session starts on the requested destination, selects the other, then returns. `outlineDroveBinding` is true on both engines. Positive selection ends on `detail` with a navy count of 16000 and a green count of 0. Negative selection ends on `other` with green 16000 and navy 0. The midway value is the other destination, so the binding moved.

SwiftUI `argumentsApplied` is true. The bound argument id is `"7"`. The argument mark count is 1024 on both destinations, because the argument id stays `"7"` while the destination changes. AppKit `argumentsApplied` is false, the argument string is empty, and the mark count is 0. History on both is `api: absent`, `stackDepth: null`, `canPop: false`. No pop was sent.

Crop `deltaOver20` is 59052, max delta 255. The negative separates by 45613 pixels on SwiftUI and 42088 on AppKit. The shared detail color matches. The delta is the SwiftUI sidebar chrome and the argument mark.

Loss: SwiftUI “A selection binding chooses the detail column. It does not store a URL path or route arguments.” AppKit “Split items show view controllers side by side. There is no bound path and no route-argument object.”

![navigation.destination at 390](evidence/plate-navigation.destination-390.png)

![navigation.destination at 1440](evidence/plate-navigation.destination-1440.png)

## Capture record

| Meaning | Crop, logical points | Crop, pixels at scale 2 | Decision |
| --- | --- | --- | --- |
| `scroll.axis` | 130×80 | 260×160 | measured-match |
| `control.edit` | 220×80 | 440×160 | measured-behavior |
| `control.action` | 200×80 | 400×160 | measured-match |
| `list.items` | 200×150 | 400×300 | measured-behavior |
| `navigation.destination` | 340×200 | 680×400 | measured-behavior |

Plates are SwiftUI, AppKit, and delta. Delta is red where the channel gap is above 20, blue where it is above 0, and white where it is 0. Raw frames are `evidence/swiftui-<meaning>-<id>-<width>-<pass>.png` and `evidence/appkit-...`.
