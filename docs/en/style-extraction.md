# Style extraction: compiled CSS, no library parsers

English | [简体中文](../zh-CN/style-extraction.md) | [한국어](../ko/style-extraction.md)

Status: locked 2026-11-29 by the maintainer (준혁). Tracking: [#529](https://github.com/de-novo/dui/issues/529). Code removal: [#530](https://github.com/de-novo/dui/issues/530). This replaces the 2026-11-27 line that listed Tailwind classes as "easy, map directly".

## Rule

dui reads styles at compile level and never parses for a specific library or a specific app.

- **Web styles come only from the app's compiled CSS**, the stylesheet its own build produces. dui maps those declarations into the v1 source-model schema.
- **`className` is only a set of class names.** dui resolves the names at compile level from the TS/TSX AST, matches them to selectors in the compiled CSS, and takes the declarations of the matching rules. A class token never carries meaning on its own: `p-8` or `teal-600` means nothing until a compiled rule says so.
- **Anything that depends on one library is a removal target**: utility parsers, built-in palettes, source-CSS directive rewrites, class-merge or variant helpers recognized by import name, icon-bundle shapes, and per-app or per-screen style branches.

## Pipeline

```mermaid
flowchart LR
  S[Project source<br/>TS / TSX AST] --> X[Compile-level extract<br/>components, slots, class names]
  B[App build<br/>compiled CSS] --> M[Match class names<br/>to compiled selectors + cascade]
  X --> M
  M --> J[Source model<br/>JSON schema v1]
  X --> J
  R[Mock / catalog / item schema<br/>host state] --> J
  J --> D[dui renderer<br/>default picture]
  J -. opt-in .-> C[--capture<br/>pixel verification only]
```

Runtime-only values (session, query, theme, viewport) are supplied by mock, catalog, item schema or host state. dui does not run the app to get them. Chromium and `--capture` stay opt-in pixel verification, never the default picture or a fallback.

## Allowed and forbidden

| Allowed | Forbidden |
|---|---|
| Class names resolved from the AST by general static evaluation (strings, templates, arrays, objects, conditionals, any helper function through module resolution) | Recognizing a helper by its library or import name (`twMerge`, `clsx`, `classnames`, `cva`, ...) and applying that library's semantics |
| Selector matching and cascade over the compiled stylesheet | Deriving a property from the class token text |
| Standard CSS in the compiled sheet: `var()`, `calc()`, `clamp()`, `color-mix()`, `oklch()`, `:is()`, `@media`, `@layer`, custom properties | Reading library source directives (`@apply`, `@theme`, `@utility`, `@variant`, `@plugin`, `--alpha()`, `--spacing()`) or a built-in palette |
| SVG `<use>` / `<symbol>` present in project source or the compiled artifact | Scanning bundled JS for one icon library's descriptor shape |
| Static condition evaluation, module resolution, mock / catalog binding | Falling back to a utility parser when compiled CSS is missing |
| `unresolved` or a placeholder when nothing proves the value | Style `if`s for one app, route or screen |

## What went wrong, what is right, what comes next

```mermaid
flowchart TB
  subgraph W[Wrong]
    W1[Library-specific parse / resolve]
    W2[Utility meaning from class tokens]
    W3[Utility parser fallback<br/>when compiled CSS is missing]
    W4[Per-app / per-screen style ifs]
    W5[PNG or --capture as success]
  end
  subgraph G[Right]
    G1[Compile-level TS extract]
    G2[Class names matched to<br/>compiled CSS selectors]
    G3[Compiled CSS declarations<br/>mapped into the schema]
    G4[General module resolution,<br/>proven static eval + mock / catalog]
    G5[Standard CSS in the compiled sheet,<br/>SVG use / symbol from source or artifact]
    G6[Project-independent mapping table]
    G7[Render from the source model]
  end
  subgraph N[Next]
    N1[Design lock in repo] --> N2[Agent rule in AGENTS.md]
    N2 --> N3[Remove library-specific code<br/>#530]
    N3 --> N4[Always use the compiled CSS path]
    N4 --> N5[Remaining draw holes only via<br/>compile level + compiled CSS cascade]
    N5 --> N6[Independent DOM verification,<br/>not an agent claim or PNG]
  end
```

## Fixing what does not draw

A missing or wrong card is fixed in one of these general places, never with a library parser or an app-specific rule:

1. **Static evaluation** of a condition or expression that the source proves.
2. **Module resolution** of an import, including helper functions and SVG sprites.
3. **Mock binding** of a runtime value (session, query, theme, viewport) through mock, catalog, item schema or host state.
4. **Cascade of the compiled sheet**: selectors, specificity, layers, media conditions and standard values.

If none of these proves a value, it stays `unresolved`.

## Research mapping table

The project-independent style mapping table (16 meanings × platforms, a platform is added as data only) comes before per-screen parity. Its web input is compiled CSS, not Tailwind or any other source syntax. Native platforms map their own compile or source styling into the same neutral schema, without per-library parsers.

## Verification

A visual match is claimed only with independent DOM evidence of the mounted card. An agent's summary, a PNG recapture, a `--capture` run or a placeholder count is not evidence of success.
