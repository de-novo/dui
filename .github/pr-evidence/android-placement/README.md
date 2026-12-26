# Android container placement

The [fixtures](../../../adapters/render-gpui/scripts/android-placement/controls.mts) vary one public XML attribute at a time. Each group has an original, an alternate and an omission at 390×844 and 1440×920, each at 1× and 2×. Layoutlib 17.1.1 inflates complete layouts in the light device theme. The XML reader takes the same resources through the pinned native-map WebAssembly build. The model alone goes through control expansion and GPUI. No SDK measurement or pixel enters the model.

## What the XML can establish

The input inventory uses the [Android bindings](../../../rules/input/native.v1.json) and the [GPUI column](../../../rules/render/gpui.json) at `ca46a3b50`. The checks here do not register any new support.

| Model property | Unproven forms relevant to the investigation | Android source and control |
| --- | --- | --- |
| `slotPlacement` | auto, start, center, end, bottom, keyboard, overflow, status, inherit, token | `showAsAction` belongs to menu items. Its end and overflow choices require a menu host. |
| `anchorPlacement` | auto, start, end, over | `overlapAnchor` belongs to a popup. A sibling view cannot demonstrate popup overlap. |
| `edgeConstraint` | none, inherit | RelativeLayout emits named edge equations. The omitted rule uses the child's own parent edges. Neither equation is a keyword proof. |
| `baselineChild` | auto, none | `baselineAlignedChildIndex` selects an integer index. Leaving it out does not explicitly select a keyword. |
| `imageSampling` | smooth, high-quality | `filter` and `mipMap` belong to a bitmap drawable. The resource reader cannot resolve the bitmap wrapper. |
| `trackGap` | thumb, inherit, token | `splitTrack` on enabled and disabled SeekBars needs a visible independent change. |
| `scrollbarPlacement` | auto, right, start, end, top, bottom | `verticalScrollbarPosition` accepts defaultPosition, right and left. The runtime thumb diagnostic blocks credit. |
| `contentTintColor` | none, currentcolor | `ImageView` tint colors exercise the color form. |
| `controlTrackColor`, `controlThumbColor` | auto, inherit, token | SeekBar tint colors exercise the color forms. |

Gravity, padding, image fitting, positioning and tint mode already have proof for their concrete forms. The trials still exercise their interaction with placement.

## Reproduction

On a configured macOS renderer host with the pinned SDK, JDK 21, repository dependencies and Rust targets, run `sh .github/pr-evidence/android-placement/replay.sh` from the repository root. Set `DUI_ANDROID_HOST` to the directory prepared by [setup.sh](../../../scripts/platforms/android-host/setup.sh). The replay rebuilds the converter, regenerates every window and compares [geometry](geometry.txt), [measurements](results.json) and all retained PNGs. The [initial measurements](before.json) used the same first 42 groups at `6735df472`, whose product code matches `ca46a3b50`.

The three entries of `change` count unequal SDK pixels for original versus alternate, original versus omitted, then alternate versus omitted. Each `all` entry gives the exact unequal pixel count against its own window, then the deliberately wrong control (alternate for original, original for both other variants). The fingerprints are SHA-256 of the converted node JSON and decoded full RGBA buffers. Any unresolved source, open or unsupported report, pixel difference, identical pair of SDK controls, or matching wrong control prevents independent proof. A missing resource has a reason in place of an image score.

## Results

The [61 groups](groups.tsv) have 732 SDK windows. GPUI drew 708 of them. The 24 bitmap-wrapper windows have SDK evidence only. Of the 468 exact windows without diagnostics, 432 belong to 36 groups with distinct original, alternate and omitted pictures at both sizes and both densities. The other 36 match all three variants, but the two linked anchors produce identical cropped content. Separate chain fixtures make those three rules observable.

Of the original 504 windows, 220 matched exactly without diagnostics before these changes and 324 match now. Pixel differences decreased in 112 and increased in zero. The [regression check](../../../adapters/render-gpui/scripts/android-placement/regression.mts) compares each variant and its SDK control differences to the first pass.

- Without sibling links, a relative layout still places each child against the parent. Frame children share a grid cell. Center gravity applies the remaining half of the opposing margin difference after centering the margin box.
- A non-text leaf can supply a baseline to a row, a selected child or an edge constraint. Solid ImageViews isolate this placement. The sampled bitmap version still differs.
- The SDK clips children at resolved padding by default. With a negative 4 dp top margin, the SDK starts the uncut box at physical row 11 and 21 at 1× and 2×. GPUI starts at 10 and 20. Both clip at the same rows when clipping is enabled. These cases remain open.
- SeekBar tint windows differ, and the split controls do not produce independent SDK pictures. The runtime scrollbar diagnostic remains visible even for the exact left and right pictures. Image fitting, sampling and tint differences stay recorded individually.

## Visual evidence

The [SDK](sdk) and [GPUI](dui) directories retain full windows for six groups including the failed negative margin control. The [mobile](390x844.mp4) and [desktop](1440x920.mp4) clips show consecutive GPUI originals, alternates and omissions for the RTL stack, centered frame, sibling chain, chosen baseline and sibling baseline. Each frame uses the corresponding unscaled capture. The videos illustrate the changes. Only decoded PNG pixels enter the comparison.
