# Project-independent style mapping foundation v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

The four-platform v1 fixture set is complete. Of the 64 cells, 33 pass the tested cases and 31 have a measured visual or demonstrated semantic loss.

- [x] Load all 16 read, draw and loss mappings for web, iOS, Android and macOS. Seven toolkits share the registry. An added JSON column or webview alias needs no change to its loader. The registry suite passed 7/7 on Boat. [Registry](../../experiments/platform-style-rules/README.md)
- [x] Verify all 64 independent pixel fixtures at both widths. Web, iOS, Android and macOS each cover 16/16. The last cell, Android eager Grid, differs by 1,944 pixels at both widths on the M1 Robolectric Canvas. [Grid](../../experiments/style-wrapper-round2/android-grid-source/evidence/results.json)
- [x] Scan reusable rules for project-specific branches, paths and fixture assumptions. On the M1, all 15 inventory probes and five guard tests passed. The scan found zero violations across the 40 inventoried reusable mapping files. [M1 result](../../experiments/style-wrapper-round2/android-grid-source/evidence/independence.json) [Project-independence audit](../../experiments/platform-style-rules/independence-audit.md) Replaying committed sources at `03ebc6f` found zero violations across 39 reusable files. The working-tree scan also included the untracked `field-shapes/read.mjs`. [Committed inventory](../../experiments/platform-style-rules/evidence/independence-03ebc6f.json)
- [x] Activate the 16 mappings for WinUI, WPF, GTK and GPUI in the research registry. Electron and Tauri reuse the web document rules. Boat passed 7 registry tests, 5 guard tests and 15 independence probes. Four native draw operations report an explicit unsupported diagnostic. Native pixel verification remains open. [Desktop verification](../../experiments/platform-style-rules/evidence/desktop-activation.md) GTK 4.14.5 has an exploratory native grid capture at both widths and scales. GTK 4.24.1 passed the native `layout.grid` fixture at both widths and scales. The four source/target pairs were byte-identical. Other desktop cells retain their existing status. [Pinned grid](../../experiments/style-wrapper-round2/gtk-grid-pinned/README.md) [Grid evidence](../../experiments/style-wrapper-round2/gtk-grid-native/README.md)
  GTK 4.24.1 also passed the vertical `flow.block` fixture at both widths and scales. [Block flow](../../experiments/style-wrapper-round2/gtk-flow-block/README.md)
  The LTR `flow.inline` child anchor passed at both widths and scales. All 16 X11 root-window readbacks matched the GSK snapshots. [Inline anchor](../../experiments/style-wrapper-round2/gtk-flow-inline/README.md)
  In the RTL fixture, moving the anchor to the logical end shifted the widget 54 logical pixels left at both widths and scales. All 16 mapped X11 readbacks matched their GSK snapshots. Physical panel output remains unmeasured. [RTL evidence](../../experiments/style-wrapper-round2/gtk-flow-inline-rtl/README.md)
  The GTK `layout.axis` fixture preserved the horizontal allocation. Flipping only the axis changed the box from 132×28 to 56×82 logical pixels. Replaying the GTK-specific `homogeneous` field restored equal slot widths. All 28 X11 readbacks matched their GSK snapshots. [Axis evidence](../../experiments/style-wrapper-round2/gtk-layout-axis/README.md)
  GTK `layout.overlay` · Changing child order preserved allocations and changed only the 36×30 overlap. Including the larger overlay child in GTK measurement increased the natural size from 120×80 to 180×104. All 36 X11 readbacks matched the GSK snapshots. Clipping and physical display output remain unmeasured. [Overlay evidence](../../experiments/style-wrapper-round2/gtk-layout-overlay/README.md)
  The single-line GTK `text.run` fixture preserved the Latin/Hebrew label. Changing the Pango run language from en-us to fr preserved the pixels for this string. All 48 X11 readbacks matched GSK. Individual glyph IDs and physical panel output remain unverified. [Text run evidence](../../experiments/style-wrapper-round2/gtk-text-run/README.md)
  GTK `image.fit` preserved the contain and scale-down reference cases. In a 192×144 box, scale-down kept the 64×96 portrait at intrinsic size while contain enlarged it to 96×144. All 48 X11 readbacks exactly matched their GSK snapshots. Physical display output remains unmeasured. [Image fit evidence](../../experiments/style-wrapper-round2/gtk-image-fit/README.md)
  GTK `control.edit` reproduced populated and empty unfocused GtkText fields. A hint change affected visible ink only in the empty field. GTK allocations and all 52 X11 readbacks agreed with the fixture expectations and GSK snapshots. Input delivery, IME and physical display output remain unmeasured. [Edit control evidence](../../experiments/style-wrapper-round2/gtk-control-edit/README.md)
