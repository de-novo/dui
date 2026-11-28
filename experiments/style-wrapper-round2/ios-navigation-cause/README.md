# navigation.destination white band

The neutral-matrix `nav-pushed` row is the baseline. SwiftUI is still the reference and UIKit still replays `push-controller`. Both arms keep the frozen destination and argument except the two destination controls. Bar visibility, safe-area underlap, and install are probe conditions. They are not plan fields. The registry, the product, and `experiments/style-wrapper-round2/ios` were not changed.

Frozen input SHA-256 is `01a52f656f4377a1023e65edfa51ac8708a946275ebccdee5934d58a2bbed1f4`. `results.json` SHA-256 is `c087dd212ed247cf04316cf3cf83c2fe8b6d342d9ac9b08b78385207e01eb0bf`.

Held fixed from `nav-pushed`: authored and plan argument `oak`, root `#e7e1d6`, detail `#123a73`, canvas `#ffffff`, source `NavigationLink`, plan operation `push-controller`. `UIHostingController.safeAreaRegions` stays empty. Mismatch is a max channel gap above 20. Nonblank is any channel below 250. Settle times stay 0.2s, 0.35s, and 0.08s. Font size 17, text padding 12, marker 4×4. Viewports are 390×844 and 1440×920 at scale 1.

## Reproduce

From the repo root, with Xcode’s iOS 26.5 simulator installed:

```sh
python3 scripts/ios_simulator.py ios-navigation-cause -- experiments/style-wrapper-round2/ios-navigation-cause/capture.sh
swiftc -O experiments/style-wrapper-round2/ios-navigation-cause/score.swift -o /tmp/ios-navigation-cause-score
/tmp/ios-navigation-cause-score experiments/style-wrapper-round2/ios-navigation-cause/evidence experiments/style-wrapper-round2/ios-navigation-cause/evidence
```

`capture.sh` regenerates the plan and stops if it differs from `frozen-input.json`. Scoring is AppKit on the Mac. The simulator wrapper creates one iPhone and deletes it when the command exits.

## Host

Captured on an M1 Pro, arm64, macOS 26.5.2 (25F84), Xcode 26.6 (17F113). The device type was iPhone 17, runtime `com.apple.CoreSimulator.SimRuntime.iOS-26-5`. The created simulator was `dui-ios-navigation-cause-cb83ef44` (`31516C0D-FA06-4DBB-AAAF-EEEEF14C6988`). `simctl list` after the run had no simulator with that label. The window style was light. At 390 the horizontal size class was compact. At 1440 it was regular. Both were vertical regular.

26 rows, 0 failed checks. Every SwiftUI and UIKit scope was `navigation-top`. SwiftUI’s controller class was `SwiftUI.UIKitNavigationController`. UIKit’s was `UINavigationController`. Pass a against pass b was 0 above 20 on both arms, every row. `geometryStable` was true on every row.

## Oracle

The band is the union of the rows outside each top view-controller frame and each visible navigation-bar frame. Edges round outward to whole pixels. A hidden bar adds no rect. The white runs are counted separately and do not define the band. A factor accounts for the band only when the band-only count above 20 is within the SwiftUI repeat, and the arm that was not supposed to move keeps the matrix geometry.

That oracle does not include a safe-area inset that lies inside a top view whose frame already covers the viewport. On the matrix the top view is `(0, 0)` at the full viewport on both arms, so the status-bar rows and the bottom inset are outside the band unless a bar frame happens to cover them.

## Matrix replication

`matrix` matches the finished `nav-pushed` counts.

| Width | SwiftUI nonblank | UIKit nonblank | Blank SwiftUI | Whole delta > 20 | Region 360×300 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 390 | 282,360 | 329,131 | 46,800 | 46,951 | 41,911 |
| 1440 | 1,108,800 | 1,324,771 | 216,000 | 216,151 | 41,911 |

UIKit blank is 29 at both widths. Both repeats are 0.

The SwiftUI blank is exactly the measured white runs. Top run 116 at both widths. Bottom run 4 at 390 and 34 at 1440. `116×390 + 4×390 = 46,800`. `116×1440 + 34×1440 = 216,000`.

Resolved frames on the pushed detail, both widths:

| Arm | Top view | Top safe area | Window safe area | Bar |
| --- | --- | --- | --- | --- |
| SwiftUI | `(0, 0)` full viewport | top 116, bottom 4 or 34 | top 62, bottom 4 or 34 | visible, translucent, background `none`, `(0, 62)` 54 pt, full width |
| UIKit, unhosted | `(0, 0)` full viewport | 0 | no window | visible, translucent, background `none`, `(0, 10)` 44 pt, full width |

The SwiftUI bar rect is entirely blank: 21,060 pixels at 390 and 77,760 at 1440. Those are `54×width`. The host safe top is 62 and the bar height is 54, and `62+54 = 116`, the top view’s safe top and the white run. The bottom white run equals the bottom safe area. Compact 390 reports bottom 4. Regular 1440 reports bottom 34.

