# iOS layout.overlay pilot

SwiftUI is the reference. The candidate is the same fixture replayed through UIKit from the neutral plan produced by the existing registry in `experiments/platform-style-rules`. Nothing in that registry was changed. The fixture was frozen before capture: parent offset (28, 18), size 160×90, color `#e7e1d6`; child offset (24, 16), size 36×20, color `#921c36`. The negative case uses child offset (−24, −16), the sign flip of that child offset. Viewports are 390×844 and 1440×920 at scale 1, on white `#ffffff`.

`plan.mjs` reads a SwiftUI `ZStack` fact and lowers it to UIKit. The lowered operation is `layered-views`. The plan keeps `children`, `alignment` (`topLeading`) and `offsets`, including the negative child. It drops `width`, `height` and `color` as `platform-specific-field` and records `size-proposal` for SwiftUI and `constraints` for UIKit. Both renderers paint the frozen sizes and colors. Positions come only from `plan.fields.offsets`. UIKit places the parent frame at the parent offset and the child subview at the child offset. `clipsToBounds` stays false. SwiftUI is a top-leading `ZStack` of the two rectangles, with the child `.offset` and the stack offset by the parent.

Captured on an M1 Pro, arm64, macOS 26.5.2, Xcode 26.6, a fresh iPhone 17 simulator, iOS 26.5 (`com.apple.CoreSimulator.SimRuntime.iOS-26-5`). `simctl spawn` printed `IOSurfaceClientSetSurfaceNotify failed e00002c7`. The PNGs were still written at scale 1 and the expected pixel sizes. The owned simulator was shut down and deleted. No other simulator was booted.

Mismatch counts a pixel when any RGB channel differs. The established threshold is a difference above 20. Nonblank counts a pixel when any channel is below 250. The region is the top-left 360×300. Each renderer was run twice. Ink boxes are exact authored-color pixels. UIKit layout frames are the views after `layoutIfNeeded`.

| Case | Viewport | Nonblank SwiftUI / UIKit | Repeat delta > 0 | UIKit vs SwiftUI delta > 0 | Above 20 | Parent ink | Child ink |
|---|---|---:|---:|---:|---:|---|---|
| positive | 390×844 | 14,400 / 14,400 | 0 | 0 | 0 | 28,18 160×90 | 52,34 36×20 |
| positive | 1440×920 | 14,400 / 14,400 | 0 | 0 | 0 | 28,18 160×90 | 52,34 36×20 |
| negative-origin | 390×844 | 15,072 / 15,072 | 0 | 0 | 0 | 28,18 160×90 | 4,2 36×20 |
| negative-origin | 1440×920 | 15,072 / 15,072 | 0 | 0 | 0 | 28,18 160×90 | 4,2 36×20 |

Whole frames are 329,160 and 1,324,800 pixels. The 360×300 region also has 0 differing pixels. UIKit’s second render matches its first on every pixel. UIKit’s reported frames are the same rectangles as the ink. Samples at the child center are RGB (146, 28, 54). Samples in the parent interior are RGB (231, 225, 214). Positive nonblank equals 160×90 because the child lies inside the parent. Negative nonblank equals 14,400 + 720 − 48: the child extends outside the parent and covers 48 parent pixels. Neither viewport moves the boxes.

The UIKit replay does not differ from the SwiftUI reference by more than the reference repeat, which is also zero. That is agreement on this fixture. It does not measure the web overlay card, and it does not show that a wrapper reduced an earlier error. Width, height and color still do not survive lowering.

Plates show the top-left 220×130. Red would be a channel delta above 20 and blue a delta from 1 through 20. Both diff columns are empty.

[390 plate](evidence/plate-390.png) · [1440 plate](evidence/plate-1440.png) · [scores](evidence/results.json) · [plan](evidence/plan.json) · [layout frames](evidence/renders.json)

`results.json` SHA-256 is `5be60a6c82bcdf0d0e207708d274d90b0315f8aa91830a19bb7c64ae43a2b056`.

From the repo root, with Xcode’s iOS simulator available:

```sh
python3 scripts/ios_simulator.py wrapper-followup-ios -- experiments/wrapper-followup/ios/capture.sh
swiftc -O experiments/wrapper-followup/ios/score.swift -o /tmp/wrapper-followup-ios-score
/tmp/wrapper-followup-ios-score experiments/wrapper-followup/ios/evidence experiments/wrapper-followup/ios/evidence
```

`capture.sh` regenerates `evidence/plan.json`, compiles `Probe.swift` for the iOS 18 simulator target, and runs it on the fresh simulator. Scoring uses AppKit on the Mac and does not boot a simulator.
