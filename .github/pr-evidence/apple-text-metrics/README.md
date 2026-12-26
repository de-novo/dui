# Mac Catalyst attributed text

[Native facts](captures/samples.json) · [Full-window hashes](images.tsv) · [Metric comparisons](scores.tsv) · [30-point widths](fractions.tsv) · [Equivalences](findings.json)

The opt-in [TextKit host](Text.swift) draws attributed strings offscreen on Mac Catalyst. It loads the repository's Droid Sans Fallback in this process and checks the actual PostScript name and every required glyph. TextKit records glyph origins, baselines and used line rectangles separately from the input. GPUI exposes line geometry, so the comparison checks line origins, widths, heights, baselines and text along with both frames and every RGBA byte. No glyph positions are inferred from line widths.

| Declaration | Given | Doubled | Minimum visible changes on omission | Minimum visible changes on doubling |
| --- | ---: | ---: | ---: | ---: |
| fixedGlyphAdvance | 24 pt | 48 pt | 466 | 1,061 |
| paragraphSpacingBefore | 10 pt | 20 pt | 1,908 | 1,929 |

The two target declarations come from the UIKit converter. The string's explicit font family and size are model inputs. The 18-point root and 23-point local face provide separate measurements. The ordinary element-only metric helper sees the same declarations, with the sole text leaf detached for traversal and restored before any redraw. Removing the requested declaration from each alternative must recover the independently built omitted tree. The renderer must also recover the omitted picture and report.

Both widths (390×844 and 1440×920) and both densities (1× and 2×) pass for both amounts in ch, ex, cap, ic, lh and each root equivalent. That gives 20 distinct unit cases, 80 scores and 160 exact restorations of boxes, text, metrics and pixels. The [checker](check.mts) requires the complete set under the standard metric rules. The shared ledger records 20 equivalences under Mac Catalyst attributed text. These add zero direct captures. They give no credit to AppKit, iPhone or general iOS. The product renderer is unchanged.

## Failures retained

- The 15-point advance overlaps ink. The pictures differ by 47 pixels at 1× and 46 at 2×. Blue text differs by 889 and 1,778 pixels for the single line and by 1,320 and 2,634 for the paragraphs. These twelve full-window comparisons fail. No transfer curve or smoothing correction is applied.
- At 30 points the direct drawing agrees, but cap, ic, rex and rcap change the reported 150-point width by a floating-point step. All 16 failures remain in the report even though their pixels match.
- The separate UILabel font input adds fontLeading. The plain text gate rejects it. Missing faces, missing metric glyphs, a wrong root metric, incomplete or duplicated views and ineffective alternate or omission controls must also fail.

## Replay

Run `bash .github/pr-evidence/apple-text-metrics/replay.sh PATH_TO_DRAW_MODELS` at the repository root with the native-map WebAssembly tool built. The default run compiles the local Mac Catalyst executable and requires three identical captures per window and density. Add `--recorded` to redraw against the committed native captures.

Run `node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host mac-catalyst-attributed-text --metric-lengths --tool PATH_TO_DRAW_MODELS` to compare the complete set with the ledger. A property filter limits the report only. The checker always redraws all controls. Only a complete replay matching the archived scores, geometry diagnostics and full-window hashes may write the entries with `--proofs FILE`.

The [frame index](frames.tsv) identifies every decoded frame in the [390×844 1×](390x844-1x.mp4), [390×844 2×](390x844-2x.mp4), [1440×920 1×](1440x920-1x.mp4) and [1440×920 2×](1440x920-2x.mp4) clips. Each sequence shows GPUI before the declaration, the native original, GPUI with the matching local unit and GPUI with the doubled root unit. These are changes of input on one renderer revision. No simulator or iPhone result is implied.