The two bar rects do not overlap. UIKit’s unhosted bar covers rows 10 through 53. SwiftUI’s bar covers rows 62 through 115. The band area is `44×width + 54×width`: 38,220 and 141,120. Band delta above 20 is 38,179 and 141,079.

The rows the bars miss are 0 through 9 and 54 through 61, plus the bottom run. `18×width + bottom×width + 192 = 8,772` at 390 and `75,072` at 1440. That is the remaining count. The 192 is the same at both widths.

## Counts

Blank is the white-pixel count. Whole, band, and remaining are delta above 20. The white runs are full rows.

| Arm | What moved | 390 blank S/U | 390 whole, band, remaining | 1440 blank S/U | 1440 whole, band, remaining | White run top S/U |
| --- | --- | ---: | --- | ---: | --- | --- |
| matrix | nothing | 46,800 / 29 | 46,951, 38,179, 8,772 | 216,000 / 29 | 216,151, 141,079, 75,072 | 116 / 0 |
| bar-hide-source | SwiftUI bar hidden | 25,740 / 29 | 25,891, 17,119, 8,772 | 138,240 / 29 | 138,391, 63,319, 75,072 | 62 / 0 |
| bar-hide-plan | UIKit bar hidden | 46,800 / 29 | 46,951, 21,060, 25,891 | 216,000 / 29 | 216,151, 77,760, 138,391 | 116 / 0 |
| bar-show-source | SwiftUI bar explicit | same as matrix | same as matrix | same as matrix | same as matrix | 116 / 0 |
| bar-show-plan | UIKit bar explicit | same as matrix | same as matrix | same as matrix | same as matrix | 116 / 0 |
| underlap-source | SwiftUI background ignores safe area | 17 / 29 | 436, 244, 192 | 17 / 29 | 436, 244, 192 | 0 / 0 |
| underlap-plan | UIKit hosted, transparent, edges all | 46,800 / 53 | 46,891, 21,000, 25,891 | 216,000 / 53 | 216,091, 77,700, 138,391 | 116 / 0 |
| respect-source | SwiftUI opaque white bar background | same as matrix | same as matrix | same as matrix | same as matrix | 116 / 0 |
| respect-plan | UIKit hosted, opaque white, edges none | 46,800 / 45,269 | 1,799, 0, 1,799 | 216,000 / 167,069 | 49,199, 0, 49,199 | 116 / 116 |
| hosted-plan | UIKit hosted, system bar and edges | 46,800 / 53 | 46,891, 21,000, 25,891 | 216,000 / 53 | 216,091, 77,700, 138,391 | 116 / 0 |
| source-only-root | authored destination root | 25,740 / 29 | 329,119, 17,119, 312,000 | 138,240 / 29 | 1,324,759, 63,319, 1,261,440 | 62 / 0 |
| plan-only-root | plan destination root | 46,800 / 0 | 329,154, 38,220, 290,934 | 216,000 / 0 | 1,324,794, 141,120, 1,183,674 | 116 / 0 |
| initial-path | initial stack, no push | same as matrix | same as matrix | same as matrix | same as matrix | 116 / 0 |

Bottom white runs stay 4 and 34 for every SwiftUI arm except `underlap-source`, where both bottom runs are 0. UIKit’s bottom run is 0 on every arm.

## What the factors did

Hiding the SwiftUI bar sets `isHidden` and moves the bar to `y = -54`. The top view’s safe top falls from 116 to 62. Blank falls by exactly `54×width` (21,060 and 77,760). The 62-point status inset and the bottom inset stay. The UIKit arm is unchanged. This removes the bar slice of the white field and leaves the rest. Band-only stays above the repeat, so the rule does not credit the factor with the whole band.

Hiding or explicitly showing the unhosted UIKit bar does not change a pixel. The hidden bar moves to `y = -44`. Explicit visible matches the matrix frame `(0, 10)` height 44. The UIKit fill is not that bar.

Explicit SwiftUI `.toolbar(.visible)` matches the matrix on every count and frame. The default pushed bar is already visible.

`underlap-source` keeps the same bar `(0, 62)` height 54, the same safe top 116, and the same full-size top view. The destination color is a background that ignores the safe area. Both white runs fall to 0. Blank falls to 17 at both widths. Whole delta falls to 436 at both widths: 244 inside the chrome rects and 192 outside. The 17 blank pixels sit inside the SwiftUI bar rect. The bar’s resolved background is still `none` and it stays translucent, so the destination color is what paints that rect. The strict rule does not pass, because 244 is above the repeat of 0. The white field itself is gone, and what remains does not grow with width.

`respect-source` asks for an opaque white toolbar background. The resolved bar background stays `none`, the frames stay on the matrix, and every count stays on the matrix. This inverse did not change the capture.

`hosted-plan` puts the same `UINavigationController` in a window and changes nothing else. The UIKit bar and safe area then match SwiftUI: bar `(0, 62)` height 54, safe top 116, bottom 4 or 34, top view still `(0, 0)` full size, translucent, background `none`, edges `all`. The white run stays 0. Blank rises only from 29 to 53. Whole delta falls by 60. Hosting resolves the chrome and does not stop the destination color.

