# render-gpui shared paint evidence (PR #727, issue #724)

## Site and Obora captures

Each `*-side-by-side.png` is Chrome on the left and GPUI on the right.

- `site-index-1440-side-by-side.png` — orange fill is present on the primary button and active tab; the language select is closed with one displayed value.
- `obora-390-side-by-side.png` and `obora-1440-side-by-side.png` — `오보라` is semibold, the Google button has no stray inner outline, and the language select is closed.

## Obora geometry

`geometry/geom-obora-390.json` and `geometry/geom-obora-1440.json`: 25/25 visible oracle elements within 2px on every axis at both viewports.

## Synthetic schema-catchup fixtures

`schema-catchup/summary.json`: 11/11 pass. The new cases are:

- `filled-button-390` — solid author fill plus border;
- `bold-cjk-fallback-390` — weight 700 Hangul after font fallback;
- `closed-select-390` — only the selected value is visible.

## Gates

- `check-fixtures.mjs`: 390 fixtures valid
- `check-layout-fixtures.mjs`: wrap, maxWidth, fallback inheritance pass
- schema-catchup: 11/11 pass
- `cargo clippy --locked --manifest-path adapters/render-gpui/Cargo.toml --all-targets -- -D warnings`: pass
- glyph readiness probe: `layoutMode:"shared"`, `glyphCoverage.missing:0`, `probeMissing:0`
