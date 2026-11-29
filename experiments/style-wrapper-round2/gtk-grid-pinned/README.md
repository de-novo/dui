# GTK 4.24.1 pinned grid

GTK 4.24.1 realized the exploratory grid fact from Ubuntu 26.10's published `libgtk-4-1` `4.24.1+ds-1`. The neutral, target, and changed fixture hashes match that 4.14.5 placement. This directory does not compare those pixels with the 4.14.5 frames. No source build ran (`sourceBuildStarted` is false).

The host on Boat `bx_b2433yv3` (`dui-render-forms`, small) is Ubuntu 24.04.4 LTS with glibc 2.39 and host `libgtk-4.so.1` sha256 `cdc584775543f6020a367e85ebe28e8ffec6fe107a7ff8d94bb312a8a10f3c46`. The probe loaded GTK from the Ubuntu 26.10 runtime. The probe ran inside a separate root at `/tmp/gtk-4241/root`.

For replay from stored captures, install the parent lockfile and run `node score-run.mjs` from a scratch copy of this directory. For a new capture, the published launcher uses the VM’s installed debootstrap with stonking support, the Ubuntu archive keyring and a private temporary directory. The acquisition below used an unpacked copy of debootstrap. The historical resolution record has no digest for that bootstrap package.

## Runtime

Upstream tag 4.24.1 is commit `2ea935e3ec680fb122f245b28e18c3495df8c344`. `meson.build` from that tag is sha256 `5b873274012a073ba189075862430a6407261368a4164cb992bafa9b37800a28` (35637 bytes). Required for a build: meson ≥ 1.8.0, glib/gio/gobject/gmodule ≥ 2.89.3 (`GLIB_VERSION_2_90`), pango/pangoft2/pangocairo ≥ 1.58, cairo/cairo-gobject ≥ 1.18.2, fribidi ≥ 1.0.6, harfbuzz and harfbuzz-subset ≥ 8.4.0, gdk-pixbuf ≥ 2.30, libpng, libtiff, libjpeg, epoxy ≥ 1.4, graphene ≥ 1.10. This probe also needs gobject-introspection (PyGObject) and the X11 stack (`GDK_BACKEND=x11`). Wayland, xkbcommon, gstreamer ≥ 1.28, vulkan, tracker, colord, cloudproviders, accesskit, sysprof, cups, iso-codes, and cairo-script-interpreter stay optional for this probe. Classification is in `deps.json`.

Ubuntu 26.10 (stonking) publishes the exact binary. GNOME SDK was not used. The archive index resolved `libgtk-4-1`, `gir1.2-gtk-4.0`, and `libgtk-4-common` at `4.24.1+ds-1`, with glib `2.90.0-1`, pango `1.58.0-1`, and cairo `1.18.4-3`. Release signature key id `F6ECB3762474EDA9D21B7022871920D1991BC93C` validated. Apt pin `4.24.1+ds-1` priority 1001. Upstream 4.24.2 and 4.25 were not installed.

`debootstrap` `1.0.144ubuntu1` was unpacked from its stonking deb into `/tmp` because the host image has no debootstrap binary. A user namespace failed while extracting `libpam-modules-bin` (`security.capability`). Passwordless `sudo -n` then extracted the root under `/tmp` only. The host dpkg database was not upgraded. The successful rerun found the root already at `4.24.1+ds-1` and did not repeat debootstrap.

`dpkg-query` inside the root recorded these packages. Apt also fetched `libgtk-4-common` `4.24.1+ds-1` in the same install; that name was not in the recorded query.

| package | version |
| --- | --- |
| libgtk-4-1 | 4.24.1+ds-1 |
| gir1.2-gtk-4.0 | 4.24.1+ds-1 |
| libglib2.0-0t64 | 2.90.0-1 |
| libpango-1.0-0 | 1.58.0-1 |
| libcairo2 | 1.18.4-3 |
| libc6 | 2.44-1ubuntu2 |

Also installed in that root: python3, python3-gi, xvfb, ca-certificates. Disk free at resolution was 56810340352 bytes. `/tmp` is excluded from Boat snapshots, so this root is not on the persistent disk.

## Linked libraries

