# AppKit template image treatment

**Decision requested.** Preserve the image's template treatment independently of an explicit content tint. A plain bitmap and a template made from the same bitmap currently produce the same model when there is no tint assignment. AppKit draws them differently. A nil assignment after an explicit tint restores the template treatment, while the model's `contentTintColor=none` exposes the bitmap.

The public macOS 26.5 SDK describes `NSImage.isTemplate` as metadata for drawing derived images in context (AppKit/NSImage.h). In NSImageView.h, `contentTintColor` applies only to template images and nil keeps the standard effects. NSCell.h defines `backgroundStyle` as the surface context for cell drawing. The [host](host.swift) uses those APIs on macOS 26.5 (25F71), Xcode 26.6 (17F113) on an M5 Pro. The views are offscreen. The bitmap is drawn from rectangles with opaque and half-alpha regions, at its destination density.

## What changes

[Recorded calls](facts.jsonl) · [SDK comparisons](controls.tsv) · [Model tint declarations](styles.jsonl) · [SDK and GPUI pairs](pairs.tsv) · [Video frame identities](frames.tsv)

The 320 SDK controls cover two image modes, two appearances, both viewports and both backing scales. Of 32 SDK/GPUI comparisons, all eight ordinary defaults and eight explicit template tints matched byte for byte. All eight untouched templates and eight resets differed across 2,112 pixels at 1× and 8,448 at 2×. Removing the reset restored the earlier explicit tint in all eight GPUI redraws.

Each transparent sheet has the following grid, read from the top left. The columns describe independent child views with the same source pixels. Parent and child use different explicit inks.

| First | Second | Third | Fourth |
| --- | --- | --- | --- |
| Untouched | Child tint | Child tint then nil | Nil alone |
| Parent tint only | Parent and child tints | Both, then child nil | Copy parent's tint into child |
| Parent disabled | Child disabled | Disabled child with tint | Disabled child with tint then nil |
| Emphasized | Emphasized with tint | Emphasized with tint then nil | Explicit same appearance |
| Opposite child appearance | Secondary label color | Disabled control text color | Alternate selected control text color |

- The effective appearance follows the parent unless overridden. The inherited and direct appearance pictures agree. Switching the child to the opposite appearance reproduces the opposite sheet's untouched case.
- A parent's content tint and disabled state do not propagate. An explicit copy of the parent's tint affects a template. Resetting the child to nil never selects the parent's tint. No `inherit` or `currentcolor` conversion follows from a copied color.
- The ordinary image ignores tint, including resets. A disabled ordinary image changes independently. The normal template follows the child tint. Nil and omitted tint agree in each matching context. Disabling a template changes its treatment and preserves a visible response to tint. In the emphasized case even an explicit tint leaves the emphasized picture unchanged.
- The last three SDK color arguments are controls. They approximate the untreated, disabled and emphasized template pictures within one channel level in these captures. They do not establish an API contract for a substitute color. The test compares complete transparent rasters, including alpha.

## Model boundary

The [native registry](../../../rules/input/native.v1.json) uses `AppKit.NSImage.template` to check the context of tint and emits no declaration for the flag itself. The [model](../../../docs/en/source-model.md) has a single tint color and a blending mode. [GPUI](../../../adapters/render-gpui/src/shared/image_content.rs) has no tint to apply when the color is absent or none. A fallback applied there to all untinted images would damage ordinary pictures. Replacing nil with a measured color would lose the reset and fail to express the other states.

[draw.mts](draw.mts) uses the real native converter and the unchanged draw-models binary. It compares complete component trees and document style for the two untouched inputs, allowing the source file digests to differ. For each reset it removes only the child's none declaration, preserves the earlier tint, and verifies that the resulting model equals the explicit-tint control. Context sheets are SDK observations. Only the ordinary default and template default, explicit tint and reset cases are submitted to GPUI.

A converter could flatten a single resolved appearance into a replacement tint, but that would discard the independent none declaration. It would also lose the distinction between a later reset and restoring the previous explicit assignment. A second color on the same property cannot survive an explicit none override.

The missing fact is the treatment of the image's alpha mask when tint is absent or cleared. A possible model addition is a non-inherited template image treatment, with a normal image as the default. The adapter or look would supply the effective treatment for the current appearance and state, retaining an independent explicit tint and its reset. Emphasized treatment needs to be able to suppress the tint. This requires a model decision before changing conversion or drawing. No platform verdict, renderer or shared rule changes here.

## Replay

With Node 26 the committed comparisons can be checked without a Mac SDK. For a live replay use the same [build steps](../apple-symbol-modes/README.md#replay) for native-map and draw-models. Run from the repository root under the machine's build guard.

```sh
bash .github/pr-evidence/appkit-template-tint/replay.sh --check-records
bash .github/pr-evidence/appkit-template-tint/replay.sh
```

The second command compiles the SDK host, converts and draws the cases again, compares the saved rows and checks the clips with FFmpeg and ffprobe. A prebuilt draw-models path may be supplied as the first argument.

Each 8-second clip alternates SDK and GPUI every half second for the ordinary default, template default, explicit tint and reset, first in Aqua then in Dark Aqua. The full-size PNGs retain their original dimensions.

| Viewport | Clips | Example sheets | Reset pair at 2× |
| --- | --- | --- | --- |
| 390×844 | [1×](390-1x.mp4) · [2×](390-2x.mp4) | [Ordinary](captures/390-2-light-ordinary.png) · [Template](captures/390-2-light-template.png) | [SDK](captures/390-2-light-template-reset-sdk.png) · [GPUI](captures/390-2-light-template-reset-gpui.png) |
| 1440×920 | [1×](1440-1x.mp4) · [2×](1440-2x.mp4) | [Ordinary](captures/1440-2-dark-ordinary.png) · [Template](captures/1440-2-dark-template.png) | [SDK](captures/1440-2-dark-template-reset-sdk.png) · [GPUI](captures/1440-2-dark-template-reset-gpui.png) |
