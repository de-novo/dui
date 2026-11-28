# Full-frame scores for the hosted macOS windows

Owned directory: `experiments/style-wrapper-round2/macos-hosted/full-frame`. The frozen PNGs in `../evidence` were read and not rewritten. No window, simulator, or Boat capture.

## Method

`run.sh` checks for Apple M1 arm64, then `score.swift` decodes each frozen PNG with `NSBitmapImageRep`. Orientation changes only when the probe anchor requires a vertical flip. None did: every file stayed `png-row-0`. Straight alpha is flattened over white with the same formula as `../score.swift`. Comparisons are unshifted, pixel `(x, y)` against pixel `(x, y)`. A mismatch is a maximum absolute RGB channel delta above 20. Nonblank ink is any channel below 250. The crop is the plan crop in points times the measured width scale. The crop-excluded residual counts mismatches outside that rectangle. It dominates a row when that count is larger than the crop count. Reference is SwiftUI (`sourceDeclaration.values`). Candidate is AppKit (`plan.fields`). Repeats are pass `a` against pass `b`. Each negative is that engine's positive against its own negative. [results.json](results.json) holds the file names, sha256 values, sizes, and counts. Recomputed crop counts match `../evidence/results.json` on all 10 rows for the positive pair, both repeats, and both negatives (`cropAgreementFailures` 0).

## Raster

Scored on Apple M1 Pro, arm64, macOS 26.5.2 (25F84), Swift 6.3.3. The frozen capture environment is the same machine and OS; see [environment.txt](environment.txt) and `captureEnvironment` in the JSON. Every decoded bitmap is 8 bits per channel, 32 bits per pixel, `kCGColorSpaceSRGB`. All 40 files at a logical width share one physical size, and each sha256 matches the render record.

| Logical | Physical | Scale | Pixels | Files |
| --- | --- | --- | --- | --- |
| 390×844 | 780×1688 | 2 | 1,316,640 | 40 |
| 1440×920 | 2880×1840 | 2 | 5,299,200 | 40 |

`scaleY` equals `scale` on every file. The two widths produce the same difference counts. The extra canvas does not add mismatches.

## Rows

Counts are full-frame `deltaOver20`. They equal the crop. Residual `deltaOver20` and residual `deltaOver0` are 0. Outside the crop, both engines have 0 nonblank pixels. Reference and candidate repeats, including the negative repeats, are 0.

| Meaning | Full | Reference repeat | Candidate repeat | Negative reference | Negative candidate | Reference ink | Candidate ink |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `scroll.axis` | 0 | 0 | 0 | 11,520 | 11,520 | 11,520 | 11,520 |
| `control.edit` | 2,465 | 0 | 0 | 543 | 764 | 14,760 | 14,352 |
| `control.action` | 0 | 0 | 0 | 4,032 | 4,032 | 4,032 | 4,032 |
| `list.items` | 24,440 | 0 | 0 | 25,168 | 22,528 | 37,752 | 33,792 |
| `navigation.destination` | 59,052 | 0 | 0 | 45,613 | 42,088 | 46,461 | 29,073 |

Max channel delta is 0, 225, 0, 211, and 255 in that order. `deltaOver0` is 0, 3,084, 0, 24,440, and 59,955. Both engines have ink on every row.

No row is dominated by the rest of the window. The residual bounds are empty. Observed: every pixel outside the crop is blank on both engines, each channel at least 250, and the engines match exactly there. There is no unidentified paint in that region.

### `control.action`

The source button frame is 88×28 points, 9,856 physical pixels, and 0 of them are nonblank. The candidate frame is the same. The 4,032 nonblank pixels are the counter swatch on both engines. This capture has no label ink. It stays insufficient for a button pixel pass. The full-frame match is the swatch, not the label "Go".

## Plates

A cell is red where any source pixel has channel delta above 20, blue where any delta is above 0, and white where the block matches. Green is the crop. Orange would be the outside-crop bounds. No orange is drawn, because that set is empty. The same counts were measured at both widths.

![Full frame at 390](plate-full-390.png)

![Full frame at 1440](plate-full-1440.png)

The crop plates already show SwiftUI, AppKit, and the crop delta: [scroll 390](../evidence/plate-scroll.axis-390.png), [scroll 1440](../evidence/plate-scroll.axis-1440.png), [edit 390](../evidence/plate-control.edit-390.png), [edit 1440](../evidence/plate-control.edit-1440.png), [action 390](../evidence/plate-control.action-390.png), [action 1440](../evidence/plate-control.action-1440.png), [list 390](../evidence/plate-list.items-390.png), [list 1440](../evidence/plate-list.items-1440.png), [navigation 390](../evidence/plate-navigation.destination-390.png), [navigation 1440](../evidence/plate-navigation.destination-1440.png).
