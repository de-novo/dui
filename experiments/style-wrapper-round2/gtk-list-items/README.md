# GTK list items (`list.items`)

Opt-in GTK 4.24.1 native pixel, row-binding, reorder, and lifecycle fixture for `list.items` (`Gtk.ListView` → `list-rows` with neutral fields `items`, `keys`). Uses a native `GtkListView` (`Gtk.ListView`, CSS node `listview`, `GtkNoSelection` model, `GtkSignalListItemFactory`, `GtkListItemWidget` CSS `row` children containing `GtkLabel`) — never `GtkListBox`, `GtkColumnView`, `GtkGridView`, `GtkFlowBox`, `GtkBox`, or a drawn substitution. Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG codec in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce an authored native `GtkListView` independently across `items` and data-derived `keys` without `source.ui` replay? | [source.ui](source.ui) authors a `280×164` vertical `GtkListView` (`show-separators=false`, `single-click-activate=false`, `enable-rubberband=false`, `focusable=false`) bound to `GtkNoSelection` wrapping a `GtkStringList` with four distinguishable keyed records (`rec-71\|North`, `rec-42\|Export Archive 2026`, `rec-88\|Oak`, `rec-19\|Cedar Report`) and a `GtkSignalListItemFactory`. `capture.py extract` connects factory lifecycle handlers, reads each live `GtkStringObject` record (deriving `keys` strictly from actual item data, never row position), verifies exact `GtkListView` GType, walks live mapped `GtkListItemWidget` (`row`) children and child `GtkLabel` bound text/Pango layouts/bounds, and writes `read.json`. `run.sh` deletes `source.ui` from the chroot before running `lower.mjs` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`meaning: "list.items"`, `diagnostics: []`, `source.residual: {}` → `list-rows`; cross-platform lowering to `web` emits `list-boxes` with `check-platform-semantics` carrying GTK's `"A list item factory binds rows from a selection model. Rows are recycled and have no HTML markers."` and web's `"markers"`). `capture.py realize` runs in a fresh process without `source.ui`, instantiating a new `Gtk.ListView` over a `Gio.ListStore` of custom `DuiListItem` `GObject`s (`item_key`, `item_label`, `instance_id`) and a new `GtkSignalListItemFactory` solely from `lowered.json` and shared presentation in [authored.json](authored.json). `source`, `target`, `repeat`, and `rekeyed` are byte-identical in every `(width, scale)` case (`0` differing pixels). |
| Do independent pixel-level checks prove that the expected rows moved on reorder while preserving identity of the two swapped items? | Yes. Both `reordered` (freshly realized from `lowered.reordered`, permutation `[0, 2, 1, 3]`) and `live-reordered` (realized from `lowered.target` and then mutated in place via `Gio.ListStore.splice(1, 2, [obj2, obj1])` preserving the two `DuiListItem` `GObject` instances) swap row 1 (`rec-42` / `"Export Archive 2026"`) and row 2 (`rec-88` / `"Oak"`) while keeping row 0 (`rec-71` / `"North"`) and row 3 (`rec-19` / `"Cedar Report"`) fixed. Against `target`: row band 0 (`[18, 18, 276, 40]`) and row band 3 (`[18, 138, 276, 40]`) have `0` differing pixels and `0` byte mismatches; row band 1 (`[18, 58, 276, 40]`) and row band 2 (`[18, 98, 276, 40]`) each change by `929` px (`1,094` exact byte diffs) at scale 1 and `3,014` px (`3,262` exact byte diffs) at scale 2, summing to exact full-frame diffs (`1,858` / `6,028` px, `0` leaked pixels outside moved bands). Cross-band pixel comparisons prove `target[band 1]` equals `reordered[band 2]` and `target[band 2]` equals `reordered[band 1]` with `0` differing pixels and `0` exact byte mismatches at every viewport and scale (and `reordered` vs `live-reordered` is byte-identical at `0` differing pixels). Landmark ink (`x >= 100` mid-wing, `x >= 160` far-wing) transfers cleanly from band 1 (`499` / `199` at s1; `1,578` / `621` at s2) to band 2 while band 1 drops to `0` / `0`. |
| How does GTK 4.24.1 separate row widget lifecycle/reuse from logical keys? | Three distinct identities are measured directly. (1) **Logical keys vs pixels (`rekeyed`)**: changing `keys` from `rec-*` to `alt-*` with identical `items` produces byte-identical PNGs (`0` pixel diff vs `target`) while live extracted keys change (`pixelsAreIdentity: false`). (2) **Same-`GObject*` live reorder (`liveReorderProbe`)**: calling `Gio.ListStore.splice(1, 2, [obj2, obj1])` with the exact same two `DuiListItem` `GObject` instances causes GTK 4.24.1's `GtkListItemManager` to match by `GObject*` pointer identity and move the existing bound row widgets (`row-widget-3` `2 → 1`, `row-widget-2` `1 → 2`) via `notify::position` (`setup: 0, bind: 0, unbind: 0, teardown: 0, positionChanged: 2`). (3) **Fresh-`GObject` splice (`rowReuseProbe`, post-capture)**: splicing in two newly allocated `DuiListItem` instances carrying the exact same logical keys (`rec-42`, `rec-88`) causes GTK 4.24.1 to ignore application logical keys, calling `setup: 2, bind: 2, unbind: 2, teardown: 2, positionChanged: 0` (`row-widget-3`, `row-widget-2` torn down; brand-new `row-widget-5`, `row-widget-6` bound while untouched rows 0 and 3 remain on `row-widget-1` and `row-widget-4`). Thus GTK tracks `GObject*` identity and factory widget lifecycle, not `list.items` logical keys. |

