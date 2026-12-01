# Issue 556 built-CSS combinator cascade evidence

Baselines are origin/main `aa01a895318ec453ba0496b79d0c7ceffd3e768d`; branch measurements are the merge commit containing that main.

## Unresolved counts

| Path / target | Width | Main cascade-unknown | Branch cascade-unknown | Main unresolved / total | Branch unresolved / total |
|---|---:|---:|---:|---:|---:|
| `dui model` Obora `LoginPage` | 390 | 28 | 8 | 108 / 545 | 89 / 527 |
| `dui model` Obora `LoginPage` | 1440 | 28 | 8 | 108 / 545 | 89 / 527 |
| `dui model` demo `Viewer` | 390 | 4015 | 2928 | 5779 / 11300 | 4973 / 10909 |
| `dui model` demo `Viewer` | 1440 | 3632 | 2619 | 5346 / 10760 | 4611 / 10470 |
| product `dui map` Obora `LoginPage` | source model | 220 | 144 | 495 / 2085 | 421 / 2023 |

The product path reaches 22 components in both runs. The direct `dui model src/routes/login.tsx` path reaches only 5 components, so both paths are reported.

`counts.json` has the complete reason breakdown. `declaration-diff.md` enumerates every declaration-level difference found by the comparison script. `samples.md` lists fifteen newly resolved declarations with their winning selectors.

## Changed resolved values

There are no newly unresolved resolved values. Twelve already-resolved dark-scheme declarations change in the demo, all on the two `select` nodes in `src/features/inspector/ScreenInspector.tsx#ScreenInspector`: `background` changes from `var(--card)` (`#202020`) to `var(--glass-surface)` (`#ffffff14`), and the five border-color longhands change from `var(--border)` (`#444444`) to `var(--glass-line)` (`#ffffff26`). This is a correction: those selects are statically inside `<aside className="inspector glass-panel">`, so `.inspector select` now proves the descendant relationship and correctly beats the lower-specificity element rule `select`.

Most other removed rows are not lost values: they are cascade-only unresolved placeholders for selectors now proven not to match. Added rows are conditional/theme alternatives exposed after a winner is proven. Full rows are in `declaration-diff.md`.

## Dark-theme finding

The base viewer chooses the color scheme in `apps/canvas/src/features/model/ApproximateModelFrame.tsx:28-30`: `useViewerColorScheme` reads `document.documentElement.dataset.theme` and treats anything other than `dark` as light. That attribute is installed by `apps/canvas/index.html:17-20` from the viewer preference, defaulting to the host system preference; `apps/canvas/src/styles/tokens.css:2-50` and `apps/canvas/src/preview.css:3` define the viewer-only theme behavior. Thus the target model follows the viewer chrome theme rather than the target app's own default. For Obora, `:root,.dark` is the default dark token scope and `.light` is the opt-in override. A fix would decouple model rendering from viewer chrome: infer/select the target stylesheet's unconditional or root-default scheme as the base render (or explicitly render both color-scheme-conditioned variants), using the viewer theme only as an audit override.

## Local checks on the measured head

- `cargo fmt --all --check`: pass (exit 0)
- `cargo test -p dui-lang-typescript`: pass (exit 0)
- `npm run check:style`: pass (exit 0)
- `npm run check:tsx-model`: fail (exit 1). The failure is the stale expectation at `scripts/check-tsx-model.mts:820`: it expects `fontSize` to remain `unresolved` because `.external div` used to be unprovable; the branch now correctly proves that ancestor cascade and returns a length. The script is outside the approved `built.rs`-only scope and was not edited.
- `cargo clippy --workspace --all-targets -- -D warnings`: fail (exit 101) with 51 error lines. The same command already fails on unmodified origin/main `aa01a895` (exit 101) because of pre-existing workspace lint debt outside `built.rs`; no lint configuration was loosened.
