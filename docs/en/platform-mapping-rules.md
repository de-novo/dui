# Design for a platform UI mapping registry

[English](../en/platform-mapping-rules.md) | [한국어](../ko/platform-mapping-rules.md)

[Executable research registry and dispatch tests](../../experiments/platform-style-rules/README.md)

Each ID names one proposed neutral meaning. The [v1 crosswalk](source-expression-crosswalk.md) records current JSON fields and implementation coverage. Each platform cell gives **source to read → operation to draw / semantic difference or loss**. The last column proposes a fixture.

| ID | HTML / CSS | SwiftUI | Compose | Fixture |
|---|---|---|---|---|
| flow.block | div + display:block → block formatting / collapsed margins | VStack → vertical stack / proposal & spacing | Column → vertical measure / constrained children | Two adjacent vertical margins |
| flow.inline | span + text → inline fragments / bidi & anonymous boxes | Text runs → attributed text / inline views restricted | AnnotatedString → text layout / placeholders need dimensions | Mixed Korean, Latin and inline icon |
| layout.axis | flex-direction → flex / shrink, basis and wrap | HStack or VStack → stack / layout priority | Row or Column → axis / scoped weight | Unequal intrinsic widths under pressure |
| layout.grid | grid-template-columns → tracks / intrinsic track sizing | Grid + GridRow → content-sized columns and cell spans; LazyVGrid + GridItem → explicit lazy tracks / different sizing inputs | Grid + gridItem → row and column spans, LazyVerticalGrid → lazy cells / column spans only | Narrow spanning cell (Grid); adaptive lazy tracks separately |
| layout.overlay | position + containing block → positioned box / sticky scope | ZStack → aligned layers / proposal | Box → aligned children / constraints | Overlay at nonzero parent origin |
| text.run | text + font family/features → shaped runs / fallback | Text + Font → platform text / Dynamic Type & opsz | Text + TextStyle → paragraph / sp, fallback and font scale | Wrap boundary, baseline and glyph ink |
| image.fit | img + object-fit → replaced box / intrinsic ratio | Image + resizable + aspectRatio → fitted image / asset scale | Image + contentScale → measured painter / intrinsic size | Unspecified height and cropped image |
| control.edit | input → native field / UA chrome, focus, IME | TextField → styled field / environment & keyboard | TextField → Material field / decoration and padding | Empty, focused, filled |
| control.action | button → button / appearance & disabled state | Button → button style / role and environment | Button → Material button / tokens & minimum touch area | Disabled button in tight parent |
| list.items | ul/li → list boxes / markers and counters | List with ForEach → rows / identity and separators | LazyColumn items → keyed rows / lazy realization | Stable keys after insert |
| scroll.axis | overflow:auto → scrollport / nested clipping | ScrollView → scroll container / safe area & bounce | verticalScroll → scroll modifier / bounded viewport | Nested clips at declared offset |
| navigation.destination | a[href] → declared destination / browser history | NavigationLink → stack destination / path binding | NavHost + navigate → destination / runtime arguments | Two declared destinations and back state |
| style.winner | matching declarations → cascade / origin, importance, layer, specificity, order | modifier scope → ordered wrappers / no selector ranking | modifier chain → ordered nodes / no selector ranking | Layered important rule; reversed padding/background |
| style.default | initial → property initial value, inherit → parent computed value (root uses initial), unset → choose by inheritedness / UA rules participate in the cascade | environment key → inherited or default value / view style | CompositionLocal → provided or default value / Material tokens | div with display:initial vs revert, inherited color on sibling |
| length.resolve | %, em, rem, viewport → used length / reference box | frame or padding in pt → proposal response / parent negotiation | dp or sp → pixels / density and font scale | Root font change and bounded parent |
| paint.order | stacking context + z-index → grouped paint / nested isolation | zIndex → sibling display order / overlay scope | zIndex + drawWithContent → sibling/custom draw / parent scope | Intersecting nested layers |

## How a rule would drive the tools

