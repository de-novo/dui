# GTK RTL inline child anchor (`flow.inline`)

Opt-in GTK 4.24.1 native pixel fixture for RTL `flow.inline` (`Gtk.TextView.anchor` → `text-child-anchor`), reusing the shared harness in [../gtk-flow-inline](../gtk-flow-inline) (`source.ui`, `runtime.sh`, `run.sh`, `capture.py`, `lower.mjs`, `score.mjs`, `verify-display.mjs`). This harness is never invoked on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce an RTL inline anchored widget with genuine strong RTL runs? | [authored.json](authored.json) sets `direction: "rtl"` on an explicit RTL `GtkTextView` (`view.set_direction(Gtk.TextDirection.RTL)`) with logical runs `"שלום "` (Hebrew, strong `R`), an anchored 24×12 `#ff0000` `GtkDrawingArea` (`chip`), and `" العربية "` (Arabic, strong `AL`). `capture.py extract` reads the live `GtkTextBuffer`, widget direction, Pango context/layout direction, per-character `get_iter_location`, widget allocation, and visual run order. `lower.mjs` lowers through `experiments/platform-style-rules/registry.mjs` to `text-child-anchor`. `capture.py realize` builds an independent `Gtk.TextView` in a separate process from the lowered plan alone. |
| Does `view.set_direction(RTL)` alone force RTL base direction? | No. In GTK 4.24.1 (`GtkTextLayout` with `pangoAutoDir: true`), the live control probe ([direction-probe.json](evidence/direction-probe.json)) shows that `view.set_direction(RTL)` on strong Latin text (`"Left "`, `chip`, `" Right "`) keeps `pangoResolvedDir: "ltr"`, `pangoRunLevels: [0]`, left-aligned `chip` at `x=35`, LTR visual order, and a `+52` px rightward shift in `moved`. Conversely, strong Hebrew/Arabic text resolves `pangoResolvedDir: "rtl"` and `pangoRunLevels: [1, 1]` even with `view.set_direction(LTR)`. Setting explicit `view.set_direction(RTL)` aligns widget direction and `pangoContextBaseDir` (`rtl`) with the strong RTL buffer text (`bufferStrongBaseDir: "rtl"`). |
| Does moving the anchor to the logical end shift it leftward in RTL? | Yes. Moving `chip` from logical run index 1 (buffer offset 5) to logical run index 2 (buffer offset 14, after `" العربية "`) shifts `chip` leftward by `-54` logical pixels in all four width/scale cases (`324 → 270` at 390px, `1374 → 1320` at 1440px). Widget allocation (`bounds.chip`), normalized text iter (`iterLocation`), and decoded `#ff0000` PNG pixels all agree on the `-54` logical pixel leftward shift. |

## Measured native result

GTK 4.24.1 rendered the RTL child-anchor fixture into Xvfb on November 30, 2026. All 16 frames (`source`, `target`, `repeat`, `moved` across `390×844` and `1440×920`, scales `1` and `2`) reported `widgetDirection: "rtl"`, `pangoContextBaseDir: "rtl"`, `bufferStrongBaseDir: "rtl"`, `pangoResolvedDir: "rtl"`, `pangoRunLevels: [1, 1]`, `pangoUnknownGlyphs: 0`, and resolved font `DejaVu Sans 12` (`16px` CSS).

In `source`, `target`, and `repeat`:

- Live buffer text: `"שלום \ufffc العربية "` (15 chars, anchor offset `5`).
- Live visual order (left to right from `get_iter_location`):
  - `390×844`: `" العربية "` (`x=275..319`) → `chip` (`x=324..348`) → `"שלום "` (`x=353..388`).
  - `1440×920`: `" العربية "` (`x=1325..1369`) → `chip` (`x=1374..1398`) → `"שלום "` (`x=1403..1438`).
- Raw `iterLocation` reported negative Pango RTL width `[348, 3, -24, 12]` (390) and `[1398, 3, -24, 12]` (1440); normalized rects `[324, 3, 24, 12]` and `[1374, 3, 24, 12]` matched widget allocation `bounds.chip` with `[0, 0, 0, 0]` delta.
- Both text runs had strictly right-to-left intra-run character progression (`intraRunOrder: "rtl"`).

In `moved`:

