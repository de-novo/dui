# GTK single-line edit control (`control.edit`)

Opt-in GTK 4.24.1 native pixel fixture for `control.edit` (`Gtk.Text` → `single-line-text` with neutral fields `value`, `hint`, `enabled`). Uses actual standalone `GtkText` (`Gtk.Text`, CSS node `text`) — never `GtkEntry` or a drawn substitution. Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG codec in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce authored standalone `GtkText` widgets independently across all three `control.edit` fields? | [source.ui](source.ui) authors two standalone `280×44` `GtkText` widgets (`halign=start`, `valign=start`, `width-chars=12`, `propagate-text-width=false`, `truncate-multiline=true`, `xalign=0.0`, `focusable=true`, `can-focus=true`, `sensitive=true`, `editable=true`) inside a `#ffffff` stage with `16px` padding: `text-primary` (`value="Ada 42"`, `hint="Enter name"`, `enabled=true`) and `text-empty` (`value=""`, `hint="Enter name"`, `enabled=true`). `capture.py extract` verifies `isinstance(w, Gtk.Text)` and `not isinstance(w, Gtk.Entry)` and reads live `get_text()`, `GtkEntryBuffer`, `get_placeholder_text()`, `get_sensitive()`, `is_sensitive()`, `get_editable()`, `get_state_flags()`, focus/selection/caret state, `compute_cursor_extents()`, and `compute_bounds(window)`. `lower.mjs` extracts `control.edit` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`diagnostics: []`, `source.residual: {}`) and lowers to `single-line-text` (cross-platform lowering to `web` emits `text-input` with `check-platform-semantics` carrying GTK's loss string `"GtkText is a single-line entry. Input-method and CSS node padding are not a user-agent stylesheet."` and web's `"ua-appearance-ime"`). `capture.py realize` runs in a fresh process without reading `source.ui`, creating standalone `Gtk.Text` instances from `lowered.json` and shared presentation in [authored.json](authored.json). `source`, `target`, and `repeat` are byte-identical in every `(width, scale)` case (`0` differing pixels), as are `empty-source` and `empty-target`. |
| Do value, populated-vs-empty-with-hint, and hint-on-empty controls discriminate rendered glyphs against independent blank falsifiers and geometric landmarks? | Yes. Explicit `DejaVu Sans 16px` CSS styles `text` (`#f2f6ff` fill, `2px` `#1d4ed8` border, `#111111` value ink), `text > placeholder` (`#b45309` warm-amber hint ink, `opacity: 1`), `text:disabled` (`#d6dce5` fill, `2px` `#6b7280` border, `#4b5563` ink), and `text:disabled > placeholder` (`#9a480f` ink), plus `#e11d48` caret and `#ec4899` selection sentinels. `blank` (`value=""`, `hint=""`, `enabled=true`) and `disabled-blank` (`enabled=false`) have `0` interior ink pixels in every `(width, scale)` case; subtracting them from every non-blank mode equals the mode's measured interior ink pixel count identically (`315` / `964` for `target`, `836` / `2,713` for `value-changed`, `494` / `1,549` for `empty-target`, `1,004` / `3,268` for `hint-changed-empty`, `286` / `936` for `disabled-populated`, `492` / `1,546` for `disabled-empty-hint`). Alpha-invariant darkening-vector hue classification confirms `100%` value ink (`0` placeholder px) in all populated modes and `100%` placeholder ink (`0` value px) in all empty-with-hint modes. Decoded ink bounds match live `gtk_text_compute_cursor_extents` (in `GtkText` content-box coordinates offset by `12, 10`) within `0–1` logical px (`0–3` device px) and match Pango placeholder ink extents within `0–1` logical px (`0–2` device px). Right-zone length landmarks confirm `0` ink past `x=130` for `"Ada 42"` vs `293` / `920` px for `"Grace Hopper 1906"` (`cursorAdvancePx` `56 → 156`), and `0` ink past `x=145` for `"Enter name"` vs `393` / `1,255` px for `"Search workspace 2026"` (ink width `92 → 190` logical px). |
| How are hint-while-populated, `enabled` (widget sensitivity), `editable`, and focus/selection/caret distinguished without ambiguity? | (1) `hint-changed-populated` mutates only `fields.hint` (`"Enter name"` → `"Search workspace 2026"`) while `value="Ada 42"`: live GTK `placeholder-text` updates cleanly while `value` stays rendered with `0` placeholder pixels and `0` full-frame pixel diff vs `target` (byte-identical PNG; the scorer verifies state change without assuming a pixel change). (2) `disabled-populated`, `disabled-empty-hint`, and `disabled-blank` set `sensitive=false`: live GTK state records `sensitive=false`, `isSensitive=false`, `stateFlags=["dir-ltr","insensitive"]`, and `initialFocusWidget=null` on `window.present()`, while `text:disabled` shifts `12,207`–`12,320` px (scale 1) / `49,098`–`49,280` px (scale 2) yet still paints value ink (`286` / `936` px vs `disabled-blank`) and placeholder ink (`492` / `1,546` px vs `disabled-blank`). (3) `readonly-editable-false` carries `editable: false` as a GTK platform residual (`platform-specific-field`, preserved in GTK `platformFields` and stripped on cross-platform `web`): live GTK state records `editable=false` with `sensitive=true`, `isSensitive=true`, `hasInsensitiveFlag=false`, and `initialFocusWidget="realized-readonly-editable-false"` on `window.present()` (confirming GTK still treats `editable=false` as sensitive and focusable, unlike `sensitive=false`), with `0` pixel diff vs `target` (byte-identical PNG) and `12,207` / `49,098` differing pixels vs `disabled-populated`. (4) Every mode disables cursor blink, select-on-focus, and keynav-caret (`GtkSettings`), clears post-present focus (`window.set_focus(None)`), and records `focusable=true`, `canFocus=true`, `hasFocus=false`, `isFocus=false`, `windowFocusWidget=null`, `selection.hasSelection=false`, `caretExpectedVisible=false`, and `0` crimson caret / magenta selection sentinel pixels. |

