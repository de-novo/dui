# GTK layout overlay (`layout.overlay`)

Opt-in GTK 4.24.1 native pixel fixture for `layout.overlay` (`Gtk.Overlay` → `overlay-child` with neutral fields `children`, `alignment`, `offsets`, `childClip`). Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG decoder in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce a `GtkOverlay` with distinct overlapping opaque children independently? | [source.ui](source.ui) authors `overlay-primary` (`GtkOverlay`, `halign=start`, `valign=start`, `overflow=visible`) with a `120×80` main child (`base` `#1f4e79`, `fill`) and two overlapping opaque overlay children: `mid` (`64×44` `#ff0000`, `topStart`, `margin-start=18`, `margin-top=14`) and `front` (`52×36` `#00ff00`, `bottomEnd`, `margin-end=22`, `margin-bottom=16`), both `measure=false` and `clip-overlay=false`. `capture.py extract` reads the live main child, widget paint order (`get_first_child`/`get_next_sibling`), per-child alignments, widget margins, `overflow`, `get_measure_overlay`, and `get_clip_overlay`. `lower.mjs` extracts `layout.overlay` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`diagnostics: []`) and lowers it to `overlay-child`. `capture.py realize` runs in a separate process without reading `source.ui`, creating fresh `Gtk.Overlay` and `Gtk.DrawingArea` instances from `lowered.json` and child templates in [authored.json](authored.json). |
| Does occlusion discriminate overlay paint order when all allocations stay identical? | Yes. `lower.mjs` emits `reordered`, changing only `fields.children` from `["base", "mid", "front"]` to `["base", "front", "mid"]` while keeping `alignment`, `offsets`, and `childClip` identical. GTK allocates identical `overlayBounds` (`[0, 0, 120, 80]`) and identical child rectangles (`base [0, 0, 120, 80]`, `mid [18, 14, 64, 44]`, `front [46, 28, 52, 36]`), while every pixel of the `36×30` overlap `[46, 28, 36, 30]` flips from `#00ff00` (`front`) to `#ff0000` (`mid`). Full-frame diffs are exactly `1,080` device pixels at scale 1 and `4,320` at scale 2. |
| Do `alignment` and `offsets` controls shift child placement and overlap? | Yes. `lower.mjs` emits `shifted`, changing `front` from `bottomEnd` (`end: 22, bottom: 16`) to `topEnd` (`top: 8, end: 6`). `front` moves from `[46, 28, 52, 36]` to `[62, 8, 52, 36]`, shrinking `mid ∩ front` from `[46, 28, 36, 30]` (`1,080` logical px) to `[62, 14, 20, 30]` (`600` logical px). Full-frame diffs are exactly `2,592` device pixels at scale 1 and `10,368` at scale 2. |
| How does `Gtk.Overlay` `measure-overlay` (`false` vs `true`) discriminate parent natural-size semantics? | `source.ui` pairs `overlay-measure-false` and `overlay-measure-true`, both with main child `base` (`120×80`, `fill`), larger overlay `wide` (`180×36` `#e6007a`, `topStart`, `margin-top=68`, total measured requirement `180×104`), and corner overlay `anchor` (`28×20` `#ffaa00`, `bottomEnd`, `margin-end=6`, `margin-bottom=6`), differing only in `wide`'s `GtkOverlayLayoutChild:measure` (`false` vs `true`). With `measure=false`, `overlay.measure()` and `overlayBounds` remain `120×80`, `base` stays `[0, 0, 120, 80]`, `anchor` sits at `[86, 54, 28, 20]`, and `wide` paints unclipped at `[0, 68, 180, 36]` outside `overlayBounds`. With `measure=true`, live extraction emits `measureOverlay: ["wide"]`, which `registry.mjs` strips out of neutral `fields` into `source.residual` with diagnostic `platform-specific-field` (and cross-platform lowering to `web` produces `positioned-box`, `platformFields: {}`, and `check-platform-semantics` carrying GTK's loss string `"The main child is measured. Overlay children can be marked not to affect measurement, which is not CSS absolute positioning."`). `overlay.measure()` and `overlayBounds` expand to `180×104`, `base` expands to `[0, 0, 180, 104]`, and `anchor` shifts `+60/+24` to `[146, 78, 28, 20]`. Dropping `platformFields` (`measure-dropped`) collapses back to `measure-false-source` (`0` differing pixels, `5,200` / `20,800` differing pixels vs `measure-true-source`); replaying `platformFields.measureOverlay` (`measure-replayed`) recovers `measure-true-source` with `0` differing pixels. |

