# NSImageView orientation

The macOS matrix records SwiftUI `image.fit` none with the red 6×6 at (18, 16) and the custom AppKit traversal with that red at (18, 34). This study asks which of three inputs produces that gap: the offscreen `CGContext` traversal, the image representation, or `plan.fields.fit`.

The measured cause is the traversal. A plain `NSImageView` (`isFlipped` false, no draw override) drawn by that traversal puts red at (18, 34) and green at (18, 16) at both 390 and 1440. `cacheDisplay` of that same view, saved before compositing, keeps red at local (0, 0) and green at local (0, 18). Composited into the flipped host, that bitmap matches the SwiftUI oracle on every pixel.

Representation and fit do not move the red mark between those two y values. `none` and `fill` keep one vertical order on the traversal and the other on `cacheDisplay`. Three image constructions do the same.

## Environment

Apple M1 Pro, arm64. macOS 26.5.2 (25F84). Xcode 26.6 (17F113). SDK MacOSX 26.5. Swift 6.3.3 (swiftlang-6.3.3.1.3 clang-2100.1.1.101). Locale `ko_KR`, left as found. Appearance is `NSAppearance.aqua` on the host and SwiftUI `colorScheme` light. `backingScaleFactor` is 2. Render scale is 1, so one logical point is one scored pixel.

`NSApplication.setActivationPolicy(.prohibited)` returned false (`activationPolicyAccepted` false). The process stayed inactive (`appActiveAtStart` false, `appActiveAtEnd` false, `activationChanged` false). Offscreen `cacheDisplay` already had chroma, so `windowAttempts` is 0. No window was created, ordered, or made key.

Viewports are 390×844 and 1440×920. Passes are `a` and `b`. The scorer region is the top-left 360×300. The plate crop is the top-left 240×160. A mismatch is a max RGB channel absolute difference above 20. Nonblank is any channel below 250. Upright means exact red `minY` is above exact green `minY`. Flipped means exact red `minY` is below exact green `minY`.

Asset SHA-256 is `69fafc5cdbff88679ee096544f5942db33dd3bd2e6e6ba519006347bed2a3d38`, the same file as `experiments/style-wrapper-round2/macos/evidence/asset-marks.png`. ImageIO reports orientation absent and TIFF orientation absent. Pixel size is 32×24. The generated PNG is IHDR, IDAT, and IEND. Rendered PNGs can carry an `eXIf` chunk from ImageIO; that chunk is output metadata.

## What was compared

`plan.mjs` rebuilds that asset, checks the hash, and lowers only `image.fit` none and fill through `compile` / `extract` / `lower`. The authored box is `rect(18, 16, 48, 32)` and stays in `fixed`. `plan.fields` carries `asset`, `fit`, and `intrinsicSize` 32×24. The lowered operation is `image-content-mode`, read `NSImageView.imageScaling`. The probe throws if `plan.fields.fit` is not the authored fit or the operation is not `image-content-mode`.

SwiftUI `ImageRenderer` reads `sourceDeclaration.values` only. None draws the intrinsic 32×24 image inside the box. Fill draws a resizable image in the 48×32 box. Scale is 1.

AppKit measurement arms use `NSImageView` with no subclass. `imageScaling` is `.scaleNone` for none and `.scaleAxesIndependently` for fill. Alignment is `.alignTopLeft`, frame style `.none`, `animates` false. `NSImageView.isFlipped` is false. The traversal is the matrix `drawTree`: the outer context is translated to the top and scaled by `(1, -1)`, and `NSGraphicsContext` is flagged with `view.isFlipped`. `NSImageView` is drawn with `view.draw`, not `cell.draw`.

`cacheDisplay` uses a 1× `NSBitmapImageRep` cleared to white (`deviceRGB`). The view-sized PNG is written before it is placed. The 2× rep from `bitmapImageRepForCachingDisplay` is recorded and, for the primary cache arm, saved. It is not composited into the scale-1 frame.

Placement uses top-left bitmap coordinates. A flipped host keeps `frame.minY`. An unflipped host uses `rootHeight - frame.maxY`. The cache compositor was chosen by drawing the asset into top-left rect (18, 16, 32, 24) and reading both the `CGImage` and a PNG round-trip. `yDown` failed that test (the stored (18, 16) sample was green). `bottomLeft` passed (red at (18, 16), green at (18, 34)), so production uses `bottomLeft`. The pixel reader is `direct`: asset (0, 0) is red. A y-down reader sees green there.

The wrong-flip cache arm is the only `NSImageView` subclass. It flips the CTM inside `draw` before `super.draw`, and only for `cacheDisplay`. Overriding `draw` changes the traversal path, so every traversal arm stays a stock `NSImageView`. The traversal wrong-flip arm draws that stock view, then flips the pixels inside `placedRect`. `flipIsNativeDraw` is false on that arm.