- Live buffer text: `"שלום  العربية \ufffc"` (15 chars, anchor offset `14`; `GtkTextBuffer` coalesces the two adjacent text runs into `"שלום  العربية "`).
- Live visual order (left to right): `chip` (`x=270..294` at 390; `x=1320..1344` at 1440) → `"שלום  العربية "` (`x=299..388` at 390; `x=1349..1438` at 1440).
- Raw `iterLocation` was `[294, 3, -24, 12]` (390) and `[1344, 3, -24, 12]` (1440); normalized rects `[270, 3, 24, 12]` and `[1320, 3, 24, 12]` matched `bounds.chip` with `[0, 0, 0, 0]` delta.
- Text ink shifted from flanking both sides (`197` left / `186` right at scale 1; `701` left / `580` right at scale 2) to right-only (`0` left / `383` right at scale 1; `0` left / `1,281` right at scale 2).

| Viewport | Scale | Control `chip` rect | Moved `chip` rect | Shift X | Source vs target | Target vs repeat | Target vs moved | X11 vs GSK diff |
|---|---:|---|---|---:|---:|---:|---:|---:|
| 390×844 | 1 | `[324, 3, 24, 12]` | `[270, 3, 24, 12]` | `-54` | 0 | 0 | 772 | 0 |
| 390×844 | 2 | `[324, 3, 24, 12]` | `[270, 3, 24, 12]` | `-54` | 0 | 0 | 2,968 | 0 |
| 1440×920 | 1 | `[1374, 3, 24, 12]` | `[1320, 3, 24, 12]` | `-54` | 0 | 0 | 772 | 0 |
| 1440×920 | 2 | `[1374, 3, 24, 12]` | `[1320, 3, 24, 12]` | `-54` | 0 | 0 | 2,968 | 0 |

Counts are device pixels differing by more than 20 in any RGBA channel across all 33,079,200 full-frame pixels. Source, target, and repeat had byte-identical PNG SHA-256 hashes in every case. Across all 16 frames, mapped X11 root drawable readbacks (`xwd -silent -nobdrs -screen -id <xid>`) matched the independent GSK Cairo snapshots with 0 pixel differences. Physical display scanout is out of scope for this fixture.

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: eb04231706774a8cf34c5f0ba3b587e4ba4badb24e090bf3491f68879a48a880`)
- [Display comparison](evidence/display.json) (`sha256: 7155a0e8a4033e22147ea3c7cceb9a50dc23b6a0b242971efb9a9aee713d883c`)
- [Direction control probe](evidence/direction-probe.json) (`sha256: 235479b6071783e21205952267279e9d25e77c5e4a5ce1d62e0f007d4f68087b`)
- [Host record](evidence/host.json)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, no public URL, and `$0` start cost. Isolated Ubuntu 26.10 (`stonking`) runtime provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_bajl3s72y3fb` exited 0; retrieved archive (`97,644` bytes) matched SHA-256 `0d8a7ecf03bc4697b411d9e06a86c5919dbf29248f4b0aae1d8b4b82d1fed8c8`. Clean unforced stop `stop_7e33f7935c916192` completed at `2026-11-30T04:57:31.300Z` with verified snapshot `2026-11-30T04:57:31.226Z`.

## Local replay and checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-flow-inline/score.mjs \
    experiments/style-wrapper-round2/gtk-flow-inline-rtl/evidence \
    --authored experiments/style-wrapper-round2/gtk-flow-inline-rtl/authored.json
node experiments/style-wrapper-round2/gtk-flow-inline/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-flow-inline-rtl/evidence
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-flow-inline/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-flow-inline/score.test.mjs \
            experiments/style-wrapper-round2/gtk-flow-inline-rtl/rtl.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-flow-inline -p "*_test.py" -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-flow-inline-rtl -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh \
      experiments/style-wrapper-round2/gtk-flow-inline/run.sh \
      experiments/style-wrapper-round2/gtk-flow-inline-rtl/run.sh
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-flow-inline`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/platform-style-rules`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline-rtl/run.sh" "$work"
```

## Physical display

The local Mac reported an online built-in panel. Its hardware inventory identified the built-in FaceTime camera and USB buses. This run acquired zero samples of light emitted by the panel. Physical display output remains unmeasured. [Sanitized hardware inventory](evidence/physical-inventory.json).

The Pango diagnostics use a separate layout created from the live view's context and buffer text. The per-character iterator rectangles and anchored widget allocation come directly from the GtkTextView. The direction probe with Latin text and an RTL widget setting was a separate control during this run.

After running the two local replay commands above, verify the stored inputs, raw XWD readbacks, GTK records, snapshots, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```