## Measured native result

GTK 4.24.1 rendered all 9 modes (`source`, `target`, `repeat`, `reordered`, `shifted`, `measure-false-source`, `measure-true-source`, `measure-dropped`, `measure-replayed`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`36` frames, `74,428,200` device pixels). Every frame's live `overlay.measure()`, `overlayBounds`, per-child `compute_bounds()`, full-frame decoded pixels, and overlap occlusion winners matched independent expectations with `0` unexpected pixels.

| Mode | Measure (`H × V`) | Overlay bounds (logical) | Child bounds (logical) | Overlap region & top winner |
|---|---|---|---|---|
| `source`, `target`, `repeat` | `120 × 80` | `[0, 0, 120, 80]` | `base [0, 0, 120, 80]`, `mid [18, 14, 64, 44]`, `front [46, 28, 52, 36]` | `[46, 28, 36, 30]` (`1,080` px) → `front` (`#00ff00`) |
| `reordered` (layer-order control) | `120 × 80` | `[0, 0, 120, 80]` | `base [0, 0, 120, 80]`, `front [46, 28, 52, 36]`, `mid [18, 14, 64, 44]` | `[46, 28, 36, 30]` (`1,080` px) → `mid` (`#ff0000`) |
| `shifted` (alignment/offset control) | `120 × 80` | `[0, 0, 120, 80]` | `base [0, 0, 120, 80]`, `mid [18, 14, 64, 44]`, `front [62, 8, 52, 36]` | `[62, 14, 20, 30]` (`600` px) → `front` (`#00ff00`) |
| `measure-false-source`, `measure-dropped` | `120 × 80` | `[0, 0, 120, 80]` | `base [0, 0, 120, 80]`, `wide [0, 68, 180, 36]`, `anchor [86, 54, 28, 20]` | `[86, 68, 28, 6]` (`168` px) → `anchor` (`#ffaa00`) |
| `measure-true-source`, `measure-replayed` | `180 × 104` | `[0, 0, 180, 104]` | `base [0, 0, 180, 104]`, `wide [0, 68, 180, 36]`, `anchor [146, 78, 28, 20]` | `[146, 78, 28, 20]` (`560` px) → `anchor` (`#ffaa00`) |

| Viewport | Scale | Source vs target | Target vs repeat | Target vs reordered | Target vs shifted | Measure true vs false | Measure true vs dropped | Measure dropped vs false | Measure true vs replayed | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 1,080 | 2,592 | 5,200 | 5,200 | 0 | 0 | 0 |
| 390×844 | 2 | 0 | 0 | 4,320 | 10,368 | 20,800 | 20,800 | 0 | 0 | 0 |
| 1440×920 | 1 | 0 | 0 | 1,080 | 2,592 | 5,200 | 5,200 | 0 | 0 | 0 |
| 1440×920 | 2 | 0 | 0 | 4,320 | 10,368 | 20,800 | 20,800 | 0 | 0 | 0 |

Counts are full-frame device pixels differing by more than 20 in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, and `repeat` had byte-identical PNG SHA-256 hashes; `measure-false-source` and `measure-dropped` had byte-identical PNG SHA-256 hashes; and `measure-true-source` and `measure-replayed` had byte-identical PNG SHA-256 hashes. Across all 36 frames (`74,428,200` device pixels), mapped-window X11 root drawable readbacks (`xwd -silent -nobdrs -screen -id <xid>`) matched the independent GSK Cairo PNG snapshots with `0` RGB/alpha differences.

## Scope: verified vs unmeasured & field gaps

