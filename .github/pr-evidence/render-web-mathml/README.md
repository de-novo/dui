# Formula pages with and without MathML

Evidence for #2931. One small page with an inline and a display formula, mapped, executed and drawn by dui at 1440×920 and 390×844. `dui` 0.0.1-dev+05d0a2585f61; pictures from `draw-models`.

| Page | MathML in the page | Picture |
|---|---|---|
| KaTeX 0.19.5, as it is | yes, in a clipped 1 px box | `katex-*.png` |
| KaTeX, `.katex-mathml` removed | no | the same bytes as `katex-*.png` |
| KaTeX, MathML elements renamed to unknown `x-…` elements | not recognized | the same bytes as `katex-*.png` |
| Temml 0.14.1, as it is | yes, visible | `temml-*.png` |
| Temml, MathML elements renamed to unknown `x-…` elements | not recognized | `temml-unknown-*.png` |

The renamed elements stand in for a dui without its MathML code. No such build was made. Temml's markup was written to the page beforehand, because the page that runs Temml itself did not execute (`input-missing`).

SHA-256 of all three KaTeX pictures: `c7d2a2ea952e8c4abfe371d45c3ddf066709ac791070c9ce3af21782653488b1` at 1440, `8691499b82b8184dbb0ff96406579b2c05e720d99edf1e2a9af718b594fc11d6` at 390.

`chrome-katex-*.png` is the KaTeX page in Chrome 159.0.8154.112 at the same sizes. `katex-page.html` is its source. Put it beside `katex.js`, `katex.css` and `fonts/` from the `dist` folder of the npm package `katex@0.19.5`.
