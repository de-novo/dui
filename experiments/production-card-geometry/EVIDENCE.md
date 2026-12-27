> Historical experiment with a retired viewer. Reproduce only at the recorded revision. Use the [current runtime contract](../../docs/en/roadmap.md) for new work.

# Outer card geometry evidence (#502)

Probe: [RECIPE.md](RECIPE.md). Production main `3b2f54fd7007e5069e5b13945271a052dddc6c0a`. The scored document is the viewer source model, screen `route:/`, component `src/preview.tsx#Viewer`.

## Archive and selection

Inner control bytes, not the scored card:

- runs.json `6d75a466274a05ead2320955bccf80a4df6f3567a11c649f51518b87f90916e3`
- shadcn-admin graph `39e6177c6755d9c1e0b78aaa0f4678a372d437660bfdf6dc9ae77ff21a240cf7`
- audit `f1393c1b2e74b5c08a672e1f6606e238dada4f497d93ad1fc0f8f4720d6b2126`

Pinned outer `--entry src/preview.tsx` run `0001795893139455-8GbmjE`:

- graph `533d6d09f1d6e930577f8b19a7bb64b63af4171426dfa836bf3723cdb0338699`
- source model `200bc90221010dff2b22a1ba20f6c47573679f03a9b4fee91f5787edadd3c82a`
- serve key `86625539c3ff3c877f18b8556e7d598bbb60f3f3ee1799d85051dc5feded5c46`

Ordinary `dui map apps/canvas` and direct-bare `dui map` from `apps/canvas` both exited 0 and matched those two hashes. `sourceEntry` is `src/preview.tsx`. Screens are `route:/` (Viewer), `route:/?view=diff`, and `route:/?view=model`. Raw result: `captures/logical-stock/compare.json`.

Selection uses the public URL. `view=overview` keeps the screen selected and the inspector closed. `width` and `height` set the model viewport.

```
?run=86625539c3ff3c877f18b8556e7d598bbb60f3f3ee1799d85051dc5feded5c46&screen=route%3A%2F&view=overview&width=1440&height=920
?run=86625539c3ff3c877f18b8556e7d598bbb60f3f3ee1799d85051dc5feded5c46&screen=route%3A%2F&view=overview&width=390&height=844
```

## Outer host

Parity rows use host Chrome 3000×2000, device pixel ratio 1, mobile emulation off, and the product control "Zoom to 1:1 actual capture size". The crop is the mounted `.approximate-model-content` rect at clip scale 1. Flow scale is 1. All 17 ancestors contain the target. The four edges hit `.approximate-model-frame`.

`captures/logical-after/summary.json` records that click: `zoomClicked` true, content scale 1, and flow scale 1 at both 1440×920 and 390×844. There is no video, trace, or HAR of it. No already-on #514 public demo was available for another capture, and no VM was started. A session recording of the 1:1 selection is pending.

Host controls that stayed visible: Select workspace, Collapse rail, Zoom In, Zoom Out, Fit View, Find screen, Minimap, Zoom to 1:1 actual capture size, Map options, Inspect screen. These are viewer chrome. They are not the card's primary content.

## Border repair

Stock `.screen-card.selected` set `border-width: 2px` on a border-box card. Expanded source-model metrics reserve 1px outside the logical width, and `.model-frame-shell` scales to the content box. Measured model rects:

| Row | Border | Content scale | Rect | PNG |
|---|---|---|---|---|
| 1440×920 stock | 2px | 0.998611 | 1438×918.72 | 1438×918 |
| 390×844 map stock | 2px | 0.994872 | 388×839.67 | 388×839 |
| 1440×920 repaired | 1px | 1 | 1440×920 | 1440×920 |
| 390×844 map repaired | 1px | 1 | 390×844 | 390×844 |

