> Status: Experimental implementation for the cell-proof column ({all_proven} of {total} cells are proven: dui paints {proven} of their models as Chrome does and {host_proven} as a platform host's toolkit does; {differs} differ from Chrome's pictures of their models and {failed} from its pictures of their reference pages; {equality_only} are equality only: equal to Chrome's picture, but the scene shows no effect of the value; {not_proven} cannot be proven by a picture of Chrome or a host, which says nothing about whether dui draws them; {placeholder} are unresolved values drawn as placeholders) and the shipped GPUI WebAssembly viewer (`dui.sh/demo/`, `dui open`).

The inventory is the one of the web column: **{total} cells**, which [`adapters/render-web/model-validator`](../../adapters/render-web/model-validator/src/cells.rs) derives from the model into [`rules/render/web.json`](../../rules/render/web.json). [`rules/render/gpui.json`](../../rules/render/gpui.json) gives each cell the result of the committed picture verdicts in [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) ({browser}, `{options}`) and of the platform hosts' proofs in [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json).

| Result | Cells |
|---|---:|
| Proven: dui paints the model as Chrome does | {proven} |
| Proven: dui paints the value as a platform host does | {host_proven} |
| Different from Chrome's picture (`assertion-failed`) | {differs} |
| Different from Chrome's drawing of the reference page, or reported as not drawn (`picture-check-failed`) | {failed} |
| Equality only: equal to Chrome's picture, but the scene shows no effect of the value (`equality-only`) | {equality_only} |
| Not proven: Chrome cannot draw the value (`no-official-renderer-proof`) | {chrome} |
| Not proven: the web renderer does not draw the value yet (`no-official-renderer-proof`) | {web_not_drawn} |
| Not proven: the web renderer's own picture of the value is not proven (`no-official-renderer-proof`) | {web_unproven} |
| Unresolved value, drawn as a placeholder (`placeholder-only`) | {placeholder} |
| **Total** | **{total}** |

A cell is proven when dui paints its model as Chrome paints its reference page, the picture changes without the value, and dui also paints the model as Chrome paints it through the web renderer. `gpui-pictures cells` makes the first comparison and decides the web column. [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json) lists the cells it does not prove. "Not proven" means that no picture proves the cell; it does not mean that dui draws nothing. A value that Chrome cannot draw is proven instead by a picture of a platform host (`gpui-pictures platform --proofs`): dui's picture must equal the host's, the model must declare the value, and drawing it without the value must change the picture. The same value in another unit, as `clamp`, as a token or inherited is proven when the proven picture drawn with it is byte for byte the same. The detail of every other such cell says what the hosts found, or that no host picture uses it.

The ordinary Chrome comparison passes when at most 8 pixels differ by more than 24 in a colour channel beyond the range of neighbouring pixels in the other picture. A pass allows differences in antialiasing and colour. Full pixel agreement requires identical dimensions and identical channel values at every coordinate. The [typography measurements](../../.github/pr-evidence/web-type-controls/rgb.tsv) also report the number and percentage of pixels where any RGB channel differs by more than 2 at the same coordinate. A zero count at that tolerance still allows smaller differences. The `detail` of each unsupported row says why in plain words, with what dui reports for the model. `npm run check:column` checks every row against the verdicts without drawing.

When both comparisons pass, the column counts the cell once under the platform host. The Chrome comparison remains required.

The paired [Android](../../.github/pr-evidence/android-shapes/README.md) and [SwiftUI](../../.github/pr-evidence/apple-treatments/README.md) programs test which descendant tiles a rounded clip includes. The matrix keeps each host observation and counts shared cells once. Android also tests explicit dash lengths and gaps. [AppKit](../../.github/pr-evidence/apple-lines/README.md) tests explicit interline gaps with zero intrinsic leading. These controls establish no source extraction, filled-edge smoothing, default dash pattern, bullet, stripe, glass or automatic leading support.

The archive dates from 2026-12-27 KST. The opt-in replay uses macOS 26.5 and Android layoutlib 17.1.1 with JDK 21. Both values and the omission must agree at every pixel at 390×844 and 1440×920, each at 1× and 2×. The alternative and removal must each visibly change more than eight pixels. The checker prints the UTC replay time and keeps the models and images in the reported temporary directory.

{differences}
