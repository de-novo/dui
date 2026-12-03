| fixture | compared nodes | max delta px | result |
|---|---:|---:|---|
| `svg-geometry` | 7 | 0.00 | PASS |
| `fill-layers` | 3 | 0.00 | PASS |
| `placeholders` | 4 | 1.22 | PASS |
| `placeholders-dark` | 4 | 1.22 | PASS |
| `unresolved-marker` | 3 | 0.00 | PASS |
| `long-text-wrap` | 2 | 0.00 | PASS |

Notes: web bounds are `getBoundingClientRect()` output from dui's render-web adapter; Android bounds are the adapter's `frames.json` export. Placeholder boxes are extracted from `.dui-placeholder` in the web page because placeholder nodes intentionally do not carry `data-dui-node` in render-web. SVG child bounds therefore compare like-for-like vector geometry boxes. Fill-layer ordering, gradient/image painting, light/dark placeholder palettes, and the unresolved marker are shown in the paired PNG captures; the marker itself is outside the node box and does not change measured geometry.
