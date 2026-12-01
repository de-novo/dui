# Issue 562 built-CSS cascade evidence

Scope: `crates/dui-lang-typescript/src/style/built.rs` only, measured with the product `dui map` path. The baseline binary was built at `62727ca0` as requested by the coordinator. The after binary was built from the implementation branch before merging the later unrelated `dui-expand` main commit; no files outside `built.rs` changed in the implementation commit.

## Model metrics

| target | metric | before `62727ca0` | after |
|---|---:|---:|---:|
| Obora `login.tsx#LoginPage` | unresolved declarations | 487 / 2,252 (21.6%) | 205 / 1,949 (10.5%) |
| Obora `login.tsx#LoginPage` | cannot determine value | 301 | 19 |
| Obora `login.tsx#LoginPage` | cannot prove cascade | 178 | 178 |
| Obora `login.tsx#LoginPage` | background unresolved/resolved | 10 / 16 | 2 / 16 |
| Demo `preview.tsx#Viewer` | unresolved declarations | 8,491 / 16,922 (50.2%) | 7,793 / 16,295 (47.8%) |
| Demo `preview.tsx#Viewer` | cannot determine value | 2,795 | 2,197 |
| Demo `preview.tsx#Viewer` | cannot prove cascade | 5,322 | 5,250 |
| Demo `preview.tsx#Viewer` | background unresolved/resolved | 175 / 93 | 140 / 131 |

## Declaration diff

| target | newly resolved | newly unresolved | changed | only before | only after |
|---|---:|---:|---:|---:|---:|
| Obora `login.tsx#LoginPage` | 282 | 0 | 0 | 304 | 1 |
| Demo `preview.tsx#Viewer` | 647 | 0 | 0 | 891 | 259 |

Required gates are met: `newlyUnresolved = 0` and `changed = 0`; there are no changed rows to justify.

### Key-category explanation

- Obora `onlyBefore`: 291 dark-scheme rows and 13 light-scheme rows. The dark rows are mostly redundant conditional duplicates: the unconditional `:root` half of `:root,.dark` is now resolved as the base value, so an identical dark refinement is not emitted again. The remaining light rows are represented through the corrected light-scheme environment; one light box-shadow row is new because the nested Tailwind shadow chain now resolves there.
- Demo `onlyBefore`: 591 dark-scheme rows are redundant once unconditional `:root` light/default declarations form the base environment. 186 unconditioned rows and 89 `maxWidth=768px` rows were replaced or re-emitted under the corrected media/cascade keys rather than changing a row in place.
- Demo `onlyAfter`: principally 186 `maxWidth=768px` rows and 40 unconditioned rows from universal/preflight declarations that now participate with their real cascade rank, plus a small number of light/dark conditional rows. These are additions or rekeyed conditional declarations, not regressions: no shared key moved from resolved to unresolved.
- The large remaining cascade group is dominated by dynamic class strings, component-boundary ancestors, and conditional classes. Those inputs are deliberately unproven under the issue rules and were not guessed.

Machine-readable details are in `metrics-and-diff.json`; 20 spot-check samples with node, property, value, winning declaration/selector, and custom-property chain are in `newly-resolved-samples.json`.

## Focused test coverage

The implementation adds tests for:

- `@property` registrations, including `inherits:false` and `initial-value`;
- inherited `:root` custom properties and nested/embedded `var()` substitution;
- outer fallbacks after an invalid nested `var()` chain;
- no fallback when the winning custom-property cascade is uncertain;
- Tailwind 4 `@supports` universal resets when the reset is indistinguishable from the registration initial;
- universal preflight specificity zero and `@layer` order;
- reversed layer order for `!important`;
- `:root,.dark` versus `.light` base and color-scheme refinements;
- legacy pseudo-element preflight selectors (`:before`, `:after`) not applying to real elements.
