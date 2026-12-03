# macOS renderer catch-up evidence

All side-by-side PNGs are **web on the left** and **macOS SwiftUI on the right**. Bounds reports compare exported per-node boxes with the renderer gate threshold of 2 px.

## Synthetic fixtures

| Fixture | Coverage | SwiftUI result | AppKit result | Image |
| --- | --- | ---: | ---: | --- |
| `layout` | long text wraps at 390 px, `maxWidth`, `box-sizing`, form-control boxes | pass: 10/10 within 2 px | pass: 10/10 within 2 px | [png](fixtures/layout-side-by-side.png) |
| `unresolved` | unresolved declarations use the cascade without that declaration; dashed outline plus badge does not change geometry | pass: 4/4 within 2 px | pass: 4/4 within 2 px | [png](fixtures/unresolved-side-by-side.png) |
| `svg` | intrinsic SVG element and child geometry | pass: 5/5 within 2 px | pass: 5/5 within 2 px | [png](fixtures/svg-side-by-side.png) |
| `alignment` | `justifyItems`, `justifySelf`, `alignSelf`, `alignContent` | pass: 14/14 within 2 px | 13/14 within 2 px; remaining diff is the implicit grid container's fill width, while all six grid-cell placements and all flex alignment placements match | [png](fixtures/alignment-side-by-side.png) |
| `fills` | ordered solid, linear-gradient and radial-gradient `fillLayers` | pass: 2/2 within 2 px | pass: 2/2 within 2 px | [png](fixtures/fills-side-by-side.png) |
| `placeholders` light | placeholder subject labels and light-scheme chrome | web exporter emits only the containing element box; visual subject/styling comparison in the PNG | same | [png](fixtures/placeholders-light-side-by-side.png) |
| `placeholders` dark | placeholder subject labels and dark-scheme chrome | web exporter emits only the containing element box; visual subject/styling comparison in the PNG | same | [png](fixtures/placeholders-dark-side-by-side.png) |

Reports are beside each fixture as `*-swiftui-report.json` and `*-appkit-report.json`.

## Real expanded models

The models were produced on main with the real-screen harness, expanded with `dui expand`, rendered once by `adapters/render-web` and once by the macOS SwiftUI renderer, then compared by exported node id. These are parity measurements for the whole renderer, not pass/fail gates for this catch-up PR; the remaining diffs are dominated by pre-existing text measurement, flex sizing, and document-layout gaps outside the four schema-v1 properties.

| Model | Viewport | Compared | Within 2 px | Match share | Image |
| --- | ---: | ---: | ---: | ---: | --- |
| Obora login (`mock:LoginPage.bag-object`) | 390x844 | 25 | 17 | 68.0% | [png](real/obora-login-390-side-by-side.png) |
| Obora login (`mock:LoginPage.bag-object`) | 1440x920 | 25 | 17 | 68.0% | [png](real/obora-login-1440-side-by-side.png) |
| `/demo` Viewer, canvas variant | 1440x920 | 267 | 1 | 0.4% | [png](real/demo-viewer-1440-side-by-side.png) |
| dui site `index.html#document` | 1440x920 | 189 | 2 | 1.1% | [png](real/site-index-1440-side-by-side.png) |

The detailed per-node diffs are in `real/*-report.json`.
