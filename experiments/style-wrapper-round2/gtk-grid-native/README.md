# GTK grid native placement

GTK 4.14.5 produced an exploratory native baseline for `layout.grid`. The GTK 4.24.1 checklist item remains open.

The image on Boat `bx_b2433yv3` (`dui-render-forms`, small) has GTK 4.14.5. `evidence/pinned-gate.json` records `matchesPinnedGtk: false`, `canBuildPinned: false`, and `sourceBuildStarted: false`. The blocker is glib 2.80.0, which is below 2.89.3 and `GLIB_VERSION_2_90`. The host also reported Pango 1.52.1 and cairo 1.18.0. The recorded version inventory left the introspection, Wayland protocols and GStreamer entries unmeasured. No source build was started.

## What was compared

`probe.py extract` reads `Gtk.Grid.query_child` and `compute_bounds` after a realized grid. Those measured column widths, not the stimulus size requests, become the neutral fact. `lower.mjs` lowers that fact through the existing registry to a distinct `grid-attach` target. The same-platform copy keeps placement, row height, background, and spacing as platform fields. A web `display:grid` declaration is withheld in `evidence/withheld-css.json` (`unconverted-css-declaration` on `tracks` and `spans`) and is not drawn.

The intentional change sets the `span` child’s span and attach width from 2 to 1. Canonical hashes differ:

| fixture | sha256 |
| --- | --- |
| neutral fact | `38bf1e6a3946b38f6aa40f0558394966573c30584476c49e18cd5b6ee3345937` |
| target | `e1aee69756141d0e096308db6b89008085a014bfcde3471b10ffb3ac9c156004` |
| changed | `b5c8123c422b264f9ec91a20d317f6928b94f772bde2b0a15bfa2d45975a3228` |

Measured placement at both viewports: columns 40 and 60, row height 18. `query_child` returned `span` at column 0 row 0 width 2 height 1, `b` at 0,1,1,1, and `c` at 1,1,1,1. The changed arm’s `span` allocation width is 40; the target arm’s is 100.

## Pixels

Cells are painted with `Gtk.Snapshot.append_color`. `DrawingArea.set_draw_func` needs a `cairo.Context` converter from `python3-gi-cairo`, which this image does not load. GTK itself imported, so no package install was required. Backend `x11`, display `:0`, `GSK_RENDERER=cairo`, renderer `CairoRenderer`. `xvfb-run` was not on `PATH`; the sandbox already had display `:0`.

`get_scale_factor()` was 1 and 2. Offscreen textures are logical size times that factor. Scale 2 is 780×1688 and 2880×1840, not a second copy of the scale-1 bytes.

Scoring is full-frame, every pixel, channel threshold 20, one repeat of the target arm. No subsample.

| scale | viewport | texture | samples | over threshold | max channel | repeat over |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 390×844 | 390×844 | 329160 | 1080 | 197 | 0 |
| 1 | 1440×920 | 1440×920 | 1324800 | 1080 | 197 | 0 |
| 2 | 390×844 | 780×1688 | 1316640 | 4320 | 197 | 0 |
| 2 | 1440×920 | 2880×1840 | 5299200 | 4320 | 197 | 0 |

At scale 1 the captured source and lowered target also have identical decoded RGBA bytes at both widths. The source was captured at scale 1 only. The changed fixture adjusts both the neutral span and the GTK attachment width. This checks their shared effect on placement.

Scored frames 4. Scored samples 8269800. The differing rectangle is the 60×18 logical region the span no longer covers (1080 pixels at scale 1, 4320 at scale 2). Allocation ink agrees for `span`, `b`, and `c` on both arms: every pixel inside the rounded allocation matches that child’s color, and none of that color is outside it.

`evidence/report.json` records `role: exploratory-baseline`, `pinned4241: false`, `ok: true` for this 4.14.5 baseline only.

## Commands

Install the locked PNG decoder with `npm ci --ignore-scripts --prefix experiments/style-wrapper-round2`. The published scorer uses pngjs. Replaying the stored frames reproduced the original report byte for byte. Run native capture from a scratch copy, because it regenerates the evidence directory. On the VM, from the extracted tree, the final run was `bash experiments/style-wrapper-round2/gtk-grid-native/run.sh` (inner clock 2026-11-29T23:27:10Z to 2026-11-29T23:27:13Z):

```
node --test lower.test.mjs gate.test.mjs score.test.mjs
GDK_SCALE=1 python3 probe.py extract --scale 1
node lower.mjs
GDK_SCALE=1 python3 probe.py realize --scale 1
GDK_SCALE=2 python3 probe.py realize --scale 2
node score.mjs
```

Node tests: 9 pass, 0 fail (Node v24.22.1). Python 3.12.3. Ubuntu 24.04.4. GTK 4.14.5, glib 2.80.0, pango 1.52.1, cairo 1.18.0.

## Boat

Resume was already logged at 2026-11-29T23:19:21Z (`--no-env --ttl 1800`, next start dollars 0). Stop `stop_611880a6032dbe39` completed unforced at 2026-11-29T23:28:47.968Z. Snapshot status `completed`, verified 2026-11-29T23:28:47.879Z. `url` and `desktopUrl` were null. Inbound stayed `boat-only` (`network.status` was `pending` at the stop read). The run directory was `/tmp/dui-gtk-grid`, which Boat does not keep in the snapshot; the evidence copy is this directory. No other VM was started.