The stock PNGs are the wrong size. There is no pixel delta against them, and no percentage of those undersized frames. Metrics: `captures/logical-stock/summary.json`. Repaired metrics: `captures/logical-after/summary.json`. The shadow ring is unchanged. `nodeMetrics` still adds 10px of horizontal chrome below 800px.

The 1px width applies only to `.screen-card.selected:has(.model-frame-shell)`. That shell is the scaled frame at both measured widths, including the 390 model, which is expanded and is not `.screen-card-large`. `.screen-card.selected` keeps `border-width: 2px` for image and other cards. Those cards are not in the model crops, so this evidence does not show that their selection looks the same. A capture of a selected image or compact card is pending.

## Frozen unresolved-versus-native score

Linux subtract of the public fixture blobs at `888b59e36465545f7a55a4c69dd2ce9b27a5edc6`. `compare-pixels.py` blob `8f772ae969ac0b34fc31f70a11f8811ae6214ec4`. No resize. VM `bx_pkntwmgb` was already on, then stopped with snapshot `2026-11-28T19:46:08.914Z`. The counts are also in [#522](https://github.com/de-novo/dui/pull/522) and on [#502](https://github.com/de-novo/dui/issues/502). Denominators are the full 1440×920 and 390×844 frames.

| Width | Denominator | Exact | >2 | >20 |
|---|---:|---:|---:|---:|
| 1440×920 | 1324800 | 158463 | 1108310 | 51797 |
| 390×844 | 329160 | 175418 | 112644 | 48425 |

## Public fixtures

Repaired mounted crops, the pre-manifest reference once 1:1 holds:

- `fixtures/unresolved-mounted-1440x920.png` sha256 `3fce607e4e7a3f6d2bf9d3fa13d1bf9c9c7e638d74c6ab39318bcaa5b1caf8ad` (1440×920)
- `fixtures/unresolved-mounted-390x844.png` sha256 `1bcba7fc9fbebf4fe11d86a12006701d41cf6fc81f7e0f055dbb6163b3b52af2` (390×844)

Frozen native capture `~/.t3/handoff/dui-502-demo-ref`, pair `a`, copied here without regeneration:

- `fixtures/native-reference-1440x920.png` sha256 `d7338c295ce2372685661a0c2f803386c03a12f6c618748b708885b43f4f8e30`
- `fixtures/native-reference-390x844.png` sha256 `a37ee558a0fc2b2e4c70e9635ec03e1ed872f6e3ae8fb7a1c31affeb806af4d4`

The native repeat, already scored on Linux and not recomputed here (`summary.json` in that handoff):

- 390×844, 329160 px: gt0 0, gt2 0, gt20 0
- 1440×920, 1324800 px: gt0 87, gt2 60, gt20 45, max 56

The unresolved-versus-native counts are the table above. They are the pre-manifest reference. Stock crops stay out of that subtract.

## What the card shows

The repaired crops paint unresolved source placeholders (`staticDemo`, unresolved components, `Dialog.Root`). The archive catalog is not mounted. Absent from the card: a runs-backed workspace picker and the shadcn dashboard. Placeholder tokens are scanned labels, not primary controls.

## Desktop and mobile behavior

At 1440 the host `matchMedia` and the model viewport agree. At 390 inside the 3000×2000 host, host `matchMedia` stays desktop and the model viewport is mobile (`max-width: 768px` and `max-width: 390px` hold on the model). The shadow stylesheet has no `@media` rules. The exact 390×844 deck viewer matches the model viewport.

`fixtures/mobile-deck-ux-390x844.png` sha256 `cdec3ceddef3884b1ba581cebb299e898cdb4cd0503e066d8b5cb4587d139875` is the deck fit, not a parity crop. Logical model 390×844, scale 0.899519, border 1px, no 1:1 control, bottom past the deck. The same PNG hash was recorded before the border repair.

## Edits withheld

No per-width baseline of 10 real picker-control edits is included. This card did not show a keyed picker control in that cohort. Plan those edits with #514 after the manifest mounts one.