`drive.py` records `/proc/self/maps` from inside the probe. `processRoot` reads as `/` in the chroot. The runtime marker is `suite=stonking` plus the dpkg lines above. `loadedGtkDiffersFromHost` is true at scale 1 and scale 2. An outer cross-check hashed `/tmp/gtk-4241/root` plus each mapped path and matched the probe hashes (`linkedCrossCheck.ok` true). Those bytes differ from the host `libgtk-4.so.1`.

| mapped path | sha256 | size |
| --- | --- | --- |
| `/usr/lib/x86_64-linux-gnu/libgtk-4.so.1.2400.1` | `dd01ee061b274caa659081705743720ae8df6d3f9e513534227fe6058999de81` | 13155456 |
| `/usr/lib/x86_64-linux-gnu/libglib-2.0.so.0.9000.0` | `9990987ffc88baf5bf5a24c0e1d39fe47834556c3a9c058917362e378f2078a3` | 1412840 |
| `/usr/lib/x86_64-linux-gnu/libgobject-2.0.so.0.9000.0` | `296d483391d16288c2b2b9d1f66377cd51b37cfffff534c41a7737401e20a139` | 408024 |
| `/usr/lib/x86_64-linux-gnu/libpango-1.0.so.0.5800.0` | `10cc5f7dfb975c45ecf7ff4156d5b9bbe49960b4db257f44646c031cdb48dfc4` | 470992 |
| `/usr/lib/x86_64-linux-gnu/libcairo.so.2.11804.4` | `f8ed09b8ed35a1c19be81434bf7cb0fde1c1a0355b8ac74b7d3cf97788bdffe6` | 1366968 |
| `/usr/lib/x86_64-linux-gnu/libgstreamer-1.0.so.0.2807.0` | `1cebd48eca451815dbc3a8f4260c019b6bde4367172feb6c231f18c504556fe6` | 1498592 |

Gtk import reported 4.24.1 at both scales. Backend `x11`, display `:100`, `GSK_RENDERER=cairo`, renderer `CairoRenderer`, paint `Gtk.Snapshot.append_color`. The C locale fallback warning and the MESA-EGL DRI3 warning are in `evidence/commands.log`. Cairo still painted. The chroot environment cleared `LD_LIBRARY_PATH`, `LD_PRELOAD`, `GI_TYPELIB_PATH`, `PKG_CONFIG_PATH`, `GTK_PATH`, `DISPLAY`, `WAYLAND_DISPLAY`, `GDK_SCALE`, and `GTK_GRID_NATIVE_SCALE_APPLIED`.

## What was compared

The probe reuses `gtk-grid-native/probe.py` and the parent `package-lock.json` pngjs decoder. `extract` reads `Gtk.Grid.query_child` and `compute_bounds`. `lower-run.mjs` lowers that fact through the existing registry to a distinct `grid-attach` target. The web `display:grid` declaration is withheld (`unconverted-css-declaration` in `evidence/withheld-css.json`). `lower-summary.json` has `withheldOperation: null` because that operation sits on `fact.source.operation`.

The falsifier changes the `span` child's span and attach width from 2 to 1. Canonical fixture hashes match the 4.14.5 exploratory placement:

| fixture | sha256 |
| --- | --- |
| neutral fact | `38bf1e6a3946b38f6aa40f0558394966573c30584476c49e18cd5b6ee3345937` |
| target | `e1aee69756141d0e096308db6b89008085a014bfcde3471b10ffb3ac9c156004` |
| changed | `b5c8123c422b264f9ec91a20d317f6928b94f772bde2b0a15bfa2d45975a3228` |

Measured columns are 40 and 60, row height 18. `query_child` returned `span` at column 0 row 0 width 2 height 1, `b` at 0,1,1,1, and `c` at 1,1,1,1. Target `span` allocation width is 100. Changed `span` allocation width is 40.

Scoring runs on the host Node process, outside the chroot, with pngjs. Full frame, channel threshold 20, one repeat. Scale 2 textures are logical size times 2.

`evidence/report.json` records `role: pinned-4.24.1`, `ok: true`, `pinned4241: true`, `gtkVersion: 4.24.1`, `toolkit: true`, `linkedOk: true`, `fourCases: true`, scored frames 4, scored samples 8269800. Every source frame matches its independently realized target exactly (`overThreshold` 0, `maxChannel` 0, sha256 equal). Every changed-span comparison is nonzero. Every repeat matches its target.

