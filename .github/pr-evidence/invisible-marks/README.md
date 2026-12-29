# Visible text marks

The pictures come from the GTK style and Apple value hosts and the shared GPUI renderer. The renderer was built at `0f143cae3d6b41808252fa10f14e38509d084896`. The model conversion was built at `2056658a7`. No source input or matrix status was replaced with a screenshot.

## Results

- GTK had 11 equal comparisons and one near. All six at 2× were equal. At 1× the light spaces scene had nine differing pixels, five at the open box, two at the separator dot and two at the following line’s f. The default limit is eight. Removing the property changed all eight pictures of spaces and ignorables. The four LF cases stayed unchanged. No GTK case reported the property as unsupported.
- The eight Apple outputs matched the previous renderer byte for byte in decoded RGBA. Six were equal to the official host under the comparator. Both 1× iPhone pictures stayed near. Only the invisible switch had a visible effect.
- Of 150 single-character comparisons, 130 changed when the declaration was removed. LF and U+2029 account for the 20 unchanged samples. Keeping the marks reduced the absolute channel error in 126 cases. At 48 px, ZWNJ and ZWNBS had larger errors at both scales. The initial letter’s measured advance differs there (26.95 px in GPUI against 24.84 px in the host), shifting the whole box. The label faces also differ. These are partial results.

## Pictures

[390 × 844](gpui-390x844.png) and [1440 × 920](gpui-1440x920.png) are GPUI captures. Each stacks the six GTK model roots by flag, first light and then dark. Within each group the rows show spaces, ignorables and line breaks. Background and text colors come from the host facts. In the [six-second clip](marks.mp4) the same mobile models alternate between removing the declaration and keeping it. Each frame is a GPUI render. The LF case stays unchanged.

For each row of [comparisons.csv](comparisons.csv), the host folder contains three PNGs with the same stem. `official` is the archived host picture, `gpui` the expanded source model, and `removed` the same model with only `invisibleCharacterMarks` removed. Both GPUI runs use the same viewport, font environment, screen scale and output scale.

- `verdict` and `outside` are the comparison tool's verdict and differing pixels at its normal thresholds. An equal verdict does not mean byte equality.
- `rawWith` and `rawRemoved` count pixels with any differing RGBA channel against the host. `rawEffect` counts pixels changed by removing the property. `absoluteWith` and `absoluteRemoved` sum the absolute channel errors against the host. No mask, tolerance or exclusion applies to these raw columns.
- The three hashes are SHA-256 over decoded row-major RGBA bytes. `beforeVsAfter` compares the Apple pictures against the previous local GPUI binary, built before this work. The Apple archive contains light pictures only.
- `unrenderable` reports renderer diagnostics. TextKit control characters have no positive observed mark and remain explicitly unsupported. The two switches still convert independently.

## Discriminating samples

[probes.csv](probes.csv) uses archived GTK 4.24.1 / Pango 1.58 pictures from [marks.py](../../../scripts/platforms/gtk-host/marks.py). For each row, GPUI drew the same three characters (`a`, the indicated Unicode scalar, `b`) in the converted TextView and TextTag. The model uses the probe's white background, black ink, zero margins, size and viewport, with the archived Adwaita Sans font. Each render was repeated after removing just the property.

The host's combined flags reproduce the spaces flag for U+0020, U+0009, U+00A0 and U+2003, and the line-breaks flag for U+2028, LF and U+2029. This held in all 98 archived comparisons across the five Adwaita Sans sizes, Sans and Monospace at 18 px, and both scales. The return arrow belongs to U+2028 alone. See [official](line-separator@2x-official.png), [GPUI](line-separator@2x-gpui.png) and [removed](line-separator@2x-removed.png). A plain LF cannot prove a visible return arrow.

The probes also show ZWS, ZWNJ, ZWJ, WJ, ZWNBS, SHY, LRM and LRE in boxes. The two-column advance is 0.51446 em plus seven strokes. The third column adds 0.25723 em and one stroke. The measured stroke is 1/43 of the natural font height. The mark rectangles, tab stops and line breaks are independent of the label font. Other default ignorables, unmeasured separators and joiners in complex shaping contexts stay unresolved. The Unicode set used to detect gaps comes from [DerivedCoreProperties](https://www.unicode.org/Public/17.0.0/ucd/DerivedCoreProperties.txt).

Archive SHA-256 for the GTK probes

- `marks-1.json` — `dc7a3562ddd3278dc6565bd3abe2e4fa33bd87c032331b3b27c5212365c8e170`
- `marks-2.json` — `b6ef51f0fefdb3e261debb4f766156e4c43f7930ea74aad08e22f33260883d86`

## Reproduction

Place the archived host pictures in their usual target directories, including the GTK style fonts. Build the native map, expand_controls and draw-models, then run the stock comparison for each scale. The comparison needs no changes to proof files.

```sh
for scale in 1 2; do
  for host in gtk-styles uikit-values iphone-values; do
    filter=text-marks
    if [ "$host" = gtk-styles ]; then filter=style-marks; fi
    out="target/marks-$host-$scale"
    node adapters/render-gpui/scripts/compare-platform-pictures.mjs \
      --host "$host" --filter "$filter" --scale "$scale" --out "$out" --json "$out.json"
  done
done
```

For the removal runs, delete the one mark declaration in each expanded model's style arrays. Reuse its row in `dui.tsv` with the new input and output paths. The GTK and iPhone jobs use the comparator's plain-glyph binary, and GTK sets `DUI_DRAW_FONTS` to the archived style fonts. Compare the decoded PNGs byte for byte.