## Measured native result

GTK 4.24.1 (`libgtk-4-1 4.24.1+ds-1`, `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`) rendered all 13 modes (`source`, `target`, `repeat`, `value-changed`, `empty-source`, `empty-target`, `hint-changed-empty`, `hint-changed-populated`, `disabled-populated`, `disabled-empty-hint`, `readonly-editable-false`, `blank`, `disabled-blank`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`52` frames, `107,507,400` device pixels). Every frame used standalone `GtkText` (`isGtkEntry = false`, `cssName = "text"`), had live `textBounds = [16, 16, 280, 44]`, `0` stage margin spillover pixels, `0` border ring mismatches, `0` caret or selection sentinel pixels, exact blank-subtraction parity, and `0` RGB/alpha differences between mapped X11 root drawable `xwd` readbacks and GSK Cairo PNG snapshots.

| Mode | `value` | `hint` | `sensitive` / `editable` | `stateFlags` | `initialFocus` → captured | Cursor adv (px) | Interior ink (s1 / s2) | Value / Hint ink (s1) | Right-zone ink (s1 / s2) | Ink box (logical, s1) |
|---|---|---|---|---|---|---:|---:|---|---:|---|
| `source`, `target`, `repeat` | `"Ada 42"` | `"Enter name"` | `true` / `true` | `dir-ltr` | widget → `null` | `56` | `315` / `964` | `315` / `0` | `0` / `0` | `[28, 30, 55, 13]` |
| `value-changed` | `"Grace Hopper 1906"` | `"Enter name"` | `true` / `true` | `dir-ltr` | widget → `null` | `156` | `836` / `2,713` | `836` / `0` | `293` / `920` | `[29, 30, 155, 16]` |
| `empty-source`, `empty-target` | `""` | `"Enter name"` | `true` / `true` | `dir-ltr` | widget → `null` | `0` | `494` / `1,549` | `0` / `494` | `0` / `0` | `[29, 30, 92, 13]` |
| `hint-changed-empty` | `""` | `"Search workspace 2026"` | `true` / `true` | `dir-ltr` | widget → `null` | `0` | `1,004` / `3,268` | `0` / `1,004` | `393` / `1,255` | `[29, 30, 190, 16]` |
| `hint-changed-populated` | `"Ada 42"` | `"Search workspace 2026"` | `true` / `true` | `dir-ltr` | widget → `null` | `56` | `315` / `964` | `315` / `0` | `0` / `0` | `[28, 30, 55, 13]` |
| `disabled-populated` | `"Ada 42"` | `"Enter name"` | `false` / `true` | `dir-ltr`, `insensitive` | `null` → `null` | `56` | `286` / `936` | `286` / `0` | `0` / `0` | `[28, 30, 55, 13]` |
| `disabled-empty-hint` | `""` | `"Enter name"` | `false` / `true` | `dir-ltr`, `insensitive` | `null` → `null` | `0` | `492` / `1,546` | `0` / `492` | `0` / `0` | `[29, 30, 92, 13]` |
| `readonly-editable-false` | `"Ada 42"` | `"Enter name"` | `true` / `false` | `dir-ltr` | widget → `null` | `56` | `315` / `964` | `315` / `0` | `0` / `0` | `[28, 30, 55, 13]` |
| `blank` | `""` | `""` | `true` / `true` | `dir-ltr` | widget → `null` | `0` | `0` / `0` | `0` / `0` | `0` / `0` | `null` |
| `disabled-blank` | `""` | `""` | `false` / `true` | `dir-ltr`, `insensitive` | `null` → `null` | `0` | `0` / `0` | `0` / `0` | `0` / `0` | `null` |

