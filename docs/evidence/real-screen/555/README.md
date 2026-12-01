# Evidence for #555 — shared expansion pass

Date: 2026-12-02. Scope: the shared `dui-expand` crate, the `dui expand` CLI, and the
web renderer's explicit unresolved-value placeholders. Pixel captures and pixel-diff
tables were removed after the maintainer stopped requiring pixel comparison; native
renderer wiring is deferred to follow-up PRs.

## Model/expand gate

Extraction used a pristine `origin/main` build at `aa01a895318ec453ba0496b79d0c7ceffd3e768d`.
The product-path commands were run in scratch copies:

- Obora: `dui map . --entry src/router.tsx` from a scratch copy of
  `~/dui-reanalysis-1201/obora/apps/obora-web`, preserving the surrounding pnpm workspace.
- demo: `dui map . --entry src/preview.tsx` from a scratch copy of `~/dui-reanalysis-1201/demo`.

The expansion pass used this branch's `dui expand` with the archived `source-inputs.json`,
widths 390 and 1440, and heights 844/920. Exact machine output is in
`expand-reports/` and `unresolved-counts.json`.

Obora extraction benchmark: the LoginPage reachability closure contains 22 components,
65 elements, 44 texts, 26 instances, and 23 branches. Paraglide message calls resolve to
real Korean text in the expanded tree.

| model | width | instances | branches | lists | outlets | placeholders by reason | unresolved declarations by reason | refinements painted |
|---|---:|---:|---:|---:|---:|---|---|---:|
| Obora LoginPage | 390 | 12 | 6 | 0 | 2 | captcha 1; element 2; error 1 | built CSS value 114; effective document style 28; winning cascade 109; viewport/clamp 1 | 0 |
| Obora LoginPage | 1440 | 12 | 6 | 0 | 2 | captcha 1; element 2; error 1 | built CSS value 114; effective document style 28; winning cascade 109; viewport/clamp 1 | 0 |
| demo Viewer | 390 | 7 | 5 | 1 | 1 | Unresolved component 2; nine opaque expressions 9; staticDemo 1 | document CSS value 5; built CSS value 82; effective document style 3; winning cascade 384; unsupported CSS value 2; viewport/clamp 4 | 0 |
| demo Viewer | 1440 | 7 | 5 | 1 | 1 | Unresolved component 2; nine opaque expressions 9; staticDemo 1 | document CSS value 5; built CSS value 82; effective document style 3; winning cascade 384; unsupported CSS value 2; viewport/clamp 4 | 0 |

The demo placeholder table abbreviates repeated one-off opaque expressions; the exact keys
are in the JSON reports. Unresolved `unresolvedStyle` entries are reported separately:
Obora 31 (`Unsupported style syntax`); demo 15 (`Unsupported style syntax`).

## Refinement policy proof

`dui-expand` strips every typed `refinement` from unresolved style values before writing
the expanded schema-v1 model. The report counts removed envelopes: 36 for Obora and 168
for demo at both widths. A recursive key census of each serialized expanded model found
zero `refinement` keys. Renderers therefore have no refinement value available to paint.

The web renderer additionally treats every `unresolved` value as unresolved even if a
hand-written or older model still contains a refinement. It draws a small per-node label
instead of the refined value; void/replaced elements use a sibling label because they
cannot contain children. Full-screen debug overlays remain behind the existing debug
query flags.

## Unit evidence

`cargo test -p dui-expand` covers instance/branch/list/outlet expansion, recursion and ID
uniqueness, conditional-spread intersection, and unresolved values with and without a
refinement. `adapters/render-web` `npm test` covers the per-node labels, including the
no-refinement-painted case.
