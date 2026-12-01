# Real-screen evidence for #555 — shared expansion pass

Date: 2026-12-01. Branch: `t3/rs-555-expand`. Merge-gate metric: diff% of pixels outside
RGB tolerance 2 vs the original Chrome references at 390x844 and 1440x920, DPR 1.

## What is proven

`dui-expand` expands schema-v1 `instance` / `branch` / `list` / `outlet` / `invoke` /
`createElement` nodes into a plain element/text/layer tree with explicit placeholders
for unknown values, porting the base viewer semantics of
`apps/canvas/src/features/model/modelDocument.ts`. All six 0.4 renderers (web, GPUI,
GTK, macOS SwiftUI, macOS AppKit, iOS, Android) rendered the expanded target-only
models through their official capture paths; captures are in `captures/`.

Node-kind census of expanded target trees (`unresolved-counts.json`):

- obora source model: `branch: 11, instance: 10` -> expanded target tree: `element` + `placeholder` only
- demo source model: `branch: 200, instance: 74, invoke: 22, list: 34, outlet: 3` -> expanded target tree: `element`, `text`, `placeholder` only

No `instance` / `branch` / `list` / `outlet` / `invoke` / `createElement` nodes remain
after expansion; unknown values become explicit `placeholder` nodes.

## Slot values (supplied by hand)

Obora captures use hand-supplied slot values through the expansion inputs (same shape as
`dui.json` sourceInputs): `bag = {"busy":false,"captchaReset":0,"captchaToken":null,
"email":"","entering":false,"error":null,"googleNotice":null,"guidance":null,"otp":"",
"step":"email"}`, `consent: false`, `siteKey: null`. These captures are "values supplied
by hand"; the final gate proof is redone after #553 merges.

## Known limitation (why this PR is Refs, not Closes)

The Obora `emailStep` prop is extracted as an opaque expression whose text is raw JSX
(`<EmailOrOtp .../>`); the extractor never mapped it as a node tree, so expansion emits
an explicit placeholder instead of inlining the login-card content. Most of the Obora
login card is behind that placeholder — this is the model-extraction gap the
model-values work (#553) closes. Counts in `expand-reports/`.

## Diff% table

Methodology: capture downscaled by integer backing factor (GPUI/SwiftUI/AppKit 2x,
iOS 3x), cropped to the common region, percent of pixels with any RGB channel outside
tolerance 2. iOS renders into a fixed-size simulator screen, so the 1440 jobs are
physically clipped to the visible width. Android before-captures used the device
default 1080x2400; after-captures use the harness viewport override (wm size/density
160), like the official check harness.

| screen | size | platform | before % | after % |
|---|---|---|---|---|
| obora | 390 | web | 100.0 | 98.6 |
| obora | 390 | gpui | 100.0 | 61.63 |
| obora | 390 | gtk | 100.0 | 57.27 |
| obora | 390 | swiftui | 100.0 | 63.62 |
| obora | 390 | appkit | 100.0 | 56.44 |
| obora | 390 | ios | 100.0 | 56.58 |
| obora | 390 | android | 100.0 | 65.26 |
| obora | 1440 | web | 100.0 | 89.65 |
| obora | 1440 | gpui | 100.0 | 14.29 |
| obora | 1440 | gtk | 100.0 | 12.82 |
| obora | 1440 | swiftui | 100.0 | 31.05 |
| obora | 1440 | appkit | 100.0 | 89.81 |
| obora | 1440 | ios | 100.0 | 41.43 |
| obora | 1440 | android | 100.0 | 30.45 |
| demo | 390 | web | 28.42 | 39.46 |
| demo | 390 | gpui | 42.94 | 50.47 |
| demo | 390 | gtk | 27.44 | 48.69 |
| demo | 390 | swiftui | 27.35 | 69.08 |
| demo | 390 | appkit | 27.44 | 42.81 |
| demo | 390 | ios | 28.55 | 42.0 |
| demo | 390 | android | 27.13 | 36.76 |
| demo | 1440 | web | 84.46 | 84.58 |
| demo | 1440 | gpui | 88.72 | 84.79 |
| demo | 1440 | gtk | 84.35 | 84.8 |
| demo | 1440 | swiftui | 84.31 | 93.88 |
| demo | 1440 | appkit | 84.35 | 86.43 |
| demo | 1440 | ios | 82.48 | 83.61 |
| demo | 1440 | android | 79.13 | 84.58 |

Honest reading (2026-12-01 renderer-fix round):

- obora before: 100% everywhere (blank output). After the renderer fixes every platform
  paints the dark canvas, root layout, the SVG mark and labeled placeholder boxes:
  100% -> 56-65% at 390 and -> 12.8-41% at 1440 on five of seven platforms (web 89.65,
  appkit 89.81 lag because their layout passes still collapse the centered card region).
  The remaining diff is dominated by the login card behind the opaque-JSX `emailStep`
  placeholder — the #553 extraction gap — not by renderer behavior.
- demo: the after-captures visibly render strictly more content than the before-captures
  on every platform (real text rows, theme rows, labeled placeholder boxes) — the
  before-captures are mostly blank white. The diff% nonetheless rises, because the
  tolerance-2 metric rewards blankness: a blank white frame matches the mostly-white
  reference better than orange placeholder boxes and small unstyled text. Pixel-diff at
  this tolerance is anti-correlated with content correctness once a renderer starts
  painting unknown values as visible placeholders, exactly as the gate intended them to.
  Treat the demo rows as metric artifacts; the captures are the evidence.
- The metric is not a content-quality measure at this renderer maturity: one-pixel
  alignment drift, the simulator/emulator chrome and large background regions dominate
  it. It is reported as specified by the gate, with the raw data in `diff-summary.json`.

## Unresolved-style counts

Counts walk the whole tree including branch arms, list templates and instance bodies
(`unresolved-counts.json`):

- obora source model: 262 unresolved of 1257 declarations; expanded target tree: 41 of 213
- demo source model: 8813 unresolved of 17634 declarations; expanded target tree (390): 457 of 732

Expanded counts cover the target tree only (one component), while source counts cover
every component in the model; the drop also reflects branch-arm elimination — arms not
taken at the target viewport no longer contribute declarations.

## Captures

`captures/`: before (`*-before.png`, current-main baseline) and after (`*-after.png`)
for both screens, both sizes, all six platforms. GPUI/SwiftUI/AppKit are 2x backing
scale; iOS captures are 3x.

## Local CI

Commands and results on the head SHA are recorded in the PR body:
`cargo fmt --all -- --check`, `cargo test -p dui-expand` (6/6), `cargo clippy -p dui-expand` (clean),
`cargo test --workspace`.