| Viewport | Scale | Src vs Tgt | Tgt vs Rep | Emp Src vs Tgt | Tgt vs Val | Tgt vs Emp | Tgt vs Blank | Emp vs Blank | Emp vs HintChg | Tgt vs HintPop | Tgt vs DisPop | Emp vs DisEmp | Blank vs DisBlank | DisPop vs DisBlank | DisEmp vs DisBlank | Tgt vs RO | RO vs DisPop | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 0 | 1,001 | 657 | 315 | 494 | 1,121 | 0 | 12,207 | 12,320 | 12,320 | 286 | 492 | 0 | 12,207 | 0 |
| 390×844 | 2 | 0 | 0 | 0 | 3,289 | 2,083 | 964 | 1,549 | 3,630 | 0 | 49,098 | 49,280 | 49,280 | 936 | 1,546 | 0 | 49,098 | 0 |
| 1440×920 | 1 | 0 | 0 | 0 | 1,001 | 657 | 315 | 494 | 1,121 | 0 | 12,207 | 12,320 | 12,320 | 286 | 492 | 0 | 12,207 | 0 |
| 1440×920 | 2 | 0 | 0 | 0 | 3,289 | 2,083 | 964 | 1,549 | 3,630 | 0 | 49,098 | 49,280 | 49,280 | 936 | 1,546 | 0 | 49,098 | 0 |

Counts are full-frame device pixels differing by more than `20` in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, `repeat`, `hint-changed-populated`, and `readonly-editable-false` had byte-identical PNG SHA-256 hashes, and `empty-source` and `empty-target` had byte-identical PNG SHA-256 hashes. Note `gtk_text_compute_cursor_extents` reports coordinates in `GtkText`'s content box (offset `[12, 10]` logical px inside the `2px` border + `8px 10px` padding).

## Scope: verified vs unmeasured & limitations

