# Shared layout engine

English | [简体中文](../zh-CN/layout.md) | [한국어](../ko/layout.md)

> Status: phase-2 GTK, macOS, and iOS renderer rollouts in review, 2026-12-04 · Issues: [#684](https://github.com/de-novo/dui/issues/684), [#713](https://github.com/de-novo/dui/issues/713), [#717](https://github.com/de-novo/dui/issues/717). Architectural context: [architecture](architecture.md). Input model: [source model](source-model.md).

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
    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)>;
    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)>;
}
```

A renderer implements shaping, font fallback and line breaking with its platform fonts. The layout crate never loads font files itself. Shaped font metrics may include fallback fonts and are used for `line-height: normal`; first-available-font metrics are independent of the shaped text and are the only font metrics used for explicit line-height layout bounds. The spike has three measurers outside the production library path: a deterministic test measurer, a fontdb/rustybuzz measurer used only by the example harness, and a macOS verification measurer in the same harness. The macOS verification harness forwards measurement requests to a small Swift/Core Text helper. The macOS renderer also provides `dui-coretext-measurer`, an explicit capture/verification JSON-lines executable consumed through `dui layout-boxes --measurer`. The verifier and renderer measurer share the same `CoreTextMeasure` implementation for font resolution, shaping, fallback, kerning and normal line height. Neither helper is linked into `dui-layout`, neither is used by the default map/open path, and neither launches or embeds a browser.

`TextStyle::line_height` is optional measurer input. `None` means CSS `line-height: normal` (including an absent line-height declaration, whose initial value is `normal`); `Some` is an explicit length or multiplier already resolved to CSS pixels. Platform measurers may substitute their font-metric normal line box in `TextMeasure::height` for `None`; measurers without platform metrics can keep the deterministic fallback.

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
└── BoxNode {
      id, kind, tag, x, y, width, height, border, padding, unresolved,
      textLines: [
        { line, text, nodeId?, x, y, width, height, baseline, style }
      ],
      blockEllipsis?: { line, x, y, height, baseline, available, style },
      children
    }
```

Coordinates are CSS pixels in viewport space. Sizes are border-box sizes. The additive `border` and `padding` edge records expose the widths included in those sizes so shells can derive client-box and content-box measurements without recomputing style. `textLines` is additive output for text leaves: each fragment is one shaped text run on one line after wrapping, white-space handling, inline-item merging, and line alignment. Its `x`, `y`, `width`, `height`, and `baseline` are relative to the containing box's border-box origin, so the renderer can paint the fragment at `box.x + fragment.x` and `box.y + fragment.baseline` without wrapping or aligning it again. `nodeId` identifies the inline source node when a line contains mixed inline runs; adjacent compatible runs from one node may be merged. Consumers that do not paint text fragments can ignore the field.

