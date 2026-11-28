# Project-independent style mapping foundation v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

Astra 6.2 adjudicates. Grok 4.7 Fast collects sources and measurements. Completion requires all three gates across four platforms.

- [x] Verify data-only registration of a new platform column and a webview alias on Boat.
- [x] Register read, draw and loss cells for all 16 meanings on web, iOS, Android and macOS. Seven toolkit columns load from data. The registry suite passed 6/6 on Boat, including the staged webview aliases and source-located unsupported draws. [Registry tests](../../experiments/platform-style-rules/registry.test.mjs)
- [ ] Attach independent reference, candidate, repeated reference and discriminating negative controls to all 64 cells. Pass when the candidate difference stays within repeat variation at both widths. Otherwise record the row, platform, source expression and measured loss. Hold a missing or blank positive render or an indistinguishable negative. An authored empty-list negative remains valid when it differs from the populated reference.
- [x] Confirm zero project-specific rules by a scoped inventory and automated checks on reusable rules and generic fixtures. On the checked revision, all 15 inventory/behavior probes and all five guard self-tests passed on Boat. The guard reported zero violations and zero missing inputs, and rejected the injected project and fixture identities. Re-run when adding sources. [Audit and limits](../../experiments/platform-style-rules/independence-audit.md#reproducible-inventory-on-the-native-matrix-revision)
- [ ] After v1, verify Windows, Linux and GPUI columns. Then measure affected-card invalidation and paired 66 ms outcomes.

## Pixel evidence ledger

P means a passing wrapper fixture, L a measured or source-verified wrapper loss, C a captured control, and — pending paired evidence. A C can report measured pixel differences for a stock card, a substitute operation or a partial reference. The linked report names which condition applies. Counts are whole-frame mismatches at 390/1440 with a maximum RGB-channel delta above 20. Both reference repeats have zero such pixels for the recorded web and Android pairs. Android uses Robolectric SDK 33 native Canvas. Its general fixture replay takes the operation name while its separate overlay experiment reads the clipping policy. On web the overlay pixel correction consumed a parent margin from length.resolve.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | L 3200/3200 | P 0/0 | C 0/0 | P 0/0 |
| flow.inline | P 0/0 | L 3145/3145 | C 70/70 | L 381/381 |
| layout.axis | L 386/4557 | P 0/0 | C 0/0 | P 0/0 |
| layout.grid | P 0/0 | P 0/0 | C 972/972 | P 0/0 |
| layout.overlay | P 0/0 | P 0/0 | P 0/0 | P 0/0 |
| text.run | P 0/0 | L 778/778 | C 0/0 | L 337/337 |
| image.fit | P 0/0 | L 24/24 | C 0/0 | L 12/12 |
| control.edit | P 0/0 | L 167/167 | C 249/249 | L 2465/2465 |
| control.action | L 836/836 | L 1710/1710 | C 321/321 | C 0/0 |
| list.items | P 0/0 | L 1397/1397 | P 0/0 | L 24440/24440 |
| scroll.axis | L 4320/4320 | P 0/0 | C 0/0 | P 0/0 |
| navigation.destination | L 623/623 | L 46951/216151 | L 224/224 | L 59052/59052 |
| style.winner | P 0/0 | P 0/0 | C 0/0 | L 2100/2100 |
| style.default | P 0/0 | P 0/0 | C 320/320 | P 0/0 |
| length.resolve | L 0/0 | P 0/0 | C 0/0 | P 0/0 |
| paint.order | P 0/0 | P 0/0 | C 0/0 | P 0/0 |

[Web](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [image.fit](../../experiments/wrapper-followup/image-recheck/results.json) · [iOS](../../experiments/wrapper-followup/ios/README.md) · [Android](../../experiments/wrapper-followup/android/README.md) · [Registry](../../experiments/platform-style-rules/README.md)

## Web image-fit evidence

The archive replay matched its Chrome reference on all 30 combinations of five fit modes, three decoded PNGs and two viewports. All ten mode pairs separated on at least one input. The 16×4 ledger counts this as one web cell. Twelve web rows in the original paired run were unchanged controls. Their pixels describe the existing card path, so they provide no estimate of a wrapper effect. [390px](../../experiments/style-wrapper-round2/fit/plate-paired-390.png) · [1440px](../../experiments/style-wrapper-round2/fit/plate-paired-1440.png) · [JSON](../../experiments/style-wrapper-round2/fit/results.json)


The earlier web arms produced nine matches and seven differences. The four-platform completion gate counts the cells that exercised their own mapped meaning. [Evidence and causes](style-loss-causes.md) · [Android comparisons](../../experiments/style-wrapper-round2/android/README.md) · [Check both ledgers](../../experiments/style-wrapper-round2/checklist.mjs)

## Native clipping and macOS coverage

The Android overlay now passes all three painted cases on SDK 33 software Canvas. A viewport-sized wrapper preserved the Android root's boundary. Clipping at the owning container restored the 672 missing pixels in the negative-origin case and preserved the 592 visible pixels between the inner and outer bounds. Per-group and per-child clipping tied. Opaque modifiers remain unresolved. [390px](../../experiments/style-wrapper-round2/android-clip-isolation/evidence/plate-clip-390.png) · [1440px](../../experiments/style-wrapper-round2/android-clip-isolation/evidence/plate-clip-1440.png)

On macOS the reference read authored values and the AppKit candidate read the neutral plan. Five geometry rows passed both widths under offscreen drawing. The table reports the first named case per text, image or modifier row. RTL inline text differed by 392 pixels, the alternate text by 498, fill by 348 and reverse modifier order by 1,080. The fixed-point length and resolved-color controls matched. The percentage child and scroll reference produced no usable positive comparison. Input, button, list and destination evidence in this capture is symbolic. [Method and all cases](../../experiments/style-wrapper-round2/macos/README.md) · [390px image orientation](../../experiments/style-wrapper-round2/macos/evidence/plate-image.fit-390.png) · [1440px modifier order](../../experiments/style-wrapper-round2/macos/evidence/plate-style.winner-1440.png)

The iPhone 17 simulator ran iOS 26.5 on an M1 Pro. Both capture arms repeated exactly in all 72 case/viewport pairs. UIKit matched cover; contain differed at 24 edge pixels. The navigation numbers refer to the pushed destination. The 232-pixel inline sample used two run stacks for the operation declared as concatenated text, and is retained as a historical control. In the independent source/plan checks, changing only the lowered defaulting policy moved 1,152 pixels and changing only the lowered length unit moved 640. These deliberate differences are excluded from the loss count. [iOS source, methods and 32 comparison plates](../../experiments/style-wrapper-round2/ios/README.md)

The web input pilot rendered the stored value in the declared native box with zero whole-frame differences. Clearing that value changed 141 pixels. Its temporary field object bypassed the registry. A separate five-row web replay measured the crop only and repeated the candidate. Both provide controls for the next paired run. [Input](../../experiments/style-wrapper-round2/web-form/README.md) · [Layout](../../experiments/style-wrapper-round2/web-layout-controls/README.md)

Run `node experiments/style-wrapper-round2/checklist.mjs --evidence` to verify the grades and whole-frame counts in both languages against the captured measurements.

The named-file web replay reached the registered text, list, overlay, default and length operations. All five painted within the reference repeat at both widths. The 8em width fact names a containing reference alongside the percent fact. Its width should depend on the element’s computed font size. Emitting CSS masked the wrong neutral dependency, so this row is marked L with zero visible differences. The input field used the registered value, hint and enabled flag. Plan-only edits changed 111, 139 and 403 pixels respectively and matched their own independent reference pages. [Five web rows](../../experiments/style-wrapper-round2/web-context-replay/README.md) · [Input plates and field controls](../../experiments/style-wrapper-round2/web-registered-input/README.md)

A single iOS concatenated Text paired with UILabel.attributedText matched in the LTR order cases. The RTL case differed by 3,145 pixels and wrapping differed by 867. On macOS, changing only the default-color policy moved 720 pixels. Changing only a parent-relative multiplier to a point constant moved 800 pixels. Both references stayed fixed. A bare percentage without a parent relation emitted a diagnostic. [iOS inline](../../experiments/style-wrapper-round2/ios-inline/README.md) · [macOS scope and parent size](../../experiments/style-wrapper-round2/macos-context/README.md)

AndroidX list identity and back-stack traces were exercised at both widths. Compose and View read the same lowered input in this control. The route-mark crops differed by 224 pixels. On the separate framebuffer trial, Boat provided KVM but sdkmanager skipped emulator installation because the SDK license had not been accepted there. [List and navigation](../../experiments/style-wrapper-round2/android-list-navigation/README.md) · [Emulator preflight](../../experiments/style-wrapper-round2/android-framebuffer/README.md)

Five web layout rows now have full-frame evidence. The neutral table lost block margins, flex sizing and alignment, and per-axis overflow. At 390 the 360px crop missed the entire flex icon. The extended CSS candidate recovered all three rows at both widths. The ledger scores the registered fields. [390px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout.axis-390-x366.png) · [1440px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout-axis-1440.png) · [JSON](../../experiments/style-wrapper-round2/web-layout-plates/evidence/results.json)

All 16 web rows now have registered-path evidence. Ten pass and six retain a diagnosed loss. Preserving the disabled flag prevents the button click and reduces its whole-frame mismatch from 960 to 836. The link dispatches both declared destinations; restoring its href alone changes zero pixels. Its missing 12px margin leaves 623 mismatches. Both references repeated exactly. The pilot that recovered user-agent sizing and the margin matched visually; its additional steps are outside these registered results. [390px](../../experiments/style-wrapper-round2/web-registered-actions/evidence/plate-390.png) · [1440px](../../experiments/style-wrapper-round2/web-registered-actions/evidence/plate-1440.png)

In the independent AndroidX replay, Compose kept the authored inputs while the View list and Fragment read the neutral plan. The populated list matched in all five phases at both widths; changing only View keys moved 3,000 crop pixels. The pushed destination met the history checks and differed by 224 whole-frame pixels. Compose painted the 16px mark at the origin while View applied a 4px margin in each axis. The initial and popped screens differed by 512 pixels. This is a Robolectric software-Canvas comparison. [390px](../../experiments/style-wrapper-round2/android-list-nav-independent/evidence/plate-nav-390.png) · [1440px](../../experiments/style-wrapper-round2/android-list-nav-independent/evidence/plate-nav-1440.png) · [JSON](../../experiments/style-wrapper-round2/android-list-nav-independent/evidence/stats.json)

The macOS image study isolated a capture error. Manual CGContext traversal put the red mark at y=34 instead of y=16. NSImageView.cacheDisplay placed it at y=16 for three image representations. Intrinsic size now matches across the whole frame. Stretching still differs by 12 pixels at each width; the ledger records that remaining loss. [390px](../../experiments/style-wrapper-round2/macos-image-orientation/evidence/plate-frame-390.png) · [1440px](../../experiments/style-wrapper-round2/macos-image-orientation/evidence/plate-frame-1440.png)

Hosted macOS rows use actual 2× backing pixels at 780×1688 and 2880×1840. The whole-frame comparisons recovered the crop counts exactly; all repeats matched. Static and scrolled content agreed. Editing and list identity worked despite field chrome and row-inset differences. The destination argument marker was missing in AppKit. The action counter moved, but both button frames were blank, so that capture counts as a behavior control. [390px](../../experiments/style-wrapper-round2/macos-hosted/full-frame/plate-full-390.png) · [1440px](../../experiments/style-wrapper-round2/macos-hosted/full-frame/plate-full-1440.png)

In an independent size fixture, width:2em used the child’s 10px font (20px), font-size:2em used the parent’s 16px font (32px), and width:50% used a 200px containing block (100px). The basis-aware candidate reduced full-frame differences from 7,428 to zero at both sizes. The earlier web row still records its own semantic loss. [390px](../../experiments/style-wrapper-round2/web-length-bases/native-reference/evidence/plate-390.png) · [1440px](../../experiments/style-wrapper-round2/web-length-bases/native-reference/evidence/plate-1440.png)