- **Verified**: GTK 4.24.1 standalone `GtkText` (`Gtk.Text`, not `GtkEntry`) live extraction of all three `control.edit` neutral fields (`value`, `hint`, `enabled`) and fresh-process registry lowering round-trip (`Gtk.Text` → `single-line-text`) plus repeat stability for both populated and empty-with-hint controls; cross-platform lowering to `web` (`text-input`) emitting both GTK and web `check-platform-semantics` loss strings and stripping the GTK-only `editable` residual; single-field value change (`"Ada 42"` → `"Grace Hopper 1906"`), populated vs empty with hint, changed hint on empty (`"Enter name"` → `"Search workspace 2026"`), changed hint while populated (state-only verification without assuming pixel change), enabled vs disabled via widget sensitivity (`sensitive=false`, `GTK_STATE_FLAG_INSENSITIVE`, `:disabled`) across populated, empty-with-hint, and blank widgets; explicit distinction between `editable=false` (`sensitive=true`, no `insensitive` flag, focusable on `present()`) and `sensitive=false`; explicit focus/selection/caret state recording and crimson/magenta sentinel checks; independent blank falsifiers (`blank`, `disabled-blank`) with exact blank-subtraction ink parity, alpha-invariant value-vs-placeholder hue separation, right-zone length landmarks, and live `compute_cursor_extents` / Pango placeholder extent alignment; full-frame GSK Cairo PNG parity with raw mapped X11 root drawable `xwd` readbacks at `390×844` and `1440×920`, scales `1` and `2`.
- **Unmeasured / explicit limitations**:
  - **Keyboard input and IME**: No synthetic or real key events were delivered, and interactive typing, editing, cursor movement, clipboard/selection interaction, and IME/preedit/dead-key composition (explicitly noted in GTK's registry loss string `"GtkText is a single-line entry. Input-method and CSS node padding are not a user-agent stylesheet."`) remain unmeasured.
  - **Focused, caret, selection, and overwrite visuals**: All captures were deliberately stabilized unfocused, unselected, and caret-free (`gtk-cursor-blink=false`, `gtk-entry-select-on-focus=false`, `gtk-keynav-use-caret=false`, `window.set_focus(None)`) to eliminate blinking-caret and auto-selection ambiguity; active focus rings, visible caret geometry, selection highlights, and overwrite-mode block cursors remain unmeasured.
  - **Additional `GtkText` / `GtkEntry` features**: Password masking (`visibility=false` / `invisible-char`), horizontal scrolling and `undershoot.left`/`undershoot.right` when text exceeds the `256px` content width, `max-length` truncation, `input-purpose`/`input-hints`, emoji completion, Pango attributes/tabs on `GtkText`, `GtkEntry` wrapper chrome (icons, progress bar, default Adwaita entry CSS padding), RTL/bidi editing, and multi-line `GtkTextView` remain unmeasured.
  - **Cross-platform rendering, GPU backends, and physical display**: Only GTK lowering and cross-platform `web` lowering diagnostics are checked here (no Web/iOS/Android/macOS re-render); non-Cairo GSK renderers (`gl`/`ngl`/`vulkan`), non-integer scaling, and physical display scanout (`0` physical display samples acquired; physical display remains unmeasured).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: e72f2788fe58395a1cefea6dc549cc6c54a227b1b094ebafd77a51aa5f5e9902`)
- [Display comparison](evidence/display.json) (`sha256: b35b05197d0718b4318d15d5ad153f85480244a8a4e0af309064f62f9290c6a8`)
- [Host record](evidence/host.json)
- [SHA-256 manifest](SHA256SUMS)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.54` → `293.49` included VM hours remaining). Isolated Ubuntu 26.10 (`stonking`) runtime (`cmd_y7ojt3dutsjn`, `2026-11-30T08:45:53.924Z`–`2026-11-30T08:47:13.408Z`, exit 0) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1` (`libglib-2.0.so.0.9000.0` SHA-256 `9990987ffc88baf5bf5a24c0e1d39fe47834556c3a9c058917362e378f2078a3`), `libpango-1.0-0 1.58.0-1` (`libpango-1.0.so.0.5800.0` SHA-256 `10cc5f7dfb975c45ecf7ff4156d5b9bbe49960b4db257f44646c031cdb48dfc4`), `libcairo2 1.18.4-3` (`libcairo.so.2.11804.4` SHA-256 `f8ed09b8ed35a1c19be81434bf7cb0fde1c1a0355b8ac74b7d3cf97788bdffe6`), `libpng16.so.16.59.0` (`6bba994dcdc65ba08a8dddd43c1e33d6d562597b8ddc0bbde2482673b1f59760`), `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_hzbhxytpkcds` exited 0 (`2026-11-30T08:49:51.816Z`–`2026-11-30T08:50:18.412Z`). Retrieved archive (`387,263` bytes, pack `cmd_9nwxkp3zgqk3` / fetch `cmd_wukzcotgyp0z`) matched SHA-256 `088b5d9e8d813d21d6a5d2007add4a45d5d47927135031c0a79292f3e7c7e160`. Clean unforced stop `stop_b1e905718738db48` completed at `2026-11-30T08:50:56.551Z` with verified snapshot `2026-11-30T08:50:56.472Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-control-edit/score.mjs \
    experiments/style-wrapper-round2/gtk-control-edit/evidence
node experiments/style-wrapper-round2/gtk-control-edit/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-control-edit/evidence
```

Verify the archived inputs, raw XWD readbacks, GTK observations, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-control-edit/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-control-edit/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-control-edit -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-control-edit/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-control-edit/run.sh" "$work"
```