- **Verified**: GTK 4.24.1 `GtkOverlay` main child (`fill`) plus two overlapping opaque overlay children (`topStart` and `bottomEnd` with widget margins), fresh-process registry round-trip (`Gtk.Overlay` → `overlay-child`) and repeat stability, single-variable overlay layer reordering (`["base", "mid", "front"]` → `["base", "front", "mid"]`) proving occlusion discriminates paint order with identical allocations, alignment and offset shift control (`bottomEnd` → `topEnd` and margin change), `measure-overlay` `false` vs `true` on a larger overlay child (`180×36` at `margin-top=68`, total `180×104` > main `120×80`) showing parent `measure()` and allocation expansion plus neutral residual stripping (`platform-specific-field`, cross-platform `web` `check-platform-semantics`), full-frame GSK Cairo PNG pixels, and mapped X11 root readbacks (`xwd`) on Xvfb at `390×844` and `1440×920`, scales `1` and `2`.
- **Unmeasured / explicit field gaps**:
  - **Clipping (`childClip="bounds"`, `GtkOverlay:clip-overlay=true`, `GtkWidget:overflow=hidden`)**: Untested. Only default unclipped `childClip="visible"` (`overflow=visible`, `clip-overlay=false`) is extracted, lowered, realized, and measured (`realize_into_overlay` explicitly rejects `childClip != "visible"`). Per-overlay clipping (`set_clip_overlay(True)`) vs container `overflow=hidden` remains unmeasured.
  - **Field-shape divergence on `alignment` and `offsets`**: Prior iOS/Android/macOS fixtures used a single container-level `alignment` string and signed `{x, y}` offsets, whereas GTK `GtkOverlay` sets `halign`/`valign` and non-negative edge margins (`margin-start`, `margin-top`, `margin-end`, `margin-bottom`) per child widget. This fixture therefore records per-child maps (`alignment: { id -> token }`, `offsets: { id -> { start, top, end, bottom } }`); cross-platform lowering does not yet normalize these shapes.
  - **Custom positioning & negative origins**: `GtkOverlay::get-child-position` signal handlers, `GtkScrolledWindow` main-child content-relative overlays, and negative-origin overlays (requiring transforms or `get-child-position`) are unmeasured.
  - **Cross-platform & other visual axes**: Cross-platform rendering in CSS `position:absolute`, SwiftUI `ZStack`, or Compose `Box` (only registry lowering output and loss diagnostics are verified here), RTL `margin-start`/`margin-end` mirroring, semi-transparent compositing, constrained viewports smaller than the overlay, and physical display scanout (`0` physical display samples acquired; physical display remains unmeasured).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: ff5e6b45742c8bd98a91bc4d4cc891f171d385d1cdd6b324c0745078feea0cbf`)
- [Display comparison](evidence/display.json) (`sha256: ab8dacf18c68e54667d9fc8278a5e9a48663c3d680e35cc66c7454587c386ee5`)
- [Host record](evidence/host.json)
- [SHA-256 manifest](SHA256SUMS)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.90` → `293.78` included VM hours remaining). Isolated Ubuntu 26.10 (`stonking`) runtime (`cmd_jxlvkmxir8ve` timed out at 300s while chroot dpkg unpacked dependencies; `cmd_3xvksbi5wsag` waited for dpkg completion and finished `fonts-dejavu-core` and `x11-apps` with exit 0) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1`, `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_vkwneuv1xyjx` exited 0 (`2026-11-30T06:10:50.734Z`–`2026-11-30T06:11:05.433Z`). Retrieved archive (`81,934` bytes, `cmd_hqxqupnopfkg`) matched SHA-256 `425d99e67aed5c22d453229a3bcdae7de92c92ca91bd4583f715a7d193bb0a49`. Clean unforced stop `stop_45ca76aa0104665a` completed at `2026-11-30T06:11:49.897Z` with verified snapshot `2026-11-30T06:11:49.830Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-layout-overlay/score.mjs \
    experiments/style-wrapper-round2/gtk-layout-overlay/evidence
node experiments/style-wrapper-round2/gtk-layout-overlay/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-layout-overlay/evidence
```

Verify the archived inputs, raw XWD readbacks, GTK observations, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-layout-overlay/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-layout-overlay/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-layout-overlay -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-layout-overlay/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-layout-overlay/run.sh" "$work"
```
