# dui source model

English | [简体中文](../zh-CN/source-model.md) | [한국어](../ko/source-model.md)

> Status: schema version 1, decided 2026-11-27 ([#353](https://github.com/de-novo/dui/issues/353)). Phase 1 of the [default pipeline](roadmap.md#default-pipeline). Related: [Architecture](architecture.md) · [Domain model](domain-model.md) · [Roadmap](roadmap.md).

The source model is what source code declares about its UI. Language adapters write it from syntax, and an official compiler may refine it. The approximate renderer, hot reload, slot and state toggles, and later exports read only this model, so a new language needs only an adapter that writes it.

| Part | File |
| --- | --- |
| JSON Schema | [`schemas/source-model.v1.schema.json`](../../schemas/source-model.v1.schema.json) |
| Rust types and reader | [`crates/dui-core/src/source_model/`](../../crates/dui-core/src/source_model/mod.rs) |
| Reference example | [`fixtures/source-model/model.json`](../../fixtures/source-model/model.json) for the TSX sources in [`fixtures/source-model/src/`](../../fixtures/source-model/src/) |
| Check | `npm run check:source-model` |

Run `dui model PROJECT ENTRY.tsx` to print schema-v1 JSON from a TSX entry and its relative imports. Try `dui model fixtures/source-model src/App.tsx`. The adapter reads named function and arrow components, destructured props, local state, declared call return types, JSX branches and list templates, React Router routes and links, inline styles, and common utilities in projects that import Tailwind CSS. CSS Modules, unsupported classes and dynamic expressions retain their source. The command requires no project install, type checker or browser.

Literal URL query selection is also source evidence. When a strict `URLSearchParams` equality controls a branch that resolves to one component, the adapter records the `/` or `/?name=value` screen. Literal dynamic imports that select those components are read as source. Query-only links such as `?name=value` or `?` resolve only when their source screen is a root query screen and the destination exists; runtime gates and `history` writes stay opaque or unresolved.

For React class components the adapter reads the instance `render()` method. It preserves a conditional child assigned once inside an `if` block and used in the returned JSX. An initialized literal `Router({...})` table in `componentDidMount()` can identify hash views when its paths also occur as literal hash links reachable from the class screen. Locations point to the route key and the link, and a conditional link remains conditional in the model. A single class field, or one unconditional constructor assignment, of a closed literal record is the initial `state`. Reads of `this.state` and its static fields in `render` use that record as a local slot, and `in` is recorded when it is applied to those reads. Another initializer, a conditional constructor write, a field or index write through `this.state`, a mutation or call that can change an object or array alias used to build the record, a prop or fallback, or a key outside the record stays unknown. Later `setState` and error-lifecycle updates are not run; an explicit slot override selects them.

Static HTML has a first-party adapter in `crates/dui-lang-html`. `dui map PROJECT` uses it when the project has an unambiguous root `index.html` and no explicit `dui.json` host profile. The reusable public extraction API reads the entry and literal same-project `.html` anchors breadth-first without executing scripts, starting a server or opening a browser. It records semantic HTML elements and attributes, including tables and local images, reads linked project stylesheets, and represents each closed native `dialog` as a separate `#overlay:` screen. A presentation edge is emitted only from explicit declarative evidence (`aria-controls`, `commandfor` or `popovertarget`); script-only invocation remains unknown rather than invented.

A bounded local raster or vector image keeps its source `src` fact and gains an `assetSrc` extraction fact naming content-addressed bytes (`asset-<sha256>.<extension>`) for the run archive. The archive writer re-reads the file and re-checks its path, length, digest, extension and magic bytes. Remote, data, missing, escaping or oversized image sources are not materialized.

Pass `--built-css FILE` to read one explicit bundled stylesheet inside the project. Automatic extraction uses every `.css` file in `dist/` (or in `build/` when `dist/` is absent). It combines them in the order the page applies them: stylesheet links in the built HTML, in document order, then CSS named by JS chunk preload or dependency lists, or by `.vite/manifest.json` when present. File names and hashes never establish order; a byte-identical copy only identifies a file already named by the build output. Diagnostics list the files used and any unproven order. Files whose relative order is unproven share cascade source order, so a cross-file conflict at otherwise equal rank stays unresolved rather than inventing a winner.

Static HTML uses the same shared `dui-css` built-CSS evidence as the TypeScript path. Linked project stylesheets and `<style>` blocks become one ordered `builtCssCascade` table in document order; inline `style` attributes remain declarations with inline origin. The HTML adapter records static class, id, attribute and element evidence plus cascade references on elements, but does not choose stylesheet winners itself. `dui expand` evaluates those shared rules per expanded instance, including custom properties, logical properties in a proven writing direction, gaps, grid track values it can represent, and supported typed values. A potentially winning rule with an unknown condition, unsupported selector, unsupported value or unproven custom-property chain stays unresolved rather than a guess. Inherited or browser-default computed values remain outside extractor output.

The same stylesheet read can add optional top-level `documentStyle` context with `root` and `body` typography declarations. Only document-anchored selectors participate: `html`, `body`, `:root`, their supported compound selectors, and a direct child or descendant of `html`. Importance, layers, specificity, source order and the supplied root attribute decide the winner. Escaped generated utility classes are decoded before that test, so a utility such as `.text-\[17px\]` does not make the document cascade uncertain unless the class is proven on the document root. Font, color, background, color scheme, font family and line height are proven when the winning declarations and their custom-property chain are known. A supported width-dependent winner is emitted as an ordered conditional declaration rather than evaluated away. When a selector, at-rule or cascade result cannot be proven, the declaration is explicit `unresolved` rather than a guess. Bare class or ID selectors that give no document anchor do not participate.

`documentStyle.rootFontSize` is expansion evidence, not extractor output. `dui expand` selects the applicable root `fontSize` declarations for the requested viewport, resolves the result to px, and records it here for renderers. That value defines `rem` and the initial `em` in the expanded artifact. An explicit `dui expand --font-size` overrides the model value. When no value is proven this field is absent; renderers may use their 16px fallback only with the root unresolved marker still visible.

`documentStyle.colorScheme` is expansion evidence, not extractor output. `dui expand` selects the applicable root `colorScheme` declarations for the requested viewport and records a proven `light` or `dark` result here for renderers. Theme-dependent declarations remain selectable states and do not themselves prove the document default; an unresolved, `normal`, or untranslatable winner leaves this field absent. Renderers use an explicit caller scheme first, then this proven scheme, and only then `light` with the root unresolved marker still visible.

`documentStyle.externalStylesheets` records external stylesheet URLs declared by the document HTML, such as font stylesheet links. `documentStyle.fontFaces` records `@font-face` facts from built, linked and imported sheets. A local font source is bounded, content-hashed and named as an archive `asset-<sha256>.<extension>`. A public HTTPS remote font or font stylesheet may be materialized only during extraction: the adapter uses one fixed request policy, follows at most three redirects, rejects credentials, localhost and private or reserved addresses, bounds each font, stylesheet, total face bytes and the cache, and stores bytes content-addressed under `$DUI_FONT_CACHE` or `~/.dui/font-cache`. The model records the declared URL, final retrieved URL, stylesheet hash, font hash and byte count. A license or license URL is recorded when present in the font name table; omission means unknown rather than a guess. Font extraction never executes the document and never guesses a missing file.

Materialized remote bytes are copied into the run archive under the same `asset-<sha256>.<extension>` contract as local bytes. Archive rendering remains offline: the renderer reads only archived assets and never follows a remote stylesheet or font URL. If bounded extraction cannot materialize a public remote source, that source stays explicit evidence without asset fields and the family can fall back exactly as the source cascade allows. Runtime effects that later add a font class or stylesheet are application behavior unless the adapter can prove their default from source. For the narrow provider pattern of one template class whose default is the first string in a statically enumerable array, the document cascade may use that default root class; more dynamic state stays unknown.

Add `--viewport-width PX` to evaluate a single pixel-based width media condition at the specified viewport. Supported forms include `min-width`, `max-width`, and comparisons such as `(width < 768px)`. Other media conditions stay unresolved.

For a direct child or descendant selector with two simple parts, the TSX adapter checks intrinsic JSX ancestors up to the component boundary. To inspect a model, run `dui serve`, choose **Open source model** in the workspace picker and select the exported JSON. The viewer draws the selected component from schema v1 and lists unresolved styles.

`builtCssCascade` is additive cascade evidence, not a decision. Each logical rule has a stable `id`, exact selector text plus a small `selectorAst` (compounds for tag, classes, ids, attributes and pseudo-classes, with explicit combinators), CSS specificity as `[id, class, type]`, optional cascade `layer`, `sourceOrder`, `important`, nested media `when` facts, per-rule `matchLimits`, and its source `declarations`. Selector-list alternatives and mixed declaration importance are separate logical participants so those fields stay exact. A declaration keeps the written `cssProperty`, typed longhand values where the extractor proves them locally, raw `unresolved` text otherwise, and `omittedLonghandResets` for shorthand-implied initial values. Custom-property declarations (`--*`) are preserved with case-sensitive names and arbitrary token text because they are inputs to the element cascade environment rather than model style properties. Raw shorthand text in an unresolved value is provenance and must not be treated as the longhand value when decomposition failed.

`matchLimits` names every unsupported selector, media or at-rule feature that can affect matching, such as `@supports`, unsupported media logic or unsupported selector syntax. The table-level list is the union of the rule lists. Absence of a limit never represents a proof that the feature is irrelevant. A declaration unresolved with `Cannot prove the winning built CSS cascade` may carry additive `cascade`: a `candidateSetId` into the table's `candidateSets`, the competing `cssProperty`, `proof` (`definition-local-incomplete`) and `incompleteness` categories such as `outer-ancestor`, `caller-classes`, `conditional-classes`, `media`, unsupported selector/media data and custom properties. Each candidate set has a deterministic `id` and an ordered nonempty `ruleIds` list; identical ordered lists are interned once, with ids assigned by first use in a stable model traversal. The candidate list is a sound prefilter for the element's own compound and property: it may over-include, but a rule that could match must not be absent. Consumers evaluate the shared rules per instance; the table itself changes no resolved value or unresolved reason. `dui expand` performs that evaluation only on the fully expanded instance tree. It completes the chain to the static document root evidence, evaluates proven width and colour-scheme media facts, applies importance including reversed important layer order, layer, specificity and source order, and treats unproven classes, attributes, positions or `matchLimits` as uncertainty rather than absence. When the writing mode is proven horizontal-tb and the direction is proven ltr, physical and logical spellings for the same box side, inset, size, border side or radius compete in that same cascade; a proven rtl or non-horizontal writing mode, or unproven direction evidence, leaves the row unresolved. Expansion also evaluates custom properties as inherited per-element environments with the same cascade rules, substitutes `var()` references and fallback chains, detects dependency cycles, and treats a value invalid at computed-value time as absent. Valid `@property` rules are additive `registeredProperties` in stylesheet order; the last registration with a name wins. Expansion currently uses only universal `syntax: "*"` registrations, including their `inherits` flag, optional initial value, and the guaranteed-invalid initial when no initial value exists. Typed syntaxes require computed-value-time validation that is not modeled yet, so they keep the environment unknown rather than guessing. Unproven custom-property evidence or unsupported post-substitution syntax keeps the consuming declaration unresolved. `registeredProperties` is platform-neutral evidence about named custom values rather than a CSS-only style type: Web/CSS reads it from `@property`; SwiftUI/AppKit, Compose, GTK, GPUI and WinUI have no corresponding registration mechanism and therefore no adapter may invent one, though they may consume an already resolved platform-neutral value. A uniquely proven winner replaces an unresolved cascade declaration and keeps the winning declaration provenance in `from`; when every candidate is proven not to match, that unresolved declaration is removed so normal inheritance or the initial value applies. When expansion proves a closed class list for an element whose source class input was dynamic, it also re-evaluates that element's unconditional stylesheet declarations for the exact instance and evaluates class-driven properties that extraction could not emit; a proven winner is added or replaced, a proven absence removes the row, and uncertainty leaves the source fact unchanged rather than inventing a value. Any uncertainty on a decisive competitor leaves an unresolved declaration unresolved. The additive expansion report field `builtCssCascade` records decided winner, decided absent and residual counts plus residual reasons; the source model table remains evidence rather than a decision.

Expansion adds several conservative first-visit proofs to that per-instance cascade evaluation. React attribute projection follows DOM presence: for a boolean HTML attribute, `false`, `null` and `undefined` mean the attribute is absent, while a non-boolean attribute such as `aria-disabled` keeps the string `"false"`; unknown or dynamic attribute inputs remain uncertain. User-interaction pseudo-classes that require a completed editing or input action, such as `:user-invalid` and the legacy Mozilla `:-moz-ui-invalid` / `:-moz-ui-valid` aliases, are false on the initial static render (<https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Selectors/:user-invalid>). Adjacent- and general-sibling combinators are evaluated from tree order when the preceding siblings are closed; placeholders and conditional children make positions uncertain instead of absent. `:has()` is evaluated over closed descendant evidence for supported relative-selector shapes; unknown children or unsupported leading combinators remain uncertain. A proven `autofocus` attribute can prove `:focus` only for the first rendered, focusable autofocus target in tree order. Focusability uses the element kind and the proven `disabled`, `inert`, `hidden`, `tabindex`, `contenteditable`, link and media-control attribute evidence; a proven `display:none` element or ancestor is not rendered and cannot be that target. This follows the HTML autofocus and focus processing model (<https://html.spec.whatwg.org/multipage/interaction.html#the-autofocus-attribute>); multiple or uncertain targets keep `:focus` unresolved.

A shorthand declaration whose written value contains `var()` is pending-substitution rather than locally decomposable evidence. At computed-value time, `dui expand` substitutes proven `var()` references in that element's inherited custom-property environment and only then applies the normal shorthand decomposition and omitted-longhand initial-value rules. This follows custom-property substitution and the shorthand pending-substitution rule in CSS Variables (<https://www.w3.org/TR/css-variables-1/#using-variables>, <https://www.w3.org/TR/css-variables-1/#resolve-custom-properties>) together with shorthand reset behavior in CSS Cascade (<https://www.w3.org/TR/css-cascade-5/#shorthand>). If any decisive custom property is unproven, cyclic or invalid for that use, every longhand produced from that shorthand remains unresolved; the shorthand's raw text is never reinterpreted as one longhand value. Explicit `inherit` on `text-decoration-line` likewise uses the parent's computed value even though the property is not inherited by default, with `none` as its initial value (<https://www.w3.org/TR/css-text-decor-4/#text-decoration-line-property>, <https://www.w3.org/TR/css-cascade-5/#inherit>); an unproven parent chain keeps the value unresolved.

A CSS-wide keyword used as the whole value of a shorthand is copied to that shorthand's longhands before local shorthand parsing. This is the defaulting-keyword rule in CSS Cascade (<https://www.w3.org/TR/css-cascade-5/#defaulting-keywords>). For the modelled font longhands, `font: inherit` therefore produces `font-size: inherit`, `line-height: inherit`, `font-family: inherit` and `font-weight: inherit`; richer non-keyword `font` grammar remains opaque. After the cascade is decided, expansion resolves `inherit` and inherited uses of `unset` for inherited text properties against the nearest proven parent value in the expanded tree, seeding that chain with proven document-root built CSS. Only concrete proven values are substituted. When no ancestor value is proven, expansion may use a spec-defined initial value it can represent exactly (for example `font-weight` initial `normal`, represented as `400`); otherwise the keyword or unsupported value remains unresolved. Known user-agent typography distinctions, such as form-control font choices or bold heading elements, keep the inherited context unproven unless a cascade value is proven for that element. A resolved font-family list is an ordered font fallback list, not a single family. The legacy Blink spelling `BlinkMacSystemFont` is normalized to the standardized `system-ui` alias in that list because Blink retains the old name only as an alias for `system-ui` (<https://groups.google.com/a/chromium.org/g/blink-dev/c/hvN9YVvIb5c>, <https://www.w3.org/TR/css-fonts-4/#system-ui-def>); other family names keep their source spelling.

`classEvidence` is expansion-only additive evidence on an element. `dui expand` evaluates finite project-source class expressions—string literals, template strings, string concatenation, conditional expressions, `&&`, `||`, `??`, and arrays explicitly joined with `.join(" ")`, and class-list arrays already produced by the adapter for class inputs. When extraction records a versioned registry class-helper call as `registryClass`, expansion also evaluates the documented `clsx`, `cva`, `tailwindMerge`, and `cn` semantics for the installed package version; unproven helper inputs remain tri-state and runtime-opaque strings stay open. A proven condition selects its arm; an unproven condition with finite arms produces tri-state evidence: a token in every arm is `present`, a token in some arms is `maybe`, and a token in no arm is absent when `closed` is true. An opaque class string makes `closed` false, so absence is never proven from it. Opaque additions do not erase presence facts for separate literal array or class-helper inputs: those tokens remain `present` even when `closed` is false, except through a `tailwindMerge`/`cn` merge where an unknown tail may override them. Each class fact may carry caller `sources` (`instance`, `prop`, and the instance `location`) when a caller class prop supplied the token through inlined project components. Source extraction does not write this field.

When the project selects its theme with a root data attribute, supply the same value during extraction, for example `--root-attribute data-theme=dark`. The adapter resolves simple matching root variable declarations from the bundle. Without that context, conflicting definitions stay unresolved.

Root-scoped `.dark` and `.light` rules, simple `[data-theme=light|dark]` selectors, and exact `(prefers-color-scheme: light|dark)` media rules are compiled as selectable `colorScheme` states when their class, attribute, or media syntax is explicit. Theme-dependent custom properties are overlaid on the unconditional `:root` values for that state. Selectors or cascade results that remain uncertain retain their source text and the best proven typed refinement rather than being guessed. The canvas applies the state matching its explicit color scheme; without that explicit context it uses the expanded model's proven document scheme, and otherwise falls back to light as unresolved rather than inferring a theme.

The built CSS reader maps display mode, horizontal overflow and auto-fit grids with a minimum column width into model properties. A single flexible track is also supported. A literal body root preserves document colors. Scoped theme overrides stay uncertain when the ancestor chain cannot be established.

The bundled CSS reader resolves independent row and column gaps and common flex shorthands into growth, shrinkage and basis.

The reader expands block spacing in horizontal layouts and preserves font-family fallback lists, including resolvable var() references. Built text-decoration lines, viewport minimums in spacing and ID selectors remain unresolved.

Built CSS preserves physical edge border widths, colors and styles, table border collapse, keyword vertical and text alignment, text case and whitespace. The adapter resolves a single backdrop blur and sRGB, oklab, or oklch mixes of a supported color with transparent at an explicit percentage. Other filter chains and color interpolation spaces stay unresolved.

Intrinsic JSX fragments preserve their children without a layout box. Built CSS supports positioning, stacking order, physical offsets and circular corner radii. Dot backgrounds with equal hard stops and two explicit tile dimensions are represented as model colors and lengths. A complete CSS `box-shadow` list is represented as `boxShadow`, a canonical serialized list after custom-property resolution when every layer uses the supported local grammar (two to four pixel lengths, an explicit hex color, and optional `inset`, or `none`); unsupported grammar or an unknown winning value remains unresolved rather than dropping layers.

Intrinsic elements and component instances can carry ordered `propSources` when JSX spreads a named external input or a bounded conditional object. The model applies each record in source order, then trailing named props, then authored children. An unknown record can override an earlier value or supply an optional prop. When every arm of a conditional spread is a bounded object literal, a key absent from the selected arm does not replace an earlier prop. If that condition is unknown, a key missing from one arm or carrying different values stays unresolved, a key with the same proven value on every arm keeps that value, and keys outside those arms stay independently proven. An arm that is not a bounded object literal can override any earlier prop. Authored JSX children replace a `children` value carried by the spread. Host inline `style` objects also remain props during expansion; when the object evaluates exactly, expansion folds the bounded numeric width/height/opacity and translate/scale transform subset into ordinary inline style declarations, while unsupported properties remain unresolved style evidence.


Intrinsic-element `propSources` mean conditional inert element attributes in a platform-neutral sense: an attribute is present with a proven value, absent, or unresolved. Web/CSS maps supported inert attributes to DOM attributes; SwiftUI/AppKit, Compose, GTK, GPUI, and WinUI map them to the nearest accessibility/help/metadata property when one exists and otherwise omit the unknown attribute with the unresolved marker already used for unsupported element props. No platform may invent a value.

For a source-proven empty object, `Object.values(...)` is the empty array; slicing that array stays empty and its length is `0`. Larger objects are not ordered through JSON evidence, so their values remain unproven.

A module `const` can map status strings to zero-argument functions whose returned objects hold field expressions. `const base = defaults[kind]()` records `base` as a keyed lookup when `defaults` is that const and `kind` is a prop or a literal, including when the const is wrapped in `as` or `satisfies`. Each present key is kept even when every value is unresolved. A literal stays a literal. A closed intrinsic element is a `nodeValue`. A call such as `words["key"]()` stays an opaque expression whose `text` is that source accessor. A missing key is absent, not an unknown value. The field does not become a guessed string. This extractor does not apply a catalog binding. That integration is downstream, and the accessor stays opaque. The source keyword `undefined` is an `undefined` expression, a known undefined value. An opaque expression whose text is that word stays unresolved. `title ?? base.title` keeps a supplied title and otherwise uses the looked-up field. `action === undefined ? base.action : action` uses the looked-up field only when the caller omitted `action`. An explicit element stays in front of that fallback. A function value remains a `template` and is not drawn as text. An unknown key, a function that takes arguments, an async function, a conditional factory, or a dictionary that is not a module const stays an external read.

Generated route trees may declare a screen with a named path parameter but no known values. The adapter records that pattern as `routeTemplate` and links the leaf component. A template has no concrete `route`. Discovery reports template and concrete-route counts separately. Session, loader and parameter values remain unknown until supplied.

For dependencies declared with the `workspace:` protocol, TSX extraction follows installed package links whose source stays inside the selected project root. It reads exact string exports in `package.json` that point to a `.ts`, `.tsx`, or `.css` file. Conditional exports, wildcard exports, and declaration-only targets remain unresolved. Select the workspace root to include sibling packages. A package without an exports map can import its own source subpath through a verified installation link, including a hoisted link pointing back into the selected package.

Registry-installed packages are input evidence, not code to execute. The adapter looks only in `node_modules` directories already inside the selected project root, walking from the importing source through ancestor `node_modules` directories, including a workspace-hoisted installation. A symlinked registry package is accepted only when its canonical target remains inside the selected root and inside a `node_modules` installation, as in a pnpm store link; links outside the root remain non-evidence. The adapter never fetches a package, never executes package code, and never follows a package entry point. A missing or unknown package keeps today's external `element` with `module`. Static data exports may be read as data by explicit package rules. For `lucide-react`, the installed export map and static icon data files may lower an icon to intrinsic `svg` geometry with `package` provenance such as `lucide-react@1.77.0`; package defaults and documented default classes are source evidence only when fixed for that installed version, while provider-supplied context stays unresolved rather than being filled with package defaults. Runtime-layout libraries such as `@xyflow/react` remain explicit placeholders naming the package and layout runtime. A documented deterministic render-delegation helper may be evaluated only by a versioned rule in `rules/`; a package version outside that rule range keeps the opaque behavior. The initial rule is `base-ui-use-render-1.9` for `useRender` from `@base-ui/react/use-render` (<https://base-ui.com/react/utils/use-render>, <https://base-ui.com/react/handbook/composition>): a truthy `render` input is rendered, otherwise the documented intrinsic `defaultTagName` receives the declared props with the same class and inline-style evidence as an authored intrinsic element. For the documented element case the hook props are defaults for the rendered element, ordinary props from the rendered element win, `className` values join with the rendered value first, `style` objects merge with the rendered value winning, and event handlers compose. That merge is represented by additive `createElement.renderDelegate` when the render value is supplied through a slot. Callback render values, ref merging, prop-merge details not fixed by the public documentation, and conversion of state to data attributes remain unresolved. Packages whose output depends on runtime measurement or layout remain placeholders, except where a versioned rule pins the documented behaviour. One such rule is the `@de-novo/canvas` 2D camera-fit rule (`>=0.2.0 <1`). The package types a 2D view state as `{ offset: [x, y], zoom }` in canvas-local CSS pixels and documents the per-frame layer transform as `translate(offset) scale(zoom)`. When a component creates the runtime with the documented `createCanvas` entry point, the adapter reads by syntax which element refs receive that exact translate/scale transform assignment and which project function computes the initial view state handed to `setViewState`; the fit must be a project function whose bounded transitive body reads the runtime host measurement (`runtime.canvas.getBoundingClientRect()`). That fit is then compiled by the bounded pure compiler like any other pure project code, with the host element measurement rewritten to the logical expansion viewport, which is the proven size of a full-bleed canvas host surface; a host that is not the full expansion viewport is not yet proven and stays unwritten. The resulting transform expression is recorded as ordinary inline-style evidence on exactly the layer elements the project writes it to, so expansion evaluates it with the same pipeline as project-authored inline styles and the zoom clamping, centring and padding come from the project's own pure arithmetic rather than from the rule. A missing package, a version outside the range, an ambiguous or impure fit, or transform writes outside the documented shape leave the layers exactly as before. Documented class-helper calls may likewise be recorded as additive `registryClass` expressions only by versioned rules in `rules/class-helpers.json` when the exact supplying package is installed. The rules record provenance as `name@version`; a missing package or a version outside the documented range keeps the legacy opaque/class-array behavior. `clsx` contributes documented string, number, array, and truthy object-key semantics. `cva` contributes statically read base, variant, default, compound, and `class`/`className` passthrough classes. `tailwind-merge` and fixed-semantics `cn` may remove an earlier class only when a later class is known to be in the same documented conflict group with the same modifiers; uncertain conflicts remain `maybe`, and no presence or absence proof may depend on a class that the merge might remove. A project-local rest-forwarding class helper whose single returned expression is exactly `clsx(inputs)` or `twMerge(clsx(inputs))` is represented as the composition of those installed in-range registry helpers rather than as project code execution. A local `twMerge` factory may be recognized only when it is initialized directly by the documented `extendTailwindMerge` export and its static extension is limited to `extend.theme` string arrays; those theme keys are additive extraction evidence in `registryClass.config`. Unsupported factory configuration or control flow keeps the project helper opaque. In a class input, the adapter may also substitute the simple positional parameters of a same-file, single-expression project function at its call site and then apply these finite class rules to that returned expression; unsupported syntax inside the body remains opaque with its substituted reads.

The versioned component-state rule `base-ui-dialog-1.9` in `rules/component-state.json` applies only when `@base-ui/react` 1.9.x is installed and JSX resolves to `@base-ui/react/dialog` parts. It is written from the public Dialog documentation and types (<https://base-ui.com/react/components/dialog>): `open` is the controlled state, `defaultOpen` is the uncontrolled initial state and defaults to `false`, the root groups the parts without rendering its own HTML element, and the portal, backdrop and popup are present only while the dialog is open. Extraction carries that open value as ordinary model evidence from the root to descendant parts, including through project wrappers when imports, re-exports, JSX props and rest forwarding already resolve in the source model; wrapper names are never used. When the value is proven closed the gated parts expand to nothing. When it is proven open they keep their authored structure. An unproven value remains a labelled expansion placeholder rather than a guessed open or closed state, and a missing package or a version outside the range keeps the legacy external element unchanged. The value expression still reads the project's ordinary state slot, so a declared or mock state can set that slot to `true` and inspect the open dialog.

Path aliases declared directly in a `tsconfig.json` or `jsconfig.json` are scoped to the nearest such file above the importing source, inside the selected root. Child projects may reuse an alias name. Editing a nested configuration refreshes the import graph. Extended configurations and compiler-inferred project membership remain outside this syntax-only rule.

A relative emitted `.js` specifier selects a same-stem authored `.ts`, then `.tsx`, inside the selected source root. Declaration-only and JavaScript-only targets remain unresolved.

## 1. Principles

1. **Declared, not observed.** The model holds what the code says. It runs no handlers, calls no APIs and starts no browser. Capture results stay in the [capture context](domain-model.md#2-entities-value-objects-and-identities).
2. **Nothing is invented.** A value known only at runtime is an `opaque` expression. A type the adapter cannot read is `unknown`. Syntax it cannot map is a `placeholder` node. A style it cannot resolve is an `unresolved` value or an `unresolvedStyle` entry. Each one keeps its source text or a reason.
3. **Every fact has a place.** Screens, components, slots, nodes, styles, tokens, item schemas and edges carry a source location. Facts that may come from different sources carry an `origin`: `syntax`, `compiler` or `inferred`. `inferred` marks a gap filled by AI or a heuristic.
4. **Deterministic.** The same source gives the same bytes. The model has no timestamps and no absolute paths. Top-level lists are sorted by identifier. Children keep source order. Writers omit absent optional fields, `false` flags and empty lists and maps.
5. **Language-neutral.** Layout, state, navigation and style use neutral terms. Each adapter maps its syntax onto them.

## 2. Document

```mermaid
flowchart LR
  F[files] -.-> L((locations))
  S[screens] --> C[components]
  C --> SL[slots]
  C --> N[node tree]
  N -->|instance| C
  N --> ST[style declarations]
  ST --> T[tokens]
  SL --> IS[itemSchemas]
  N -->|list itemType| IS
  E[edges] -->|from| N
  E -->|to| S
```

| Field | Content |
| --- | --- |
| `schemaVersion` | `1` |
| `extractor` | `name` and `version` of the adapter that wrote the model |
| `files` | Project-relative `path` (`/` separators), `language` (`typescript`, `vue`, `swift`, `kotlin`, `dart`, `css`), `sha256` of the bytes read, and the project files it `imports`. Hot reload uses the digests and the import graph |
| `screens` | `id`, `name`, `route` when a router declares it, the root `component`, `origin`, `location` |
| `components` | `id`, `name`, `location`, `slots`, and one `root` node |
| `itemSchemas` | Shapes of collection items: `id`, `name`, `fields` (`name`, `type`, `optional`), `origin`, `location` |
| `tokens` | Design tokens: `id`, `name` as written, `group`, `value`, optional `modes`, `syntax`, and a `location` or a `package` |
| `motion` | Optional ordered motion items. Each item has `id`, the target node `target`, one style `property`, `trigger`, endpoint values `from` and `to`, `durationMs`, `easing`, optional `delayMs`, `iterations` and `reducedMotion`, and `location` |
| `builtCssCascade` | Optional shared built-CSS cascade evidence: `version`, ordered `layers`, `rules`, ordered valid `registeredProperties`, interned `candidateSets`, and the union `matchLimits`. Rules and candidate-rule sets are stored once and referenced by id |
| `edges` | Navigation: `id`, the trigger node `from`, `kind`, `to`, `origin`, `location` |
| `diagnostics` | `code`, `message` and an optional `location` for anything else the adapter wants to report |
| `mockValues` | Optional expansion-only evidence: input `value`s selected from type-derived mock states, each with its `slot` or `expression` key and provenance. Source extraction does not write this field |
| `viewportValues` | Optional expansion-only evidence: values proven exactly from the expansion viewport or proven document colour scheme, each with its `slot` key, concrete `value`, and `viewport:` provenance. Source extraction does not write this field |

A **location** is `file`, 1-based `line` and `column` (column counts Unicode scalar values), and 0-based UTF-8 byte offsets `start` and `end` (`end` exclusive).

## 3. Identifiers

Identifiers are opaque strings. Only adapters create them, and they must stay the same while a declaration's file, name and position in its tree stay the same, so hot reload can patch only what changed. The reference uses this pattern. Other adapters should follow it.

| Entity | Pattern | Example |
| --- | --- | --- |
| Component | `<file>#<name>` | `src/Orders.tsx#Orders` |
| Slot | `<component>.<name>` | `src/Orders.tsx#Orders.filter` |
| Node | `<component>@<path>`: child indexes from the root, with branch arms counted as one level | `src/Orders.tsx#Orders@0.2.1.0` |
| Screen | `route:<path>`, or the component ID for a root view | `route:/settings` |
| Item schema, token | `<file>#<name>`, or `<package>#<name>` for framework defaults | `tailwindcss#--text-2xl` |
| Edge | `<trigger node>:<kind>` | `src/Orders.tsx#Orders@0.3:link` |

A screen with a `route` maps to the capture context's `ScreenId` through its path, so optional capture evidence can be shown next to the model.

## 4. Slots and expressions

A **slot** is a value a component reads that a reviewer may set: a `prop`, declared `local` state, or data from a `store`, `context`, `route`, `query` or other `external` call. This is the [state slot](../i18n.md#glossary) of the glossary. A slot has a `type`, an optional `initial` value (a local state's initial value or a prop's default), `optional` for props, and the `source` text of the read for non-local data.

For a destructured parameter such as `{ title: heading = "Untitled" }`, the public prop slot is named `title`. Reads of the local binding `heading` refer to that same slot, including in later parameter defaults.

The TypeScript adapter can initialize a query slot with a deterministic populated sample. It reads value syntax, including literal query fixtures and local collection factories connected to a literal resource key. For a generator that pushes records, it samples up to three records from the record expression. Dynamic fields without usable evidence are omitted. The slot carries `origin: inferred`, and the `static-query-sample` diagnostic identifies the resource, fixture location, and omitted fields. These are preview values. The adapter does not execute the generator, make a request, or use a type oracle for this step. Explicit source inputs still take precedence.

| Type `kind` | Meaning |
| --- | --- |
| `boolean`, `string`, `number` | Primitive values |
| `enum` | A closed set of literal `values` |
| `array` | A list of `item` |
| `object` | An object described by the item schema `schema` |
| `node` | UI content passed in (children, `ReactNode`, `@ViewBuilder`) |
| `function` | A callback |
| `unknown` | Not readable; optional source `text` |

An **expression** says where a value comes from.

| Expression `kind` | Meaning |
| --- | --- |
| `array` | An ordered array of modeled values. |
| `template` | A render-function node that captures slots, list items and parameters in its declaring scope. It is drawn only through `invoke`. |
| `nodeValue` | A UI node drawn where the expression is read. A render function is not a node value. |
| `project` | A bounded array projection over one lexical parameter. |
| `entries` | A string-keyed lookup built from an array of pairs. |
| `literal` | A JSON `value` written in the source |
| `staticAsset` | JSON bytes shipped in the project, identified by project-relative `path` and lowercase `sha256`. The model stores provenance only; the bytes or decoded JSON are inputs, not model payload. |
| `undefined` | The source keyword `undefined`, a known undefined value. An opaque expression is not this value. |
| `slot` | A read of a slot of the same component, with an optional field `path` such as `["length"]` |
| `item` | A read of the current item of an enclosing `list` node, with a field `path`. These are the field-to-UI bindings |
| `object` | A bounded object literal with statically visible keys |
| `index` | A bounded keyed lookup. A missing key or unknown input stays unresolved rather than falling back to another entry |
| `optionalIndex` | A bounded lookup on a nullable receiver. A known null or undefined receiver evaluates to undefined. Unknown receivers stay unresolved. |
| `conditional` | Resolves the selected arm of a conditional expression when its condition is known. |
| `unary` | A deterministic `!` operation over one expression |
| `binary` | A deterministic `+`, `&&`, `||`, `??`, `in`, strict or loose equality, or numeric comparison operation over two expressions. `in` is true for an own key of a known object. It is false only when that object is a source-proven closed record with no prototype and the key is absent. Inherited names, partial records, null, and non-objects stay unresolved |
| `function` | A pure project function or closure with positional `parameters` and a model-expression `body`; evaluation binds arguments in its captured lexical scope |
| `program` | A bounded statement body whose statements are modeled in source order and which returns only a modeled expression. Local arrays, maps, and sets created inside it may be mutated while they remain confined to that evaluation |
| `call` | A bounded positional call of a `function` value |
| `builtin` | A documented pure operation from a closed adapter-written operation set, with modeled arguments |
| `opaque` | Code the model does not evaluate: its `text` and the slot and item `reads` in it |

Pure project functions are compiled, never executed. The TypeScript adapter may lower same-file or imported function declarations, function-valued module `const`s, closures returned by those functions, and immutable module constants when their bodies use only the bounded expression vocabulary: literals, arrays and objects, template strings, ternaries, `!`, unary `-`, `typeof`, arithmetic, logical and nullish operators, equality and numeric comparisons, member or index access, positional calls, simple lexical bindings and lexical rebinding, bounded statement sequences, `if` control flow, bounded classic `for` and `for…of` loops, non-fall-through `switch` statements, `try` bodies whose exceptional paths stay unproven, and return statements. Object destructuring parameters and declarations are supported when every property is statically named; array destructuring is supported for statically indexed positional entries. An object literal may start with one spread whose properties are then overridden by statically named fields. Empty or entry-array `Map` and `Set` construction, membership, and lookup are part of the bounded value vocabulary. A narrow memoising wrapper may be flattened when its cache is a non-exported module-level `new Map()` or `new WeakMap()`, the body is cache `get`, a miss branch that computes and `set`s the same key, and a return, and no other write to that cache exists. Nested memo caches that only wrap pure object views can be flattened by the same rule. The cache is evidence of result reuse, not part of the result. Recursion is finitely unrolled only to a small compile-time bound and evaluation remains depth- and work-bounded; beyond the bound the recursive call stays an explicit opaque subexpression. Async functions, generators, `finally`, fall-through `switch` cases, default or rest parameters, dynamic members, writes to parameters or captured/module bindings, host objects, and arbitrary method or package calls do not compile. Host render inputs are visible only at the outermost call written in that render scope; imported function bodies do not capture the caller file or its props. Opaque leaves produced inside an otherwise bounded expression keep the direct host slot reads visible at the same bounded syntax depth. When an object literal is written directly in render scope, each statically named value is compiled in that scope: a shorthand or value may read the enclosing list item, callback parameter, or immutable local constant, while an unsupported value remains an unresolved leaf rather than making the object itself unknown.

A statement body may compile to the additive `program` expression only when every statement is in the modeled subset. Its statements are declarations, assignments to lexical locals, evaluated expressions, `if` statements, bounded classic `for` and `for…of` statements, non-fall-through `switch` statements lowered to exact branches, `continue`, `break`, array `push`, `Set.add`, `Map.set`, and a final `return`. Compilation has statement, nesting, and work bounds; expansion adds collection-size, step, and depth bounds. Mutation is confined to arrays, maps, and sets proven to be constructed inside the current evaluation, including immutable input copies made there by an explicit modeled copy or iteration. Reads observe earlier writes in source order, and `for…of` over such a local array observes entries appended during iteration, as JavaScript does. A write to a parameter, captured binding, imported/module state, nested object or array reached through one of those values, or an unknown collection makes the entire function call unproven rather than producing a partial result. Because expansion is deterministic and local collections do not escape the evaluation, this statement form does not model shared mutable application state.

A parameterless React `useMemo` callback is part of the first render: an expression body is projected directly, and a statement-block body is projected only when the bounded pure compiler accounts for every statement. The dependency array is evidence for invalidation in the running application, but it does not change the first-render value. A zero-argument lazy `useState` initializer follows the same rule; effects do not run and cannot change the already created first-render state.

The closed `builtin` operation names are `encodeURIComponent`, `replace`, `regexTest`, `trim`, `slice`, `find`, `map`, `filter`, `some`, `every`, `flatMap`, `reduce`, `toSorted`, `sort`, `array`, `spread`, `set`, `setAdd`, `setHas`, `map.create`, `get`, `urlSearchParams`, `urlSearchParams.get`, `nan`, `infinity`, `number`, `number.isInteger`, `number.isFinite`, `array.isArray`, `includes`, `at`, `join`, `reverse`, `keys`, `math.round`, `round`, `math.abs`, `math.ceil`, `math.floor`, `math.sqrt`, `math.min`, `math.max`, `math.hypot`, `boolean`, and `string`. `round` is the compatibility spelling retained for models written before the `math.*` names; current adapters write `math.round`. `regexTest` accepts a regex literal only in the regular-only ASCII subset (literals and `.`, character classes, `\s`/`\d`/`\w` and their negations, anchors, plain or non-capturing groups, alternation, and simple quantifiers, with no flags other than optional global `g`); expansion proves it only for ASCII input without line terminators, where the subset has the same existence semantics in JavaScript and the Rust regex engine. `replace` accepts a string pattern or a regex literal only when the regex is a fixed literal after unescaping, has no flags other than optional global `g`, and the replacement contains no `$` substitution syntax. Array callbacks must themselves compile as pure functions. Any other builtin, unsupported argument shape, unknown receiver, or unproven callback leaves the expression or the relevant subexpression opaque rather than producing a value.

A call becomes a literal when it is a pure catalog lookup and four facts are closed constants in source: the locale, the namespace, the key, and a JSON module inside the project that those indexes select. The locale and namespace are static property names or static indexes on that module. A missing key, a dynamic import, a parameter, a session or request locale, or an interpolation argument stays an opaque expression. The adapter does not invent fallback copy.

### Explicit runtime input states

A source model remains a record of source facts. Runtime fixture values are supplied separately in trusted local project configuration. Set `sourceInputs` in `dui.json` either to this object or to a project-relative JSON file containing it:

```json
{
  "defaultState": "populated",
  "states": {
    "populated": {
      "slots": {
        "src/Orders.tsx#Orders.orders": [
          { "id": "o1", "title": "Fixture order", "status": "open" }
        ]
      },
      "expressions": {
        "formatCurrency(order.total)": "$42.00"
      }
    },
    "empty": {
      "slots": {
        "src/Orders.tsx#Orders.orders": []
      }
    }
  }
}
```

Static JSON reads are additive evidence. When bounded source analysis proves that a `fetch`/`json` URL names a JSON file shipped with the project — including a document `<meta name="dui-static-archive">` base or a Vite-style `public/` file exposed at its root URL — the adapter records either a small literal or a `staticAsset` expression. Requests whose URL contains an unproven selection or query input do not guess a fallback: only proven keys receive values. Each referenced file is also recorded in `files` with its sha256.

Large static JSON is hydrated through the top-level `assets` object of `source-inputs.json`, keyed by the lowercase sha256 digest. Each asset record carries its project-relative `path`, matching `sha256`, `encoding: "json"`, and the decoded immutable `value`; a run archive may externalize that payload to a content-addressed sibling file and hydrate it again before invoking the expander. Slots and expression values may contain exactly `{ "$asset": "<sha256>" }` as a reference. Expansion performs no file or network I/O: it reads only this hydrated input object, so hashing and reading bytes happen only in the CLI adapter shell. Bounded input generation normalizes, deduplicates, and caps static assets rather than copying one large payload into every state.

A project-declared state may point a slot or expression value at a project JSON file with `{ "$file": "fixtures/orders.json" }`. During input generation the file is read once, stored in `assets` by content hash, and the state value is rewritten to the corresponding `$asset` reference. The reference is a value-level indirection, not a template or interpolation language; sibling fields are invalid. Generated settled values use `static-asset` provenance. Loading and error states remain ordinary explicit states, and missing files, invalid JSON, absent asset values, oversized inputs, escaped project paths, or references with siblings make the exact input invalid rather than producing a substitute.

Slot keys are the exact stable slot ids in the extracted model; expression keys are the exact `text` of opaque expressions. `dui map PROJECT --entry ENTRY.tsx` validates every supplied key against the extraction and fails rather than guessing or ignoring an unknown key. Valid values are copied verbatim into the immutable run archive as `source-inputs.json`, and the viewer graph references it as `sourceInputs`. The archive values are explicit review evidence, not secrets.

The TypeScript adapter also records a generated state named `default` when it can prove first-visit runtime facts. This state means empty storage, no URL query, and no host-set globals. It fills only values fixed by that contract (for example `null` for a storage read or an absent query parameter) or values selected by a fallback already declared in source (for example a provider's declared default locale). For a React external store, the first client render reads the client snapshot argument of `useSyncExternalStore`; the server snapshot is only for server rendering and hydration. When bounded source projection proves that client snapshot returns a literal, a module binding's literal initial value, or a static field of one, the slot may carry the additive `firstVisit` expression and input generation copies it into this layer with provenance. For zustand 5.x the versioned installed-package rule in `rules/store-zustand.json` uses the public `create` and `persist` contracts (<https://zustand.docs.pmnd.rs/reference/apis/create>, <https://zustand.docs.pmnd.rs/reference/integrations/persisting-store-data>): a pure single-parameter selector over a project-source initial object can be reduced only when the initial field or result is a closed JSON value. An uncustomized persisted store starts from that initial object on the first visit because persisted storage is empty; `skipHydration: true` also starts there. Custom storage, merge, migration, hydration callbacks, open spreads that may overwrite a selected key, effects, calls and non-literal results stay unproven. A runtime read with no source-declared fallback stays unresolved. A direct zero-argument project-function call in the render path may likewise carry `firstVisit` when bounded source projection proves its return from module-level `let`/`const` literal initial values or a `Set`, `Map`, `WeakSet`, or `WeakMap` constructed empty; mutations inside functions are outside the first render by definition of this layer, while a top-level write or unsupported control flow stays unproven. Generated entries may carry a `provenance` object beside `slots` and `expressions`:

```json
{
  "slots": { "src/App.tsx#App.locale": "en" },
  "provenance": {
    "slots": {
      "src/App.tsx#App.locale": "default state: locale \"en\" is the source-declared i18n fallback at src/App.tsx:12"
    }
  }
}
```

Provenance is evidence metadata only; renderers receive value maps, not provenance. The name `default` is reserved for the first-visit layer rather than an alternative project state. Project-supplied keys in a state also named `default` override generated keys, become part of that layer, and remain explicit reviewer evidence. The layer applies underneath the project-selected `defaultState`: generated values fill only keys that state does not supply. When a project does not choose `defaultState`, the layer itself is the unselected expansion state. Other named states stay separate and exact; first-visit storage and URL facts are not imposed on a state that may describe a later visit. Server and router data such as a session is outside the first-visit contract, so the generated layer never supplies it; only a project-declared state can.

#### Type-derived mock states

When the project's official TypeScript compiler is available, `dui map` also derives types for runtime-read slots that have no source-proven initial or first-visit value and adds deterministic `mock:` states to `source-inputs.json`. This is a browserless compiler query, not program execution. If the compiler is unavailable or a value is `any`, `unknown`, `undefined`, a function, or otherwise not JSON-representable, no value is invented; the input remains a placeholder with its existing reason.

The generation rules are closed and deterministic. Nullable and union types enumerate their member variants; literal unions enumerate each literal. Booleans produce `false` and `true`. Strings produce a field-name-based value such as `mock error`; numbers produce `1`. Arrays produce empty, one-item, and three-item (`many`) states. In a multi-item array, item generation carries a 1-based index recursively through objects and nested arrays: strings gain that index (for example `mock name 1`), numbers differ by index, and string or numeric identifiers are therefore unique within the array. Booleans and literal unions cycle through valid values of their finite domains. In a mixed union, indexed generation prefers a representable non-null member so nullable string and numeric fields can still carry the item index; null remains only when no non-null member is representable. Single-item variants keep the unindexed representative values. Objects produce a representative object and one-at-a-time field alternates for scalar, nullable, literal, Boolean, and array fields rather than a cartesian product. Generation is depth- and work-bounded, object shapes are bounded by compiler-shape extraction, and a map emits at most 768 individual variant states. The legacy rule-based combinations are `mock:combined-first` and `mock:combined-last`, which pair the first or last variant of each generated slot. In addition, each screen receives one deterministic `mock:combined-<screen>` state containing every mockable input reachable through that screen's component-instance closure, including loader-data reads. Its representative rule is closed: unions choose the non-null/non-empty candidate with canonical-JSON ties, Booleans choose `true`, arrays contain one representative item, objects fill every representable field, and unknown/function/node shapes are omitted. Each input keeps its own provenance. Inputs already supplied by the first-visit layer or a project-declared state are not mocked. The total count is therefore bounded and does not grow as a cartesian product.

Every mock entry is additive and carries provenance in the input state's `provenance` map, in the form `mock: type <T> at <file>:<line>`. Mocks never rewrite or replace project-declared states or the generated first-visit `default` layer. A state whose name starts with `mock:` is an investigation of the expansion default: expansion applies the selected mock value first, then the first-visit layer, then the declared project default. This keeps unrelated default-proven structure present while allowing the mock value to fill inputs that those authoritative layers do not prove. Non-mock named states keep their existing exact-state semantics. The precedence for a key visible in several layers is therefore declared project default, then first-visit default, then mock value; a project-declared non-mock state still wins over every mock because mocks are separate additive states and never overwrite it.

#### Runtime-measurement states

Element geometry reads are runtime measurements, not viewport estimates. The TypeScript adapter records a slot with additive `measurement` evidence when bounded source projection sees `ResizeObserver`, `getBoundingClientRect`, element `offset*`/`client*` reads, or a project hook that wraps those reads and returns its React `useState` value. Derivations that read a measured slot carry measurement lineage in `dependsOn`; direct numeric measurements do not receive invented values. A measured derivation becomes independently controllable only when the official compiler proves a closed scalar domain (for example a literal union such as `type PanelWidth = "wide" | "medium" | "narrow" | "mobile"`) and it does not depend on another finite measured derivation. Those independent slots receive deterministic measured states such as `mock:Shell.width-mobile`, join each reachable screen's combined state as explicit variants, and carry provenance in the form `measured: type <T> at <file>:<line>`. Downstream Boolean comparisons and bounded pure helper conditionals remain expressions, so the selected width propagates through context providers and derivations instead of becoming independent inconsistent choices.

When source projection proves the measurement hook's first client value, input generation places that value in the first-visit `default` layer with first-render provenance. This is evidence, never an estimate: for a nullable `ResizeObserver` state the first render can be the null-measurement branch declared by the project. An explicitly selected measured state may replace that generated first-render value so every finite domain value is inspectable; a project-declared default or declared state still has precedence. Projects can pin viewport-specific behavior by declaring ordinary `sourceInputs` states for the exact measured slot id and choosing the appropriate state for the viewport under review. Numeric measurements without a finite derived domain stay unresolved unless such a declared state supplies them.

An expanded model may contain the additive top-level `mockValues` list. Each entry identifies the `slot` or `expression`, the concrete JSON `value`, and its mock provenance. This field is expansion evidence only: it lets viewers and renderers label values as mock without changing the source facts or the meaning of ordinary slots.

When no state is selected, `defaultState` applies with the first-visit layer underneath it. An explicit `state=default` selects this same expansion default, so it can add generated first-visit values but cannot remove values proven by the project default. An explicit project state name selects that state; when it is the declared `defaultState`, the first-visit layer remains underneath it, and otherwise the state is exact. An unknown explicit state selects no values. The renderer receives only the resulting slot and expression maps; unsupplied slots keep their source-modeled initials or placeholders. Hot reload patches source facts only and reapplies the same immutable input state after every patch. No application code, browser route interception or network payload injection is part of this path.

A fragment may supply a scoped value through `provides`. A `context` expression reads the nearest matching declaration, including inside projected children. A `record` expression preserves individually known fields of an initial store. In a fresh state the adapter can trace a lazy initializer, a deferred-hydration store and a field selector through local wrappers. Source inputs can supply persisted or mock state. Unresolved fields, selectors and effects stay unknown.

## 5. Nodes

| Node `kind` | Fields | Meaning |
| --- | --- | --- |
| `element` | `tag`, `module`, optional `package`, optional `role`, `props`, `style`, `unresolvedStyle`, `children` | A platform element, or a component from a package (`module`) the model does not describe. Attributes that became style are not repeated in `props` |
| `layer` | `style`, `from`, `children` | A box that wraps exactly one child. Outer layers apply before inner layers, preserving modifier order such as padding-then-background versus background-then-padding |
| `instance` | `component`, `props`, `children` | A use of a model component. Prop names match the target's `prop` slots |
| `text` | `parts` | Text made of literal and bound parts |
| `branch` | `on`, `arms` | UI that depends on a value: `if`, `&&`, ternaries and `switch`. Each arm has `when` and `children` |
| `list` | `source`, `item`, `itemType`, `key`, `children` | UI repeated for each item. `children` is the per-item template |
| `outlet` | `slot` | Draws the UI content held by a `node` slot |
| `placeholder` | `reason`, optional `subject` | Source the adapter could not map. `reason` is the full diagnostic; expansion may add `subject`, a short structural label for the unresolved input or expression head |

An element `role` is a platform-neutral kind independent of the source spelling in `tag`: `container`, `text`, `image`, `button`, `textField`, `list`, `listItem`, `scroll` or `link`. The field is optional; absent means no role was declared.

`module` names an undescribed package boundary. `package` is different additive provenance: when static data from an installed registry package produced an intrinsic element, it records the exact installed `name@version` that supplied the data. It never means that package code ran.

React intrinsic SVG `props` retain the source spelling used at the model boundary. Authored JSX uses React's camel-case spelling such as `strokeWidth`, while static package lowering may already provide the SVG spelling `stroke-width`; both spellings are evidence for the same SVG attribute. Each renderer owns its target conversion. The web renderer applies React DOM's documented aliases when materializing SVG nodes (`strokeWidth` → `stroke-width`, `strokeLinecap` → `stroke-linecap`, `fillOpacity` → `fill-opacity`, and the other hyphenated SVG attributes); native renderers consume either spelling as the same source fact. React documents the camel-case DOM prop convention and its supported SVG attribute vocabulary in [DOM Elements](https://legacy.reactjs.org/docs/dom-elements.html#all-supported-svg-attributes); [`react.dev`](https://react.dev/reference/react-dom/components/common#common-props) documents the same DOM-props convention for built-in components. This conversion is renderer behavior, not a schema rewrite, so the model does not gain a web-only prop vocabulary and native renderers continue to consume the same source facts.

Every node has `id` and `location`. A branch arm's `when` is `{"equals": <value>}`, `{"truthy": true|false}` or `"otherwise"`. `otherwise` comes last. A reviewer can pick a value of `on` or an arm directly, so toggling `isOpen` or a list count changes the picture without running code.

## 6. Style

The model has one `gap`. Both CSS and inline TSX can express it as `1.5rem 1.5rem`. Unequal values and individual `row-gap` or `column-gap` declarations retain their unresolved source.

An element's `style` is a list of declarations. Each has a `property`, a `value`, an optional `when` condition and `from`, the source of the declaration: `syntax` (`class`, `inline`, `modifier`, `stylesheet`, `theme`), its `text` (one class, one inline entry, one modifier) and its `location`. Declarations apply in order. Among those whose conditions hold, the later one wins.

| Group | Properties | Values |
| --- | --- | --- |
| Layout | `direction` | `row`, `column`, `overlay` |
| | `alignItems` | `start`, `center`, `end`, `stretch`, `baseline` |
| | `justifyContent` | `start`, `center`, `end`, `spaceBetween`, `spaceAround`, `spaceEvenly` |
| | `wrap` | `wrap`, `nowrap` |
| | `grow` | number |
| Spacing | `gap`, `paddingTop`, `paddingBottom`, `paddingStart`, `paddingEnd` | length |
| | `marginTop`, `marginBottom`, `marginStart`, `marginEnd` | length, `auto` |
| Size | `width`, `height`, `minWidth`, `maxWidth`, `minHeight`, `maxHeight` | length, `auto`, `fill`, `fit` |
| Color | `color`, `background`, `borderColor` | color |
| | `opacity` | number |
| Typography | `fontFamily` | any keyword |
| | `fontSize`, `letterSpacing` | length |
| | `fontWeight` | number |
| | `fontStyle` | `normal`, `italic` |
| | `lineHeight` | length or number |
| | `textAlign` | `start`, `center`, `end`, `justify` |
| Radius and border | `borderRadius`, `borderWidth` | length |

The additive v1 style vocabulary adds these properties. As with the original vocabulary, `unresolved` is accepted everywhere and `inherit` remains the universal keyword; an absent property means "not specified" and has no new default.

| Property | Allowed values | Meaning |
| --- | --- | --- |
| `overflowY` | keyword: `auto`, `scroll`, `hidden`, `clip`, `visible` | How vertically overflowing content is shown, clipped or scrolled |
| `writingDirection` | keyword: `ltr`, `rtl` | Whether this element and descendants take start and end from left-to-right or right-to-left writing; absence follows the parent, and absence at the root means unspecified |
| `boxSizing` | keyword: `content-box`, `border-box` | Whether widths, heights and size limits are measured on the content box or border box |
| `gridTemplateColumns`, `gridTemplateRows` | `tracks` | The ordered list of column or row tracks |
| `gridColumnStart`, `gridRowStart` | integer number at least 1, or keyword `auto` | The first grid line where a child is placed |
| `gridColumnEnd`, `gridRowEnd` | nonzero integer number, or keyword `auto` | The ending grid line; negative lines count back from the explicit-grid end edge |
| `gridColumnSpan`, `gridRowSpan` | integer number at least 1 | How many grid tracks a child occupies |
| `transform` | `transforms` | Ordered paint-time translate, scale and rotate operations; they do not move the layout box |
| `transformOriginX`, `transformOriginY` | length or clamp | The transform reference point; when absent it is the element center |
| `isolation` | keyword: `auto`, `isolate` | With `isolate`, this element starts a new stacking group so descendant `zIndex` values do not interleave outside it |
| `fontOpticalSize` | length or clamp, or keyword `auto` | The font optical-size axis; `auto` follows the font size |
| `lineSpacing` | length or clamp | Extra spacing added between lines, separate from the `lineHeight` line-box height |
| `colorScheme` | keyword: `normal`, `light`, `dark` | The document or element color scheme proven from source |
| `justifyItems` | keyword: `start`, `center`, `end`, `stretch`, `baseline` | The default inline-axis placement of children inside their layout areas |
| `justifySelf` | keyword: `auto`, `start`, `center`, `end`, `stretch`, `baseline` | A child's inline-axis placement inside its layout area; `auto` follows the container's `justifyItems` |
| `alignSelf` | keyword: `auto`, `start`, `center`, `end`, `stretch`, `baseline` | A child's cross-axis placement inside its line or layout area; `auto` follows the container's `alignItems` |
| `alignContent` | keyword: `start`, `center`, `end`, `stretch`, `baseline`, `spaceBetween`, `spaceAround`, `spaceEvenly` | How extra cross-axis space is distributed among lines or tracks when there is more than one |
| `appearance` | keyword: `none`, `auto`, `textfield`, `menulist`, `button` | Whether a native form control uses the platform control appearance |

`direction` remains the layout axis (`row`, `column`, `overlay`) and does not carry writing direction. `fontFamily` remains its source fallback-list text: families are tried in order, generic names use the platform default font, and a missing font is diagnostic evidence rather than a schema type change. `order` affects only visible placement, not reading order. When `boxShadow` is present it wins; the five `shadow*` properties describe one shadow only when `boxShadow` is absent.

`Start` and `end` are the leading and trailing sides in the writing direction.

### Platform mapping for secondary alignment

These four properties are platform-neutral placements, not copies of CSS property names. `start` and `end` follow the writing direction; inline means the horizontal axis in horizontal writing. Platform mappings are:

| Property | Web/CSS | SwiftUI / AppKit | Compose | GTK | GPUI | WinUI |
| --- | --- | --- | --- | --- | --- | --- |
| `justifyItems` | `justify-items`; `place-items` contributes this longhand | No general container child-alignment property. The native renderer composes fixed grid cell frames/NSGridCell placement and otherwise reports the unsupported marker | Grid-like layouts place each cell explicitly or apply the same child modifier; no general one-to-one container property | Compose by assigning the container-wide horizontal default to each child (`halign` in horizontal writing); otherwise custom layout/marker | Not exposed by the public GPUI style in the current fixture target, even though Taffy has the concept internally; unsupported marker | Compose with child `HorizontalAlignment`, cell placement, or control content alignment; otherwise marker |
| `justifySelf` | `justify-self`; `place-self` contributes this longhand | Per-child `.frame(alignment:)`, fixed grid cell alignment, or `NSGridCell` placement; no universal property | Per-child placement/modifier in a custom or grid-like layout; not a universal `Modifier` | Child `halign` in horizontal writing | Not exposed by the public GPUI style; unsupported marker | Child `HorizontalAlignment` |
| `alignSelf` | `align-self`; `place-self` contributes this longhand | Per-child placement in the custom flex layout; simple native stacks otherwise use the unsupported marker | `Modifier.align` inside `RowScope`/`ColumnScope`; custom layout placement in dui's flex composition | Child cross-axis alignment: `valign` in a row/grid placement area, `halign` in a column flow | Taffy/GPUI `align_self`; `auto` means no override | Child `VerticalAlignment` |
| `alignContent` | `align-content`; `place-content` contributes this longhand | Custom flex line distribution for center/end/spaceBetween/spaceAround/spaceEvenly; stretch and baseline use the unsupported marker | Line distribution in the custom flex layout; otherwise a custom layout/marker for layouts without a line model | No direct property. For wrapped row flex containers with a proven height, compose exact spacer widgets for `center`, `end`, `spaceBetween`, `spaceAround` and `spaceEvenly`; use expansion for `stretch`; grid track distribution is an unsupported marker | Taffy/GPUI `align_content` | No direct core panel property. Compose rows/spacers or use a layout panel with equivalent distribution; otherwise marker |

When a platform cannot express a value, the renderer must not substitute a visually different value silently. It leaves the property unrendered and reports the property with its source text as the platform fallback marker. Values outside the neutral vocabulary (for example CSS `normal`, physical `left`/`right`, `self-start`/`self-end`, safe/unsafe overflow alignment, and first/last baseline distinctions) remain `unresolved` in extraction rather than being coerced.

| Value `kind` | Fields |
| --- | --- |
| `length` | `value` and `unit`: `px`, `rem`, `em`, `percent`, `pt`, `dp`, `sp`, `vw`, `vh`, `svw`, `svh`, `lvw`, `lvh`, `dvw`, `dvh`, `vmin`, `vmax` |
| `clamp` | literal length operands `min`, `preferred` and `max` |
| `color` | `value`: lowercase sRGB `#rrggbb` or `#rrggbbaa` |
| `number` | `value` |
| `keyword` | `value` from the property's list |
| `tracks` | nonempty ordered `tracks`. Each track is a length, `{fr: number}`, keyword `auto`, `min-content` or `max-content`, or a `{min, max}` pair of tracks |
| `transforms` | nonempty ordered `operations`: `{translate: {x, y: length}}`, `{scale: {x, y: number}}` or `{rotate: {degrees: number}}` |
| `token` | `token` ID and, when resolved, the final value as `resolved` |
| `unresolved` | Source `text` and a `reason`, plus optional typed `refinement`. Accepted for every property |

`sp` is a logical-pixel length multiplied by the render environment's font scale. The font scale is runtime input supplied by the fixture or review environment; when it is not supplied it is 1. Three-dimensional transforms, matrices and richer transform grammar stay `unresolved`.

Viewport lengths and bounded literal `clamp()` expressions are exported in the existing `unresolved` envelope with typed numeric `refinement`, so a v1 consumer that does not know the refinement retains its prior fallback. During expansion with `--width`/`--height`, `vh`/`vw` (including the small, large and dynamic variants), `vmin`, `vmax`, and supported `calc()`/`min()`/`max()`/`clamp()` arithmetic over them, `px`, and `rem` are evaluated exactly to `px` when the required viewport dimension is present. Such replacement declarations carry additive `provenance: "viewport"`; without a viewport the declaration remains unresolved. Arithmetic with percentages, unsupported units, division by zero, invalid spacing around binary `+`/`-`, unbounded functions and non-literal values remains unresolved. Other arbitrary calc expressions, unbounded or non-literal clamps and unsupported units remain unresolved without a refinement.

A condition holds when all its fields hold: `minWidth` and `maxWidth` (lengths), `interaction` (`hover`, `focus`, `pressed`, `disabled`), `colorScheme` (`light`, `dark`), and `expr`, an expression that must be truthy. Style the adapter saw but could not map onto a property, such as a CSS Module class, goes into `unresolvedStyle` with its `syntax`, `text`, `reason` and `location`. A browser never fills it.

The reference maps easy syntax: Tailwind classes and inline styles. Tailwind spacing steps are recorded as their resolved lengths. Medium and hard syntax ([style and design tokens](roadmap.md#default-pipeline)) uses the same declarations once its adapters exist.

For a default import from `.module.css`, `className={styles.card}` reads matching `.card` and `tag.card` rules. The adapter orders declarations by selector specificity and source order, applies inline styles last, and records simple `min-width` or `max-width` media conditions. Each declaration points to its CSS source. Unsupported values and properties retain their source. When a module uses selectors or at-rules outside this subset, composition, or `!important`, its class reference stays unresolved.

Stylesheet `padding-inline-start: 12px` and inline `paddingInlineStart: 12` both emit `paddingStart` with a length of `12px`. Logical start and end are preserved for either writing direction. Margins also accept negative lengths and `auto`.

For example, `padding-inline: 2px 5%` and `paddingInline: "2px 5%"` emit `paddingStart` of `2px` and `paddingEnd` of `5%`.

## 7. Tokens

A token keeps the name the source uses (`--color-brand`, `--text-2xl`) so it can later become a design variable. `group` is `color`, `spacing`, `typography`, `radius`, `size` or `other`. `value` is a final value, or a `token` value that aliases another token. Aliases must not form a cycle. `modes` holds values per mode, such as `dark`. A project token has a `location`. A framework default has a `package` (`tailwindcss`) and no location.

Within one imported theme stylesheet, a color or radius token can refer to another token of the same group with `var(--name)`. The model keeps the immediate reference and resolved value. Cycles, missing definitions and fallback expressions retain their source as unresolved values.

## 8. Edges

`kind` is `link` (a declarative link such as `<Link>` or `NavigationLink`), `navigate` (an imperative call) or `present` (a sheet or dialog over the current screen). `to` is a `screen`, a `route` path that matches no screen in the model, or an `opaque` expression. An edge starts at the node that triggers it. Its screens follow from the screens that draw that node, including through component instances (`SourceModel::screen_edges`).

## 9. Motion

`motion` is an optional top-level list, sorted by `id` like the other lists. One item describes one style property on one existing target node. `from`, `to` and a replacement `reducedMotion.value` must be values accepted by that property. `durationMs` is finite and non-negative, `delayMs` is finite, and `iterations` is finite and positive when present.

| Field | Shape |
| --- | --- |
| `trigger` | `{"kind":"state","condition":<condition>}`, `{"kind":"presence","phase":"enter"|"exit"}`, `{"kind":"gesture"}` or `{"kind":"scroll"}` |
| `easing` | `{"kind":"linear"}`, `{"kind":"ease"}`, `{"kind":"ease-in"}`, `{"kind":"ease-out"}`, `{"kind":"ease-in-out"}` or `{"kind":"cubicBezier","points":[number,number,number,number]}` |
| `reducedMotion` | `{"kind":"none"}` or `{"kind":"replacement","value":<style value>}` |

A state trigger carries the same condition shape as style declarations. Gesture velocity, scroll progress and the animation clock are playback inputs, not source facts. Reduced-motion substitution is declarative data; the runtime decides whether it applies.

## 10. Validation and versions

The JSON Schema checks shapes, enums, patterns and required fields. The Rust reader (`SourceModel::from_json`) also checks the rules a schema cannot express:

- sorted, unique identifiers, and slot names unique within a component;
- every location and import names a listed file;
- every reference resolves: screen and instance components, instance props, slot reads within the same component, item reads inside their list, item schemas, tokens, edge nodes and screens, motion targets, and built-CSS cascade candidate rules;
- a `layer` wraps exactly one child, grid starts and spans are integers at least 1, and motion timing values are finite and in range;
- style values fit their property, token aliases do not loop, and `otherwise` arms come last.

`npm run check:source-model` validates the reference against the schema, checks that bad shapes are rejected, and runs the reader's tests. Those tests also check that every reference location points at the fixture source and that the file digests match.

`PlaceholderSubject` is the additive reader feature for placeholder `subject`; older readers may ignore the label but must never treat the full reason as display text.

Reader feature negotiation is explicit in `dui-core`. `SourceModel::from_json` is equivalent to `from_json_with_capabilities` with `ReaderCapabilities::current()`. A reader declares additive features in `ReaderCapabilities`; `ReaderCapabilities::base()` declares none, and validation reports `unsupported additive feature` errors rather than silently ignoring fields. `SourceModel::required_features()` reports the additive features a document uses. This is reader negotiation only. Platform capability and loss data stay outside the schema in shared rule-pack JSON records that point at v1 field paths.


### Platform mapping for layered fills

`fillLayers` is defined by painter order and visible tiling geometry, not by CSS property spelling. The existing `background` remains the bottom solid background colour. CSS extraction therefore does not duplicate `background-color` as a solid layer; the solid `paint` variant exists for platforms and adapters whose compositional background model needs one. The legacy `dotRadius`, `dotColor`, `tileWidth` and `tileHeight` properties remain valid for older readers. When both representations are present, a renderer that understands `fillLayers` uses the layered value and must not draw the legacy dot tile a second time.

| Platform | Mapping | Fallback or unsupported marker |
| --- | --- | --- |
| Web/CSS | CSS background layers, written front-most first. Solid paints can be represented as a uniform linear gradient; linear/radial/conic gradients and `url()` map directly. Tile size, position, repeat, origin and clip map to the corresponding `background-*` longhands | Grammar outside the bounded neutral shapes stays `unresolved`; project or remote image bytes are not fetched on the offline rendering path |
| SwiftUI/AppKit | Paint ordered solid, linear-gradient and radial-gradient layers in the native box painter. Conic gradients, images and general tiling/position geometry use the unsupported marker | No single multi-layer background object. Repeat/round/space modes or exact CSS position semantics that cannot be composed are left unrendered with the property marker |
| SwiftUI/UIKit (iOS) | Paint ordered solid, linear-gradient and radial-gradient layers in the Core Graphics box painter, including ordinary explicit/auto sizing, alignment/offset positioning, `repeat`/`noRepeat` tiling, and border/padding/content origin-clip boxes where representable | No single multi-layer background object. Conic gradients, repeating gradients, image fills/resource loading, and `space`/`round` repeat modes are left unrendered with the property marker |
| Compose | Paint ordered layers bottom-to-top in `drawBehind`: solid paints as `SolidColor`, linear, radial and conic gradients as `Brush.linearGradient`, `Brush.radialGradient` and a sweep shader, with explicit/auto tile size, alignment/offset position, `repeat`/`noRepeat` tiling and border/padding/content origin-clip boxes | Repeating gradients, conic stops that are not percentages, `space`/`round` repeat modes, `cover`/`contain` sizing, and image fills (image bytes are not available to the offline renderer) stay unrendered with the property marker |
| GTK | GTK CSS layered `background-image` layers, written front-most first after reversing painter order. Solid paints are uniform gradients; linear/radial/conic gradients, per-layer size, position, repeat, origin and clip map to GTK CSS longhands. External image URLs use GTK CSS `url()`; project/archive image bytes are not fetched on the offline rendering path | Platform CSS differences, missing image resources and unsupported repeat/origin combinations stay unrendered with the property marker |
| GPUI | Manual bottom-to-top layer composition. Solid paints draw as quads; linear, radial and conic gradients are rasterized per tile at paint time; project/archive/local image bytes and explicit opt-in external image bytes draw through GPUI image painting. Per-layer explicit/auto/cover/contain size, alignment/offset position, repeat/no-repeat tiling, and border/padding/content origin/clip boxes are composed by the renderer | `space`/`round` repeat modes, absolute-length gradient stop positions, gradient center offsets, missing or undecodable image bytes, and geometry outside the bounded manual-composition subset stay unrendered with the property marker rather than being approximated |
| WinUI | Compose layered panels or brushes: `SolidColorBrush`, `LinearGradientBrush`, `RadialGradientBrush` and `ImageBrush`, with per-layer alignment and stretch where available | Conic gradients and exact repeat/origin/clip combinations are not universal; they stay unrendered with the property marker |

CSS extraction maps `background-image`, layer-aligned `background-size`, `background-position`, `background-repeat`, `background-origin`, `background-clip`, and the bounded `background` shorthand into this value. CSS writes the front-most layer first; extraction reverses it into painter order. Unknown cascade winners, unsupported color-stop grammar, `calc()` positions, `image-set()`, `element()`, `paint()`, blend modes, attachments and malformed URLs remain `unresolved`; extraction never drops one layer while keeping the rest.

### Schema evolution

The maintainer-approved rules for schema v1 are:

1. **Additive only.** A new optional field, a new style property, a new enum value or a new node kind that older readers can ignore stays in version 1. Removing or renaming a field, enum value or kind, making an optional field required, or changing what an existing value means creates `schemaVersion` 2 with a new schema file; the version 1 file and reader then stop changing.
2. **Platform-neutral extensions.** Every new property or node kind is defined by its on-screen meaning rather than a source-framework spelling. Its documentation includes a per-platform mapping for web/CSS, SwiftUI/AppKit, Compose, GTK, GPUI and WinUI, including the composition or fallback marker used when a platform cannot express it.

Version 1 changes only by addition. A new optional field, a new style property, a new enum value or a new node kind that older readers can ignore stays in version 1. Removing or renaming a field, enum value or kind, making an optional field required, or changing what an existing value means creates `schemaVersion` 2 with a new schema file; the version 1 file and reader then stop changing. `npm run check:source-model-additive` compares the version 1 schema with the pull request's base and fails on any removal or rename. Readers reject versions they do not know.

## 11. Drawing the model

A renderer reads `SourceModel` from `dui-core`, which has no I/O and builds for `wasm32-unknown-unknown`, so the desktop viewer and a web canvas share one reader. Every property maps onto a flexbox engine. [GPUI](roadmap.md#default-pipeline), the reference target, maps them as follows. Cards drawn this way are labeled approximate.

| Model | GPUI |
| --- | --- |
| `direction` `row`, `column` | `flex_row`, `flex_col` |
| `direction` `overlay` | Children positioned `absolute` over each other |
| `alignItems`, `justifyContent`, `wrap`, `grow` | The Taffy flexbox values of the same names |
| Spacing and size properties | Padding, margin, gap and size of the same names. `start` and `end` map to left and right, because GPUI lays out left to right |
| `fill`, `fit`, `auto` | `relative(1.)`, content size, `auto` |
| `px`, `rem`, `percent` | `px`, `rems`, `relative` |
| `pt`, `dp` | `px`. All three are logical pixels |
| `em` | `px`, multiplied by the element's font size |
| `color` | `rgba` |
| Intrinsic SVG elements | Serialized into a bounded SVG document from proven scalar geometry/presentation props and painted through GPUI's SVG image pipeline. React camel-case props such as `strokeWidth` are converted to SVG spellings; child vector bounds are derived from the parsed SVG geometry. Unproven or non-scalar props make the SVG explicitly unrenderable rather than silently dropping facts |
| `lineHeight` number | `line_height(relative(n))` |
| `textAlign` `justify` | `start`. GPUI has left, center and right only |
| `when` with `minWidth` or `maxWidth` | Relative units use the initial user-agent font size for the logical viewport, independently of the modeled root and parent fonts, then resolve against the cell width before layout |
| `when` with `interaction`, `colorScheme` or `expr` | Applied when the reviewer selects that state |
| `token` | Its `resolved` value. A token without one is drawn like `unresolved` |
| `unresolved`, `unresolvedStyle`, `placeholder`, `opaque` text | A labeled placeholder. Never filled by a browser. When `subject` is present, draw a neutral unknown glyph plus that single-line ellipsized label; never parse or redraw `reason` as content. Keep the full reason in an accessible description or tooltip and in the expansion report. Use readable scheme-aware ink, border and low-contrast fill/hatching for the proven document colour scheme; keep the placeholder box geometry unchanged, centre the label when it fills a stretched region, and do not let unresolved-count badges cover the label |

For the web canvas's TypeScript/DOM model preview, `documentStyle` root typography is applied to the isolated model document or shadow host, and body typography is applied to the body or document-body wrapper. Ordinary `em` remains a CSS length so it resolves in its property context. Expanded-model renderers read `documentStyle.rootFontSize` for `rem` and the initial `em`; when it is absent they use 16px only as a visibly unresolved fallback. In a shadow-root card, `rem` resolves against the modeled root font and viewport lengths resolve against the logical card viewport; both are emitted as pixels so they cannot use the viewer document or outer viewport. A typed clamp keeps the same base resolution operand by operand and remains a bounded CSS clamp.

A built stylesheet can publish ordered single-class display declarations in `documentStyle.displayClasses`. A component ID selects the stylesheets linked by that route’s generated HTML, and `*` denotes an explicitly supplied common bundle. The renderer evaluates the declared width bounds against the card’s logical viewport. Forwarded class names and supported class joins keep their source inputs. A `viewportMatches` expression represents a legacy literal width-only query whose client snapshot returns the result of `matchMedia`. The additive `viewportMedia` expression preserves any other literal media query; expansion evaluates the bounded supported subset (`width`/`height` minima, maxima, exact values, and `prefers-color-scheme`) exactly against the expansion viewport and proven document colour scheme. `viewportWidth` and `viewportHeight` represent `window.innerWidth` and `window.innerHeight`. Unsupported query features, missing height, missing viewport, or an unproven colour scheme remain unresolved; no boolean or size is guessed. Evaluated slot initials are copied into expansion-only `viewportValues` evidence with `viewport:` provenance. Style declarations evaluated exactly from viewport units instead carry `provenance: "viewport"` on the declaration; this field is additive expansion evidence and is absent from extractor output.

Source-proven inert attributes are drawn from model props only. The preview delivers the supported visual attributes, including `aria-busy`, and a `data-*` state attribute whose name is a lowercase token. Names reserved for the viewer, `data-model-*` and `data-dui-*`, stay under viewer control. Boolean `aria-busy` is the string `true` or `false`. Boolean `true` on a data attribute is the string `true`; boolean `false`, null, and unknown values stay absent. String and number values are written with the DOM attribute API, so the serialized markup escapes them. Event handlers and unsupported attributes stay off the element. The shadow host stays inert.

For a project with a Lingo i18n.json manifest and one declared JSON catalog pattern, the TypeScript adapter can preview literal i18next keys. The inferred $previewLocale context slot uses locale.source as the static preview default. A matching sourceInputs slot supplies the request locale when known. Missing keys, interpolation and dynamic keys stay unresolved and appear in the card diagnostics.