Keep each rule in a version-controlled declarative record with a stable ID, semantic definition, unit and value grammar, preconditions, v1 field path or reason it cannot be encoded, per-platform read pattern, draw operation, loss code, official references and fixture IDs. For example, text.run needs the string, font reference, language, direction and available width. A missing face yields a missing-font diagnostic with its source span. Line breaks remain a measured output.

Generate extractor pattern dispatch, renderer operation dispatch and source-located loss explanations from that record. Reference versioned adapter functions for complex platform operations. Reject duplicate IDs, overlapping patterns without precedence, missing draw or loss branches and dangling fixtures. Keep dynamic bindings distinct from sample state. Treat custom drawing and UIKit/View bridges as opaque until a rule describes them.

Give each row equivalent minimal platform fixtures. Snapshot extracted facts first, then render a fixed model to isolate drawing failures. Pin oracle versions, viewport, scale, font size preferences, font bytes, locale and state in opt-in Chrome, iOS simulator and Android emulator tests. Record full-frame and region pixel differences, box and baseline displacement and line breaks. Fail empty renders. For navigation and IME, also verify destination and input values across the pictured states. Report rule coverage separately from whole-app passes.

Delegate CSS declaration ranking to a standards implementation, then apply property inheritance and defaults while preserving unresolved expressions. Surface unsupported layers and conditions as losses. Resolve SwiftUI environment and Compose local scopes independently. Prioritize child sizing under parent constraints and font-dependent line breaking. Image ratios, intrinsic controls and optical sizing can change geometry even with identical declarations. See the [layout study](../../experiments/home-source-layout), [native font evidence](../../experiments/swift-opsz-followup), and [rule fixtures](../../experiments/run39-rule-fixtures). The proposal retains JSON v1.

## Official references

[HTML rendering and controls](https://html.spec.whatwg.org/multipage/rendering.html) · [defaulting keywords](https://www.w3.org/TR/css-cascade-5/#defaulting-keywords) · [CSS cascade and value stages](https://www.w3.org/TR/css-cascade-5/) · [CSS Text](https://www.w3.org/TR/css-text-3/) · [Flexbox](https://www.w3.org/TR/css-flexbox-1/) · [Grid](https://www.w3.org/TR/css-grid-2/) · [painting order](https://www.w3.org/TR/CSS22/zindex.html)

[Grid / GridRow](https://developer.apple.com/documentation/swiftui/grid) · [GridItem](https://developer.apple.com/documentation/swiftui/griditem) · [SwiftUI layout](https://developer.apple.com/documentation/swiftui/laying-out-a-simple-view) · [environment](https://developer.apple.com/documentation/swiftui/environmentvalues) · [text](https://developer.apple.com/documentation/swiftui/text) · [controls](https://developer.apple.com/documentation/swiftui/controls-and-indicators) · [lists](https://developer.apple.com/documentation/swiftui/lists) · [navigation](https://developer.apple.com/documentation/swiftui/navigation) · [zIndex](https://developer.apple.com/documentation/swiftui/view/zindex(_:))

[grid item spans](https://developer.android.com/develop/ui/compose/layouts/adaptive/grid/item-properties) · [Compose constraints and modifiers](https://developer.android.com/develop/ui/compose/layouts/constraints-modifiers) · [CompositionLocal](https://developer.android.com/develop/ui/compose/compositionlocal) · [fonts](https://developer.android.com/develop/ui/compose/text/fonts) · [Material controls](https://developer.android.com/develop/ui/compose/components) · [lists and grids](https://developer.android.com/develop/ui/compose/lists) · [navigation](https://developer.android.com/develop/ui/compose/navigation) · [drawing](https://developer.android.com/develop/ui/compose/graphics/draw/modifiers)

### A rule with a lossy target

For `layout.axis`, an extractor can read an explicit horizontal direction and child order from an HStack. The iOS adapter can preserve an explicit spacing in points. A web flex row additionally needs shrink and basis rules; an unspecified SwiftUI spacing can depend on adjacent views. In that case the web adapter can preserve the axis and order, emit a diagnostic for unresolved spacing, and link it to the original HStack. A paired fixture with a flexible label and a fixed-width icon should assert the order first, then compare the label's line count and the icon's position. That distinguishes a wrong mapping from a font-measurement error.
