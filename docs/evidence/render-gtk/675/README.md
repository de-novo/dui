# PR 675 GTK renderer evidence

## Synthetic fixtures

| fixture | result | bounds within 2px |
|---|---:|---:|
| [`layered-fills-1440`](synthetic/layered-fills-1440/side-by-side.png) | pass | 1/1 |
| [`layered-fills-390`](synthetic/layered-fills-390/side-by-side.png) | pass | 1/1 |
| [`long-text-wrap-390`](synthetic/long-text-wrap-390/side-by-side.png) | pass | 1/1 |
| [`maxwidth-form-controls-390`](synthetic/maxwidth-form-controls-390/side-by-side.png) | pass | 5/5 |
| [`placeholder-dark-390`](synthetic/placeholder-dark-390/side-by-side.png) | pass | 2/2 |
| [`placeholder-light-390`](synthetic/placeholder-light-390/side-by-side.png) | pass | 2/2 |
| [`secondary-alignment-390`](synthetic/secondary-alignment-390/side-by-side.png) | pass | 7/7 |
| [`svg-elements-1440`](synthetic/svg-elements-1440/side-by-side.png) | pass | 5/5 |
| [`svg-elements-390`](synthetic/svg-elements-390/side-by-side.png) | pass | 5/5 |
| [`unresolved-cascade-marker-390`](synthetic/unresolved-cascade-marker-390/side-by-side.png) | pass | 3/3 |

Each fixture directory contains the GTK and web renderings, exported per-node bounds, machine comparison JSON, and the GTK render report. Side-by-side images are labelled `web` and `gtk`.

## Real models

Real models were mapped locally with the coordinator harness, expanded from the raw run `source-model.json`, rendered by GTK on the Boat VM and by `render-web` locally, then compared by node id at a 2px threshold. These are evidence measurements, not pass gates: the remaining mismatches are dominated by pre-existing approximate-layout and font-metric differences plus honestly reported unrenderable declarations.

| model | viewport | bounds within 2px | side-by-side |
|---|---:|---:|---|
| Obora login (`mock:LoginPage.bag-object`) | 1440x920 | 3/27 | [`web/gtk`](real/obora-login-1440/side-by-side.png) |
| Obora login (`mock:LoginPage.bag-object`) | 390x844 | 6/27 | [`web/gtk`](real/obora-login-390/side-by-side.png) |
| /demo Viewer | 1440x920 | 17/307 | [`web/gtk`](real/demo-viewer-1440/side-by-side.png) |

Each directory contains both renderings, exported bounds, the comparison JSON, and the GTK unresolved/unrenderable report. `gtk.png` files include the post-paint diagnostic badges; badge compositing does not participate in layout.