- [x] Compare neutral-fact invalidation against the full and route controls. All 80 pairs were measured in all three lanes. Visible saves within 66 ms were 12/80 full, 14/80 route and 15/80 neutral. Requiring model agreement leaves 2/80, 4/80 and 5/80. The admin watcher loses four import diagnostics when it reuses cached files. Forcing the import scan on the same input restores all four. [Control](../../experiments/style-wrapper-round2/invalidation-admin-cause/README.md) Astro uses the pre-edit source state. The route lane uses the pinned file closure. The call-site trace matched the expected roots on 84/160 selective comparisons. A separate instrumented run recorded concrete renderer returns in all 160 comparisons. The distinct card sets matched in 119. Exactly one return per expected card with model agreement held in 83. The runs do not establish a neutral-fact speed advantage. [Renderer-entry results](../../experiments/style-wrapper-round2/invalidation-renderer-entry/README.md) [Redraw audit](../../experiments/style-wrapper-round2/invalidation-render-audit/README.md) [Paired results](../../experiments/style-wrapper-round2/invalidation-workloads/README.md#four-workload-interpretation)

## Pixel evidence

P is a passing fixture, L a measured visual or demonstrated semantic loss, and — a missing paired render. Counts are whole-frame pixels whose maximum RGB-channel difference exceeds 20, listed for logical widths 390 and 1440. L 0/0 means the primary picture matched and a source or behavior control exposed information loss. Pixel totals describe their own platform and capture scale.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | L 3200/3200 | P 0/0 | P 0/0 | P 0/0 |
| flow.inline | P 0/0 | L 3145/3145 | L 24/24 | L 381/381 |
| layout.axis | L 386/4557 | P 0/0 | L 1159/1159 | P 0/0 |
| layout.grid | P 0/0 | P 0/0 | L 1944/1944 | P 0/0 |
| layout.overlay | P 0/0 | P 0/0 | P 0/0 | P 0/0 |
| text.run | P 0/0 | L 778/778 | L 1120/1120 | L 337/337 |
| image.fit | P 0/0 | L 24/24 | P 0/0 | L 12/12 |
| control.edit | P 0/0 | L 167/167 | L 15769/15769 | L 2465/2465 |
| control.action | L 836/836 | L 1710/1710 | L 940/940 | L 230/230 |
| list.items | P 0/0 | L 1397/1397 | P 0/0 | L 24440/24440 |
| scroll.axis | L 4320/4320 | P 0/0 | P 0/0 | P 0/0 |
| navigation.destination | L 623/623 | L 46951/216151 | L 224/224 | L 59052/59052 |
| style.winner | P 0/0 | P 0/0 | L 0/0 | L 2100/2100 |
| style.default | P 0/0 | P 0/0 | L 320/320 | P 0/0 |
| length.resolve | L 0/0 | P 0/0 | L 0/0 | P 0/0 |
| paint.order | P 0/0 | P 0/0 | P 0/0 | P 0/0 |

## Evidence by platform

| Platform | What the controls establish | Captures and records |
|---|---|---|
| Web | Chrome 151 on Boat, DPR 1. The archive consumes five image fit modes over three aspect ratios. All 30 replays agree at both widths and all ten mode pairs separate. A fixed crop missed all 386 differing pixels of the narrow flex row. | [Fit](../../experiments/style-wrapper-round2/fit/README.md) · [Registered text and CSS](../../experiments/style-wrapper-round2/web-context-replay/README.md) · [Input](../../experiments/style-wrapper-round2/web-registered-input/README.md) · [Actions](../../experiments/style-wrapper-round2/web-registered-actions/README.md) · [Full layout frames](../../experiments/style-wrapper-round2/web-layout-plates/README.md) |
| iOS | M1 Pro, iPhone 17 simulator on iOS 26.5, scale 1. A rehosted field reproduced the source at zero difference while the original matrix differed by 167. The 116pt navigation band resolves to a 62pt safe inset and a 54pt bar. | [Matrix](../../experiments/style-wrapper-round2/ios/README.md) · [Inline text](../../experiments/style-wrapper-round2/ios-inline/README.md) · [Button and field](../../experiments/style-wrapper-round2/ios-control-causes/README.md) · [Navigation](../../experiments/style-wrapper-round2/ios-navigation-cause/README.md) |
| Android | Boat and M1 Pro, Robolectric SDK 33 native software Canvas. Compose uses the frozen authoring input and View the lowered plan. Explicit owner clipping restores the lost 672 pixels and avoids painting 80 outside the nested boundary. On the M1, preserving the eager Grid row span removes all 1,944 differing pixels at each width. | [12 independent rows](../../experiments/style-wrapper-round2/android-field-independent/README.md) · [Clipping](../../experiments/style-wrapper-round2/android-clip-isolation/README.md) · [List and navigation](../../experiments/style-wrapper-round2/android-list-nav-independent/README.md) · [Grid](../../experiments/style-wrapper-round2/android-grid-source/README.md) |
| macOS | M1 Pro, macOS 26.5.2. Offscreen fixtures use scale 1. Hosted controls use scale 2. The visible button has 222 dark label pixels in each toolkit, a one-physical-pixel glyph shift and a 230-pixel whole-frame difference. A plan-only label edit preserves the SwiftUI hash and moves AppKit. | [Matrix](../../experiments/style-wrapper-round2/macos/README.md) · [Hosted full frames](../../experiments/style-wrapper-round2/macos-hosted/full-frame/README.md) · [Button](../../experiments/style-wrapper-round2/macos-button-label/README.md) · [Image](../../experiments/style-wrapper-round2/macos-image-orientation/README.md) · [Context](../../experiments/style-wrapper-round2/macos-context/README.md) |

The earlier Linux build used compile SDK 34. The separate lazy-grid control differed by 972 pixels per width. The eager Grid result above uses compile SDK 37.1 and SDK 33 native Canvas on the M1. [M1](../../experiments/style-wrapper-round2/android-grid-source/evidence/host.txt) · [Linux](../../experiments/style-wrapper-round2/android-grid-source/evidence/linux-sdk34/gradle.txt)

[Causes and repair sites](style-loss-causes.md) · [Check the English and Korean ledgers against the records](../../experiments/style-wrapper-round2/checklist.mjs)
