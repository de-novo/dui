# GTK inline child anchor (`flow.inline`)

Opt-in GTK 4.24.1 native pixel fixture for `flow.inline` (`Gtk.TextView.anchor` → `text-child-anchor`). This harness is never invoked on the default `dui` path.

| Question | Fixture and cause |
|---|---|
| Can the registry reproduce an inline anchored widget? | The authored source (`source.ui` and `authored.json`) creates an LTR `GtkTextView` containing `"Left "`, an anchored 24×12 `#ff0000` `GtkDrawingArea` (`chip`), and `" Right "`. `capture.py extract` walks the live `GtkTextBuffer` (`get_child_anchor`, `anchor.get_widgets`) and `view.get_direction()` to emit source-derived `runs` and `direction`. `lower.mjs` extracts `flow.inline` through `experiments/platform-style-rules/registry.mjs` and lowers it to `text-child-anchor`. `capture.py realize` builds a fresh `Gtk.TextView()` in a separate process with run order and direction from the lowered plan and attaches a fresh `chip` widget from `source.ui`. |
| Can the comparison detect a moved anchor and verify repeat stability? | `lower.mjs` emits three plans per `(width, scale)`: `target` (lowered `text-child-anchor`), `repeat` (identical repeat control plan), and `moved` (moved-anchor falsifier shifting `chip` from index 1 to index 2, after `" Right "`). `score.mjs` checks plan distinctness, pinned GTK `4.24.1`, full-frame PNG SHA-256 and `[width*scale, height*scale]` dimensions, `#ff0000` ink agreement with `bounds.chip`, flanking text ink, rightward shift of `chip` in `moved`, zero over-threshold pixels for `source` vs `target` and `target` vs `repeat` (exact repeat hash), and nonzero over-threshold pixels for `target` vs `moved`. |

`target` and `repeat` reuse only the shared `chip` widget template from `source.ui` and the shared CSS presentation (`#ffffff` background, `#000000` text, `DejaVu Sans` 16px, `#ff0000` chip). The registry carries `runs` and `direction`.

## Measured native result

GTK 4.24.1 rendered the LTR child-anchor fixture into Xvfb on November 30, 2026. All four width/scale combinations preserved the authored widget placement. The live buffer reported the anchor at character offset 5. Both the text iterator and the allocated widget measured `[35, 3, 24, 12]` logical pixels. Placing the anchor after the final text run moved it to offset 12 and rectangle `[87, 3, 24, 12]`.

| Viewport | Device scale | Source vs target | Target vs repeat | Target vs moved |
|---|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 840 |
| 390×844 | 2 | 0 | 0 | 3,160 |
| 1440×920 | 1 | 0 | 0 | 840 |
| 1440×920 | 2 | 0 | 0 | 3,160 |

Counts are device pixels differing by more than 20 in any RGBA channel. Source, target and repeat also had exactly equal PNG hashes in each case. The red widget filled its allocation, with text ink on both sides in the control and only to its left after the move. [Fixture report](evidence/report.json).

Each capture synchronized the GDK display, obtained the mapped GTK window's XID, and used `xwd -screen -id` to read that region of the X11 root drawable. The capture then requested an independent GSK Cairo snapshot. Across all 16 frames, all 33,079,200 X11 RGB pixels exactly matched the opaque snapshot pixels. The compressed XWD data, PNG, live widget observations, read operations and lowered plans are archived per case. Local replay reproduced the VM's two report hashes. This measures a single LTR fixture on a virtual X11 display. RTL shaping, cross-platform inline layout and physical display scanout remain unmeasured. [Display comparison](evidence/display.json).

The run used Linux 6.8.0-117-generic x86_64, Node 24.22.1, Ubuntu GTK package `4.24.1+ds-1`, and DejaVu Sans 16px. The loaded GTK library SHA-256 was `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`. The first setup command timed out during package configuration. After the package process finished, command `cmd_ygjdb1vzyvm2` completed the setup and measurement on the same small VM. The evidence archive was hash-verified locally before stop. [Host record](evidence/host.json).

To repeat the comparisons on the stored evidence, run both commands from this directory.

```sh
node score.mjs evidence
node verify-display.mjs evidence
```

## Lightweight local checks

Run locally without GTK, Xvfb, package installation, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-flow-inline/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-flow-inline/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-flow-inline -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh
sh -n experiments/style-wrapper-round2/gtk-flow-inline/run.sh
```

What these local checks verify:

- `lower.test.mjs`: `Gtk.TextView.anchor` extracts to `flow.inline` and lowers to `text-child-anchor` through `experiments/platform-style-rules/registry.mjs` with zero diagnostics; `moved` and the `repeat` control differ at the plan level (`fields.runs`, anchor index 1 vs 2, canonical JSON, SHA-256) while `target` and `repeat` match; no-op anchor moves and non-distinguishable flanking runs are rejected; cross-platform lowering to `web` records `inline-layout` and GTK's semantic loss detail.
- `score.test.mjs`: `diffFrames`, `measureAnchorInk`, `measureInlineTextInk`, and `scoreEvidence` pass on synthetic in-memory PNG fixtures and reject identical `moved` plan hashes, zero-diff `moved` pixels, drifted `repeat` frames, non-`4.24.1` GTK versions, missing anchor ink, and SHA-256 mismatches (using zero-dependency `../../renderer-geometry-visible/png.mjs`).
- `capture_test.py`: `source.ui` XML and `authored.json` agree; `extract_from_text_view` and `realize_into_text_view` round-trip through the real `lower.mjs` CLI using a lightweight fake text buffer stub (confirming `target` and `repeat` preserve offset 5 and runs while `moved` shifts the anchor to offset 12 without altering text or direction).

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with a `$work/repo` checkout containing this experiment, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/platform-style-rules`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
probe=experiments/style-wrapper-round2/gtk-flow-inline
sudo -n unshare --mount --propagation private sh "$work/repo/$probe/runtime.sh" "$work"
sh "$work/repo/$probe/run.sh" "$work"
```

The capture phases run in separate chroot Xvfb processes (`extract` writes `read.json`, host `lower.mjs` writes `lowered.json`, `realize` reads the run sequence from `lowered.json` and reuses the shared presentation, host `score.mjs` and `verify-display.mjs` write the two reports).
