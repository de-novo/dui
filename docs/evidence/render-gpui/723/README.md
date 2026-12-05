# render-gpui shared layout evidence (PR #723, issue #718)

GPUI renderer moved onto the shared `dui-layout` engine: boxes and `textLines`
fragments painted as given, text measured with GPUI's own text system.

## Obora login vs Chrome (`scripts/compare-geometry.mts --boxes`)

| viewport | mode | within 2px | worst axis delta |
|---|---|---|---|
| 390×844 | legacy (before) | 1/22 | — |
| 390×844 | shared (after) | 25/25 | 0.65px |
| 1440×920 | legacy (before) | 1/22 | — |
| 1440×920 | shared (after) | 25/25 | 0.65px |

- `obora-390-before.png` / `obora-390-after.png` / `obora-390-chrome.png`
- `obora-1440-before.png` / `obora-1440-after.png` / `obora-1440-chrome.png`
- `geometry/` — comparison JSON and exported GPUI bounds for both modes

Korean labels are visible, on one line, and centered in the shared-mode captures,
matching Chrome. The glyph-coverage check (Hangul/CJK/emoji probes plus all measured
and painted runs) reports zero missing glyphs in the readiness line.

## dui site index at 1440 (evidence, not a gate)

- `site-index-1440-after.png` next to Chrome's `site-index-1440-chrome.png`
- `geometry/gpui-bounds-site-1440.json`

## Synthetic schema-catchup fixtures

`schema-catchup/summary.json` — 8/8 pass, including `placeholder-light-390` and
`placeholder-dark-390` (within2px 2/2, gpuiOnly 0), plus layered-fills, svg-elements,
unresolved-cascade-marker and long-text-wrap.

## Fixture gates

`adapters/render-gpui/scripts/check-fixtures.mjs` and `check-layout-fixtures.mjs` green
in shared mode (see PR body checks table).
