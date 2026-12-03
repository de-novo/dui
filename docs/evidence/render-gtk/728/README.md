# GTK select consistency evidence for PR 728

Issues: #715 and #721. Renderer: GTK painting the shared `dui-layout` tree produced with the Pango JSON-lines measurer. The GTK change in this PR is limited to consistent displayed-option selection for a closed `select`; the renderer already hid `option` nodes.

## Obora login gate

| viewport | compared | x within 2px | y within 2px | width within 2px | height within 2px | all axes within 2px |
|---|---:|---:|---:|---:|---:|---:|
| 390×844 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |
| 1440×920 | 25/25 | 100.0% | 100.0% | 100.0% | 100.0% | 100.0% |

Reports: [390 geometry](obora-login-390-geometry.json), [1440 geometry](obora-login-1440-geometry.json). Trees: [390 tree](obora-login-390-tree.json), [1440 tree](obora-login-1440-tree.json).

### 390×844

[Chrome / GTK side-by-side](obora-login-390-side-by-side.png)

### 1440×920

[Chrome / GTK side-by-side](obora-login-1440-side-by-side.png)

The shared capture paints the expanded model's input value (`mock email`); the static Chrome oracle's controlled input is empty. That runtime-state difference is visible in the image and is not a geometry mismatch.

## dui site index evidence (not a geometry gate)

[Chrome / GTK side-by-side](site-index-1440-side-by-side.png)

At 1440×920 the header language picker is one closed `EN` control rather than stacked option boxes. The orange dotted outlines are the GTK renderer's existing unresolved-style diagnostics, not new borders. The static-site capture remains evidence only; complete static-site inline formatting is still a documented open gap. The machine comparison is in [site-index-1440-geometry.json](site-index-1440-geometry.json).

## Synthetic fixture

Fixture: [select-radii-model.json](synthetic/select-radii-model.json). Comparison: [comparison.json](synthetic/comparison.json). Render-web reference image: [render-web.png](synthetic/render-web.png).

| fixture node | render-web size | dui-layout size | result |
|---|---:|---:|---|
| four different corner radii | 122×72 | 122×72 | pass |
| closed native select | 200×19 | 199.852×19 | pass, 0.148px width delta |
| author-styled select | 170×36 | 170×36 | pass |

All three rows are within the required 2px threshold. The dui-layout output contains no `option` boxes.

## Linux/GTK machine checks

Commands ran on Boat VM `bx_787er72e` at head `f61b590f`; the VM was disposable and was stopped after the checks. The VM font environment included Pretendard for parity with the real-screen oracle.

| check | result | log |
|---|---|---|
| `xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py` | pass, 17/17, exit 0 | [check-expanded.log](checks/check-expanded.log) |
| `cargo test --workspace --locked` | pass, exit 0 | [cargo-test-workspace.log](checks/cargo-test-workspace.log) |
| `npm run lint` | pass | — |
| `npm run format:check` | pass | — |
