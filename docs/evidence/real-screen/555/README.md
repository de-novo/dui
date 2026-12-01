# Evidence for #555 — shared expansion pass

Date: 2026-12-03. Scope: the shared `dui-expand` crate, the `dui expand` CLI, and the
web renderer's explicit unresolved-value placeholders. Pixel captures and pixel-diff
tables are not used as a correctness gate because the maintainer stopped requiring pixel
comparison. Native renderer wiring is deferred to follow-up PRs.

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

| model | width | instances | branches | lists | outlets | placeholders | refinements removed/painted |
|---|---:|---:|---:|---:|---:|---:|---:|
| Obora LoginPage | 390 | 12 | 6 | 0 | 2 | 4 | 36 / 0 |
| Obora LoginPage | 1440 | 12 | 6 | 0 | 2 | 4 | 36 / 0 |
| demo Viewer | 390 | 7 | 5 | 1 | 1 | 12 | 168 / 0 |
| demo Viewer | 1440 | 7 | 5 | 1 | 1 | 12 | 168 / 0 |

The expanded style totals are unchanged at both widths: Obora has 224 unresolved
declarations in the expanded tree and 31 unresolved style entries; demo has 470
unresolved declarations and 15 unresolved style entries. The exact reason histograms are
in the JSON reports.

## Placeholder provenance

Obora has the same four placeholders at both widths. Their exact report keys are:

- `captcha - unproven: external value captcha reads bag.siteKey ? ( <TurnstileWidget siteKey={bag.siteKey} locale={bag.locale} resetSig…, which is not proven` — 1
- `element - unproven: external value element reads useRender({ defaultTagName: "button", render, ref, state: { disabled, pending }, pr…, which is not proven` — 2
- `error - unproven: opaque expression error has no proven input in the selected state` — 1

The two `element` placeholders are the two brand/footer Button `useRender` results. The
source expression is external hook output, not present in `source-inputs.json`, so the
expander must not invent the element. The `captcha` expression depends on the external
`siteKey`/Turnstile conditional. The `error` local identifier is opaque in the extracted
model and has no input keyed by the exact expression.

The demo has the same twelve placeholders at both widths. Two are missing components
(`Unresolved component`). The other ten report keys name their source expressions and
unproven dependency:

- `[run.branch, run.version.split("-").at(-1… - unproven: opaque expression [run.branch, run.version.split("-").at(-1)].filter(Boolean).join(" · ") has no proven input in the selected state` — 1
- `isDiffView&&diffBefore&&diffAfter - unproven: its left operand is unproven (its left operand is unproven (external value isDiffView reads params.get("view") === "diff", which is not proven))` — 1
- `run - unproven: external value run reads runs.find((r) => r.key === key), which is not proven` — 1
- `run["project"]??t.selectWorkspace - unproven: its right operand is unproven (external value t reads useI18n(), which is not proven)` — 1
- `staticDemo - unproven: external value staticDemo reads isStaticArchiveMode(), which is not proven` — 1
- `t.collapseRail - unproven: external value t reads useI18n(), which is not proven` — 1
- `t.selectWorkspace - unproven: external value t reads useI18n(), which is not proven` — 1
- `t.themeDark - unproven: external value t reads useI18n(), which is not proven` — 1
- `t.themeLight - unproven: external value t reads useI18n(), which is not proven` — 1
- `t.themeSystem - unproven: external value t reads useI18n(), which is not proven` — 1

These values depend on runtime hooks, archive lookup results, URL parameters, or opaque
locals absent from the archived inputs. No value was invented.

## Refinement policy proof

`dui-expand` strips every typed `refinement` from unresolved style values before writing
the expanded schema-v1 model. A recursive key census of each serialized expanded model
found zero `refinement` keys. Renderers therefore have no refinement value available to
paint. The web renderer additionally ignores a refinement even if a hand-written or
older model still contains one.

## Web-renderer behavior proof

Unresolved style labels are now geometry-invariant: each affected element receives a
dashed outline, while the visible badge is a small absolutely positioned count in a
separate overlay layer. The complete property list is in the element's
`data-dui-unresolved` attribute and the badge `title`; no text is inserted into text
nodes or form controls. `render-model` also supports `--no-unresolved-labels`.

The deterministic `npm test` regression renders the same expanded model with labels on
and off and asserts that every non-label element bounding box is identical. The test
fixture includes a `select`, an `input`, a horizontally overflowing element, unresolved
values with typed refinements, and an unresolved document background. It asserts that
select/input contents are unchanged, refinements are not painted, the forced dark color
scheme is honored, the resolved root background reaches the viewport edge after
horizontal scrolling, and an unresolved root background remains unpainted.

## Unit evidence

`cargo test -p dui-expand` covers instance/branch/list/outlet expansion, recursion and ID
uniqueness, conditional-spread intersection, unresolved refinement stripping, and
placeholder reasons carrying an unproven external source expression across component
props. `adapters/render-web` `npm test` covers the geometry-invariant labels and canvas
background behavior above.
