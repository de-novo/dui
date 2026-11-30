# GTK image fit (`image.fit`)

Opt-in GTK 4.24.1 native pixel fixture for `image.fit` (`Gtk.Picture.content-fit` → `paint-picture` with neutral fields `asset`, `fit`, `intrinsicSize`). Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG codec in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce authored live `GtkPicture` widgets independently across all three `image.fit` fields? | [source.ui](source.ui) authors two `192×144` fixed-allocation picture frames (`GtkOverlay` with a `192×144` `#d4cbb8` `#picture-backdrop` main child and a `can-shrink=true`, `measure=false`, `clip-overlay=false`, `halign=fill`, `valign=fill` `GtkPicture` overlay child) inside a `#ffffff` stage with `16px` padding: `picture-primary` ([assets/wide-large.png](assets/wide-large.png), `384×192`, `content-fit=contain`) and `picture-small` ([assets/small-portrait.png](assets/small-portrait.png), `64×96`, `content-fit=scale-down`). `capture.py extract` reads live `picture.get_content_fit()`, `picture.get_can_shrink()`, `picture.compute_bounds(window)`, live `GdkPaintable` (`MemoryTexture`, `flags=3`) intrinsic dimensions (`get_intrinsic_width`/`get_intrinsic_height`), and content-bound stable asset identity (`<key>#<sha256[:16]>`) from `picture.get_file()`. `lower.mjs` extracts `image.fit` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`diagnostics: []`, `source.residual: {}`) and lowers to `paint-picture` (cross-platform lowering to `web` emits `replaced-image` with `check-platform-semantics` carrying GTK's loss string `"content-fit scales a GdkPaintable. The paintable intrinsic size can be absent until the paintable loads."` and web's `"intrinsic-ratio"`). `capture.py realize` runs in a separate process without reading `source.ui`, realizing fresh `Gtk.Picture` widgets from `lowered.json` and [authored.json](authored.json). `source`, `target`, and `repeat` are byte-identical in every `(width, scale)` case (`0` differing pixels), as are `small-source` and `small-target`. |
| Do all four GTK `Gtk.ContentFit` modes (`contain`, `cover`, `fill`, `scale-down`) pass independent geometric & landmark verification? | Yes. Both textures use distinct high-contrast colors on all four edges (`#43a047` top, `#fb8c00` bottom, `#e53935` left, `#185aeb` right), a centered square (`#fdd835`), and two off-center asymmetric marks (`#c026d3`, `#00d2b4`) on a `#2c353d` field (verified non-symmetric under X-flip, Y-flip, and 180° rotation). `score.mjs` predicts occupied content bounds, letterbox regions, cropped-out edges, visible landmark rectangles, centroids, and center aspect ratios strictly from `(fit, intrinsicSize, box)` independently of captured pixels. Eroded landmark and letterbox interiors (`2 × scale` device px seam guard for Cairo bilinear filtering) had `0` mismatched pixels across all 48 frames; occupied content bounds matched predictions with `0` device px edge delta on all 48 frames; cropped-out edges (`edgeLeft`/`edgeRight` in `fit-cover`, `edgeTop`/`edgeBottom` in `small-cover`) had `0` pixels anywhere in the box; `cover` produced `0` spillover pixels into the `#ffffff` stage margin; and `fill` stretched `center` to `24×36` (`0.6667` aspect on `wide-large`) and `46×22` / `92×46` (`2.0909` / `2.0` aspect on `small-portrait`) while keeping all four edges visible. |
| Does the fixture explicitly discriminate `contain` vs `scale-down` on an intrinsically smaller image as well as downscaling? | Yes. On intrinsically larger `wide-large` (`384×192` > `192×144`), `fit-scale-down` downscales identically to `target` (`contain`) at `[16, 40, 192, 96]` with byte-identical PNG SHA-256 (`0` differing pixels) and `9,216` / `36,864` letterbox pixels. On intrinsically smaller `small-portrait` (`64×96` < `192×144`), `small-target` (`scale-down`) stays unscaled and centered 1:1 at `[80, 40, 64, 96]` with four-sided letterboxing (`21,504` / `86,016` px), whereas `small-contain` (`contain`) upscales `1.5×` to `[64, 16, 96, 144]` with left/right pillarboxing (`13,824` / `55,296` px), differing in `11,783` (scale 1) / `47,459` (scale 2) pixels. |
| Does changing only `fields.asset` discriminate asset identity with identical geometry? | Yes. `asset-swapped` mutates only `fields.asset` from `wide-large#8986738e319a9070` to `wide-alt#dedbe9a64b0cab7a` ([assets/wide-alt.png](assets/wide-alt.png), identical `384×192` `intrinsicSize` and `contain` fit). It preserves identical `pictureBounds` (`[16, 16, 192, 144]`), identical occupied content rect (`[16, 40, 192, 96]`), and identical letterbox pixels (`9,216` / `36,864`), while flipping `10,368` (scale 1) / `41,472` (scale 2) interior pixels and passing all independent `wide-alt` landmark checks. |