`underlap-plan` is that hosted controller plus a transparent bar appearance and `edgesForExtendedLayout = .all` with extended opaque bars. Its counts match `hosted-plan`. The extra flags do not move pixels once the controller is hosted. The system hosted default already extends under a translucent bar.

`respect-plan` is the hosted inverse: opaque white bar background `#ffffff` at alpha 1, not translucent, edges `none`. The UIKit top view moves to `(0, 116)` and its height is the viewport minus 116 (728 and 804). The bar stays `(0, 62)` height 54. The UIKit top white run becomes 116. Blank is `116×width + 29` (45,269 and 167,069). Band-only delta is 0 at both widths. SwiftUI’s frames stay on the matrix. The rule credits this factor with the band.

The 1,799 and 49,199 that remain are outside that band. They are the SwiftUI bottom run plus 239 pixels: `4×390 + 239 = 1,799` and `34×1440 + 239 = 49,199`. UIKit’s bottom run stays 0 because `backgroundColor` fills the view bounds through the bottom inset. The 239 does not grow with width.

`source-only-root` leaves the plan on detail. UIKit stays on the matrix fill, including the 29 blank pixels and the push readings `root`, `detail`. SwiftUI does not push. Its readings are `root`. Nonblank is 303,420 at 390, the neutral-matrix root count. The bar is hidden at `y = -54` and the safe top is 62, so the blank is the root’s `62+bottom` runs (25,740 and 138,240). The whole-frame deltas, 329,119 and 1,324,759, are the paper-versus-navy content. The authored destination changes whether the SwiftUI bar is visible. It does not create the UIKit fill, and the band-only count does not fall to the repeat.

`plan-only-root` leaves SwiftUI on the pushed detail, blank 46,800 and 216,000, bar and safe area unchanged. UIKit does not push. Readings are `root`. Blank is 0 because paper fills the frame, including the unhosted bar rect. The plan destination selects the fill color. It does not open a white band on UIKit, and the SwiftUI band stays.

## Install

The push arms start from an empty path and from a root `UINavigationController`, then push after the window or the view is up. `pushed` is true. Readings are `root`, then `detail`. That is an actual push, not an initial path.

`initial-path` builds `NavigationStack` with path `["oak"]` and calls `setViewControllers([root, detail], animated: false)` before the window is shown. `pushed` is false. Readings are `detail`, `detail`. The plan fields are still destination `detail` and argument `oak`. The operation name stays `push-controller`; the probe install is the part that skips the push.

Those frames, white runs, bar bounds, safe areas, and delta counts match `matrix` at both widths. The white field is not a leftover of the push.

## Rule

`respect-plan` is the only arm whose band-only count is within the SwiftUI repeat, with the other arm still on the matrix geometry. The band it removes is the top white field: status inset 62 plus bar 54.

`underlap-source` removes that field and the bottom inset from the picture, and it misses the rule by 244 chrome pixels that do not scale with width. Hiding the SwiftUI bar removes only the 54-point slice. Hosting UIKit, and extending under a transparent bar, copy SwiftUI’s chrome frames and leave the navy fill. Changing one destination moves the content color and, on the SwiftUI root, hides the bar. It does not make the two fills agree.

## Alternatives the counts do not close

The 192, 239, 244, and 436 pixel leftovers are the same at both widths. They are consistent with title and back-button glyphs. This capture does not separate those glyphs further. The neutral matrix already treats SwiftUI `Text` and `UILabel` as different rasters.

`respect-source` shows that asking SwiftUI for a white toolbar background does not change `standardAppearance.backgroundColor` or the pixels. The matching white field on `respect-plan` comes from the UIKit appearance that resolved to `#ffffff`, which `layer.render` did paint. The default bars resolve to background `none`. On SwiftUI that rect is white until a destination background is painted behind it. On hosted UIKit the same `none` background lets the destination color show through.

The bottom inset is part of the white field and is outside the pre-registered band. It is 4 points in the compact 390 window and 34 points in the regular 1440 window. The top 116 does not change with that size class. `respect-plan` leaves this bottom strip in the remaining count.

The unhosted UIKit bar at `(0, 10)` height 44 is a different frame from the window-hosted bar. Pixel equality of `bar-hide-plan` with the matrix says that unhosted bar was not the source of the navy fill.

## Plates

Each row is one arm, in plan order. Columns are SwiftUI, UIKit, and the diff. The crop is the top-left 240×180, so it shows the top field and not the bottom inset. Red is a channel delta above 20. Blue is a delta from 1 through 20. On the 390 plate, `underlap-source` leaves red on the back chevron and the title, and `respect-plan` leaves the top field matching.

[390](evidence/plate-paired-390.png) · [1440](evidence/plate-paired-1440.png)

[scores](evidence/results.json) · [frozen input](frozen-input.json) · [renders](evidence/renders.json) · [environment](evidence/environment.txt)
