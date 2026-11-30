# GTK layout axis (`layout.axis`)

Opt-in GTK 4.24.1 native pixel fixture for `layout.axis` (`Gtk.Box.orientation` → `box-allocate` with neutral fields `axis`, `children`, `spacing`). Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG decoder in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce a horizontal `GtkBox` independently? | [source.ui](source.ui) authors a horizontal `GtkBox` (`axis-box`, `orientation=horizontal`, `spacing=10`, `homogeneous=false`, `halign=start`, `valign=start`) with three distinguishable `GtkDrawingArea` children (`first` 24×14 `#ff0000`, `second` 56×20 `#00ff00`, `third` 32×28 `#0000ff`, each `halign=start`, `valign=start`). `capture.py extract` reads `get_orientation()`, child sequence, `get_spacing()`, and `get_homogeneous()` from the live mapped box. `lower.mjs` extracts `layout.axis` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`diagnostics: []`) and lowers it to `box-allocate`. `capture.py realize` runs in a separate process without reading `source.ui`, creating fresh `Gtk.Box` and `Gtk.DrawingArea` instances from `lowered.json` and [authored.json](authored.json). |
| Does flipping only `axis` (`horizontal` → `vertical`) move the children predictably? | Yes. `lower.mjs` emits `flipped`, changing only `fields.axis` from `"horizontal"` to `"vertical"` while preserving `children` and `spacing`. `first` stays anchored at `[0, 0, 24, 14]`; `second` moves from `[34, 0, 56, 20]` to `[0, 24, 56, 20]`; `third` moves from `[100, 0, 32, 28]` to `[0, 54, 32, 28]`; box bounds change from `[0, 0, 132, 28]` to `[0, 0, 56, 82]`. Full-frame pixel diffs are exactly `4,032` device pixels at scale 1 and `16,128` at scale 2. |
| What happens to `homogeneous=true` under neutral lowering? | `source.ui` includes a second authored horizontal box (`axis-box-homogeneous`) differing only in `homogeneous=true`. Live extraction emits `homogeneous: true`, which `registry.mjs` strips out of neutral `fields` into `source.residual` with diagnostic `platform-specific-field` (and cross-platform lowering to `web` produces `flex-layout`, `platformFields: {}`, and `check-platform-semantics` carrying GTK's loss string `"Orientation and spacing set the axis. Homogeneous allocation is not flex-basis or flex-shrink."`). Dropping `platformFields` (`homogeneous-dropped`) collapses the layout to the non-homogeneous `target` (`0` differing pixels vs `target`, `2,632` / `10,528` differing pixels vs `homogeneous-source`, shrinking box width `188 → 132` and shifting `second` `66 → 34` and `third` `132 → 100`). Restoring only `platformFields.homogeneous=true` (`homogeneous-replayed`) recovers `homogeneous-source` with `0` differing pixels. |

## Measured native result

GTK 4.24.1 rendered all 7 modes (`source`, `target`, `repeat`, `flipped`, `homogeneous-source`, `homogeneous-dropped`, `homogeneous-replayed`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`28` frames, `57,888,600` device pixels). Every frame's actual GTK box allocation (`boxBounds`), per-child allocations (`bounds`), and decoded pixel bounding boxes matched the independent geometric expectation with `0` unexpected pixels.

| Mode | Axis | Homogeneous | Box bounds (logical) | `first` (`#ff0000`) | `second` (`#00ff00`) | `third` (`#0000ff`) |
|---|---|---|----|---|---|---|
| `source`, `target`, `repeat`, `homogeneous-dropped` | `horizontal` | `false` | `[0, 0, 132, 28]` | `[0, 0, 24, 14]` | `[34, 0, 56, 20]` | `[100, 0, 32, 28]` |
| `flipped` (axis-only falsifier) | `vertical` | `false` | `[0, 0, 56, 82]` | `[0, 0, 24, 14]` | `[0, 24, 56, 20]` | `[0, 54, 32, 28]` |
| `homogeneous-source`, `homogeneous-replayed` | `horizontal` | `true` | `[0, 0, 188, 28]` | `[0, 0, 24, 14]` | `[66, 0, 56, 20]` | `[132, 0, 32, 28]` |

| Viewport | Scale | Source vs target | Target vs repeat | Target vs flipped | Hom. source vs dropped | Hom. dropped vs target | Hom. source vs replayed | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 4,032 | 2,632 | 0 | 0 | 0 |
| 390×844 | 2 | 0 | 0 | 16,128 | 10,528 | 0 | 0 | 0 |
| 1440×920 | 1 | 0 | 0 | 4,032 | 2,632 | 0 | 0 | 0 |
| 1440×920 | 2 | 0 | 0 | 16,128 | 10,528 | 0 | 0 | 0 |

Counts are full-frame device pixels differing by more than 20 in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, `repeat`, and `homogeneous-dropped` had byte-identical PNG SHA-256 hashes, and `homogeneous-source` and `homogeneous-replayed` had byte-identical PNG SHA-256 hashes. Across all 28 frames (`57,888,600` device pixels), mapped-window X11 root drawable readbacks (`xwd -silent -nobdrs -screen -id <xid>`) matched the independent GSK Cairo PNG snapshots with `0` RGB/alpha differences.

## Scope: measured vs unmeasured

- **Measured**: GTK 4.24.1 `GtkBox` horizontal allocation (`spacing=10`, `homogeneous=false`), fresh-process lowering round-trip (`target`) and repeat stability (`repeat`), single-variable axis flip (`horizontal` → `vertical`), single-variable `homogeneous=true` slot allocation loss (`homogeneous-source` vs `homogeneous-dropped` vs `homogeneous-replayed`) with `halign=start`, `valign=start`, actual widget bounds (`compute_bounds`), decoded PNG pixel boxes, and mapped X11 root readbacks (`xwd`) on Xvfb at `390×844` and `1440×920`, scales `1` and `2`.
- **Unmeasured**: Cross-platform rendering in CSS flexbox (`flex-basis`, `flex-shrink`, `flex-grow`), child `halign=fill` / `hexpand=true` stretching inside homogeneous slots, constrained-viewport shrinking (where total child width exceeds viewport width), vertical homogeneous boxes, RTL horizontal `GtkBox` reversal, and physical display scanout (0 physical display samples acquired).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: d02838fb9ca08829612a13b64f89d8b6ba2c315d75b69e73afadfa965dc0608e`)
- [Display comparison](evidence/display.json) (`sha256: c6ac51da02d2e99fc44b779f9b69074d04a6e1b49405fbc08e5908a9cec0c7d7`)
- [Host record](evidence/host.json)
- [SHA-256 manifest](SHA256SUMS)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.99` → `293.97` included VM hours remaining). Isolated Ubuntu 26.10 (`stonking`) runtime (`cmd_wrrzlpqxlg0e`, exit 0) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1`, `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, and `x11-apps 7.7+11build4`. Measured command `cmd_swwtilnxlq2l` exited 0 (`2026-11-30T05:30:06.586Z`–`2026-11-30T05:30:18.702Z`). Retrieved archive (`48,053` bytes) matched SHA-256 `e7495eada946a7c3555242726b4693b08309d1a7a91a135cd16dddfe50cf901b`. Clean unforced stop `stop_7e9c47ab76dfd04c` completed at `2026-11-30T05:30:51.184Z` with verified snapshot `2026-11-30T05:30:51.097Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-layout-axis/score.mjs \
    experiments/style-wrapper-round2/gtk-layout-axis/evidence
node experiments/style-wrapper-round2/gtk-layout-axis/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-layout-axis/evidence
```

Verify the archived inputs, raw XWD readbacks, GTK observations, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-layout-axis/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-layout-axis/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-layout-axis -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-layout-axis/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-layout-axis/run.sh" "$work"
```
