# Registry adapter verification

## Decision manifest

Use the declarations and negative twins pinned at 4fe4fdc. Before interpreting pixels, require the fixed grid track list, two-column span, image fit and the winning important color and padding to be recoverable with their source positions. Keep the adaptive grid declaration intact. The overlay root has a physical left margin; its absolute child uses an offset relative to that root. Compare the stage and child rectangles independently. A child-only correction is a failure.

Use the original 390×844 and 1440×920 web viewports. Keep the product card and archived model constant. The candidate gets authored CSS and declared image bytes in addition to that model. Compare both candidates against the same Chrome reference and capture the reference again. Preserve the existing crop gates, visible-content checks and negative twins. Report whole-frame changes separately. A geometry or crop improvement must exceed reference repeat variation; a previously passing control that regresses prevents adoption. If the old fixture cannot distinguish an operation, retain the extraction result and leave its visual conclusion open.

Native pilot: repeat the same two-color nested overlay in SwiftUI/Compose and replay its neutral offsets in UIKit/Android View. Compare native reference and candidate at recorded logical viewport and density, repeat the reference, and move the child to the parent origin as a negative control. Results apply to this fixture and runtime only. No whole-app thresholds are part of this study.

## Decisions

- **Web.** Accept the restored grid tracks and span, important paint and padding, and the overlay stage's physical margin for the measured class-based fixtures. All three matched the paired Chrome frames at the chosen channel threshold at both widths. The twelve untouched controls matched their own baselines. [Paired comparison](web-measure/README.md)
- **Archived PNG.** The stock card had 1,536 mismatching pixels; replay under its restrictive policy had 1,669. With the explicit local image capability, the image decoded at 32×24, occupied the authored 48×32 box, computed to cover and matched Chrome with zero thresholded mismatches at both widths. Repeats also matched. Accept declared PNG replay for this fixture. The negative twin tests asset presence. The two vertical color bands do not discriminate every crop or stretch policy; general fit semantics need an asymmetric image and a competing fit mode. The research policy permits data-image sources on the selected document; asset selection happens in the wrapper. [Image recheck](image-recheck/results.json)
- **iOS.** Accept parent-relative offsets for the measured rectangles including the negative-origin child. SwiftUI and UIKit pixels agreed. [Simulator measurements](ios/README.md)
- **Android.** Accept placement for these rectangles. The default View parent clips 672 pixels that Compose paints outside it. Leave unclipped replay open until the model carries clipping scope and a repeat test passes. The reference was Robolectric native Canvas. [Measurement environment and captures](android/README.md)