| scale | viewport | texture | source = target = repeat sha256 | changed sha256 | changed px | box |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 390×844 | 390×844 | `6997e978717f1ba978ee8b60261fa854ca980bb3580d053956a1384b7fd691ec` | `a56cb0a1b3ab3e8772ab4efd7140907b9e8282c2bb578af64d84100b9509092c` | 1080 | 40,0 60×18 |
| 1 | 1440×920 | 1440×920 | `7ed14e71e894cd8d3f27ee94bc6071121185d6f427a53c52a50f5e5cbdb9237b` | `d5959b1be1871214c6f581263e71fbdf97329925093586820a8f3a38ffe3c5ef` | 1080 | 40,0 60×18 |
| 2 | 390×844 | 780×1688 | `134500f13a1acd492a7a5bf74809f650d16e1c9dfccc882c2d7ab7464b5dc49f` | `bd3525c40bb24731d30740d47fb95f8c97cfd5497800d75cf7eaf0eb87df0362` | 4320 | 80,0 120×36 |
| 2 | 1440×920 | 2880×1840 | `6705ca75dbc70fff44df5fe00e24993e5f47992fb523d47ed8de9a6d7f426753` | `932274e228b5695aeac1bb07cc41324ae00ad667b443a282c318c6f03d639250` | 4320 | 80,0 120×36 |

`maxChannel` on each changed frame is 197. Repeat `overThreshold` is 0. All sixteen dimension checks are true. The same sha256 values are stored for the 28 PNGs under `evidence/png/` in `report.json` `pngSha256`. Plates: `plate-390-scale1.png`, `plate-1440-scale1.png`, `plate-390-scale2.png`, `plate-1440-scale2.png`.

## Baseline

`evidence/baseline-compare.json`: `dpkgUnchanged` true, `donorUnchanged` true, `hostGtkUnchanged` true. dpkg status sha256 stayed `99c203bac3802e32355d83803070c104107ef31403fc6bdf12e42c1b901ad2fd`. OS stayed Ubuntu 24.04.4 LTS. Host gtk path and sha256 stayed the values above. `pkg-config gtk4` is absent on the host. `/home/user/.nvm` stayed `977563e97ddc66facf3a8e31c6cff01d236f09bd` and clean. `/home/user/astro-cause` still has no HEAD and status `?? experiments/`. `/home/user/dui` is absent. Those trees were not modified.

## Commands

Node tests on the successful rerun: 12 pass, 0 fail. The earlier user-namespace attempt exited before a complete score. Inner clock of the scored run is 2026-11-29T23:49:42Z through 2026-11-29T23:49:46Z:

```
node --test gtk-grid-native/lower.test.mjs gate.test.mjs score.test.mjs gtk-grid-pinned/compare.test.mjs
chroot xvfb-run python3 gtk-grid-pinned/drive.py extract --scale 1
node gtk-grid-pinned/lower-run.mjs
chroot xvfb-run python3 gtk-grid-pinned/drive.py extract --scale 2
chroot xvfb-run python3 gtk-grid-pinned/drive.py realize --scale 1
chroot xvfb-run python3 gtk-grid-pinned/drive.py realize --scale 2
node gtk-grid-pinned/score-run.mjs
```

Score stdout: `{"ok":true,"pinned4241":true,"gtkVersion":"4.24.1","toolkit":true,"linkedOk":true,"fourCases":true,"scoredSampleCount":8269800}`.

## Boat

Resume of `bx_b2433yv3` was logged at 2026-11-29T23:46:00Z (`--no-env --ttl 1800`, next start dollars 0, included hours 295.66). `archiveAfter` was 2026-11-30T00:16:01.396Z. Inbound stayed `boat-only`. `url` and `desktopUrl` stayed null. No other VM was started. No commit and no external post.

Unforced stop `stop_ddff646b97c9a20d` was requested at 2026-11-29T23:53:01.217Z and completed at 2026-11-29T23:53:02.601Z (`forced` false). State is `stopped`. `stoppedAt` is 2026-11-29T23:53:02.570Z. `lastSnapshotStatus` is `completed`. `snapshotVerifiedAt` is 2026-11-29T23:53:02.531Z, after the stop request. That snapshot is `71aa023c-941a-4f70-ad5b-4a0a55970ee0`, kind `incremental`, origin `captured`. `url` and `desktopUrl` are null. Inbound stayed `boat-only` (`network.status` was `pending` at the stop read). The stop line in `~/.t3/handoff/boat-starts.log` is marked not a start.
