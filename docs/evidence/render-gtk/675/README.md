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

Pending final generation.
