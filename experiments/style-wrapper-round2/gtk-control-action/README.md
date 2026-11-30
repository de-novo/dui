# GTK button action control (`control.action`)

Opt-in GTK 4.24.1 native pixel and activation fixture for `control.action` (`Gtk.Button` → `button` with neutral fields `label`, `enabled`, `action`). Uses an actual standalone `GtkButton` (`Gtk.Button`, CSS node `button`, internal `GtkLabel` child) — never `GtkToggleButton`, `GtkLinkButton`, `GtkCheckButton`, `GtkMenuButton`, or a drawn substitution. Reuses the isolated runtime bootstrap in [../gtk-flow-inline/runtime.sh](../gtk-flow-inline/runtime.sh), the GTK snapshot helper in [../gtk-grid-native/probe.py](../gtk-grid-native/probe.py), the PNG codec in [../../renderer-geometry-visible/png.mjs](../../renderer-geometry-visible/png.mjs), and the shared X11 XWD decoder in [../gtk-xwd.mjs](../gtk-xwd.mjs). This harness never runs on the default `dui` path.

| Question | Fixture and measured behavior |
|---|---|
| Can the registry reproduce an authored standalone `GtkButton` independently across all three `control.action` fields without `source.ui` replay? | [source.ui](source.ui) authors a standalone `240×44` `GtkButton` (`label="Save"`, `sensitive=true`, `action-name="probe.counter-primary"`, `has-frame=true`, `use-underline=false`, `can-shrink=false`, `halign=start`, `valign=start`, `focusable=true`, `can-focus=true`) inside a `#ffffff` stage with `16px` padding and a local `Gio.SimpleActionGroup` (`probe.counter-primary`, `probe.counter-alt`). `capture.py extract` verifies exact `GtkButton` GType and reads live `get_label()`, `get_sensitive()`, `is_sensitive()`, `Gtk.Actionable.get_action_name()`, child `GtkLabel` layout/bounds, `get_state_flags()`, and `compute_bounds(window)`. `lower.mjs` extracts `control.action` through [../../platform-style-rules/registry.mjs](../../platform-style-rules/registry.mjs) (`diagnostics: []`, `source.residual: {}`) and lowers to `button` (cross-platform lowering to `web` emits `button` with `check-platform-semantics` carrying GTK's `"GtkButton size comes from CSS and the child. There is no HTML user-agent button appearance."` and web's `"ua-appearance"`). `run.sh` deletes `source.ui` from the chroot before launching `capture.py realize` in a fresh process that builds standalone `Gtk.Button` instances solely from `lowered.json` and shared presentation in [authored.json](authored.json). `source`, `target`, `repeat`, `action-rebound`, and `unbound` are byte-identical in every `(width, scale)` case (`0` differing pixels). |
| Do visible label, blank falsifier, changed-label, and sensitivity controls discriminate rendered pixels and native allocations cleanly? | Yes. Explicit `DejaVu Sans 16px` CSS styles `button` (`#f2f6ff` fill, `2px` `#1d4ed8` border, `#111111` label ink), `button:disabled` (`#d6dce5` fill, `2px` `#6b7280` border, `#4b5563` label ink), and crimson `#e11d48` focus/active sentinels. Every mode allocates `buttonBounds = [16, 16, 240, 44]` with `0` stage margin spillover pixels, `0` border ring mismatches, and `0` active/focus sentinel pixels. `blank` (`label=""`, `enabled=true`) and `disabled-blank` (`label=""`, `enabled=false`) have `0` interior ink pixels in every `(width, scale)` case; subtracting them equals measured interior ink identically (`221` / `690` px for `"Save"`, `858` / `2,762` px for `"Export Archive 2026"`, `203` / `665` px for disabled `"Save"`). Decoded ink bounds match live `GtkLabel` child Pango layout ink extents within `0–1` logical px (`0–1` device px at scale 1; `0–2` device px at scale 2). Outer-wing landmarks (`x < 96` and `x >= 176` logical) have `0` / `0` ink px for `"Save"` vs `238` / `246` px (scale 1) and `787` / `770` px (scale 2) for `"Export Archive 2026"` (ink width `38` → `162` logical px). Sensitivity flips `10,489` / `42,101` px (`target` vs `disabled`/`disabled-action`) and `10,560` / `42,240` px (`blank` vs `disabled-blank`). |
| How are action binding, one-variable action rebind, GTK activation timing, and disabled outcomes separated honestly? | Visual XWD + GSK frames are captured **before** activation. Every mode then records pre-activation binding with `0` signals and `0` handler counts (`probe.counter-primary=0`, `probe.counter-alt=0`) before calling `Gtk.Widget.activate(button)` (supported programmatic GTK activation — never synthetic `emit("clicked")`, and explicitly **not** user pointer or keyboard delivery) and pumping `GLib.MainContext` for `420.4–425.0 ms` (well past GTK's `250 ms` `ACTIVATE_TIMEOUT`). (1) `source`, `target`, `repeat`, `label-changed`, and `blank` emit `Gtk.Button::activate` (`0.04–0.06 ms`), toggle `.keyboard-activating`, emit `Gtk.Button::clicked` (`251.0–254.5 ms`), and dispatch `probe.counter-primary` (`0 → 1`, `251.1–254.6 ms`) with `probe.counter-alt=0`. (2) `action-rebound` mutates only `fields.action` (`probe.counter-primary` → `probe.counter-alt`) with byte-identical presentation (`0` pixel diff vs `target`) and dispatches only `probe.counter-alt` (`0 → 1`, `probe.counter-primary=0`). (3) `unbound` (`action=""`, byte-identical pixels vs `target`) emits `activate=1` and `clicked=1` (`252.3–254.8 ms`) with `0` action dispatches, separating `Gtk.Button::clicked` from named `Gio.SimpleAction` dispatch. (4) **Honest disabled outcome**: `disabled` and `disabled-blank` disable only widget sensitivity (`button.set_sensitive(False)`, `sensitive=false`, `isSensitive=false`, `stateFlags=["dir-ltr","insensitive"]`, `initialFocusWidget=null`) while `probe.counter-primary` stays enabled in `Gio.SimpleActionGroup`; programmatic `Gtk.Widget.activate()` still returns `true`, emits `activate=1` and `clicked=1` (`251.8–255.3 ms`), and dispatches `probe.counter-primary=1` (`disabled-programmatic-activate-dispatched-enabled-action`). In `disabled-action`, the fixture disables the bound `Gio.SimpleAction` (`platformFields.actionEnabled=false`, stripped on cross-platform `web`), letting `GtkActionHelper` propagate `sensitive=false` (`0` pixel diff vs `disabled`); `Gtk.Widget.activate()` still emits `activate=1` and `clicked=1` (`250.5–253.6 ms`), while `Gio.SimpleAction` blocks dispatch (`probe.counter-primary=0`, `probe.counter-alt=0`, `disabled-clicked-emitted-action-blocked`). |

## Measured native result

GTK 4.24.1 (`libgtk-4-1 4.24.1+ds-1`, `libpango-1.0-0 1.58.0-1`, `libcairo2 1.18.4-3`, `fonts-dejavu-core 2.37-9`) rendered all 10 modes (`source`, `target`, `repeat`, `label-changed`, `action-rebound`, `unbound`, `disabled`, `disabled-action`, `blank`, `disabled-blank`) into Xvfb on November 30, 2026 at `390×844` and `1440×920`, scales `1` and `2` (`40` frames, `82,698,000` device pixels). Every frame used standalone `GtkButton` (`widgetGType = "GtkButton"`, `cssName = "button"`, child `GtkLabel`), had live `buttonBounds = [16, 16, 240, 44]`, `0` stage margin spillover pixels, `0` border ring mismatches, `0` active/focus sentinel pixels, exact blank-subtraction parity, and `0` RGB/alpha differences between mapped X11 root drawable `xwd` readbacks and GSK Cairo PNG snapshots.

| Mode | `label` | `sensitive` / `GAction` | `action` binding | `stateFlags` | `initialFocus` → captured | Interior ink (s1 / s2) | Wings L/R (s1) | Ink box (logical, s1) | `activate` / `clicked` | Handlers (pri / alt) | `clicked` ms (s1 390) | Activation outcome (`Gtk.Widget.activate`) |
|---|---|---|---|---|---|---:|---|---|---|---:|---:|---|
| `source`, `target`, `repeat` | `"Save"` | `true` / `true` | `probe.counter-primary` | `dir-ltr` | widget → `null` | `221` / `690` | `0` / `0` | `[117, 30, 38, 13]` | `1` / `1` | `1` / `0` | `251.0–254.3` | `dispatched-bound-action` |
| `label-changed` | `"Export Archive 2026"` | `true` / `true` | `probe.counter-primary` | `dir-ltr` | widget → `null` | `858` / `2,762` | `238` / `246` | `[55, 30, 162, 16]` | `1` / `1` | `1` / `0` | `251.8` | `dispatched-bound-action` |
| `action-rebound` | `"Save"` | `true` / `true` | `probe.counter-alt` | `dir-ltr` | widget → `null` | `221` / `690` | `0` / `0` | `[117, 30, 38, 13]` | `1` / `1` | `0` / `1` | `254.3` | `dispatched-bound-action` |
| `unbound` | `"Save"` | `true` / `null` | `""` (`null`) | `dir-ltr` | widget → `null` | `221` / `690` | `0` / `0` | `[117, 30, 38, 13]` | `1` / `1` | `0` / `0` | `252.3` | `clicked-without-action-binding` |
| `disabled` | `"Save"` | `false` / `true` | `probe.counter-primary` | `dir-ltr`, `insensitive` | `null` → `null` | `203` / `665` | `0` / `0` | `[117, 30, 38, 13]` | `1` / `1` | `1` / `0` | `252.5` | `disabled-programmatic-activate-dispatched-enabled-action` |
| `disabled-action` | `"Save"` | `false` / `false` | `probe.counter-primary` | `dir-ltr`, `insensitive` | `null` → `null` | `203` / `665` | `0` / `0` | `[117, 30, 38, 13]` | `1` / `1` | `0` / `0` | `250.5` | `disabled-clicked-emitted-action-blocked` |
| `blank` | `""` | `true` / `true` | `probe.counter-primary` | `dir-ltr` | widget → `null` | `0` / `0` | `0` / `0` | `null` | `1` / `1` | `1` / `0` | `252.2` | `dispatched-bound-action` |
| `disabled-blank` | `""` | `false` / `true` | `probe.counter-primary` | `dir-ltr`, `insensitive` | `null` → `null` | `0` / `0` | `0` / `0` | `null` | `1` / `1` | `1` / `0` | `253.3` | `disabled-programmatic-activate-dispatched-enabled-action` |

| Viewport | Scale | Src vs Tgt | Tgt vs Rep | Tgt vs Rebind | Tgt vs Unbound | Dis vs DisAct | Tgt vs LblChg | Tgt vs Blank | LblChg vs Blank | Tgt vs Dis | Blank vs DisBlank | Dis vs DisBlank | X11 vs GSK diff |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 390×844 | 1 | 0 | 0 | 0 | 0 | 0 | 967 | 221 | 858 | 10,489 | 10,560 | 203 | 0 |
| 390×844 | 2 | 0 | 0 | 0 | 0 | 0 | 3,105 | 690 | 2,762 | 42,101 | 42,240 | 665 | 0 |
| 1440×920 | 1 | 0 | 0 | 0 | 0 | 0 | 967 | 221 | 858 | 10,489 | 10,560 | 203 | 0 |
| 1440×920 | 2 | 0 | 0 | 0 | 0 | 0 | 3,105 | 690 | 2,762 | 42,101 | 42,240 | 665 | 0 |

Counts are full-frame device pixels differing by more than `20` in any RGBA channel. Within every `(width, scale)` case, `source`, `target`, `repeat`, `action-rebound`, and `unbound` had byte-identical PNG SHA-256 hashes, and `disabled` and `disabled-action` had byte-identical PNG SHA-256 hashes. Across all 40 frames, `Gtk.Button::activate` fired at `0.038–0.058 ms`, `Gtk.Button::clicked` fired at `250.543–255.331 ms` (after GTK's `250 ms` `ACTIVATE_TIMEOUT` cleared `.keyboard-activating`), dispatched `Gio.SimpleAction::activate` handlers fired at `250.925–255.429 ms` (32/40 modes; `0` dispatches in all 4 `unbound` and all 4 `disabled-action` modes), and wait loops ran `420.413–425.006 ms`.

## Scope: verified vs unmeasured & limitations

- **Verified**: GTK 4.24.1 standalone `GtkButton` (`Gtk.Button`, CSS node `button`, child `GtkLabel`) live extraction of all three `control.action` neutral fields (`label`, `enabled`, `action`) and fresh-process registry lowering round-trip (`Gtk.Button` → `button`) plus repeat stability without `source.ui` replay; cross-platform lowering to `web` (`button`) emitting both GTK and web `check-platform-semantics` loss strings and stripping the GTK-only `actionEnabled` residual; single-field label discrimination (`"Save"` → `"Export Archive 2026"`), independent blank falsifiers (`blank`, `disabled-blank`) with exact blank-subtraction parity, left/right outer-wing landmarks, and live child `GtkLabel` Pango layout extent alignment; sensitivity controls comparing widget-only `set_sensitive(False)` (`disabled`, `disabled-blank`) vs `Gio.SimpleAction.set_enabled(False)` (`disabled-action`); pre-trigger binding (`0` dispatches) separated from post-trigger observed dispatch against local harmless `Gio.SimpleAction` counters (`probe.counter-primary`, `probe.counter-alt`), one-variable action rebind with identical visual presentation (`action-rebound`), unbound `clicked`-without-action separation (`unbound`), and explicit `Gtk.Widget.activate` timing/wait and honest disabled outcome recording; full-frame GSK Cairo PNG parity with raw mapped X11 root drawable `xwd` readbacks at `390×844` and `1440×920`, scales `1` and `2`.
- **Unmeasured / explicit limitations**:
  - **User pointer/mouse and keyboard event delivery**: The fixture called `Gtk.Widget.activate(button)` directly. Mouse/pointer clicks and Space/Enter key delivery remain unmeasured.
  - **Interactive visual states**: All visual captures were taken unfocused and prior to activation (`capturedBeforeActivation: true`, `0` crimson sentinel pixels); focus rings (`:focus`, `:focus-visible`), hover (`:hover`), active/pressed (`:active`), and `.keyboard-activating` visual appearance remain unmeasured.
  - **Additional `GtkButton` and `GtkActionable` features**: Mnemonic underlines (`use-underline=true`), icon-only (`icon-name`) or custom composite child widgets, Adwaita style classes (`.flat`, `.suggested-action`, `.destructive-action`, `.circular`), `can-shrink=true` ellipsization, `action-target` `GVariant` parameters, and `GtkToggleButton`/`GtkLinkButton`/`GtkMenuButton` subclasses remain unmeasured.
  - **Cross-platform rendering, GPU backends, and physical display**: Only GTK lowering and cross-platform `web` lowering diagnostics are checked here (no Web/iOS/Android/macOS re-render); non-Cairo GSK renderers (`gl`/`ngl`/`vulkan`), non-integer scaling, and physical display scanout (`0` physical display samples acquired; physical display remains unmeasured).

## Evidence and host facts

- [Fixture report](evidence/report.json) (`sha256: 473990ad578e3567749f99655fe9da7ca4e2d0ed567c39f9b5ae854fb1c1bd6d`)
- [Display comparison](evidence/display.json) (`sha256: 6ed360ee098fe50a6e4761c95727693b433be3c46fac96707050add67d1e4b01`)
- [Host record](evidence/host.json)
- Action logs: [390-1](evidence/390-1/action-log.json) · [390-2](evidence/390-2/action-log.json) · [1440-1](evidence/1440-1/action-log.json) · [1440-2](evidence/1440-2/action-log.json)
- [SHA-256 manifest](SHA256SUMS)

Boat small VM `bx_b2433yv3` (`Ubuntu 24.04.4 LTS`, `Linux 6.8.0-117-generic x86_64`, Node `v24.22.1`, host `/var/lib/dpkg/status` unchanged at `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`) resumed with `--no-env --ttl 1800`, `inbound: boat-only`, `url: null`, `desktopUrl: null`, and `$0` start cost (`293.49` → `293.44` included VM hours remaining across the session). Isolated Ubuntu 26.10 (`stonking`) runtime (bootstrapped in `cmd_2pjkz0hnharm` via `../gtk-flow-inline/runtime.sh` and verified in `cmd_tvmvkamt2mbj`, `2026-11-30T09:20:19.132Z`–`2026-11-30T09:20:19.146Z`, exit 0) provided `libgtk-4-1 4.24.1+ds-1` (`libgtk-4.so.1.2400.1` SHA-256 `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81`), `gir1.2-gtk-4.0 4.24.1+ds-1`, `libglib2.0-0t64 2.90.0-1` (`libglib-2.0.so.0.9000.0` SHA-256 `9990987ffc88baf5bf5a24c0e1d39fe47834556c3a9c058917362e378f2078a3`), `libgio-2.0.so.0.9000.0` (`90e050acdf0a61be75230cb8cfa6262c6c0739bd28f72ff69c432746e2a1c58c`), `libpango-1.0-0 1.58.0-1` (`libpango-1.0.so.0.5800.0` SHA-256 `10cc5f7dfb975c45ecf7ff4156d5b9bbe49960b4db257f44646c031cdb48dfc4`), `libcairo2 1.18.4-3` (`libcairo.so.2.11804.4` SHA-256 `f8ed09b8ed35a1c19be81434bf7cb0fde1c1a0355b8ac74b7d3cf97788bdffe6`), `libpng16.so.16.59.0` (`6bba994dcdc65ba08a8dddd43c1e33d6d562597b8ddc0bbde2482673b1f59760`), `fonts-dejavu-core 2.37-9`, and `x11-apps 7.7+11build4`. Measured command `cmd_mnitevargabb` exited 0 (`2026-11-30T09:20:19.489Z`–`2026-11-30T09:20:58.817Z`). Retrieved archive (`245,379` bytes, pack `cmd_teimo9k6o2bu` / fetch `cmd_s8rm2qrthah7`) matched SHA-256 `d4ca505eecb7eac13dba3a8ffd507c7c30ecdd00302e13fb8a6a336c9d926288`. Clean unforced stop `stop_b5ee7a04eef3af46` completed at `2026-11-30T09:21:02.716Z` with verified snapshot `2026-11-30T09:21:02.650Z` and `0` active sandboxes remaining.

## Local replay and unit checks

Replay scoring and X11/XWD display verification locally from the repository root (reproducing both VM report SHA-256 hashes):

```sh
node experiments/style-wrapper-round2/gtk-control-action/score.mjs \
    experiments/style-wrapper-round2/gtk-control-action/evidence
node experiments/style-wrapper-round2/gtk-control-action/verify-display.mjs \
    experiments/style-wrapper-round2/gtk-control-action/evidence
```

Verify the archived inputs, raw XWD readbacks, GTK/state and action logs, GSK snapshots, lowered plans, and reports from this fixture directory:

```sh
shasum -a 256 -c SHA256SUMS
```

Run lightweight local unit tests and syntax checks without GTK, Xvfb, or a VM:

```sh
node --test experiments/style-wrapper-round2/gtk-control-action/lower.test.mjs \
            experiments/style-wrapper-round2/gtk-control-action/score.test.mjs
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover \
    -s experiments/style-wrapper-round2/gtk-control-action -p "*_test.py" -v
sh -n experiments/style-wrapper-round2/gtk-control-action/run.sh
node --check experiments/style-wrapper-round2/gtk-xwd.mjs
```

## Opt-in native reproduction

On an authorized Ubuntu x86_64 render machine with `$work/repo` containing this directory, `experiments/style-wrapper-round2/gtk-xwd.mjs`, `experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh`, `experiments/style-wrapper-round2/gtk-flow-block/runtime.sh`, `experiments/style-wrapper-round2/gtk-grid-native/probe.py`, `experiments/platform-style-rules`, and `experiments/renderer-geometry-visible/png.mjs`:

```sh
sudo -n unshare --mount --propagation private \
    sh "$work/repo/experiments/style-wrapper-round2/gtk-flow-inline/runtime.sh" "$work"
sh "$work/repo/experiments/style-wrapper-round2/gtk-control-action/run.sh" "$work"
```
