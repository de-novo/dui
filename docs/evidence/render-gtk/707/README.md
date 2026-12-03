# PR 707 GTK fragment-painting evidence

This directory records the evidence for `feat/696-text-line-fragments` at
`f73cf93d`. The implementation emits additive `textLines` fragments from
`dui-layout`; GTK shared-layout mode paints those fragments directly instead
of wrapping and aligning the same text again.

## Capture method

- Linux/GTK captures ran in an Xvfb session on Boat VM `bx_6zvfm2qc` using
  the branch checkout at `f73cf93d`.
- `gtk-after` uses the emitted fragment tree in `tree.json`.
- `gtk-before` is generated from the exact same `tree.json` after recursively
  removing `textLines`, so it exercises the retained pre-fragment GTK fallback
  against unchanged box geometry. This makes the visual comparison a text
  painting comparison rather than a layout regression test.
- Chrome oracle captures are copied from the coordinator-owned read-only
  fixtures referenced by the issue.
- Each side-by-side image is ordered **Chrome / GTK before / GTK after**.
- `fragment-summary.json` contains the relevant emitted fragments for the
  Obora labels called out in the issue.

## Obora login geometry gate

Element geometry is unchanged by fragment painting and remains within the
required tolerance at both widths:

| capture | boxes | within 2px | within 4px | worst residual |
|---|---:|---:|---:|---:|
| 390×844 before | 25/25 | 100.0% | 100.0% | 1.09px |
| 390×844 after | 25/25 | 100.0% | 100.0% | 1.09px |
| 1440×920 before | 25/25 | 100.0% | 100.0% | 1.09px |
| 1440×920 after | 25/25 | 100.0% | 100.0% | 1.09px |

The worst residual is `LoginPage/26` (`span`), primarily a 1.09375px width
difference. Detailed comparator output is in `compare-before.log`,
`compare-after.log`, and the corresponding `*-vs-chrome.json` files.

## Obora login text evidence

| capture | image | visual result |
|---|---|---|
| 390×844 | [side-by-side.png](real/obora-login-390/side-by-side.png) | Before: the fallback path left-aligns/re-wraps footer content and loses the Chrome alignment. After: `Google로 계속하기`, `인증 코드 보내기`, and the footer links are single lines matching Chrome's line count and centered alignment. |
| 1440×920 | [side-by-side.png](real/obora-login-1440/side-by-side.png) | Same result at desktop width; all three called-out strings remain one line and align like Chrome. |

Representative emitted fragments from `fragment-summary.json`:

| viewport | text | box width | fragment x | fragment width | line | note |
|---:|---|---:|---:|---:|---:|---|
| 390 | `Google로 계속하기` | 113.147 | 0.000 | 113.147 | 0 | one line in its text leaf |
| 390 | `인증 코드 보내기` | 260.000 | 83.663 | 92.675 | 0 | horizontally centered in the button |
| 390 | `개인정보처리방침` | 260.000 | 115.583 | 78.719 | 0 | one centered footer-link line |
| 1440 | `Google로 계속하기` | 113.147 | 0.000 | 113.147 | 0 | one line in its text leaf |
| 1440 | `인증 코드 보내기` | 260.000 | 83.663 | 92.675 | 0 | horizontally centered in the button |
| 1440 | `개인정보처리방침` | 260.000 | 115.583 | 78.719 | 0 | one centered footer-link line |

The button fragment also carries the flex vertical shift: y/base are 12/28.891
at 390×844 (44px button) and 4.625/21.516 at 1440×920 (29.25px button).

## dui site index evidence (not a gate)

[site side-by-side](real/site-index-1440/side-by-side.png) compares Chrome,
the same-layout legacy fallback, and fragment painting at 1440×920. Because
both GTK captures use the same box tree, geometry is intentionally identical
at 187/187 compared, 30.5% within 2px, and 34.2% within 4px. The remaining
geometry differences are existing inline/table formatting limitations; they
are not introduced by fragment painting. Visual text no longer depends on a
second GTK wrap/alignment pass where fragments are available.

## Synthetic schema/catch-up fixtures

`xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py` passed
15/15 cases. Full output: [synthetic/check-expanded.log](synthetic/check-expanded.log).

## Linux/GTK machine checks

All commands exited 0 on Boat VM `bx_6zvfm2qc` after merging current
`origin/main` (`247d784a`) into the branch. The implementation head used for
the checks was `8fda719c`; the final head `f73cf93d` is a docs-only commit on
top of that merge. Raw logs and exit codes are in [checks/](checks/).

| check | result |
|---|---|
| `cargo test --workspace --locked` | pass |
| `cargo clippy --workspace --all-targets` | pass (existing workspace warnings only) |
| `cargo fmt --check` | pass |
| `node scripts/check-crate-deps.mts` | pass |
| `npm run lint` | pass, 0 warnings / 0 errors |
| `npm run format:check` | pass |
| `xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py` | pass, 15/15 |

## Mac Core Text spike regression check

Inputs came from the read-only coordinator-owned `~/.t3/scratch/meas-pr697/exp/`.
The command was `cargo run --release --example layout_spike -p dui-layout --
--measurer coretext ...` with a worktree-local target directory. No
within-4px share dropped; several static-site desktop shares improved because
inline measurement/line breaking is now closer to the Core Text measurement
path. Detailed machine-readable output is in [spike/summary.json](spike/summary.json).

| pair | before within 2px | after within 2px | before within 4px | after within 4px |
|---|---:|---:|---:|---:|
| index-390 | 34.2% | 34.2% | 34.2% | 34.2% |
| index-1440 | 55.1% | 94.7% | 89.3% | 95.2% |
| examples-390 | 25.8% | 25.8% | 62.9% | 64.5% |
| examples-1440 | 61.3% | 62.9% | 64.5% | 85.5% |
| architecture-390 | 19.5% | 19.5% | 19.5% | 19.5% |
| architecture-1440 | 71.2% | 71.2% | 72.0% | 72.0% |
| cli-390 | 23.6% | 23.6% | 23.6% | 23.6% |
| cli-1440 | 23.6% | 23.6% | 24.5% | 24.5% |
| obora-390 | 100.0% | 100.0% | 100.0% | 100.0% |
| obora-1440 | 100.0% | 100.0% | 100.0% | 100.0% |