## Measured native result

GTK 4.24.1 (`libgtk-4-1 4.24.1+ds-1`, `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`) rendered all 7 modes (`source`, `target`, `repeat`, `reordered`, `live-reordered`, `rekeyed`, `empty`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`28` frames, `57,888,600` device pixels). Every frame used native `GtkListView` (`widgetGType = "GtkListView"`, `cssName = "listview"`, `GtkNoSelection` wrapping `GtkStringList` in `source` and `GListStore` in realized modes, `GtkSignalListItemFactory`, `GtkListItemWidget` CSS `row` children containing `GtkLabel`), had live `listViewBounds = [16, 16, 280, 164]`, `0` stage margin spillover pixels, `0` border ring mismatches, `0` focus/selection/active crimson sentinel pixels, Pango layout ink alignment within `0–1` device px at scale 1 and `1–2` device px at scale 2 (`<= 1` logical px), exact empty-subtraction parity (`1,872` px at scale 1; `6,076` px at scale 2), and `0` RGB/alpha differences between mapped X11 root drawable `xwd` readbacks and GSK Cairo PNG snapshots.

| Band | Row bounds (logical) | `target` key / item | `reordered` & `live-reordered` key / item | `target` ink (s1 / s2) | `target` mid / far wing (s1) | `target` ink box (logical, s1) | `reordered` ink (s1 / s2) | `reordered` mid / far wing (s1) | Same-slot diff (s1 / s2) |
|---:|---|---|---|---:|---|---|---:|---|---:|
| 0 | `[18, 18, 276, 40]` | `rec-71` / `"North"` | `rec-71` / `"North"` | `276` / `828` | `0` / `0` | `[31, 30, 43, 13]` | `276` / `828` | `0` / `0` | `0` / `0` |
| 1 | `[18, 58, 276, 40]` | `rec-42` / `"Export Archive 2026"` | `rec-88` / `"Oak"` | `858` / `2,762` | `499` / `199` | `[31, 70, 162, 16]` | `180` / `599` | `0` / `0` | `929` / `3,014` |
| 2 | `[18, 98, 276, 40]` | `rec-88` / `"Oak"` | `rec-42` / `"Export Archive 2026"` | `180` / `599` | `0` / `0` | `[31, 110, 31, 13]` | `858` / `2,762` | `499` / `199` | `929` / `3,014` |
| 3 | `[18, 138, 276, 40]` | `rec-19` / `"Cedar Report"` | `rec-19` / `"Cedar Report"` | `558` / `1,887` | `188` / `0` | `[31, 150, 104, 16]` | `558` / `1,887` | `188` / `0` | `0` / `0` |

