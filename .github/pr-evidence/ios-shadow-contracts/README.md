# iOS shadow converter evidence

The offline native mapper now distinguishes view bounds from composited alpha. These are GPUI pictures of validated source models. There is no iOS device capture or new renderer coverage here.

| Viewport | Previous converter | Corrected converter | Opacity omitted | GPUI clip | macOS CALayer control |
|---|---|---|---|---|---|
| 390 × 844 | [Before](390x844/before.png) | [After](390x844/after.png) | [Omit](390x844/omit.png) | [6 seconds](390x844/compare.mp4) | [Core Animation](390x844/macos.png) |
| 1440 × 920 | [Before](1440x920/before.png) | [After](1440x920/after.png) | [Omit](1440x920/omit.png) | [6 seconds](1440x920/compare.mp4) | [Core Animation](1440x920/macos.png) |

Each clip holds four full GPUI captures for 1.5 seconds each in the order before, after, omit, after. Verification decodes all 60 frames, checks the dimensions and duration, and compares the midpoint of each hold to the three original images. Both after frames must be closest to the after image. No image is retouched.

## Source and expected behavior

Xcode's iOS 26.5 SDK supplies the contracts. The measured layer control uses the matching macOS 26.5 header.

- [UIShadowProperties](https://developer.apple.com/documentation/uikit/uishadowproperties-c.class?language=objc), UIKit/UIShadowProperties.h lines 20–35, SHA-256 `d34b4b9a00c4ab57de1924268e63607fedf9d83e8c156a4755e9e6c6b782ecd9`. Defaults are black, opacity zero, zero offset and radius. A nil path uses the view bounds.
- [CALayer](https://developer.apple.com/documentation/quartzcore/calayer/shadowpath), QuartzCore/CALayer.h lines 697–724, SHA-256 `9a3691abc0483baad8927f70a5c64256c2ea9d218d19cdd692956e7cff37dba7`. Defaults are opaque black, opacity zero, offset (0, −3) and radius 3. A nil path takes the layer's composited alpha. A supplied path uses nonzero winding.

[Phone facts](390x844/facts.json) and [desktop facts](1440x920/facts.json) record each ordered input, including both path assignments. The labels and two columns are fixture layout. Each shadow has opacity 0.74 unless the control removes that assignment. The model uses blur twice the supplied radius. [Pixel counts](pixels.tsv) compare corresponding RGBA pixels in each frame rectangle plus 12 pixels on every side, clear of the captions. A changed channel counts the pixel once, with no tolerance. Counts describe these crops, not a similarity score.

| Row | Expected control | Observed in both sizes |
|---|---|---|
| 01 | Omit offset and radius | UIKit matches row 02. CALayer keeps its offset and blur. |
| 02 | Supply zeros | Both opaque boxes hide the unshifted sharp shadow. Removing opacity makes no visible change. |
| 03 | Offset (10, 8), radius 4 | Both cast below and to the right. UIKit uses a box, CALayer uses a drop-shadow filter. |
| 04 | Explicit triangle extending outside the box | Both use the path. Neither changed from the earlier converter. |
| 05 | Assign the same triangle, then nil | Both match row 03 exactly. The earlier converter reported two failed path reads per sheet. The corrected models and GPUI reports have no unresolved entries. |
| 06 | Fill alpha 128/255 | UIKit casts from the box. CALayer follows the partially transparent image. |
| 07 | A clear parent with two opaque children | UIKit has a continuous exterior shadow. The CALayer shadow has a gap. |

All 14 CALayer before/after crops are identical. The independent macOS control reads just the page and CALayer facts into a Metal texture through CARenderer without an app or window. Its left column and captions are intentionally absent. It confirms geometry including the reset. GPUI and Core Animation differ in blur and color, as recorded in the last column. **Transparent UIKit interiors remain unverified.** GPUI cuts ordinary outer shadows out beneath the box. The controls establish the exterior silhouette only.

## Converter and omission checks

The same serialized input batch is sent to each Rust/Wasm converter and its matching JavaScript shell. The baseline is `12d0d7862062f9cbc6e221713edbc33e04aaf7eb`. The geometry pin is `8792ab23351f6e44887ea4083f3a07d4a3085c29`. The filter correction is `13b27fc13b7c1816623047533fbaaf49fc951e8f`. The last two yield identical model and PNG hashes for these geometry sheets. The existing draw-models host calls SourceModel::from_json before painting.

A separate composite test exposed an existing collision. A CALayer alpha shadow could replace a contrast filter or be replaced by it. Even a disabled layer shadow could write an empty filter over contrast. The ordered converter now keeps the active operations in declaration order. The Apple tests exercise both orders with absent, nil, explicit and reset paths, and opacity zero or 0.5. They check the resulting operations as well as diagnostics. No filter is synthesized for a UIKit bounds shadow.

The ordinary native-input gate finds a changed accepted value for all 5,725 linked spellings, including 3,735 aliases. Counting each registered destination separately gives 13,172 observed of 14,557 links in the standard corpus, leaving 1,385 without a witness there. The [30 additional omissions](pairs.tsv) use rows 03–05 with a non-default color and remove one fact at a time. They add nine distinct links, leaving 1,376 in the combined corpus. These are corpus-specific counts. A missing witness alone does not establish a defect.

Of the 50 shadow links, 24 have direct witnesses and [26 remain unobserved](shadow-residual.tsv). The earlier 22 are other fields in the same group or constant zero spread. Four more are the UIKit color, offset, opacity and radius routes to filter. Corrected UIKit shadows use box properties with or without a path. The registry destinations and generated matrix are unchanged.

## Replay

Run from the evidence commit at the repository root with dependencies installed. The recorded host used Apple M5 Pro, macOS 26.5, Rust 1.100.1 with wasm32-unknown-unknown, Node 26.13.1, Python 3, Xcode and FFmpeg 9.0.1. The script requires the git objects for the three revisions and a new scratch directory. It exports source files from git, builds converters in isolated targets and uses the same local headless host for all frames.

```sh
proof=.github/pr-evidence/ios-shadow-contracts
(cd "$proof" && shasum -a 256 -c SHA256SUMS)
out="$(mktemp -d)/replay"
nice -n 10 bash "$proof/replay.sh" "$out"
```

[Replay hashes](replay.sha256) include the generated models, raw inputs, graphics, clips and full residual tables. Different text systems, GPUs or codecs may change media hashes. Keep those differences visible. The replay uses a temporary source export to log the existing coverage comparator's accepted destinations without changing the checkout or relaxing its negative controls.