`blockEllipsis` is additive output for a clamped line-clamp container (see §6): where the ellipsis of the last shown line starts, in the same coordinates as `textLines`. `available` is the inline space left before the line box end. An ellipsis wider than that displaces content at the end of the line ([CSS Overflow 4 §block-ellipsis](https://drafts.csswg.org/css-overflow-4/#block-ellipsis)), which the renderer does with its own font.

Translation transforms are applied to the emitted visual rectangle because renderer verification compares painted geometry; they must not affect the layout of siblings.

## 4. Cascade and unresolved values

Layout consumes expanded declarations in order after evaluating viewport media and color-scheme conditions. Inherited text properties inherit through the element tree. The fallback for an unresolved declaration is the renderer-gate rule: cascade as if that declaration did not exist. The declaration is not guessed and the box is marked with the property and reason in `unresolved`.

This fallback is intentionally not pixel-accurate when a winning declaration is layout-critical. For example, if grid tracks are unproven, layout uses the initial automatic grid behavior and marks the box. The spike's static-site result demonstrates that limitation; it is evidence for improving cascade proof, not for inventing values in the layout engine.

For browserless measurement, an `unmodeledStyle` winner is not automatically a layout unknown when the clean-room, spec-cited effect table proves it inert. A paint-only entry never blocks geometry. An entry with a recorded initial value does not block geometry only when one winning stylesheet declaration carries exactly that literal value; literal zero lengths are equal across length units, including unitless zero where CSS accepts a length. `var()` or substituted text, CSS-wide keywords, multi-token values, duplicate or ambiguous winners, and element-attached declarations whose cascade competition cannot be reconstructed keep the guard. When the property definition restricts applicability by display type, the bridge needs a proven display outside that set; an undecided display keeps the guard. For an inherited or unknown-inheritance property, a non-initial value on an element with element descendants also keeps the guard because it can inherit into a descendant where the property applies. These proofs only release the measurement guard: the original `unmodeledStyle` and diagnostic evidence stays in the model.

An `animation` shorthand or `animation-*` longhand winner is scoped by the effect its keyframes can have instead of blocking every measurement. Expansion exposes the per-element substituted value of these declarations in `unmodeledStyle[].substitutedValue`, so a name written through a custom property is classified by its substituted text; a substitution that cannot be resolved keeps the broad guard. The possible effect is the union over every potentially matching `@keyframes` rule of the winning names. Paint-only keyframes never block geometry. Transform-family keyframes — the family whose value participates in the current transformation matrix after boxes are sized and positioned ([CSS Transforms 1 §2](https://drafts.csswg.org/css-transforms-1/#transform-rendering)) — do not move or size any other box because the transform property does not affect the flow of surrounding content (same section), so sibling and ancestor geometry and the element's untransformed metrics can still be proven: the Element `client*` attributes ignore transforms ([CSSOM View §6](https://drafts.csswg.org/cssom-view/#extension-to-the-element-interface)) and so do the HTMLElement `offset*` attributes ([§7](https://drafts.csswg.org/cssom-view/#extensions-to-the-htmlelement-interface)). The element's own visual rectangle stays unknown because `getClientRects`/`getBoundingClientRect` apply transforms (CSSOM View §6), and ancestor scroll sizes stay unknown because the scrollable overflow area accounts for transformed descendants ([CSS Overflow 3 §3.3](https://drafts.csswg.org/css-overflow-3/#scrollable-overflow-calculation)). Keyframes that animate a layout-affecting or unknown property, an empty or unknown keyframes set, and an unproven animation value keep the broad layout guard. Independently of the property class, an animation proven finished without a retained fill has no effect: the proof needs a finite iteration count, the running play state, the document timeline, and delay plus duration times iteration count inside the quiet window that ends at the measured state, because effects start or change only when an input the style system reads changes — a document mutation, a form-control IDL state change such as `input.checked = true`, or a CSSOM write — and the execution clock advances on all three ([CSS Animations 1 §4](https://drafts.csswg.org/css-animations-1/#keyframes)). An infinite or paused animation, a non-document timeline, fill modes `forwards`/`both` after the active phase, mixed shorthand and longhand timing competition the proof does not reconstruct, and element-attached animation evidence that is not one unambiguous declaration all keep the guard. The scoping releases only measurement guards; the declarations stay in `unmodeledStyle` as model gaps.

## 5. Layout semantics

The engine maps the expanded style data to a Taffy style tree:

- block, flex and grid display;
- row, column and overlay neutral directions;
- margin, border, padding and box sizing;
- width, height, min/max sizes, percentages, viewport units, `rem`, `em`, `pt`, `vw`, `vh`, `vmin` and `vmax`;
- flex grow, shrink, basis and wrapping;
- if a growing flex row item with a zero basis, automatic dimensions and an explicit `aspect-ratio` collapses to zero height, the engine can retry once using the negotiated width. This lets percentage-height children use the resulting height after min/max constraints. The retry excludes stretched items and is discarded if the width changes;
- grid and flex alignment keywords;
- static, relative, absolute, fixed and sticky positioning;
- overflow insofar as it affects automatic minimum sizes;
- leaf text wrapping against the content box after border and padding are removed, rather than the border-box width;
- intrinsic image and SVG aspect ratios when width/height evidence exists. An outer `<svg>` with no sizing input uses the 300×150 default object size; a `viewBox` ratio alone gives a percentage-like automatic width in normal flow. A `viewBox` that is not a literal list of four finite numbers with a positive width and height leaves the size unproven instead of falling back to 300×150. When a winning `width`, `height`, `min-*`, `max-*`, or size-determining `aspect-ratio` constraint is present but unproven, that constraint is not equivalent to no sizing input: the replaced size stays unknown rather than falling back to intrinsic, default, percentage-like, or containing-block sizes. This rule applies on every replaced-element layout path—inline, block, flex item, grid item, and absolutely positioned—and the zero box is only the representation of that unknown, never a proven zero size;
- CSS table display types for the table structure represented in the model:
  - `table` and `inline-table` establish table layout. Row groups, rows, cells and captions are recognized from their display values rather than depending on HTML tag names or on display being absent.
  - `table-column` and `table-column-group` produce no box. The first header group is ordered before ordinary rows and the first footer group after them; captions use the default top position.
  - Consecutive `table-cell` boxes without a row parent are wrapped in anonymous row (and, when needed, anonymous table) objects that structure layout but do not appear in the output box tree.
  - Automatic table columns use min-content and max-content contributions across rows. After an initial Taffy pass establishes the table width, dui-layout distributes that width by interpolating between the min-content and max-content column sizing guesses required for automatic table layout, then performs a second layout pass with the resulting column widths. Percentage-width tables may therefore overflow their containing block exactly as automatic table layout requires.
  - Table support remains structural rather than complete CSS fragmentation and painting: fixed table layout, column spans, row spans, border-spacing and border conflict resolution, column style propagation, `caption-side`, cell baselines and `vertical-align`, and the outer inline-placement behavior of `inline-table` remain open.

Container query lengths resolve after a first solver pass, once query-container geometry exists (CSS Containment 3 §6). Each length moves out of the first pass just like an unknown font metric, then resolves per axis against the nearest ancestor whose `containerType` accepts size queries on that axis — `size` on both axes, `inline-size` only on the inline axis — using that ancestor's content box. Resolution is iterative because a container's own size, padding or border can use units relative to an outer container; the bounded pass leaves unresolved evidence in place when the proof chain does not converge. With no eligible ancestor on an axis the unit uses the small-viewport size for that axis, since the layout environment is one settled viewport whose large, small and dynamic values coincide. A finite solver result is not enough for an axis affected by size containment. The axis must be independent of the contents that containment suppresses: a definite input with independent constraints, a percentage input whose containing-block chain is proven and does not pass through an unproven grid area, the fill-available inline size of an in-flow block-level box, or an inline axis whose containment boundary was actually applied. Content-sized intrinsic inputs — including `containerType: size` with auto block size and a shrink-to-fit inline-size flex or grid item — are not read back from the uncontained first pass. They stay unresolved because the engine does not otherwise apply size containment. Table layout, multicol resizing, float-affected fill, aspect-ratio transfer, content-based minima or flex bases, non-atomic inline boxes, and percentage padding are outside the proven subset. Ancestors with an unresolved `containerType`, containers whose own geometry is unproven, and calculations that still mix in unresolved percentage bases keep the length unresolved with its reason rather than guessing. The same resolver covers every geometry length input: sizes and min/max constraints, padding, margin, gap, inset, border widths, column widths and grid track lists, including lengths inside `calc()`/`min()`/`max()`/`clamp()` arithmetic. Paint-only lengths such as border radii carry the same typed values but never move a layout box, so they need no layout resolution.

A `<length-percentage>` `calc()` such as `height: calc(100% - 1px)` resolves against the same basis as a bare percentage (CSS Values 4 §10.9) once that basis is proven. The supported percentage-calc bases are:

- **In-flow height of a block or flex child.** The parent is a block, `inline-block`, `flow-root`, `flex` or `inline-flex` box whose content-box height comes from a specified, non-percentage height with proven min/max limits, padding and borders (CSS2 §10.5, CSS Sizing 3 §5). A flex container with such a height gives its items a definite percentage basis (CSS Flexbox 1 §9.8); flexing then sets the used main size as usual. The resolved height is checked after layout; if the parent's used height differs, the whole layout is redone with the calculation left unresolved.
- **Child inside an atomic box in a line.** The atomic box's subtree is first laid out as an independent formatting context, so the in-flow block/flex proof above applies there. When the child instead participates in the atomic box's own inline formatting context, dui-layout uses a narrower direct-child bridge: the atomic box is an `inline-block` or row `inline-flex` box, its specified height is definite and non-percentage, its vertical padding and borders are proven non-percentage lengths, and the height is the child's block size or row-flex cross size. The child keeps the resolved border-box height and, in a single-line row container whose `align-items`/`align-self` resolves to the cross-start edge, starts at the container's content edge.
- **Absolutely positioned box.** Every axis resolves against the padding box of the nearest positioned ancestor once a first layout pass proves that box (CSS Sizing 3 §2.1), or against the viewport.

Everything else keeps the value unresolved with its original reason: content-sized or `auto` parents, percentage or still-pending parent heights, a leaf column `inline-flex` box in a line (the item's height is its flexible main size, which that inline-formatting proof does not compute), a leaf grid item (its grid area needs track sizing, CSS Grid 1 §9), a parent whose own geometry is unproven, an item that is not a direct child in the narrow leaf proof, and calculations with unknown terms such as an unresolved `var()` or a font metric unavailable to the path. A percentage height, min-height or max-height of the atomic root itself also stays unresolved unless its outer containing-block basis is proven; the independent subtree probe never substitutes the viewport for that basis.

The root component box is a block-level box in the viewport. Whitespace-only text nodes collapsed by CSS do not create boxes. Replaced elements and text leaves participate through measure callbacks.

Normal-flow floats follow CSS 2.1: left/right floats are placed by their margin boxes in the current block formatting context, automatic widths shrink to fit, `clear` introduces clearance, floating descendants contribute to block-formatting-context root heights, and line boxes are shortened beside same-formatting-context floats. Logical `inline-start` and `inline-end` float/clear values resolve through the element direction. The implementation uses Taffy's block float layout for box placement and dui-layout's inline formatter for vertical-position-dependent line widths; it does not yet model every corner of margin-collapsing clearance or floats nested inside split block-in-inline content.

## 6. Inline formatting and line breaking

Correct inline layout requires an inline formatting context, not a flex or block approximation. The production design is:

1. flatten text and inline elements into inline items while preserving node ids and style boundaries;
2. shape each item through `TextMeasurer`;
3. break lines at CSS soft-wrap opportunities with font metrics and white-space rules;
4. align the line with `text-align` and place inline items with baseline alignment;
5. keep atomic inline-level boxes as inline items rather than block children.

The engine implements a narrow version of this for block containers whose children are all inline text/elements. Inline content is tokenized at style boundaries and narrow soft-wrap opportunities (spaces, hyphens, and CJK boundaries), measured with mixed inline styles through the caller's `TextMeasurer`, and hard-broken for preserved newlines. `white-space: pre` and `nowrap` suppress the corresponding breaks. `text-transform` is applied before measurement so painted fragments and widths use the same transformed text. Inline-item rectangles include whitespace owned by that item. Atomic inline-level boxes such as `inline-block`, `inline-flex`, and `inline-grid` stay single unbreakable inline items and their padding and border contribute to both the inline item rectangle and the line box. A block-level child inside one of these atomic boxes does not split the outer inline box: it is inside the atomic box's independent formatting context (CSS 2.1 §9.2.1.1). The atomic item retains its source subtree. dui-layout probes its min-content and max-content inline sizes, lays the subtree out with the same block, flex, grid, replaced-element and normal-flow float implementation used outside inline content, and copies the resulting child boxes and text fragments beneath the atomic item. An automatic inline size uses the shrink-to-fit rule `min(max(preferred minimum, available), preferred)` (CSS 2.1 §10.3.9, CSS Sizing 3 §2.3), with margins, padding and border converted to the same content-box units. Because that available inline size is known only after the containing line's own width is known, the independent layout is replayed in a bounded six-pass fixed point; a failed or non-convergent replay marks the atomic box unresolved rather than keeping a guessed basis. This path covers specified widths and heights, min/max constraints, margins, padding and borders for direct children and deeper boxes, row and column flex item sizing (CSS Flexbox 1 §9), grid item sizing (CSS Grid 1 §9), replaced-element sizes (CSS 2.1 §10.3.2/§10.3.4 and §10.6.2, CSS Images 3 §4.3.1, and SVG 2 §8.12), and floats inside the independent formatting context. Percentage or otherwise circular sizes remain unknown with their precise reason; in particular, a percentage height basis of the atomic root belongs to the outer containing block and is never resolved against the viewport merely because the subtree probe has a viewport input. Percentage padding on the atomic root resolves against the containing block's inline size once that size is known to the replay; percentage padding in non-atomic inline content instead keeps unresolved evidence rather than being treated as zero. `inline-table` also keeps unresolved evidence because neither its table layout nor its outer inline placement is proven. Neither the object placeholder nor collapsible white space beside a block-level child adds an inline strut. Absolutely positioned descendants do not participate in that inline measurement; when their positioned containing block is inside the atomic subtree and its geometry and non-auto insets are proven, the engine lays out those descendants out of flow against that containing block instead of dropping their boxes. A fixed descendant, or an absolute descendant whose containing block is outside the atomic subtree, stays unresolved because the independent subtree cannot prove those coordinates. For `line-height: normal`, a measurer-supplied line box replaces the numeric fallback when available; the macOS verification measurer computes it from shaped ascent and descent, including fallback fonts. For explicit line heights, layout bounds are derived solely from the first available font's ascent and descent, ignoring glyphs shaped in fallback fonts as CSS Inline Layout requires. Line-box half-leading uses integral first-font ascent/descent metrics in the same way as the browser engines being verified; different first fonts in mixed inline runs can still expand a line box after baseline alignment, but fallback glyph metrics cannot.

The same inline-line layout that measures the leaf also emits the additive `textLines` fragments described above. Line positions include `text-align`; direct text in a flex or inline-flex leaf also follows the single flex item's main/cross alignment because the engine does not materialize a separate anonymous flex-item box. Fragments on one line share the maximum baseline of their runs so mixed font-weight, font-family, or fallback-font runs do not drift vertically. It is sufficient for the Obora login footer links, simple mixed markup, and compact badge markup, but it is not yet a complete inline formatting context: nested inline markup box tree fidelity, bidi reordering, per-run CSS baseline alignment, inline-block baselines, `vertical-align`, and complex nested atomic inline alignment remain open. These limitations are explicit spike boundaries, not hidden behavior.

**First-line indent.** A block container's modeled `textIndent` offsets the first formatted line of its inline formatting context ([CSS Text 3 §8.1](https://www.w3.org/TR/css-text-3/#text-indent-property)). Percentages resolve against the container's own inline-axis inner size, font-relative lengths freeze at the element where they are computed, and a negative value can move the first line before the content edge. Content split across anonymous blocks keeps the indent on the first piece only. During intrinsic measurement a percentage indent contributes zero while fixed lengths count toward max-content width. The `hanging` and `each-line` modifiers are not representable in the model and stay unresolved.

**Line-break strategies.** The inherited `lineBreakStrategy` selects among soft wrap opportunities ([CSS Text 4 §5.4](https://drafts.csswg.org/css-text-4/#text-wrap-style-property)). `greedy` is the first-fit behavior of `text-wrap-style: auto`. For `balance` the engine repartitions fully measured direct ASCII text into the same number of lines by narrowing the measure until a greedy wrap would gain a line, the technique the spec sketches; forced-break segments are balanced separately, and blocks of more than ten lines keep the greedy result, which the spec allows. For `pretty` the engine measures simple text and baseline inline runs with explicit line heights and moves one whole word across an ordinary space onto a one-word last line when both lines fit and their width difference decreases, recomputing both line heights and inline bounds. Neither pass establishes browser pixel parity; `pretty` in particular is a UA-defined heuristic in the spec itself. Content outside the measured subset — nested inline runs for `balance`, atomic inline boxes, preserved spaces, non-ASCII breaks, multi-column containers, tab stops — is not silently greedy: the box carries an unresolved `lineBreakStrategy` reason instead, because Chrome would break those lines differently. A mode that never soft-wraps makes the strategy inert, and a run whose hard-break segments each hold at most one word offers no break choice, so those boxes stay proven. Balancing does not compose with a nonzero first-line indent yet: such a block keeps greedy lines.

**Field sizing.** With `fieldSizing: content` a form control's intrinsic size is its measured content size ([CSS UI 4 §field-sizing](https://drafts.csswg.org/css-ui-4/#field-sizing)): a `textarea` measures its child text and a single-line `input` measures its literal `value` without wrapping. An empty control has no content to prove a size from and stays on the unknown-size path, and a `textarea` whose width is constrained while its height is automatic is outside this point-in-time measurement because its wrapped height depends on the used width. The fixed character-based UA control size for `fieldSizing: fixed` is not modeled; controls without the concept keep their existing unknown-size evidence.

**Line clamping.** A block container with `maxLines: N` is a line-clamp container ([CSS Overflow 4 §line-clamp-containers](https://drafts.csswg.org/css-overflow-4/#line-clamp-containers)) and establishes an independent block formatting context. For one inline formatting context the automatic block size ends at the bottom of the `N`th line box. Later line boxes are not emitted in `textLines`, and `blockEllipsis` marks the end of line `N` when the inherited `blockEllipsis` is `ellipsis`. With `N` or fewer lines nothing changes. Inline sizes, including shrink-to-fit widths, still count every line, as Chrome 158 does: a 1-line clamp of `aa<br>bbbbbbbbbb` is as wide as the suppressed second line. Inline boxes on suppressed lines keep their laid-out positions. Chrome 158 numbers for a 50px-wide, 16px/20px box with one word per line: 1, 2 and 3 line clamps are 20, 40 and 60px tall; two lines under a 3-line clamp are 40px; `aa<br>bb <b>cc</b><br>dd` under a 2-line clamp is 40px; padding 3px and border 2px with a 1-line clamp give 60×30. The engine matches these. Two cases stay unresolved with a reason on the box. Clamping across block-level children is one: CSS counts their line boxes, and Chrome 158 clamps three 20px paragraphs to 40px. An `inline-block` line-clamp container is the other: Chrome 158 clamps it like a block (40px), but it is laid out inside its parent's inline formatting context.

## 7. Determinism

For the same model JSON, viewport, environment values, font measurer implementation and dependency versions, layout is deterministic. The crate performs no I/O and uses ordered model data. Taffy rounding is disabled so subpixel geometry survives; paint-time snapping remains a renderer decision.

Font rasterization is not part of layout. Platform measurers must return deterministic values for the same font files and shaping inputs. Cross-platform pixel equality is not guaranteed because font versions and fallback fonts differ.

## 8. Taffy versus a clean-room engine

Evidence considered:

| Option             | Evidence                                                                                                                                                                                                                                                                                                                | Consequence                                                                                                                   |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Taffy 0.16.0 (MIT) | Implements block, flex, grid, absolute positioning, box model, percentages and min/max constraints. Actively shaped as a renderer-independent layout library. The spike reached high fidelity on the Obora screen once whitespace, intrinsic aspect ratios, flex text measurement and translations were represented.    | Recommended for phase 1 behind the `dui-layout` input/output boundary.                                                        |
| Clean-room engine  | Would avoid dependency risk and allow exact control of missing CSS semantics. However block/flex/grid plus absolute positioning and fragmentation is a large multi-year semantic surface. A partial clean-room implementation would still need correctness tests against browsers and would delay renderer convergence. | Not recommended as the first implementation. Keep the boundary narrow enough that a later clean-room replacement is possible. |

Taffy's MIT licence satisfies the permissive-license rule. Using its public API is not copying browser or project code. No browser code or Taffy implementation code is copied into dui. The semantic mismatch risk is real: Taffy is not a complete CSS inline layout engine, and CSS grid implicit-track/browser details need audit. Those gaps should be handled in dui's mapping layer, upstreamed as reproducible cases where appropriate, or covered by a narrow clean-room inline formatting module. They do not justify replacing the whole constraint solver in phase 1.

## 9. Spike evidence

The harness is `crates/dui-layout/examples/layout_spike.rs`. `scripts/compare-geometry.mts --boxes FILE` compares precomputed boxes through the same identity alignment as render-web. The controlled comparison below uses the same expanded models and engine for both harness measurers. "fontdb" is the original fontdb/rustybuzz harness measurer; "Core Text" is the macOS verification measurer. The text-run oracle itself is explicit verification only: `scripts/extract-text-cases.mts` and `scripts/measure-text-chrome.mts` extract rendered text cases and measure them in Chrome, while the production-candidate measurement path under test is the Swift/Core Text helper.

| Screen                                          | Compared | fontdb within 2px / 4px | Core Text within 2px / 4px |
| ----------------------------------------------- | -------: | ----------------------: | -------------------------: |
| Obora login, 1440×920                           |    25/25 |         100.0% / 100.0% |            100.0% / 100.0% |
| Obora login, 390×844                            |    25/25 |         100.0% / 100.0% |            100.0% / 100.0% |
| dui site `index.html#document`, 1440×920        |      187 |           32.6% / 36.4% |              55.1% / 89.3% |
| dui site `index.html#document`, 390×844         |      187 |           29.4% / 32.1% |              34.2% / 34.2% |
| dui site `examples.html#document`, 1440×920     |       62 |           56.5% / 59.7% |              61.3% / 64.5% |
| dui site `examples.html#document`, 390×844      |       62 |           19.4% / 56.5% |              25.8% / 62.9% |
| dui site `architecture.html#document`, 1440×920 |      118 |           14.4% / 17.8% |              17.8% / 18.6% |
| dui site `architecture.html#document`, 390×844  |      118 |           16.1% / 17.8% |              18.6% / 18.6% |
| dui site `cli.html#document`, 1440×920          |      110 |           10.9% / 13.6% |              14.5% / 15.5% |
| dui site `cli.html#document`, 390×844           |      110 |           26.4% / 27.3% |              24.5% / 24.5% |

The Obora comparison is intentionally strict: all four axes must be within the threshold. render-web is about 92% within 2px on Obora at main. The spike exceeds that number on this screen, but this is not yet renderer parity: the result depends on macOS font fallback, several narrow SVG and inline-item calculations in the spike harness, and only one application screen.

The static-site result remains low because many winning declarations are unresolved in the expanded model and because the remaining dominant errors are incomplete inline formatting, automatic table layout, replaced/cascade semantics, and the inline baseline model rather than raw glyph advances. On 296 extracted rendered text runs, the Core Text verification measurer reduced mean absolute width error against Chrome from 5.738px to 0.053px (maximum 74.742px to 0.484px), and all 24 `line-height: normal` cases matched Chrome exactly. In the geometry root-cause heuristic used for this experiment, text-measurement class-C rows fell from 120 to 76 while total site root causes fell from 202 to 153. Unproven built-CSS cascade declarations include layout-critical `max-width` values; UA-sheet-only form-control and `pre` values are also absent from the extracted author cascade. They remain unresolved instead of being invented. Resolving cascade proof, UA-sheet coverage, margin collapsing, complete automatic table width/row-height behavior, baseline alignment, and full inline formatting are the next semantic steps.

## 10. Rollout per renderer

1. **render-web**: use `dui-layout` first as an oracle/debug overlay. Compare its boxes with browser layout in explicit verification runs. Do not make the default map path launch a browser.
2. **render-gtk**: first implementation in review. `dui layout-boxes` runs `dui-layout` and writes a box tree; a Pango JSON-lines measurer supplies fractional, unhinted text metrics; `gtk_capture.py --layout-tree` paints expanded-model nodes at those boxes instead of asking GTK container layout to choose them. The legacy GTK constraint path remains for callers that do not supply a box tree.
3. **render-macos**: shared-mode implementation in review. `dui-coretext-measurer` supplies Core Text metrics through the JSON-lines measurer protocol. A capture job with `layoutTree` paints the supplied boxes and `textLines` fragments exactly, using the same Core Text font-resolution and fallback implementation as measurement. CSS-styled controls remain CSS-painted boxes; native chrome is limited to proven unstyled `appearance: auto` controls. Capture jobs without `layoutTree` keep the legacy SwiftUI/AppKit native-layout fallback used by the existing cell fixtures.
4. **render-android**: shared-mode implementation in review. `tools/android_measurer.py` bridges the JSON-lines measurer protocol through adb to a loopback server in the emulator app, so measurement and fragment painting both use Android's `android.text`/`Paint` font fallback and line metrics. A capture job with `layoutTree` paints boxes and `textLines` fragments at their supplied coordinates without Compose re-layout, re-wrapping or re-alignment. CSS-styled controls remain CSS-painted boxes; native Android chrome is limited to proven unstyled `appearance: auto` controls. Capture jobs without `layoutTree` keep the legacy Compose native-layout scaffold used by the existing cell fixtures.
5. **render-ios / mobile surfaces**: the iOS shared-mode implementation is in review. It uses the same Apple `CoreTextMeasure` source and shared-layout schema as the macOS verification renderer, paints supplied boxes and `textLines` fragments without native re-layout, and applies the same CSS-styled/native-control policy. Other mobile surfaces supply platform text measurement (Core Text or the platform equivalent), paint boxes directly, and keep platform scrolling/input hit-testing synchronized with the box tree.
6. **render-gpui**: shared-mode implementation in review. The standalone crate depends on `dui-layout` directly and measures text with GPUI's own text system (`WindowTextSystem`), so measuring and painting fonts agree by construction. The capture binary computes the box tree when its window is created, writes bounds directly from the tree, and paints every box and `textLines` fragment at its exact viewport coordinates in one canvas pass: no re-layout, re-wrapping or re-alignment. CSS-styled controls paint as CSS boxes; native-looking chrome is limited to controls with no author box styling and a non-`none` appearance. A glyph-coverage check counts missing (`.notdef`) glyphs across fixed Hangul, CJK and emoji probes plus every measured and painted run, reported in the readiness line. `--layout-mode legacy` keeps the previous GPUI Taffy path as an explicit fallback, and the renderer falls back to it with a stderr warning if shared layout fails. Placeholder strips are renderer artifacts and export no geometry box, matching the web oracle.
7. **all renderers**: treat unresolved boxes as renderer evidence. They may paint the fallback box but must expose the unresolved marker; they must not silently invent a winning declaration.
8. **production gate**: before replacing a platform layout path, require geometry regression fixtures for block, flex, grid, absolute positioning, intrinsic media, wrapped text and mixed inline content on at least one narrow and one desktop viewport.

The first GTK evidence is in `../evidence/render-gtk/689/`. On Obora login, the shared-mode GTK boxes are 100% within 2px of the Chrome reference at both 390×844 and 1440×920 (25/25 elements). The synthetic expanded-model fixtures continue to match render-web within 2px. The static-site comparison remains low and is honest evidence for the open inline-formatting, UA-control, and cascade/grid gaps below rather than a pass gate for this rollout.


The first GPUI shared-mode evidence is in `../evidence/render-gpui/718/`. On Obora login, the shared boxes are 100% within 2px of the Chrome reference at both 390×844 and 1440×920 (25/25 elements in each viewport, worst axis delta 0.65px), up from 1/22 within 2px in the legacy path. The captures keep the Korean labels visible, on one line, and centered like Chrome, and the schema-catchup synthetic fixtures stay green.

The first macOS shared-mode evidence is in `../evidence/render-macos/714/`. On Obora login, the shared boxes are 100% within 2px of the Chrome reference at both 390×844 and 1440×920 (25/25 elements in each viewport). The captures keep the Korean labels visible, on one line, and centered like Chrome. The static-site capture is evidence rather than a gate because the open cascade and inline-formatting gaps remain.

The first iOS shared-mode evidence is in `../evidence/render-ios/719/`. On Obora login at 390×844, the shared boxes are 100% within 2px of the Chrome reference (25/25 elements). The simulator capture keeps the Korean labels visible, on one line, and centered like Chrome. The static-site capture is evidence rather than a gate because the open cascade and inline-formatting gaps remain.

The first Android shared-mode evidence is in `../evidence/render-android/725/`. On Obora login at 390×844, the Android-measured shared boxes are 100% within 2px of the Chrome reference (25/25 elements), with a maximum absolute box delta of 1.3125px. The emulator capture keeps the Korean labels visible, on one line, and centered like Chrome. The dui site index capture is evidence rather than a gate because the open cascade and inline-formatting gaps remain.

## 11. Open phase-2 questions

- Complete inline formatting and line breaking, including bidi and baselines.
- Audit Taffy's implicit grid track behavior against browsers and map explicit `tracks` values.
- SVG interior geometry: execution answers `getBoundingClientRect` for SVG content from the proven outer `<svg>` box ([#980](https://github.com/de-novo/dui/issues/980)). These answers come from layout reads, not from layout: dui-layout still lays out only the outer box. They cover object bounding boxes, without stroke, for these cases:
  - `rect`, `circle`, `ellipse` with both radii, `line`, `polyline`, `polygon` and `path`. Cubic and quadratic extrema are solved exactly.
  - Containers `g` and `a`.
  - The outer viewport's `viewBox` and `preserveAspectRatio` in their exact grammar.
  - SVG `transform` lists, and proven CSS transforms of the content and of its HTML ancestors.
  - Never-rendered sources such as `defs`, `title`, `marker` and `pattern`, which return empty boxes.

  The answer stays unproven, with a reason, in these cases:
  - elliptical arcs, `use`, SVG text, nested `svg` viewports, `switch` and auto-sized `image`;
  - path data that does not begin with a moveto;
  - number lists containing anything other than finite numbers;
  - a zero-width or zero-height child that would join a parent's union;
  - a geometry property (`x`, `y`, `width`, `height`, `cx`, `cy`, `r`, `rx`, `ry`, `d`) decided by anything other than its own presentation attribute.

  Whether SVG interior geometry moves into a renderer-specific paint tree remains open.
- Complete baseline alignment and inline-box metrics now that measurers can report platform `line-height: normal` metrics.
- Expand cascade proof so static HTML does not lose layout-critical grid/template declarations.
