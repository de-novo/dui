# Web style extraction

English | [简体中文](../zh-CN/style-extraction.md) | [한국어](../ko/style-extraction.md)

> Status: locked 2026-11-30, rescoped with execution in [#762](https://github.com/de-novo/dui/issues/762) and documented for [#529](https://github.com/de-novo/dui/issues/529). Related: [Roadmap compile level](roadmap.md#compile-level) · [Source model](source-model.md).

Web styles come only from CSS emitted by the application's compile or build. dui never parses a styling library's source to reconstruct meaning. Class lists and other values that only the application computes come from executing the app's built client JS in dui's browserless, deterministic runtime ([#762](https://github.com/de-novo/dui/issues/762)); they are not re-implemented as syntax rules.

## Compile level

Compile level is comprehensive. It covers the app's TypeScript/bundler compile, the production web build, CSS compilation, and the emitted JS, CSS, HTML, and SVG artifacts. Rebuilding the `dui` binary is not this compile level.

The stylesheet input is the CSS the build actually emitted, or an explicit `--built-css` pointing at that artifact. Source CSS such as `src/styles.css`, `globals.css`, `@import "tailwindcss"`, `@theme`, `@apply`, and `@utility` is not compiled CSS. It is not treated as the built sheet.

## Wrong and right inputs

```mermaid
flowchart LR
  subgraph wrong [Wrong]
    L[Library source or class-token meaning] --> P[Library-specific parser]
    S[Source CSS as if it were built CSS] --> P
    P --> G[Guessed style]
  end
  subgraph right [Right]
    B[App build / compile] --> C[Emitted compiled CSS]
    B --> J[Built client JS]
    J --> R[Browserless execution under a selected state]
    C --> M[Source-model style declarations]
    R --> N[Class lists and runtime values]
    N --> M
  end
  G -. forbidden .-> M
```

| Input | Status |
| --- | --- |
| Compiled CSS emitted by the app build, or `--built-css` pointing at it | Allowed |
| Standard CSS in that sheet: custom properties, `var()`, `calc()`, `clamp()`, `color-mix()`, `oklch()`, `lab()`, `lch()`, `:is()`, `@media`, `@layer` | Allowed within the shared CSS model |
| Class names proven by source evidence or browserless execution, matched to selectors in compiled CSS | Allowed |
| General module resolution and execution of the app's built JS under #762 | Allowed |
| Meaning inferred from a class token such as `p-8` or `teal-600` | Forbidden |
| Tailwind, tailwind-merge, cva, clsx/classnames, lucide, shadcn, or any other library-specific parser, palette, resolver, rewrite, or special case | Forbidden as a style-extraction input; removal is tracked in [#530](https://github.com/de-novo/dui/issues/530) |
| Source CSS treated as the compiled sheet | Forbidden |
| A missing or unproven value filled by a new parser or a browser fallback | Forbidden |

When compiled CSS or execution does not prove a style or value, it stays unresolved or a placeholder. Agents must not develop an unnecessary parser to fill it.

For compiled CSS, the cascade evaluates [`:lang()`](https://www.w3.org/TR/selectors-4/#the-lang-pseudo) from the nearest explicit HTML `lang` on a proven ancestor chain, including the element itself. The requested UI locale and route do not establish the content language. Unescaped ASCII ranges, lists and quoted wildcards use case-insensitive subtag matching with [extension boundaries](https://www.rfc-editor.org/rfc/rfc4647#section-3.3.2). An explicit empty value stops inheritance. Missing language evidence, open attributes, XML or SVG ambiguity and unsupported tokens remain uncertain. Registry alias conversion is outside this subset.

Legacy property spellings take part in the cascade as the standard property. The table in `crates/dui-css/src/legacy.rs` holds only names that Chromium 161 parses or computes as that property. The value is rewritten where the older grammar means something else: `-webkit-border-radius: 1px 2px` sets the horizontal and vertical radius, so it becomes `1px / 2px`. A legacy value that has no standard equivalent, or that depends on `var()`, stays unresolved. Source text keeps the author's spelling.

## Development flow

1. Build or compile the app with its own toolchain.
2. Use the emitted stylesheet and built client JS as evidence.
3. Execute the built JS only in dui's bounded browserless runtime when a selected state needs runtime-computed values.
4. Match proven class names to compiled selectors and map standard CSS declarations into the source-model schema.
5. Leave anything unproven unresolved; do not add a library-specific branch.
