## Route attribution and native text metrics

Two reused default Boat Linux x86_64 VMs ran the web jobs with Chrome 151, separating dui.sh layout from shadcn-admin and Obora style processing. The Mac-only job used SwiftUI ImageRenderer on the iOS 26.5 simulator and actual GPUI windows on M1 Pro macOS 26.5.2. Scores compare pixels whose maximum channel difference exceeds 20. Web scores use the whole viewport; native ink scores use the union of foreground pixels. The mobile and desktop widths were 390 and 1440.

### dui.sh home

| Intervention | Changed pixels 390 | Changed pixels 1440 |
|---|---:|---:|
| Original flat Taffy projection | 29.21% | 19.49% |
| Add overflow clipping through Taffy ancestor rectangles | 29.14% | 19.45% |
| Insert images/SVG at Taffy boxes | 42.04% | 27.87% |
| Insert assets and apply ancestor clipping | 41.96% | 27.84% |
| Browser flow control, structure intact after style processing | 0.09% | 0.02% |
| Force inline/inline-block/inline-flex elements to block | 31.77% | 13.82% |
| Force grid elements to block | 34.40% | 18.39% |
| Hide image/SVG/picture paint but keep geometry | 7.01% | 11.64% |
| Set overflow containers to visible | 1.11% | 0.02% |

The individual flow interventions start from the same intact page; percentages overlap. The inline override displaced every sampled box beyond 1 px. With grid overridden only 15/34 mobile and 15/37 desktop boxes stayed within 1 px. Unclipping includes hidden and clipped ancestors and measures the initial viewport only. Restoring graphics before fixing their boxes increased mismatch.

A separate browser-card prototype serialized element namespace, tag, attributes and ordered text/children into JSON, rebuilt fresh elements and let Chrome lay out the tree with the original stylesheet and assets. It reproduced 34/34 and 37/37 reference boxes within 1 px. One mobile pixel and zero desktop pixels exceeded the threshold. This is a same-document drawing ceiling using live DOM input. It does not measure source-to-model extraction or isolated card stylesheet delivery.

### shadcn-admin /403 and Obora /login

| Pipeline stage or narrowly restored selector | shadcn 390 / 1440 | Obora 390 / 1440 |
|---|---:|---:|
| Lightning CSS compilation before the Rust match filter | 0.00% / 0.00% | 0.06% / 0.01% |
| Apply the previous independent Rust match filter | 7.79% / 1.94% | 5.18% / 2.00% |
| Keep browser matching for the theme list alone | 0.08% / 0.02% | 0.89% / 0.13% |
| Keep browser matching for the reset list alone | 6.82% / 1.69% | 5.39% / 2.05% |
| Keep both, and keep filtering the remaining rules | 0.00% / 0.00% | 0.77% / 0.19% |

Both sites have document rules with mixed selector lists. The Rust adapter returned no document-root match for the theme selector `:root, :host` and reset selector `html, :host`. The previous filter consequently removed the browser's one root match from each. The theme list supplies inherited variables such as --spacing, --text-sm and --default-font-family. The reset consumes inherited typography. Under the filter shadcn had 15 changed line heights; Obora had 31 changed font families, sizes and line heights, with the body falling from the Pretendard stack to Times New Roman. Keeping just those two lists on the browser's matcher recovered all four screens under 1%. This correction preserves selector-list specificity and the original cascade. It is scoped to document styles; shadow-host matching requires a separate fixture. Independent page captures include time-dependent content, so tiny residuals cannot all be assigned to CSS. Raw records include property transitions and mismatched selectors.

### SwiftUI stack

The line with the greatest error was the first wrapped paragraph line. In a 288 px center crop the SwiftUI right edge was x=210 and the GPUI edge x=197, with a 1 px difference in left edge. The other paragraph right edges were short by 10 and 11 px. The title and two-label row were short by 3 and 8 px. Both widths gave the same geometry.

The local SFUI font's optical-size axis defaults to 28. Pinning it to 28 reproduced the GPUI baseline. Varying only this axis in the same GPUI renderer moved the first paragraph right edge relative to SwiftUI by +8, +3, 0, −4 and −13 px at opsz 17, 20, 21, 22 and 28. At 21 the other two paragraph edges were 0 and −1 px, and the largest of all five right-edge errors was 2 px. This is an in-sample calibration for one font and scaffold. SwiftUI tracking of −0.6 px also nearly recreated the original GPUI widths. Geometry alone therefore does not identify the OS's exact font configuration. Naming the private system font explicitly caused a CoreText fallback to Times New Roman in the simulator and was discarded. At opsz 21, 91.18% / 91.25% of union ink still differed, compared with 93.40% / 93.38% originally.

### Reproduction

Use the locked dependencies and build both Rust executables from the preceding live-app-parity experiment. Run make-home.py to generate home.mjs in the scratch directory with the binaries and npm modules. Run node home.mjs WIDTH for each width; score.py home creates the tables and plates. For the independent source-tree drawing control run flow.mjs followed by score-flow.py. Run style.mjs on the style worker followed by score.py style. No public ports or credentials are needed.

On the Mac compile SwiftProbe.swift and run in the simulator as in gpui-native. Run optical.py with the temporary output directory, prepared GPUI study stage and local simulator SFUI.ttf. swift-score.py takes the output directory and the preceding live-app-parity native stage. All font instances stay local. The evidence directory contains raw counts, typography bands, and comparison plates.
