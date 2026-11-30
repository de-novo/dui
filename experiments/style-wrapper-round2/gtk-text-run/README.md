# GTK text run (`text.run`)

Opt-in GTK 4.24.1 native pixel fixture for `text.run` (`Gtk.Label` → `pango-layout` with neutral fields `text`, `font`, `language`, `direction`). Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG decoder in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce an authored live `GtkLabel` independently across all four `text.run` fields? | [source.ui](source.ui) authors `label-primary` (`GtkLabel`, `use-markup=false`, `use-underline=false`, `wrap=false`, `halign=start`, `valign=start`, `xalign=0.0`, `yalign=0.0`) with neutral-leading mixed-bidi text `"(1) Alpha / שלום"` and explicit `PangoAttrList` attributes (`font-desc="DejaVu Sans 18px"`, `language="en-us"`) on explicit shared presentation (`#ffffff` background, `#111111` ink, `16px` stage padding, `sans-serif 12px` context CSS font so context font differs from requested label font). `capture.py extract` reads `text`, `font`, `language`, and `direction` from the live mapped `GtkLabel` and inspects `gtk_label_get_layout` (`label.get_layout()`) directly—never an auxiliary `PangoLayout`. `lower.mjs` extracts `text.run` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`diagnostics: []`, `source.residual: {}`) and lowers to `pango-layout` (while cross-platform lowering to `web` emits `shape-text` and `check-platform-semantics` carrying GTK's loss string `"GtkLabel uses one Pango layout. Markup is not a CSS font-feature run list."`). `capture.py realize` runs in a separate process without reading `source.ui`, creating fresh `Gtk.Label` instances from `lowered.json` and shared presentation in [authored.json](authored.json). `source`, `target`, and `repeat` are byte-identical in every `(width, scale)` case (`0` differing pixels). |
| Do single-field `text` and `font` controls discriminate typography and differentiate requested vs effective fonts? | Yes. Changing only `fields.text` (`"(1) Alpha / שלום"` → `"(9) Beta text / עולם!"`, `text-changed`) changes glyph count `16 → 21`, logical width `139.74 → 177.05` px (`labelBounds` `140×21 → 178×21`), and full-frame pixels (`1,082` at scale 1, `3,603` at scale 2). Changing only `fields.font.size` (`18px → 28px`, `font-size`) changes effective run font `DejaVu Sans 13.5` (`18px`) → `DejaVu Sans 21` (`28px`), logical extents `139.74×20.95 → 217.37×32.59` px, baseline `16.71 → 25.99` px, `labelBounds` `140×21 → 218×33`, nonblank ink `706 → 1,472` (scale 1), and full-frame pixels (`1,997` / `6,935`). Changing only `fields.font.family` to `"NonexistentDuiFont, DejaVu Sans Mono"` (`font-fallback`) demonstrates per-run font fallback directly on `label.get_layout()`: Latin/digit run 0 resolves to `DejaVu Sans Mono 13.5` (`18px`, advance `130.04` px vs `99.91` px), while Hebrew run 1 falls back to `DejaVu Sans 13.5` (`18px`, advance `39.83` px), with `0` unknown glyphs and `1,202` / `3,963` differing pixels. |
| How does `GtkLabel` handle `direction` across default `auto_dir=true` vs explicit `auto_dir=false` and neutral-only text? | Three regimes were measured directly on `label.get_layout()`. (1) `direction-rtl-auto`: changing only `fields.direction` (`ltr → rtl`) on `"(1) Alpha / שלום"` with GTK's default `auto_dir=true` flips widget `halign=start` placement to the right edge (`x=16 → 234` at 390, `16 → 1284` at 1440) and sets `pangoContextBaseDir="rtl"`, **yet `resolvedDirection` stays `"ltr"`** (`runLevels=[0, 1]`, visual order `["(1)", "Alpha", "שלום"]`) because Pango's `auto_dir` skips neutral `"(1) "` and sees strong Latin `'A'`. (2) `direction-rtl-explicit`: carrying `pangoAutoDir: false` as a GTK platform residual (`platform-specific-field`, stripped on cross-platform `web`) and applying `label.get_layout().set_auto_dir(False)` before `window.present()` keeps identical bounds (`x=234` / `1284`, `140×21`) while flipping `resolvedDirection` to `"rtl"`, `runLevels` to `[1, 1, 2, 1, 2, 1]`, visual order to `["שלום", "Alpha", "(1)"]`, and `1,123` (scale 1) / `3,807` (scale 2) pixels inside the exact same widget box. (3) `neutral-ltr-source` / `neutral-ltr-target` vs `neutral-rtl`: on neutral-only `"(12) / (34)!"` (`textStrongBaseDir="neutral"`), `GtkLabel`'s untouched default `auto_dir=true` honors `direction="rtl"`, flipping `resolvedDirection` `ltr → rtl`, `runLevels` `[0] → [1, 2, 1, 2, 1]`, visual order `["12", "34"] → ["34", "12"]`, and `978` / `3,247` pixels. |
| Is `language` preserved into Pango shaping without assuming a pixel change? | Yes. Under `LANG=C.UTF-8`, `layout.get_context().get_language()` is `"c"`. In `source`/`target`/`repeat`, `PangoAttrLanguage("en-us")` propagates into every shaped `PangoItem.analysis.language` (`effectiveRunLanguages: ["en-us"]`). Changing only `fields.language` to `"fr"` (`language-changed`) switches both `label.get_attributes()` and `label.get_layout()` `effectiveRunLanguages` to `["fr"]` while leaving `text`, `font`, and `direction` unchanged. On `"(1) Alpha / שלום"` in `DejaVu Sans`, `targetVsLanguageChanged` was `0` pixels (byte-identical PNG); the scorer validates Pango language preservation directly without assuming pixel differences. |

## Evidence correction

The archived per-glyph arrays at `layout.runs[].glyphs` are unreliable. In the 390×844 scale-1 target's first run, their widths sum to about 1,923,970px while Pango's native run advance is 99.9053px. The raw records and their original hashes are preserved for audit. The scorer uses the layout and run measurements, character positions and decoded images independently of these arrays. Individual glyph IDs and individual glyph offsets remain unverified. Subsequent captures omit the faulty array read.

## Measured native result

GTK 4.24.1 (`libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`) rendered all 12 modes (`source`, `target`, `repeat`, `text-changed`, `font-size`, `font-fallback`, `language-changed`, `direction-rtl-auto`, `direction-rtl-explicit`, `neutral-ltr-source`, `neutral-ltr-target`, `neutral-rtl`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`48` frames, `99,237,600` device pixels). Every frame came from `gtk_label_get_layout` (`unknownGlyphs: 0`), had real nonblank ink whose decoded bounding box agreed with `labelBounds + layoutOffsets + pixelExtents.ink` within `1` device px at scale 1 and `1–2` device px at scale 2, and matched mapped X11 root drawable `xwd` readbacks with `0` RGB/alpha differences.

| Mode | `labelBounds` (390 / 1440, logical) | Logical extents (px) | Baseline (px) | Glyphs | Nonblank ink (s1 / s2) | Req / Ctx / Strong / Auto → Resolved dir | Visual token order | Effective run font(s) | Effective run lang (`ctx="c"`) |
|---|---|---|---:|---:|---:|---|---|---|---|
| `source`, `target`, `repeat` | `[16, 16, 140, 21]` / `[16, 16, 140, 21]` | `139.74 × 20.95` | `16.71` | `16` | `706` / `2,328` | `ltr / ltr / ltr / true → ltr` | `(1)`, `Alpha`, `שלום` | `DejaVu Sans 13.5` (`18px`) | `en-us` |
| `text-changed` | `[16, 16, 178, 21]` / `[16, 16, 178, 21]` | `177.05 × 20.95` | `16.71` | `21` | `923` / `3,016` | `ltr / ltr / ltr / true → ltr` | — (`"(9) Beta text / עולם!"`) | `DejaVu Sans 13.5` (`18px`) | `en-us` |
| `font-size` | `[16, 16, 218, 33]` / `[16, 16, 218, 33]` | `217.37 × 32.59` | `25.99` | `16` | `1,472` / `5,192` | `ltr / ltr / ltr / true → ltr` | `(1)`, `Alpha`, `שלום` | `DejaVu Sans 21` (`28px`) | `en-us` |
| `font-fallback` | `[16, 16, 170, 21]` / `[16, 16, 170, 21]` | `169.88 × 20.95` | `16.71` | `16` | `731` / `2,354` | `ltr / ltr / ltr / true → ltr` | `(1)`, `Alpha`, `שלום` | `DejaVu Sans Mono 13.5` + `DejaVu Sans 13.5` (`18px`) | `en-us` |
| `language-changed` | `[16, 16, 140, 21]` / `[16, 16, 140, 21]` | `139.74 × 20.95` | `16.71` | `16` | `706` / `2,328` | `ltr / ltr / ltr / true → ltr` | `(1)`, `Alpha`, `שלום` | `DejaVu Sans 13.5` (`18px`) | `fr` |
| `direction-rtl-auto` | `[234, 16, 140, 21]` / `[1284, 16, 140, 21]` | `139.74 × 20.95` | `16.71` | `16` | `706` / `2,328` | `rtl / rtl / ltr / true → ltr` | `(1)`, `Alpha`, `שלום` | `DejaVu Sans 13.5` (`18px`) | `en-us` |
| `direction-rtl-explicit` | `[234, 16, 140, 21]` / `[1284, 16, 140, 21]` | `139.74 × 20.95` | `16.71` | `16` | `722` / `2,354` | `rtl / rtl / ltr / false → rtl` | `שלום`, `Alpha`, `(1)` | `DejaVu Sans 13.5` (`18px`) | `en-us` |
| `neutral-ltr-source`, `neutral-ltr-target` | `[16, 16, 99, 21]` / `[16, 16, 99, 21]` | `98.62 × 20.95` | `16.71` | `12` | `481` / `1,611` | `ltr / ltr / neutral / true → ltr` | `12`, `34` | `DejaVu Sans 13.5` (`18px`) | `en-us` |
| `neutral-rtl` | `[275, 16, 99, 21]` / `[1325, 16, 99, 21]` | `98.62 × 20.95` | `16.71` | `12` | `497` / `1,636` | `rtl / rtl / neutral / true → rtl` | `34`, `12` | `DejaVu Sans 13.5` (`18px`) | `en-us` |

| Viewport | Scale | Src vs Tgt | Tgt vs Rep | Tgt vs Text | Tgt vs Size | Tgt vs Fallback | Tgt vs Lang | Tgt vs Dir Auto | Tgt vs Dir Expl | Dir Auto vs Expl | Neut Src vs Tgt | Neut Tgt vs RTL | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 1,082 | 1,997 | 1,202 | 0 | 1,412 | 1,428 | 1,123 | 0 | 978 | 0 |
| 390×844 | 2 | 0 | 0 | 3,603 | 6,935 | 3,963 | 0 | 4,656 | 4,682 | 3,807 | 0 | 3,247 | 0 |
| 1440×920 | 1 | 0 | 0 | 1,082 | 1,997 | 1,202 | 0 | 1,412 | 1,428 | 1,123 | 0 | 978 | 0 |
| 1440×920 | 2 | 0 | 0 | 3,603 | 6,935 | 3,963 | 0 | 4,656 | 4,682 | 3,807 | 0 | 3,247 | 0 |

Counts are full-frame device pixels differing by more than 20 in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, `repeat`, and `language-changed` had byte-identical PNG SHA-256 hashes, and `neutral-ltr-source` and `neutral-ltr-target` had byte-identical PNG SHA-256 hashes. Note also an observed GTK 4 / GSK X11 invalidation detail encountered during harness development: mutating `label.get_layout().set_auto_dir(False)` *after* `window.present()` had already painted an LTR frame left 20 (scale 1) / 17 (scale 2) stale antialiasing pixels along row `y = 18` (1 px above `GskTextNode`'s declared ink top) in X11 `xwd` relative to a fresh GSK snapshot; configuring `label.get_layout().set_auto_dir(False)` after `window.realize()` and before `window.present()` eliminated all stale pixels (`0` X11 vs GSK differences across all `99,237,600` device pixels).

## Scope: verified vs unmeasured & field gaps

- **Verified**: GTK 4.24.1 `GtkLabel` plain single-line text extraction (`text`, `font`, `language`, `direction`), fresh-process registry lowering round-trip (`Gtk.Label` → `pango-layout`) and repeat stability, direct `gtk_label_get_layout` (`label.get_layout()`) inspection of `auto_dir`, resolved direction, bidi run levels, resolved per-run Pango fonts and languages, glyph counts/IDs/advances, layout extents/baseline, and per-character visual positions; single-field discrimination for `text`, `font.size`, `font.family` fallback, `language` preservation (`en-us` → `fr`, distinct from `C.UTF-8` context `"c"`), and `direction` across default `auto_dir=true` mixed-bidi, explicit `auto_dir=false` mixed-bidi (`pangoAutoDir` platform residual), and default `auto_dir=true` neutral-only text; full-frame GSK Cairo PNG ink/extents agreement and mapped X11 root drawable `xwd` parity at `390×844` and `1440×920`, scales `1` and `2`.
- **Unmeasured / explicit gaps and caveats**:
  - **Markup and font features**: Pango markup (`use-markup=true`), mnemonics (`use-underline=true`), and OpenType/CSS `font-feature-settings` run lists (named in GTK's registry loss string `"GtkLabel uses one Pango layout. Markup is not a CSS font-feature run list."`) are unmeasured.
  - **Wrapping, ellipsization, and multi-line layout**: Only single-line `wrap=false`, `ellipsize=none` labels narrower than the `390` logical px viewport are measured. Multi-line line breaking, justification, `line-height` / `line-spacing`, letter-spacing, and constrained-width overflow are unmeasured.
  - **Shaping breadth**: Only Latin + Hebrew + ASCII digits/punctuation under `fonts-dejavu-core 2.37-9` are measured. No broad shaping claims are made; Arabic contextual joining/ligatures in `GtkLabel`, Indic/Devanagari, Thai, CJK vertical writing, variation selectors, and color emoji are unmeasured.
  - **Language-driven glyph substitution**: This probe verifies Pango `AttrLanguage` preservation into shaped `PangoItem.analysis.language` (`en-us` → `fr`) without assuming pixel changes; OpenType `locl` pixel-changing substitutions (e.g., Cyrillic Serbian/Bulgarian or Turkish dotted/dotless `i` in `locl`-capable fonts) are unmeasured.
  - **Field-shape divergence on `font`**: Prior web/iOS/Android/macOS fixtures recorded `font` as `{size,lineHeight}`, `{family,size,weight}`, `{family,sizeSp}`, and `{name,size}`; this GTK fixture records `{family,size,unit,weight,style}` from `PangoFontDescription`. Cross-platform lowering does not yet normalize these shapes.
  - **Cross-platform rendering and physical display**: Rendering the lowered plan on Web/iOS/Android/macOS (only registry lowering to `web` `shape-text` and loss diagnostics are checked here), subpixel/hinting/LCD filter variations, non-integer scaling, and physical display scanout (`0` physical display samples acquired; physical display remains unmeasured).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: 151e463060dcb7d7aba59f496855825e9a499929fe6210a43606f7d3ceddffd3`)
- [Display comparison](evidence/display.json) (`sha256: e94a429b68780349df148b21dbc7d09ab04564f93be4f51671baddaeeb36a778`)
- [Host record](evidence/host.json)
- [SHA-256 manifest](SHA256SUMS)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.78` → `293.73` included VM hours remaining). Isolated Ubuntu 26.10 (`stonking`) runtime (`cmd_kt0jsw5vdv0v`, `2026-11-30T06:40:34.175Z`–`2026-11-30T06:41:36.011Z`, exit 0) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1`, `libpango-1.0-0 1.58.0-1` (`libpango-1.0.so.0.5800.0` SHA-256 `10cc5f7dfb975c45ecf7ff4156d5b9bbe49960b4db257f44646c031cdb48dfc4`), `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_nexy8v42vasd` exited 0 (`2026-11-30T06:44:54.323Z`–`2026-11-30T06:45:17.034Z`). Retrieved archive (`544,203` bytes, `cmd_u5xbxuejyevn`) matched SHA-256 `c3cca5bff9efa038ecc468364b1b967821c0b1601628faeec5133343113f8984`. Clean unforced stop `stop_4774d2a270ad0617` completed at `2026-11-30T06:45:47.904Z` with verified snapshot `2026-11-30T06:45:47.834Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-text-run/score.mjs \
    experiments/style-wrapper-round2/gtk-text-run/evidence
node experiments/style-wrapper-round2/gtk-text-run/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-text-run/evidence
```

Verify the archived inputs, raw XWD readbacks, GTK/Pango observations, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-text-run/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-text-run/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-text-run -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-text-run/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-text-run/run.sh" "$work"
```
