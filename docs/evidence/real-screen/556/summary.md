# Issue 556 built-CSS combinator cascade evidence

Product-path measurement only: `dui map . --entry <entry>` in the real-screen harness, then `model_metrics.py` and `model_diff.py` over the reachable component closure. The compared baselines are origin/main `aa01a895318ec453ba0496b79d0c7ceffd3e768d` and the reviewed old PR head `490a6d49f2fdf89e28edb837f73195dee60821f9`. The corrected binary was built from the working tree that became the pushed fix commit.

## Cascade and unresolved counts

| Screen | Main cascade-unknown | Old-head cascade-unknown | Corrected cascade-unknown | Main unresolved / total | Old head unresolved / total | Corrected unresolved / total |
|---|---:|---:|---:|---:|---:|---:|
| Obora `LoginPage` | 220 | 144 | 172 | 500 / 2085 | 426 / 2023 | 454 / 2049 |
| demo `Viewer` | 4045 | 2958 | 3928 | 6088 / 11574 | 5282 / 11183 | 6041 / 11637 |

Both closures stay at 22 reachable components for Obora and 29 for the demo in all three measurements. Literal-text and node-kind counts are unchanged in `counts.json`.

The corrected gain is intentionally smaller than the old PR head. The old head treated a component/function/program boundary as a complete document chain, so it falsely disproved selectors that could still enter through the mount context. The corrected head keeps those outcomes unknown. Compared with the old head, that makes 2 Obora declarations and 260 demo declarations newly unresolved; those are removals of unsound resolutions, not accepted regressions.

## model_diff category counts

| Screen | Compared heads | newlyResolved | newlyUnresolved | changed | onlyBefore | onlyAfter |
|---|---|---:|---:|---:|---:|---:|
| Obora `LoginPage` | main -> corrected | 10 | 0 | 0 | 36 | 0 |
| Obora `LoginPage` | old PR head -> corrected | 0 | 2 | 0 | 0 | 26 |
| demo `Viewer` | main -> corrected | 46 | 0 | 12 | 14 | 77 |
| demo `Viewer` | old PR head -> corrected | 0 | 260 | 0 | 69 | 523 |

`declaration-diff.md` contains the exact harness output and every changed row. `samples.md` samples newly resolved declarations.

## Changed resolved values

There are 12 changed rows in the demo main-to-corrected diff and none in Obora. All are dark-scheme corrections on the two `select` nodes statically inside `<aside className="inspector glass-panel">` in `src/features/inspector/ScreenInspector.tsx`: `background` changes from `var(--card)` (`#202020`) to `var(--glass-surface)` (`#ffffff14`), and the five border-color longhands change from `var(--border)` (`#444444`) to `var(--glass-line)` (`#ffffff26`). The `.inspector select` ancestor match is fully inside the component and outranks the element rule `select`.

## What remains unknown

Remaining cascade-unknown declarations are dominated by context that cannot be proven inside one component: the unknown parent chain above a component root, including the mount element and root theme classes or attributes; dynamic classes and spreads; sibling combinators (`+`, `~`); `:has()` and unsupported pseudo/attribute selector grammar; and uncertain media or at-rule context. Sibling and `:has()` shares are not separately counted here because the model stores the unresolved declaration text rather than a selector-level reason.

When JSX itself proves document structure, the chain can complete at `html`. A `body` element also supplies the structural `html` parent, but that implicit parent has unknown classes and attributes, so root-context selectors such as `.dark …` remain unknown unless the source proves them. Completing a screen-root component through the actual mount element requires per-instance caller context and is not available inside `built.rs`; that belongs to the expand pass as a follow-up.

## Local checks on the measured source

- `cargo fmt --all --check`: pass (exit 0)
- `cargo test -p dui-lang-typescript`: pass (exit 0)
- `npm run check:tsx-model`: pass (exit 0)
- `npm run check:style`: pass (exit 0)
- `cargo clippy` was not used as a gate: unmodified main already fails it under the local rustc 1.93 toolchain. The change adds no `unwrap_used` or `wildcard_enum_match_arm` violations.