Color views and `CGContext.draw` of the asset are controls. They are 32×24, the intrinsic image, not the 48×32 image view. Their verdict is `control`.

`./run.sh` regenerates `evidence/`. It exits 1 if `Probe.swift` names a focus or foreground API.

## Primary result

Flipped host, `scaleNone`, `NSImage(cgImage:size:)` 32×24. The view frame and the placed rect are both (18, 16, 48, 32).

| Capture | Red | Green | Blue | Magenta | Orientation | Whole `deltaOver20` | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SwiftUI oracle | (18, 16) 6×6 | (18, 34) 6×6 | | | upright | | |
| Traversal | (18, 34) 6×6 | (18, 16) 6×6 | (44, 34) 6×6 | (26, 22) 4×4 | flipped | 176 | measured-mismatch |
| `cacheDisplay` | (18, 16) 6×6 | (18, 34) 6×6 | (44, 16) 6×6 | (26, 30) 4×4 | upright | 0 | measured-match |

Both widths agree. Pass `b` matches pass `a` with `deltaOver20` 0. Nonblank is 768 on SwiftUI and AppKit, which is the 32×24 image. Region 360×300 and the authored 48×32 box give the same `deltaOver20` as the whole frame, because the ink sits inside the box.

(19, 17) is red (255, 0, 0) on SwiftUI and on the cache frame. On the traversal it is green (0, 170, 0). That is the matrix sample.

Corners of the 48×32 placed view, traversal then cache: local (0, 0) is green, then red. Local (47, 0), (0, 31), and (47, 31) are white on both. The 32×24 image is top-left inside the 48×32 view, so the right 16 points and the bottom 8 points stay empty. The traversal has flipped the content of that 24-point image. It has not moved the view.

The raw `cacheDisplay` PNG, before compositing, is 48×32 on both widths and on both hosts. Red is (0, 0), green (0, 18), blue (26, 0). Buffer row 0 and PNG row 0 are both (255, 0, 0, 255). The last row is white. The upright full-frame result is already in the view bitmap. The compositor only places that bitmap at the top-left visual rect.

## Representation

`NSImage(cgImage:size:)`, `NSImage(contentsOf:)` with `size` set to 32×24, and `NSBitmapImageRep(cgImage:)` added to an `NSImage` of that size share one result on each path. Traversal red is (18, 34) and whole `deltaOver20` is 176. `cacheDisplay` red is (18, 16) and whole `deltaOver20` is 0. File and bitmap reps are 32×24. The `cgImage` path reports `NSCGImageSnapshotRep` at 64×48, the 2× backing size of the point size. That pixel-size difference does not change the scored orientation.

## Fit

`plan.fields.fit` is the real lowered field. Fill uses `.scaleAxesIndependently`.

| Capture | Red | Green | Nonblank | Orientation | Whole `deltaOver20` |
| --- | --- | --- | --- | --- | --- |
| SwiftUI fill | (18, 16) 9×8 | (18, 40) 9×8 | 1536 | upright | |
| Traversal fill | (18, 40) 9×8 | (18, 16) 9×8 | 1536 | flipped | 348 |
| `cacheDisplay` fill | (18, 16) 8×7 | (18, 41) 8×7 | 1536 | upright | 12 |

The raw fill cache is 48×32 with red at (0, 0), green at (0, 25), and blue at (40, 0). Row 0 is red and the last row is green, so the stretch is upright and fills the view. The 12-pixel gap against SwiftUI is the stretch raster: SwiftUI's marks are 9×8 with green at y=40, and AppKit's are 8×7 with green at y=41. Vertical order still matches none on each capture path. Fit changes scale.

A plan-only edit sets `plan.fields.fit` and re-renders SwiftUI from the unchanged `sourceDeclaration.values`. The probe throws if that SwiftUI SHA-256 changes. Fill-from-none lands on the authored fill traversal at both widths and differs from the none traversal. None-from-fill lands on the authored none traversal. SwiftUI stayed on the source fit in both directions.

There is no aspect-fill crop in the lowered plan.

## Wrong flip

`cacheDisplay` of the stock view is upright. The cache-only draw override reverses it. Raw local red moves from (0, 0) to (0, 26) and green from (0, 18) to (0, 8). In the full frame that is red (18, 42) and green (18, 24). Orientation is flipped. Whole, region, box, and view-local `deltaOver20` are 656. Nonblank stays 768. Flipping this already upright capture breaks it: the 24-point image sits at the bottom of the 32-point view and its content is upside down.