## Measured native result

GTK 4.24.1 (`libgtk-4-1 4.24.1+ds-1`, `libcairo2 1.18.4-3`, `libpng16.so.16.59.0`) rendered all 12 modes (`source`, `target`, `repeat`, `fit-cover`, `fit-fill`, `fit-scale-down`, `asset-swapped`, `small-source`, `small-target`, `small-contain`, `small-cover`, `small-fill`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`48` frames, `99,237,600` device pixels). Every frame had live `pictureBounds = [16, 16, 192, 144]`, `canShrink = true`, `MemoryTexture` (`flags = 3`), `0` stage spillover pixels, `0` eroded interior mismatches, `0` cropped-out edge pixels where cropped, and `0` RGB/alpha differences between mapped X11 root drawable `xwd` readbacks and GSK Cairo PNG snapshots.

| Mode | Asset (`intrinsicSize`) | `content-fit` | Occupied content box (dev px, s1 / s2) | Letterbox px (s1 / s2) | Center measured box (s1 / s2) | Center aspect (s1 / s2; exp) | Max landmark edge Δ (s1 / s2) | Cropped edges (found px) |
|---|---|---|---|---:|---|---|---:|---|
| `source`, `target`, `repeat` | `wide-large` (`384×192`) | `contain` | `[16, 40, 192, 96]` / `[32, 80, 384, 192]` | `9,216` / `36,864` | `[100, 76, 24, 24]` / `[200, 152, 48, 48]` | `1.0` / `1.0` (`1.0`) | `0` / `0` | none |
| `fit-cover` | `wide-large` (`384×192`) | `cover` | `[16, 16, 192, 144]` / `[32, 32, 384, 288]` | `0` / `0` | `[94, 70, 36, 36]` / `[189, 141, 70, 70]` | `1.0` / `1.0` (`1.0`) | `0` / `1` | `edgeLeft`: `0`, `edgeRight`: `0` |
| `fit-fill` | `wide-large` (`384×192`) | `fill` | `[16, 16, 192, 144]` / `[32, 32, 384, 288]` | `0` / `0` | `[100, 70, 24, 36]` / `[200, 141, 48, 70]` | `0.6667` / `0.6857` (`0.6667`) | `0` / `1` | none |
| `fit-scale-down` | `wide-large` (`384×192`) | `scale-down` | `[16, 40, 192, 96]` / `[32, 80, 384, 192]` | `9,216` / `36,864` | `[100, 76, 24, 24]` / `[200, 152, 48, 48]` | `1.0` / `1.0` (`1.0`) | `0` / `0` | none |
| `asset-swapped` | `wide-alt` (`384×192`) | `contain` | `[16, 40, 192, 96]` / `[32, 80, 384, 192]` | `9,216` / `36,864` | `[100, 76, 24, 24]` / `[200, 152, 48, 48]` | `1.0` / `1.0` (`1.0`) | `0` / `0` | none |
| `small-source`, `small-target` | `small-portrait` (`64×96`) | `scale-down` | `[80, 40, 64, 96]` / `[160, 80, 128, 192]` | `21,504` / `86,016` | `[104, 80, 16, 16]` / `[209, 161, 30, 30]` | `1.0` / `1.0` (`1.0`) | `0` / `1` | none |
| `small-contain` | `small-portrait` (`64×96`) | `contain` | `[64, 16, 96, 144]` / `[128, 32, 192, 288]` | `13,824` / `55,296` | `[101, 77, 22, 22]` / `[201, 153, 46, 46]` | `1.0` / `1.0` (`1.0`) | `1` / `1` | none |
| `small-cover` | `small-portrait` (`64×96`) | `cover` | `[16, 16, 192, 144]` / `[32, 32, 384, 288]` | `0` / `0` | `[89, 65, 46, 46]` / `[178, 130, 92, 92]` | `1.0` / `1.0` (`1.0`) | `1` / `2` | `edgeTop`: `0`, `edgeBottom`: `0` |
| `small-fill` | `small-portrait` (`64×96`) | `fill` | `[16, 16, 192, 144]` / `[32, 32, 384, 288]` | `0` / `0` | `[89, 77, 46, 22]` / `[178, 153, 92, 46]` | `2.0909` / `2.0` (`2.0`) | `1` / `2` | none |

