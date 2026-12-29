# GTK label ellipses

The reference is the archived `Gtk.Inscription:text-overflow` capture from GTK 4.24.1 on Ubuntu 26.10. The `gtk` comparison uses libadwaita 1.10.0 and the `gtk-default` comparison uses GTK's own theme. Both archives matched the measured controls tables. No new host capture was made.

## What moved

The host draws “A text that is longer than its room” with left alignment in a 120 × 18 box at (8, 8). Both looks use Adwaita Sans, 14.667 px, weight 400. GPUI loaded the archived regular face (SHA-256 `99566ad05665f7f4ecb64bac08d0170e88c59dca4e076060fd24cdb3e6ab396f`). The control clips both axes. GPUI kept the correct letters and placed the marker correctly. Line height and vertical position were unchanged by the fix. At the diagnostic contrast threshold the glyph rasterizers can differ by one row vertically, including for unchanged end and clip. The retained suffix followed the glyph immediately and ended early.

| Position | Kept before the marker | Kept after it | Old suffix x | New suffix x | New right edge |
| --- | --- | --- | ---: | ---: | ---: |
| Start | | r than its room | 20.688 | 28.067 | 128 |
| Middle | A text t | ts room | 69.828 | 75.763 | 128 |

Positions are logical pixels before device snapping. Only the advance following the marker grows, after rounding the preceding runs to layout units. This avoids a second cut at the right edge. The existing compact positions still apply outside the GTK conversions. The Rust layout tests also exercise a right-to-left paragraph. There is no archived RTL inscription for a host comparison.

## Pictures

Each triplet below shows the archived host, the integration base and the corrected GPUI picture in that order. These are original 2× light PNGs.

| Theme and position | Host | Before | GPUI |
| --- | --- | --- | --- |
| gtk start | ![host](gtk-start-host.png) | ![before](gtk-start-before.png) | ![after](gtk-start-gpui.png) |
| gtk middle | ![host](gtk-middle-host.png) | ![before](gtk-middle-before.png) | ![after](gtk-middle-gpui.png) |
| gtk end | ![host](gtk-end-host.png) | ![before](gtk-end-before.png) | ![after](gtk-end-gpui.png) |
| gtk clip | ![host](gtk-clip-host.png) | ![before](gtk-clip-before.png) | ![after](gtk-clip-gpui.png) |
| gtk-default start | ![host](gtk-default-start-host.png) | ![before](gtk-default-start-before.png) | ![after](gtk-default-start-gpui.png) |
| gtk-default middle | ![host](gtk-default-middle-host.png) | ![before](gtk-default-middle-before.png) | ![after](gtk-default-middle-gpui.png) |
| gtk-default end | ![host](gtk-default-end-host.png) | ![before](gtk-default-end-before.png) | ![after](gtk-default-end-gpui.png) |
| gtk-default clip | ![host](gtk-default-clip-host.png) | ![before](gtk-default-clip-before.png) | ![after](gtk-default-clip-gpui.png) |

The [390 × 844](gpui-390x844.png) and [1440 × 920](gpui-1440x920.png) GPUI draws group the expanded controls at their measured sizes. Left is light and right is dark. Each column shows start, middle, end and clip in Adwaita, then the same four in GTK's own theme. The host archive has individual controls only.

Each of the 32 individual controls on the two GPUI sheets has the same RGBA pixels as its standalone 1× draw. The [omission clip](omission.mp4) cycles through three source models per control. Removing `inlineTruncation` clips the text. Removing only `truncationPosition` gives the default end ellipsis. Restoring both shows start on the left and middle on the right. The top row uses Adwaita and the bottom row uses GTK's own theme.

## Results

The stock comparison went from 32 to 64 equal pictures out of 64. In all 32 corrected pictures the last column of ink now agrees with the archived host at the diagnostic threshold. Neither side painted outside the label. End and clip stayed byte-identical to the base. Omitting the position changed 863–2,771 pixels for start and 483–1,542 for middle. Explicit end matches the default, so omission of that position proves nothing. Omitting the marker changed 120–369 pixels for end.

Across the two complete 1× runs only 16 of 2,872 comparison records changed, all from different to equal. The unchanged comparator excludes the two scroll-view cases without a look on each host. The integrated comparison used `288422806d9b92465dae5f4c510780dcd9aa5ba5` with the overlap and fractional line height fixes. The [host verdicts](../../../adapters/render-gpui/fixtures/platform-verdicts.json) record both stages. Omitting `start` or `middle` before expanding the control changes its picture. Removing `start-flush` or `middle-flush` from the expanded part also changes the picture. This proves the original positions through the GTK controls and the flush positions through their text parts. It does not prove that compact spacing alone matches GTK.

| 1× archive | Equal | Near | Different | Text color | Limited | Omission and equivalence draws |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| gtk | 1,300 | 68 | 46 | 2 | 20 | 70 |
| gtk-default | 1,257 | 84 | 47 | 28 | 20 | 74 |

## Reproduce

Use the archived pictures and fonts under `target/gtk-host` and `target/gtk-default-host`. Build the Rust tools as described in [the comparison script](../../../adapters/render-gpui/scripts/compare-platform-pictures.mjs). Run the command below for each host and scale. To reproduce the omission check for the whole host, omit the filter and use `--proofs` with a scratch copy of the platform verdict file.

```sh
for host in gtk gtk-default; do
  for scale in 1 2; do
    out="target/ellipsis/$host-$scale"
    node adapters/render-gpui/scripts/compare-platform-pictures.mjs \
      --host "$host" --scale "$scale" --filter text-label-overflow \
      --json "$out.json" --out "$out"
  done
done
```

The main draw used `cb26a069d83c6a94a3fb3af9e31df013d323ab5e`. The base was `fb15ac9ef99982f052bb263b56c04c00e5e07639` with a draw binary from `c798dfa93` with the same rendering sources. All 64 PNGs and text reports agreed byte for byte across these draws. The corrected draw used `c3d12489135e387bd7ebc117407d9ff5d577fd83`.

[Measurements](measures.csv) give the stock verdicts and exact counts of differing RGBA pixels against the host, between the two GPUI results, and after removing one authored declaration before expanding the control again. A stock equal verdict permits different glyph rasterization. The bounds give the first and last x, then first and last y, for pixels whose red channel differs from the background by more than 28. This diagnostic does not affect any verdict. Outside counts include every pixel unlike the background beyond the measured label rectangle. The hashes cover the original PNG files.