The traversal wrong-flip is not a native draw. After the stock traversal, the probe flips every row inside the 48×32 `placedRect` and checks the readback. Red moves from (18, 34) to (18, 24). Green moves from (18, 16) to (18, 42). The orientation metric calls that upright, because red is above green. It does not restore SwiftUI. Whole `deltaOver20` is 680. The 8 points of slack under the top-aligned image are inside the flipped rect. The flip was not limited to the 24-point image.

## Host coordinates

`NSImageView.isFlipped` stays false. The host flag only changes where the view is placed.

| Host | Capture | 390 red / green | 1440 red / green | In-view order | View-local `deltaOver20` | Whole `deltaOver20` |
| --- | --- | --- | --- | --- | --- | --- |
| Flipped | Traversal | (18, 34) / (18, 16) | same | flipped | 176 | 176 |
| Flipped | `cacheDisplay` | (18, 16) / (18, 34) | same | upright | 0 | 0 |
| Unflipped | Traversal | (18, 814) / (18, 796) | (18, 890) / (18, 872) | flipped | 176 | 1536 |
| Unflipped | `cacheDisplay` | (18, 796) / (18, 814) | (18, 872) / (18, 890) | upright | 0 | 1536 |

For an unflipped root, a view at frame y=16 height 32 has its visual top at 844−48=796 and 920−48=872. The raw cache PNG is the same upright 48×32 bitmap on both hosts. Whole-frame `deltaOver20` 1536 on the unflipped host is that placement: the SwiftUI ink remains at y=16, and the placed crop matches it (`deltaOver20` 0). View-local is a diagnostic crop. It is not a whole-frame pass.

## Traversal controls

These views are not `NSImageView` results. Each paints a 32×24 bounds at (18, 16) in a flipped host.

An unflipped color view paints red at its top. The traversal records red (18, 34) and green (18, 16). `cacheDisplay` of that view records red (18, 16) and green (18, 34). The raw cache is red (0, 0) and green (0, 18). A flipped color view stays upright in the traversal: red (18, 16), green (18, 34).

`CGContext.draw` of the asset in an unflipped view is flipped by the same traversal: red (18, 34), green (18, 16), blue (44, 34). An extra CTM flip inside that view's own `draw` restores red (18, 16) and green (18, 34), and the whole frame matches SwiftUI none (`deltaOver20` 0). The view-local compare is `size-differs` because this control is 32×24 and the SwiftUI box is 48×32. The match is the ink, on a view that draws the `CGImage` itself.

The traversal mirrors an unflipped view. `NSImageView` is unflipped, and its `draw` is mirrored with the color view and the `CGImage` draw. `cacheDisplay` keeps all three upright. The stored PNG has no orientation property, and the three representations move together, so this is not an upside-down image buffer.

## Repeat, plates, and the 2× rep

Every scored row, both renderers, both widths: pass `a` against pass `b` has `deltaOver20` 0. No AppKit frame is blank. None is 768 nonblank pixels. Fill is 1536.

Plates, each cell SwiftUI then AppKit then delta:

- [evidence/plate-frame-390.png](evidence/plate-frame-390.png) and [evidence/plate-frame-1440.png](evidence/plate-frame-1440.png) are the top-left 240×160.
- [evidence/plate-view-390.png](evidence/plate-view-390.png) and [evidence/plate-view-1440.png](evidence/plate-view-1440.png) are 4× nearest-neighbor crops of the authored box against `placedRect`. The delta cell is drawn when the two crops have the same size.

The scale-1 cache rep is the comparison. `bitmapImageRepForCachingDisplay` asked for 96×64 on the 48×32 image view. Exact red and exact green are absent on that PNG. The top pixel is (255, 37, 0), (52, 0) is (41, 64, 253), and (0, 36) is (56, 179, 41). Nonblank is 3072. That rep is saved as `evidence/raw-recommended-cache-flipped-cgimage-none-390-a.png` and is not scored.

Rows, hashes, and samples are in [evidence/results.json](evidence/results.json). Per-arm frames, representation classes, and capture metadata are in [evidence/renders.json](evidence/renders.json). The machine record is [evidence/environment.txt](evidence/environment.txt).

## Unresolved

The scorer's predicate list is empty (`unresolved` length 0). These controls stay open because those predicates do not cover them:

- The prohibited activation policy was not accepted. The process stayed inactive, and the unordered window path never ran. A window that stays invisible, non-key, and inactive is untested.
- The 2× cache rep is filtered. Exact corner colors are not on it. It is outside the scale-1 comparison.
- The traversal wrong-flip is a labeled bitmap flip of the whole placed view. It does not restore the SwiftUI marks. The draw-override flip is confined to the cache arm because that override is a different draw path.
- `cacheDisplay` fill is upright and still 12 pixels away from SwiftUI fill. The leftover is stretch sampling, not the y=34 gap.
- Focus, IME, a visible window, and aspect-fill were not tested. This study does not change the matrix fixture, the registry, or a product path.