| Viewport | Scale | Src vs Tgt | Tgt vs Rep | Tgt vs ScaleDown | Tgt vs Cover | Tgt vs Fill | Cover vs Fill | Tgt vs AssetSwap | Sm Src vs Tgt | Sm ScaleDown vs Contain | Sm ScaleDown vs Cover | Sm ScaleDown vs Fill | Sm Contain vs Cover | Sm Contain vs Fill | Sm Cover vs Fill | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 0 | 19,534 | 14,712 | 7,452 | 10,368 | 0 | 11,783 | 26,776 | 25,880 | 24,059 | 18,327 | 12,930 | 0 |
| 390×844 | 2 | 0 | 0 | 0 | 78,620 | 59,040 | 30,571 | 41,472 | 0 | 47,459 | 107,456 | 103,944 | 95,603 | 72,525 | 51,257 | 0 |
| 1440×920 | 1 | 0 | 0 | 0 | 19,534 | 14,712 | 7,452 | 10,368 | 0 | 11,783 | 26,776 | 25,880 | 24,059 | 18,327 | 12,930 | 0 |
| 1440×920 | 2 | 0 | 0 | 0 | 78,620 | 59,040 | 30,571 | 41,472 | 0 | 47,459 | 107,456 | 103,944 | 95,603 | 72,525 | 51,257 | 0 |

Counts are full-frame device pixels differing by more than `20` in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, `repeat`, and `fit-scale-down` had byte-identical PNG SHA-256 hashes, and `small-source` and `small-target` had byte-identical PNG SHA-256 hashes. Notice on upscaled modes (`small-contain`, `small-cover`, `small-fill`, and scale-2 `fit-cover`/`fit-fill`/`small-target`) Cairo bilinear filtering trims `1` device px at scale 1 (`1–2` device px at scale 2) along high-contrast landmark seams while preserving `0`-delta outer content bounds and `0` mismatched pixels inside every eroded landmark core.

## Scope: verified vs untested aspects