| Viewport | Scale | Src vs Tgt | Tgt vs Rep | Tgt vs Rekey | Reord vs LiveReord | Tgt vs Reord | Tgt vs LiveReord | Cross 1→2 / 2→1 | Tgt vs Empty | Reord vs Empty | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 0 | 0 | 1,858 | 1,858 | `0` / `0` | 1,872 | 1,872 | 0 |
| 390×844 | 2 | 0 | 0 | 0 | 0 | 6,028 | 6,028 | `0` / `0` | 6,076 | 6,076 | 0 |
| 1440×920 | 1 | 0 | 0 | 0 | 0 | 1,858 | 1,858 | `0` / `0` | 1,872 | 1,872 | 0 |
| 1440×920 | 2 | 0 | 0 | 0 | 0 | 6,028 | 6,028 | `0` / `0` | 6,076 | 6,076 | 0 |

Counts are full-frame device pixels differing by more than `20` in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, `repeat`, and `rekeyed` have byte-identical PNG SHA-256 hashes, and `reordered` and `live-reordered` have byte-identical PNG SHA-256 hashes. Cross-band comparisons (`target[band 1]` vs `reordered[band 2]` and `target[band 2]` vs `reordered[band 1]`, plus the same for `live-reordered`) have `0` over-threshold pixels and `0` exact byte mismatches in every case.

## Scope: verified vs unmeasured & limitations

