# Native reference for length bases

Paired Chrome frames for the frozen stylesheet. The reader study above this directory did not capture PNGs. These frames were taken on the already running research VM `bx_8n7e9nby` (`dui-render-web`). Cascade `bx_aej8h4ec` was stopped and was not used. Nothing was created, forked, resumed, or stopped. The scratch was `/tmp/wlb-nr-cacc979-native` and was removed after the hash transfer. Chrome stayed on `127.0.0.1`.

Chrome `151.0.7922.108`. Node `v24.22.1`. Linux `6.8.0-117-generic x86_64`. Viewports `390×844` and `1440×920`. Channel delta `20`. `122` gates, `0` failed. Numbers are in [evidence/results.json](evidence/results.json).

Fixture helpers are imported from [../fixture.mjs](../fixture.mjs): `loadSource`, `readLengths`, `swapWidthBases`, `completedReplayLabels`. Used lengths come from [../read.mjs](../read.mjs). Pages come from [../fixture-page.mjs](../fixture-page.mjs).

## Frozen inputs

Copied before capture into [frozen/](frozen/). [frozen/hashes.json](frozen/hashes.json). The capture hashed them again and they still matched `loadSource()`.

| File | sha256 |
| --- | --- |
| `lengths.css` | `e9f8881c04cc7865cf54250304c39c83b5fccb19e2f983cdaa06d0cbff5e0044` |
| `context.json` | `0da366fdc03c88d322047887c98ca9c851ce2f69fed91b506e5b8559ed3fee5c` |
| `oracle.html` | `b6bc7d4471a814f379a1071b1796ef893a7a82e794f1f9b39f7308bf96080858` |
| `mixed.html` | `dd63dffd7dd7f1ecbc08156c93ea6cb3c18c395b2473572b7100e56c79f6f5f5` |
| `unknown.html` | `ba553e5698b20a9c635d54d2da4c8cc292606e545a1642f98cc13f68156993d4` |

The reference page links `lengths.css` and has no style block. Candidate pages are drawer HTML and do not link that file. `oracle.html` stays a separate document (`b6bc7d44…`). The CSS hash was the same after every candidate.

## Measured neutral used lengths

Chrome on the linked stylesheet, both widths:

| Case | Used width | Font size |
| --- | --- | --- |
| `em-width` | 20px | 10px |
| `em-font` | 80px | 32px |
| `pct` | 100px | 16px |
| `rem` | 40px | 10px |

`pct` is 100px at 390 and at 1440. Basis-aware used pixels match these frames: full-frame delta is 0, and the PNG sha256 equals the source PNG at both widths (`889fb525…` at 390, `2fc17cf5…` at 1440).

## Arms

Each arm was shot twice. Repeat full-frame pixels with channel delta greater than 20: `0` at both widths. Every frame's own nonblank count is between 16000 and 28000.

| Arm | What changed | 390 full-frame delta against source |
| --- | --- | --- |
| source | frozen CSS file | 0 against its repeat |
| old-used | completed-replay references, then used pixels | 7428 |
| basis-used | element-font, parent-font, containing, root | 0 |
| wrong-used | plan-only swap of the em and percent references | 7344 |

Old used width of `em-width` is 4px (`2` with reference `containing`). Its `font-size: 2em` reference is also `containing`, which does not resolve a font size, so that box is not painted. Wrong-used keeps the units `2em` and `50%` and paints 4px and 500px. After that candidate, the source PNG hash was unchanged. The wrong PNG hash is `4f55eeab…` at 390 and `edbe14ae…` at 1440, different from both the source and the basis frame.

Plates: [evidence/plate-390.png](evidence/plate-390.png), [evidence/plate-1440.png](evidence/plate-1440.png). Raw frames are `evidence/raw/<width>-<arm>.png`.

## Font controls and lost context

Parent font 16px to 18px, in the stylesheet and in the basis drawer: `em-font` becomes 36px. `em-width` stays 20px, `pct` width stays 100px, `rem` stays 40px. The percent box inherits the parent font, so its computed font size becomes 18px. Full-frame delta against the neutral source is 1604. The basis drawer matches that Chrome frame (delta 0).

Element font on `em-width` from 10px to 14px: that box becomes 28px. `em-font` stays 32px, `pct` stays 100px, `rem` stays 40px. Full-frame delta is 192. The basis drawer matches. The old used width stays 4px at both viewports.

With no context numbers, all four used lengths are null. Dropping only the element font leaves `em-width` unresolved and `em-font` at 32. Dropping only the parent font leaves `em-font` unresolved and `em-width` at 20. Those frames differ from the source by 11506 and 5452 pixels at 390.

## Transfer

`boat exec` returned a 26172-byte tar, sha256 `5627ad3c5e2a5ec98c173f4c29757e6d5c37391699b8745911714a331b6dba64`, in two base64 chunks of at most 20480 characters. 32 PNGs and 2 JSON files. Each extracted file matched its chunk manifest.
