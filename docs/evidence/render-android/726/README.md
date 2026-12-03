# Android long-document capture evidence

Explicit emulator verification for issue #726. Captures are 390x844 logical px on the existing `dui-compose-api37` AVD with `wm density 160` (dp == px) and font scale 1.0. The before image was captured by the shared-layout renderer before the viewport-origin fix; the after image uses the same expanded model and Android-measured shared-layout tree after the fix.

## Capture origin

The failure was inside Compose shared-layout placement, not a scroll container, canvas origin, or capture-tool offset. A child taller than the visible viewport was measured under the viewport-sized parent constraints, so Compose coercion placed later content inside the visible window instead of preserving the shared-layout coordinates. The renderer now uses fixed shared-layout boxes: the scene root is exactly the shared-layout viewport, children are measured without imposing the parent's finite size, and each child is placed at its shared-layout offset. `clipToBounds` remains only where the shared box requires clipping.

`site-before.png` starts near the trending-app section even though the document origin is y=0. `site-after.png` starts with the header, hero and tabs, matching the top of `site-chrome.png`. The remaining visual differences are geometry and platform-font differences, not capture origin.

## Geometry gate

| screen | compared | within 2px | within 4px | root causes | max abs delta px |
|---|---:|---:|---:|---:|---:|
| Obora login (gate) | 25/25 | 100.0% | 100.0% | 0 | 1.3125 |
| dui site index (evidence) | 187/187 | 10.2% | 13.4% | 23 | 222.5957 |

Obora remains the pass gate: all 25 visible elements are within 2px of Chrome on x, y, width and height. The static-site comparison is evidence for the remaining measurement/layout gap, not a pass gate.

## Measurement-versus-layout drift

Method: the same expanded site model and the same `dui-layout` algorithm were laid out at 390x844 with three measurers. `android` is the emulator's Android text measurement bridge (Roboto/Noto shaping and metrics), `coretext` is the macOS Core Text control closest to the Chrome oracle's platform fonts, and `deterministic` is the synthetic fixed-metrics control. Only text measurement changes between these runs.

| measurer | within 2px | within 4px | max abs delta px | mean abs delta px | median abs delta px | root causes | inherited drift |
|---|---:|---:|---:|---:|---:|---:|---:|
| Android emulator measurer | 10.2% | 13.4% | 222.60 | 49.41 | 20.25 | 23 | 138 |
| Core Text control | 88.2% | 98.4% | 21.00 | 1.30 | 0.84 | 2 | 1 |
| deterministic control | 3.7% | 4.3% | 280.41 | 33.37 | 23.94 | 32 | 146 |

Direct geometry divergence between Android and Core Text runs of the same layout input is measurement-only: only 10.9% of 192 boxes are within 2px, 14.1% within 4px, with median 20.93px and max 222.60px. In the oracle comparison, 159 of 187 elements (85.0%) are measurement-dominated: Android is outside 4px while Core Text is within 4px and the two measurement runs differ by more than 2px. Twenty-five elements (13.4%) are already within 4px on Android. Three elements (1.6%) remain outside 4px even with Core Text and are mixed/residual cases.

The residual Core Text cases are concentrated in two places:

| node | classification | max abs delta px | note |
|---|---|---:|---|
| `dui-expand/index.html#document/35` | root cause | 21.00 | header language/theme control row x/width |
| `dui-expand/index.html#document/37` | inherited drift | 21.00 | language select inherits the row x/width difference |
| `dui-expand/index.html#document/121` | root cause | 8.00 | feature paragraph width/wrapping |

Representative matching text fragments show why the Android run wraps and positions text differently: Android measures narrower than Core Text for the same strings. For example, `SwiftUI & Compose source map →` is 182.89px on Android versus 207.41px with Core Text; `Rust 2024 · Fact-only UI verification` is 183.03px versus 213.46px; and `2D Web Canvas (dui open): Full-page true-aspect` is 275.57px versus 311.16px. Across 137 exactly matching fragments, the mean Android-Core Text width delta is -8.21px and the mean absolute delta is 8.47px. These are platform font metric differences and are documented here rather than corrected with font-specific compensation.

Full reports are in `geometry/`; compact aggregates are in `drift-summary.json` and fragment examples are in `text-measure-summary.txt`.

## Images

| reference | Android before | Android after |
|---|---|---|
| ![Chrome site](site-chrome.png) | ![Android site before](site-before.png) | ![Android site after](site-after.png) |
| ![Chrome Obora](obora-chrome.png) | — | ![Android Obora after](obora-after.png) |