- **Verified**: GTK 4.24.1 native `GtkListView` (`Gtk.ListView`, CSS node `listview`, `GtkNoSelection`, `GtkSignalListItemFactory`, `GtkListItemWidget` `row` children, child `GtkLabel`) live extraction of `items` and data-derived non-positional `keys` from `source.ui` (`GtkStringList`) and fresh-process registry lowering round-trip (`Gtk.ListView` → `list-rows`) plus repeat stability without `source.ui` replay (independently instantiated over `Gio.ListStore` of `DuiListItem` `GObject`s); cross-platform lowering to `web` (`list-boxes`) emitting both GTK and web `check-platform-semantics` loss strings; distinguishable 4-row rendering verified against an independent `empty` falsifier (`0` rows, `0` interior ink pixels, exact empty-subtraction parity) and live child `GtkLabel` Pango layout ink-extent alignment; discriminating reorder preserving the `(key, item)` identity of the two swapped items (`reordered` and in-place `Gio.ListStore.splice` `live-reordered`) verified by independent pixel-level per-band and cross-band translation checks (`0` fixed-band diff, `0` cross-band diff, `0` leaked diff outside moved bands, exact landmark ink transfer); explicit separation of logical keys, `GObject*` pointer identity, and factory row widget lifecycle (`rekeyed` `pixelsAreIdentity: false`, `liveReorderProbe` `moved-bound-row-widgets-by-gobject-identity`, and post-capture `rowReuseProbe` `recreated-row-widgets-on-splice`); full-frame GSK Cairo PNG parity with raw mapped X11 root drawable `xwd` readbacks at `390×844` and `1440×920`, scales `1` and `2`.
- **Unmeasured / explicit limitations**:
  - **Virtualized scrolling and large-model row recycling**: This fixture renders 4 visible rows directly without a `GtkScrolledWindow` (`scroll.axis` is a separate cell). Off-screen virtualization and recycling of `GtkListItemWidget` pools across scroll offsets over large models (`> 200` items) remain unmeasured.
  - **Selection, activation, and interactive input**: `GtkNoSelection`, `focusable=false`, and `single-click-activate=false` were used to keep steady-state pixels free of focus/selection chrome (`0` crimson sentinel pixels). `GtkSingleSelection`, `GtkMultiSelection`, rubberband selection, `GtkListView::activate`, keyboard cursor navigation, and drag-and-drop reordering remain unmeasured.
  - **Additional `GtkListView` features**: `GtkSectionModel` headers, heterogeneous variable-height rows, nested interactive widgets inside rows, and `show-separators=true` CSS separators remain unmeasured.
  - **Cross-platform rendering, GPU backends, and physical display**: Only GTK lowering and cross-platform `web` lowering diagnostics are checked here (no Web/iOS/Android/macOS re-render); non-Cairo GSK renderers (`gl`/`ngl`/`vulkan`), non-integer scaling, and physical display scanout (`0` physical display samples acquired; physical display remains unmeasured).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: fec4d67d21440f924b53d3d10fb87cf3226f60757c4cfc943c7e699b8e839401`)
- [Display comparison](evidence/display.json) (`sha256: 3317d25795f5585dba985a0a94eab46abf8a568e3d704d0e24636f8ad18b6a91`)
- [Host record](evidence/host.json)
- Row logs: [390-1](evidence/390-1/row-log.json) · [390-2](evidence/390-2/row-log.json) · [1440-1](evidence/1440-1/row-log.json) · [1440-2](evidence/1440-2/row-log.json)
- [SHA-256 manifest](SHA256SUMS)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed at `2026-11-30T09:49:53Z` with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.37` → `293.31` included VM hours remaining across the session). Isolated Ubuntu 26.10 (`stonking`) runtime (bootstrapped in `cmd_qum1zexlx6tb`, `2026-11-30T09:50:35.585Z`–`2026-11-30T09:53:16.314Z`, exit 0, via `../gtk-flow-inline/runtime.sh`) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1` (`libglib-2.0.so.0.9000.0` SHA-256 `9990987ffc88baf5bf5a24c0e1d39fe47834556c3a9c058917362e378f2078a3`), `libgobject-2.0.so.0.9000.0` (`296d483391d16288c2b2b9d1f66377cd51b37cfffff534c41a7737401e20a139`), `libgio-2.0.so.0.9000.0` (`90e050acdf0a61be75230cb8cfa6262c6c0739bd28f72ff69c432746e2a1c58c`), `libpango-1.0-0 1.58.0-1` (`libpango-1.0.so.0.5800.0` SHA-256 `10cc5f7dfb975c45ecf7ff4156d5b9bbe49960b4db257f44646c031cdb48dfc4`), `libcairo2 1.18.4-3` (`libcairo.so.2.11804.4` SHA-256 `f8ed09b8ed35a1c19be81434bf7cb0fde1c1a0355b8ac74b7d3cf97788bdffe6`), `libpng16.so.16.59.0` (`6bba994dcdc65ba08a8dddd43c1e33d6d562597b8ddc0bbde2482673b1f59760`), `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_thxaxhxlwnvc` exited 0 (`2026-11-30T09:56:08.781Z`–`2026-11-30T09:56:25.097Z`). Retrieved archive (`624,747` bytes, pack `cmd_fdqq6hrrm9rx` / fetch `cmd_uuqmmd841r9o`) matched SHA-256 `ca19224281ac930ccbe4d34ef58ae978695212d564351d71563f875b1a680011`. Clean unforced stop `stop_5681569c0c5224bf` completed at `2026-11-30T09:56:53.295Z` with verified snapshot `2026-11-30T09:56:53.211Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-list-items/score.mjs \
    experiments/style-wrapper-round2/gtk-list-items/evidence
node experiments/style-wrapper-round2/gtk-list-items/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-list-items/evidence
```

Verify the archived inputs, raw XWD readbacks, GTK row/lifecycle logs, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-list-items/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-list-items/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-list-items -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-list-items/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-list-items/run.sh" "$work"
```
