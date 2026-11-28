## Homepage grid placement and showcase intrinsic size

With the mobile stylesheet active at 390 px, the source calls for the brand and actions on the first header row and navigation on the second. Taffy previously received children in markup order. The actions occupied a third row, moving the hero down 37.46 CSS px even though its height was already within 1 px of Chrome. Disabling grid removed four 16 px gaps and partly compensated for this displacement farther down the page. The adapter now stably sorts flex and grid items by CSS order before layout.

The showcase PNG was available to the painter but its predicted height was zero. The source adapter now decodes local image dimensions using the existing canvas dependency and sends the intrinsic aspect ratio to Taffy. The 3200×2000 showcase image now measures 1044×652.5 and 322×201.25 CSS px, matching both reference sizes exactly. Its top edge differs by 0.63 and 0.66 CSS px respectively.

| Same-input projection | 1440×920 pixel mismatch | 390×844 pixel mismatch |
|---|---:|---:|
| Previous grid adapter | 12.926% | 35.400% |
| Previous adapter with grid disabled | 20.588% | 34.517% |
| Restore intrinsic images alone | 0.982% | 32.652% |
| Restore CSS order alone | 12.929% | 9.655% |
| Restore both, disable grid | 18.746% | 35.563% |
| Restore both, enable grid | **0.982%** | **2.571%** |

At the 1% screen threshold the desktop passes. On mobile, the hero's largest rectangle-coordinate error dropped to 0.05 px, and its regional pixel mismatch dropped from 43.30% to 1.93%. The header still differs on 8.04% of its pixels. The model's language picker measured 37 px wide versus 88 px in Chrome in the prior diagnostic. Form-control intrinsic sizing merits a separate control. Visible rectangles within 1 CSS px rose from 23/38 to 26/38 on desktop and from 6/35 to 28/35 on mobile.

The paired run used two Boat x86_64 Linux VMs, Chrome 151.0.7922.108 at DPR 1, Taffy 0.16, the pinned static English dark homepage from 9a26dd4, and one unscrolled viewport per mode. Pixel mismatch is the fraction of pixels with any RGB-channel difference above 20. Geometry and image size come from source HTML, CSS and local files. Chrome paints text, backgrounds and images in the projection and separately captures reference boxes and pixels. This is the research adapter. Desktop is close to the cutoff and repeated-run variability has not been estimated.

### Reproduction

Follow the parent directory's environment setup. Build and save the previous home-layout executable and source.mjs from commit 9a26dd4. In a scratch directory with blank.html, use the prior source.mjs and binary for prior.json and prior-block.json (the latter with --no-grid). Generate full.json using the updated source.mjs and none.json with its --no-images switch. Run the new home-layout with full.json for repaired.json, with full.json and --no-order for images.json, with none.json for order.json, and with full.json and --no-grid for block.json. The shapes all share stable source IDs. Run capture.mjs full.json SITE prior prior-block images order block repaired, then followup/score.py. The JSON files alongside the comparison sheets include raw pixel counts, regional denominators, and predicted/reference rectangles.