- **Verified**: GTK 4.24.1 `GtkPicture` live extraction of `asset` (content-bound `<key>#<sha16>` from live `GFile`), `fit` (`Gtk.ContentFit`), and `intrinsicSize` (live `GdkPaintable` `MemoryTexture` dimensions); fresh-process registry round-trip (`Gtk.Picture.content-fit` → `paint-picture`) and repeat stability; cross-platform lowering to `web` (`replaced-image`) carrying GTK and web loss diagnostics; all four GTK `Gtk.ContentFit` modes (`contain`, `cover`, `fill`, `scale-down`) across both downscaling (`384×192` in `192×144`) and upscaling/1:1 (`64×96` in `192×144`); explicit `contain` vs `scale-down` discrimination on an intrinsically smaller image plus downscaling equivalence on an intrinsically larger image; single-variable `asset` swap control (`wide-large` → `wide-alt`); independent region/landmark verification (eroded interiors, cropped-out edge exclusion, bounds/centroids, center stretch ratio, letterboxing, zero `cover` spillover); full-frame GSK Cairo PNG parity with raw mapped X11 root drawable `xwd` readbacks at `390×844` and `1440×920`, scales `1` and `2`.
- **Untested / explicit limitations**:
  - **Unresolved or zero intrinsic sizes**: Only synchronously loaded static local PNG `MemoryTexture` paintables (`flags = 3`, positive intrinsic dimensions) are measured. Async/deferred `GdkPaintable` loads, empty/missing paintables, or vector/symbolic paintables reporting `0×0` intrinsic size (explicitly named in GTK's registry loss string `"content-fit scales a GdkPaintable. The paintable intrinsic size can be absent until the paintable loads."`) are untested.
  - **Animation**: Animated `GdkPaintable` sources (e.g., GIF/WebP/APNG or custom paintables emitting `invalidate-contents` / `invalidate-size`) are untested.
  - **CSS `object-fit: none`**: GTK's `Gtk.ContentFit` enum defines only `fill`, `contain`, `cover`, and `scale-down`; there is no separate `none` mode (`scale-down` matches unscaled centering only when intrinsic dimensions do not exceed the allocation).
  - **Layout shrink policy and alternative image widgets**: Only `can-shrink=true` inside a fixed `192×144` allocation is measured. `can-shrink=false` (where `GtkPicture` refuses to shrink below intrinsic size and expands its parent), `alternative-text`, and `GtkImage` icon/pixel-size semantics are untested.
  - **Texture format, alpha, orientation, and color management**: Only opaque 8-bit sRGB PNG textures without EXIF orientation or ICC/HDR profiles are measured. Alpha blending, EXIF rotation, color-space conversion, and non-integer DPI scaling are untested.
  - **Cross-platform rendering, GPU backends, and physical display scanout**: Only GTK lowering and cross-platform `web` lowering diagnostics are tested here (no Web/iOS/Android/macOS re-render); non-Cairo GSK renderers (`gl`/`ngl`/`vulkan`) and physical display scanout remain unmeasured (`0` physical display samples acquired).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: 39dbc23e2894a32160c49b01b44b2e68b88fc2c6fd0a6aa1080c8b0cef910cef`)
- [Display comparison](evidence/display.json) (`sha256: 1d296ccab0e3fd3dc7cc1d47a7e93ef22c1cce34672062e25ff291fca4290f1e`)
- [Host record](evidence/host.json)
- [SHA-256 manifest](SHA256SUMS)
- Input assets: [assets/wide-large.png](assets/wide-large.png) (`384×192`, `sha256: 8986738e319a9070af1dd398b2440c458a8ca068023f9ee68e24f67258688c4e`), [assets/wide-alt.png](assets/wide-alt.png) (`384×192`, `sha256: dedbe9a64b0cab7a45a6d851216f202bb670edbbd0d75f8db2ea00d67482fa4b`), [assets/small-portrait.png](assets/small-portrait.png) (`64×96`, `sha256: 34b1bf3ab02ce6952bd292c8d6a7f881ac5df457acc9b8b8bbe29a164afd1d4e`)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.65` → `293.54` included VM hours remaining). Isolated Ubuntu 26.10 (`stonking`) runtime (initial `cmd_vq6qzpbtduqt` timed out at 360s while unpacking `x11-common`/`libunwind8`; `cmd_h2etacappxxw` completed `dpkg --configure -a` and package installs with exit 0) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1`, `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3` (`libcairo.so.2.11804.4` SHA-256 `f8ed09b8ed35a1c19be81434bf7cb0fde1c1a0355b8ac74b7d3cf97788bdffe6`), `libpng16.so.16.59.0` (`6bba994dcdc65ba08a8dddd43c1e33d6d562597b8ddc0bbde2482673b1f59760`), `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_trk59r1z4kc7` exited 0 (`2026-11-30T08:06:37.174Z`–`2026-11-30T08:06:57.059Z`). Retrieved archive (`169,822` bytes, `cmd_ey76iudokyul`) matched SHA-256 `d05de8652b2ec197ba9f48dd407cfa6259f98e918dd2f2d4e0d475fd4f5bf825`. Clean unforced stop `stop_d0e98b9a79ee64dd` completed at `2026-11-30T08:07:52.218Z` with verified snapshot `2026-11-30T08:07:52.129Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-image-fit/score.mjs \
    experiments/style-wrapper-round2/gtk-image-fit/evidence
node experiments/style-wrapper-round2/gtk-image-fit/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-image-fit/evidence
```

Verify the archived input assets, raw XWD readbacks, GTK observations, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-image-fit/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-image-fit/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-image-fit -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-image-fit/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-image-fit/run.sh" "$work"
```
