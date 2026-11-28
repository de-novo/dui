# style.default and length.resolve

Linux Chrome on the research cascade VM, compared with the frozen run39 card. Replay writes only strings taken from the frozen model, its sidecar CSS, or the frozen negative stylesheet. Used boxes are measured after paint.

Capture viewports are 390×844 and 1440×920. Pixel counts use channel delta 20. The crop is the top-left 360×300. Chrome was opened twice. The candidate arm was painted twice.

Build: Linux 6.8.0-117-generic x86_64, Node v24.22.1, Chrome/151.0.7922.108. Frozen card bundle `7bbfcdf272b14b29ffa6052ac2df88e7d83eb8a7d12280b80994963f90146d74`. Wrapper file `2d9649f674721e88fdcd07d71a26946fdcaada50aee22383f4f570fce0ed3d62`. The 390 and 1440 models are the same bytes. Each sidecar hash matches the hash stored in the model.

## What the card already keeps

`style.default` keeps the backgrounds, the 80px widths, the 16px heights, and the wrap color `#921c36`. `length.resolve` keeps the parent width 200px, the parent font-size 10px, `50%`, `8em`, the expression `4rem`, the 16px heights, and the backgrounds. Percent and em already match Chrome: 100px and 80px.

## Missing fields

| Source | Fact | Card | Wrapper |
|---|---|---|---|
| `.init { display: initial }` | unresolved, “Cannot determine style value from built CSS” | omitted, used display stays `block` | `display` unmapped, dropped with no diagnostic |
| `.revert { display: revert }` | unresolved, same reason | omitted; the 80×16 box still matches Chrome | `display` unmapped |
| `.kid { color: inherit }`, `.sib { color: unset }` | unresolved, “Unsupported CSS value” | keywords omitted; computed color still matches the parent by inheritance | `color` is in the paint set |
| `.vw { width: 10vw }` | unresolved, “Unsupported CSS value” | width omitted, so the block stretches to the 200px parent | `width` unmapped |
| `html { font-size: 20px }` | absent from every model node; present only in the sidecar | root stays 16px, so `4rem` is 64px | selector `html` unsupported |

Class names are a separate unresolved style syntax. These arms do not need them, because the facts are already attached to the nodes. The card’s unresolved list still contains the class names after the arms.

## style.default

Untouched crop and whole frame differ from Chrome by 2,352 pixels at both widths. That is the frozen loss. Chrome repeat differs by 0. The frozen negative differs by 2,528 in the crop.

`display: initial` on the init node is the whole loss. That arm alone goes to 0. The used box changes from 80×16 to 25.578×19, and computed display changes from `block` to `inline`. Inherit/unset and `display: revert` each change 0 pixels against the untouched card.

`display: revert` and the negative stylesheet’s `display: block` both produce an 80×16 block. The specified values stay `revert` and `block`. Putting `initial` on the revert node makes it inline (used width 52.40625) and leaves 1,855 crop pixels against Chrome. Putting `block` on the init node leaves the original 2,352.

Inherit and unset do not change pixels while the parent color is already `#921c36`. Setting the wrap color to the negative stylesheet’s `#111111`, and keeping `inherit` and `unset`, makes kid and sib `rgb(17, 17, 17)` with the wrap. Setting sib to `initial` makes it `rgb(0, 0, 0)` while kid stays the parent color. On the frozen negative page, kid, sib, and wrap are all `rgb(17, 17, 17)`.

The arm that applies `initial`, `revert`, `inherit`, and `unset` together matches Chrome by 0 pixels at both widths, including the repeat paint. Nonblank count is 2,490, the same as Chrome.

## length.resolve

Untouched differs by 2,832 pixels at 390 and 1,152 at 1440, in both the crop and the whole frame. Chrome repeat differs by 0. The frozen negative, whose bars are 10px, differs by 4,784 and 6,464 in the crop.

| Arm | What is written | rem used width | vw used width | Crop pixels vs untouched | Crop pixels vs Chrome, 390 / 1440 |
|---|---|---:|---:|---:|---:|
| untouched | nothing | 64 (`4rem` at root 16px) | 200 (width missing) | 0 | 2,832 / 1,152 |
| root font | sidecar `font-size: 20px` on the root | 80 | 200 | 256 | 2,576 / 896 |
| viewport | model text `10vw` | 64 | 39 at 390, 144 at 1440 | 2,576 / 896 | 256 / 256 |
| both | both of those strings | 80 | 39 / 144 | 2,832 / 1,152 | 0 / 0 |

Percent stays 100 and em stays 80 in every arm. The iframe `innerWidth` was 390 and 1440, so `10vw` resolved against the capture viewport. The 256-pixel root-only change is the 16×16 rem strip. The viewport-only change is the rest. The combined arm matches Chrome by 0 pixels at both widths, including the repeat. Nonblank matches Chrome: 4,784 at 390 and 6,464 at 1440.

## Residual

After the combined arms, no channel difference above 20 remains in the crop or the whole frame at either width. The untouched card still has the frozen loss, because this run does not change the card or the wrapper. Class-name bindings stay unresolved. No used length was substituted for an unresolved expression.

Comparison plates: [plate-390.png](evidence/plate-390.png), [plate-1440.png](evidence/plate-1440.png). Rows are Chrome, the arm, and the crop diff. Per-arm probes, hashes, and pixel counts are in [evidence/results.json](evidence/results.json) and [evidence/facts.json](evidence/facts.json).
