# GTK inline child anchor (`flow.inline`)

Opt-in GTK 4.24.1 native pixel fixture for `flow.inline` (`Gtk.TextView.anchor` → `text-child-anchor`). This harness is never invoked on the default `dui` path.

| Question | Fixture and cause |
|---|---|
| Can the registry reproduce an inline anchored widget? | The authored source (`source.ui` and `authored.json`) creates an LTR `GtkTextView` containing `"Left "`, an anchored 24×12 `#ff0000` `GtkDrawingArea` (`chip`), and `" Right "`. `capture.py extract` walks the live `GtkTextBuffer` (`get_child_anchor`, `anchor.get_widgets`) and `view.get_direction()` to emit source-derived `runs` and `direction`. `lower.mjs` extracts `flow.inline` through `experiments/platform-style-rules/registry.mjs` and lowers it to `text-child-anchor`. `capture.py realize` builds a fresh `Gtk.TextView()` in a separate process with run order and direction from the lowered plan and attaches a fresh `chip` widget from `source.ui`. |
| Can the comparison detect a moved anchor and verify repeat stability? | `lower.mjs` emits three plans per `(width, scale)`: `target` (lowered `text-child-anchor`), `repeat` (identical repeat control plan), and `moved` (moved-anchor falsifier shifting `chip` from index 1 to index 2, after `" Right "`). `score.mjs` checks plan distinctness, pinned GTK `4.24.1`, full-frame PNG SHA-256 and `[width*scale, height*scale]` dimensions, `#ff0000` ink agreement with `bounds.chip`, flanking text ink, rightward shift of `chip` in `moved`, zero over-threshold pixels for `source` vs `target` and `target` vs `repeat` (exact repeat hash), and nonzero over-threshold pixels for `target` vs `moved`. |

`target` and `repeat` reuse only the shared `chip` widget template from `source.ui` and the shared CSS presentation (`#ffffff` background, `#000000` text, `DejaVu Sans` 16px, `#ff0000` chip). The registry carries `runs` and `direction`.

## Status and what is unmeasured

**Prepared only — native GTK 4.24.1 pixels are unmeasured.** No `evidence/` directory or capture PNG is checked in, and no pixel parity claim is made here.

Unmeasured items (require an opt-in Linux x86_64 render machine with Ubuntu 26.10 GTK `4.24.1+ds-1`):

- Live GTK `4.24.1` import, `GtkBuilder` instantiation of `source.ui`, `GtkTextView` / `GtkTextBuffer` / `GtkTextChildAnchor` allocation, and Pango/Fontconfig shaping of `DejaVu Sans` 16px.
- Headless X11/Xvfb + GSK Cairo captures at `390×844` and `1440×920`, scales `1` and `2` (`source`, `target`, `repeat`, and `moved` — 16 frames total).
- Measured `bounds.chip`, `iterLocation`, `pangoFont`, `/proc/self/maps` `libgtk-4` library SHA-256, decoded device pixels, full-frame diff counts, and repeat PNG hashes.
- RTL direction rendering (`direction: "rtl"`) and cross-platform equivalence with CSS anonymous inline boxes (outside this single-source LTR fixture).
- No checklist or loss-cause document was updated.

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

The capture phases run in separate chroot Xvfb processes (`extract` writes `read.json`, host `lower.mjs` writes `lowered.json`, `realize` reads the run sequence from `lowered.json` and reuses the shared presentation, host `score.mjs` writes `report.json`).
