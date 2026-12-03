# PR 685 GPUI renderer evidence

## Synthetic fixtures

| fixture | result | bounds within 2px |
|---|---:|---:|
| [`layered-fills-390`](synthetic/layered-fills-390/side-by-side.png) | pass | 1/1 |
| [`layered-fills-1440`](synthetic/layered-fills-1440/side-by-side.png) | pass | 1/1 |
| [`svg-elements-390`](synthetic/svg-elements-390/side-by-side.png) | pass | 5/5 |
| [`svg-elements-1440`](synthetic/svg-elements-1440/side-by-side.png) | pass | 5/5 |
| [`placeholder-light-390`](synthetic/placeholder-light-390/side-by-side.png) | pass | 2/2 |
| [`placeholder-dark-390`](synthetic/placeholder-dark-390/side-by-side.png) | pass | 2/2 |
| [`unresolved-cascade-marker-390`](synthetic/unresolved-cascade-marker-390/side-by-side.png) | pass | 3/3 |
| [`long-text-wrap-390`](synthetic/long-text-wrap-390/side-by-side.png) | pass | 1/1 |

Each fixture directory contains the web and GPUI renderings (left and right in `side-by-side.png`), exported per-node bounds, machine comparison JSON, and the GPUI unresolved/unrenderable report. The machine-readable summary is [`synthetic/summary.json`](synthetic/summary.json).

Coverage notes:

- SVG evidence includes the root viewport and child circle/path/line geometry; child bounds include stroke extents in both renderers.
- Layered-fill evidence uses ordered solid, linear-gradient, radial-gradient and external-image layers at both 390x844 and 1440x920.
- Placeholder evidence covers light and dark schemes. The visible text is the short `subject`; the full reason sizes the hidden backing text and is exposed through the GPUI tooltip.
- The unresolved-marker comparison verifies that dashed outlines and badges do not move any recorded node.
- The wrapping fixture uses proven monospace metrics and an explicit 16px line height at a 390px viewport.

## Real models

The inputs are main-expanded artifacts produced by the coordinator's read-only real-screen harness: Obora login with the type-derived `mock:LoginPage.bag-object` input and the dui site `index.html#document`, both at 1440x920. These are evidence measurements, not pass gates: native layout fidelity is tracked by the shared layout-engine work in #684, so font metrics, form controls, inline layout, grid details and unsupported properties still dominate the geometry deltas.

| model | viewport | bounds within 2px | side-by-side |
|---|---:|---:|---|
| Obora login (`mock:LoginPage.bag-object`) | 1440x920 | 1/27 | [`web/gpui`](real/obora-login-1440/side-by-side.png) |
| dui site (`index.html#document`) | 1440x920 | 0/192 | [`web/gpui`](real/dui-site-1440/side-by-side.png) |

Each directory contains both renderings, exported bounds, comparison JSON, and the GPUI report. GPUI reports 44 unresolved / 11 unrenderable entries for Obora and 235 unresolved / 52 unrenderable entries for the dui site; these are explicit renderer capability and provenance losses rather than silent substitutions.
