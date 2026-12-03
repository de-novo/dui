# Shared layout engine

English | [简体中文](../zh-CN/layout.md) | [한국어](../ko/layout.md)

> Status: phase-2 GTK renderer rollout in review, 2026-12-03 · Issue: [#684](https://github.com/de-novo/dui/issues/684). Architectural context: [architecture](architecture.md). Input model: [source model](source-model.md).

## 1. Decision context

Native renderers must stop recomputing CSS layout with platform layout systems. One shared engine computes a box for every expanded-model node once; renderers paint at those boxes and supply only platform text measurement.

The phase-1 spike is `crates/dui-layout`. It is a pure Rust library: no file system, network, process, environment, clock, randomness, or async. Its only workspace dependency is `dui-core`. The caller passes the expanded model, component id, viewport, root font size, font scale, color scheme, and a text measurer. The output is a deterministic box tree keyed by the same node ids.

## 2. Crate placement and ports

`dui-layout` sits beside `dui-css` and `dui-expand` as a core-level shared library:

```mermaid
flowchart BT
  core[dui-core]
  css[dui-css] --> core
  expand[dui-expand] --> core
  layout[dui-layout] --> core
  ports[dui-ports] --> core
  renderers[native and web renderers] --> layout
```

This does **not** add a fourth port. The three ports remain the outside-world boundaries: `TypeOracle`, `Host`, and `Renderer`. Text measurement is not an independent outside-world operation of the model pipeline; it is a small value-in/value-out capability owned by the renderer that is already calling layout. The interface is therefore a Rust trait parameter:

```rust
pub trait TextMeasurer {
    fn measure(&mut self, text: &str, style: &TextStyle, available_width: Option<f64>) -> TextMeasure;
}
```

A renderer implements shaping, font fallback and line breaking with its platform fonts. The layout crate never loads font files itself. The spike has two measurers outside the production library path: a deterministic test measurer and a fontdb/rustybuzz measurer used only by the example harness.

## 3. Input and output

Input:

- expanded source model and component id;
- viewport width and height in CSS pixels;
- proven document root font size when present, otherwise caller fallback;
- font scale and color scheme;
- node style declarations already produced by expansion.

Output:

```text
BoxTree
└── BoxNode { id, kind, tag, x, y, width, height, unresolved, children }
```

Coordinates are CSS pixels in viewport space. Sizes are border-box sizes. Translation transforms are applied to the emitted visual rectangle because renderer verification compares painted geometry; they must not affect the layout of siblings.

## 4. Cascade and unresolved values

Layout consumes expanded declarations in order after evaluating viewport media and color-scheme conditions. Inherited text properties inherit through the element tree. The fallback for an unresolved declaration is the renderer-gate rule: cascade as if that declaration did not exist. The declaration is not guessed and the box is marked with the property and reason in `unresolved`.

This fallback is intentionally not pixel-accurate when a winning declaration is layout-critical. For example, if grid tracks are unproven, layout uses the initial automatic grid behavior and marks the box. The spike's static-site result demonstrates that limitation; it is evidence for improving cascade proof, not for inventing values in the layout engine.

## 5. Layout semantics

The engine maps the expanded style data to a Taffy style tree:

- block, flex and grid display;
- row, column and overlay neutral directions;
- margin, border, padding and box sizing;
- width, height, min/max sizes, percentages, viewport units, `rem`, `em`, `pt`, `vw`, `vh`, `vmin` and `vmax`;
- flex grow, shrink, basis and wrapping;
- grid and flex alignment keywords;
- static, relative, absolute, fixed and sticky positioning;
- overflow insofar as it affects automatic minimum sizes;
- intrinsic image and SVG aspect ratios when width/height evidence exists;
- CSS table display types for the table structure represented in the model:
  - `table` and `inline-table` establish table layout. Row groups, rows, cells and captions are recognized from their display values rather than depending on HTML tag names or on display being absent.
  - `table-column` and `table-column-group` produce no box. The first header group is ordered before ordinary rows and the first footer group after them; captions use the default top position.
  - Consecutive `table-cell` boxes without a row parent are wrapped in anonymous row (and, when needed, anonymous table) objects that structure layout but do not appear in the output box tree.
  - Automatic table columns use min-content and max-content contributions across rows. After an initial Taffy pass establishes the table width, dui-layout distributes that width by interpolating between the min-content and max-content column sizing guesses required for automatic table layout, then performs a second layout pass with the resulting column widths. Percentage-width tables may therefore overflow their containing block exactly as automatic table layout requires.
  - Table support remains structural rather than complete CSS fragmentation and painting: fixed table layout, column spans, row spans, border-spacing and border conflict resolution, column style propagation, `caption-side`, cell baselines and `vertical-align`, and the outer inline-placement behavior of `inline-table` remain open.

The root component box is a block-level box in the viewport. Whitespace-only text nodes collapsed by CSS do not create boxes. Replaced elements and text leaves participate through measure callbacks.

## 6. Inline formatting and line breaking

Correct inline layout requires an inline formatting context, not a flex or block approximation. The production design is:

1. flatten text and inline elements into inline items while preserving node ids and style boundaries;
2. shape each item through `TextMeasurer`;
3. break lines at CSS soft-wrap opportunities with font metrics and white-space rules;
4. align the line with `text-align` and place inline items with baseline alignment;
5. keep atomic inline-level boxes as inline items rather than block children.

The engine implements a narrow version of this for block containers whose children are all inline text/elements. Inline content is tokenized at whitespace and style boundaries, measured with mixed inline styles, wrapped at soft spaces and after hyphens, and hard-broken for preserved newlines. Inline-item rectangles include whitespace owned by that item. Atomic inline-level boxes such as `inline-block` stay single unbreakable inline items and their padding and border contribute to the inline item rectangle. It is sufficient for the Obora login footer links, simple mixed markup, and compact badge markup, but it is not yet a complete inline formatting context: nested inline markup box tree fidelity, bidi reordering, baseline alignment, floats, inline-block baselines, `vertical-align`, and mixed atomic inline content remain open. These limitations are explicit spike boundaries, not hidden behavior.

## 7. Determinism

For the same model JSON, viewport, environment values, font measurer implementation and dependency versions, layout is deterministic. The crate performs no I/O and uses ordered model data. Taffy rounding is disabled so subpixel geometry survives; paint-time snapping remains a renderer decision.

Font rasterization is not part of layout. Platform measurers must return deterministic values for the same font files and shaping inputs. Cross-platform pixel equality is not guaranteed because font versions and fallback fonts differ.

## 8. Taffy versus a clean-room engine

Evidence considered:

| Option | Evidence | Consequence |
|---|---|---|
| Taffy 0.16.0 (MIT) | Implements block, flex, grid, absolute positioning, box model, percentages and min/max constraints. Actively shaped as a renderer-independent layout library. The spike reached high fidelity on the Obora screen once whitespace, intrinsic aspect ratios, flex text measurement and translations were represented. | Recommended for phase 1 behind the `dui-layout` input/output boundary. |
| Clean-room engine | Would avoid dependency risk and allow exact control of missing CSS semantics. However block/flex/grid plus absolute positioning and fragmentation is a large multi-year semantic surface. A partial clean-room implementation would still need correctness tests against browsers and would delay renderer convergence. | Not recommended as the first implementation. Keep the boundary narrow enough that a later clean-room replacement is possible. |

Taffy's MIT licence satisfies the permissive-license rule. Using its public API is not copying browser or project code. No browser code or Taffy implementation code is copied into dui. The semantic mismatch risk is real: Taffy is not a complete CSS inline layout engine, and CSS grid implicit-track/browser details need audit. Those gaps should be handled in dui's mapping layer, upstreamed as reproducible cases where appropriate, or covered by a narrow clean-room inline formatting module. They do not justify replacing the whole constraint solver in phase 1.

## 9. Spike evidence

The harness is `crates/dui-layout/examples/layout_spike.rs`. `scripts/compare-geometry.mts --boxes FILE` compares precomputed boxes through the same identity alignment as render-web. The font numbers below use the spike fontdb/rustybuzz measurer on macOS system fonts; deterministic numbers use the deterministic test measurer.

| Screen | Measurer | Compared | within 2px (all axes) | within 4px (all axes) |
|---|---:|---:|---:|---:|
| Obora login, 1440×920 | font metrics | 25/25 | 100.0% | 100.0% |
| Obora login, 390×844 | font metrics | 25/25 | 100.0% | 100.0% |
| dui site `index.html#document`, 1440×920 | font metrics | 187 | 8.0% | 17.6% |
| dui site `index.html#document`, 390×844 | font metrics | 187 | 11.8% | 12.3% |
| dui site `examples.html#document`, 1440×920 | font metrics | 62 | 11.3% | 12.9% |
| dui site `examples.html#document`, 390×844 | font metrics | 62 | 19.4% | 35.5% |
| dui site `architecture.html#document`, 1440×920 | font metrics | 118 | 33.9% | 50.0% |
| dui site `architecture.html#document`, 390×844 | font metrics | 118 | 13.6% | 15.3% |
| dui site `cli.html#document`, 1440×920 | font metrics | 110 | 14.5% | 20.0% |
| dui site `cli.html#document`, 390×844 | font metrics | 110 | 20.9% | 21.8% |

The Obora comparison is intentionally strict: all four axes must be within the threshold. render-web is about 92% within 2px on Obora at main. The spike exceeds that number on this screen, but this is not yet renderer parity: the result depends on macOS font fallback, several narrow SVG and inline-item calculations in the spike harness, and only one application screen.

The static-site result remains low because many winning declarations are unresolved in the expanded model and because the remaining dominant errors are text measurement and incomplete inline formatting rather than box-tree alignment. Unproven built-CSS cascade declarations include layout-critical `max-width` values; UA-sheet-only form-control and `pre` values are also absent from the extracted author cascade. They remain unresolved instead of being invented. Resolving cascade proof, UA-sheet coverage, font fallback metrics, margin collapsing, complete automatic table width/row-height behavior, and full inline formatting are the next semantic steps.

## 10. Rollout per renderer

1. **render-web**: use `dui-layout` first as an oracle/debug overlay. Compare its boxes with browser layout in explicit verification runs. Do not make the default map path launch a browser.
2. **render-gtk**: first implementation in review. `dui layout-boxes` runs `dui-layout` and writes a box tree; a Pango JSON-lines measurer supplies fractional, unhinted text metrics; `gtk_capture.py --layout-tree` paints expanded-model nodes at those boxes instead of asking GTK container layout to choose them. The legacy GTK constraint path remains for callers that do not supply a box tree.
3. **render-native / mobile surfaces**: supply platform text measurement (Core Text or the platform equivalent), paint boxes directly, and keep platform scrolling/input hit-testing synchronized with the box tree.
4. **all renderers**: treat unresolved boxes as renderer evidence. They may paint the fallback box but must expose the unresolved marker; they must not silently invent a winning declaration.
5. **production gate**: before replacing a platform layout path, require geometry regression fixtures for block, flex, grid, absolute positioning, intrinsic media, wrapped text and mixed inline content on at least one narrow and one desktop viewport.

The first GTK evidence is in `../evidence/render-gtk/689/`. On Obora login, the shared-mode GTK boxes are 100% within 2px of the Chrome reference at both 390×844 and 1440×920 (25/25 elements). The synthetic expanded-model fixtures continue to match render-web within 2px. The static-site comparison remains low and is honest evidence for the open inline-formatting, UA-control, and cascade/grid gaps below rather than a pass gate for this rollout.

## 11. Open phase-2 questions

- Complete inline formatting and line breaking, including bidi and baselines.
- Audit Taffy's implicit grid track behavior against browsers and map explicit `tracks` values.
- Decide whether SVG interior geometry belongs in layout or a renderer-specific paint tree; the spike only proves the login shapes.
- Represent line-height/inline-box metrics explicitly instead of using spike ratios.
- Expand cascade proof so static HTML does not lose layout-critical grid/template declarations.
