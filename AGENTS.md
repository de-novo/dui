# AGENTS.md

Entry point for AI coding agents (and humans) working on `de-novo/dui`. Read this first, then follow the links.
Start with [the runtime contract and acceptance plan](docs/en/roadmap.md). It distinguishes current behavior from migration targets. Check the code and tests before claiming support. Old issue bodies, closed plans and release notes describe their own revisions.

## Mission

dui maps screens and states from the developer’s build or running local server. A source pass identifies routes, possible states and locations and can show a labelled preview. Successful bounded execution supplies the concrete web tree. Convert observed facts to the versioned model. Use shared layout and GPUI to draw it. Keep missing evidence explicit.

Prioritize [visual reproduction across all platforms](docs/en/roadmap.md#visual-priority). Implement one platform at a time in order. Web v0.0.1 → Flutter v0.0.2 → React Native v0.0.3 → iOS v0.0.4 → Android v0.0.5. Verify real screens and visible changes on each before advancing. Stabilize all five in v0.1.0 and extend to desktop apps in v0.2.0. Implement only the nonvisual prerequisites a concrete case needs for execution, accessibility, display or the next action. Defer broader nonvisual API support to independently testable Rust modules in the long term.

Follow the [Web implementation order](docs/en/roadmap.md#web-implementation-order). First reproduce a real build’s screen, available actions and latest saved revision. Resolve execution blockers, then style and layout, then states and interactions. Bring any prerequisite forward if it changes execution, the screen, accessibility or the next action. Track the first replay in [#2043](https://github.com/de-novo/dui/issues/2043). Keep candidate states, observed transitions and unvisited branches distinct.

Separate [reusable Rust engine modules](docs/en/architecture.md#engine-boundaries) as each case needs them. Keep live JS, DOM and event state in the runtime, versioned facts and provenance in the model, and exploration and reports outside the runtime. Keep the existing ports and one binary. Test each boundary independently, compare incremental results with clean runs and measure both.

Specialized content and device behavior remain in the full Web inventory with their [class](docs/en/roadmap.md#ui-scope). Implement only effects that a state shows. Apply the [dependency rule](docs/en/architecture.md#web-dependencies) to independent components. An inventory row alone does not justify building a subsystem. Work order changes neither tracker priorities nor the release gate.

## Source-of-truth docs (English is canonical)

| Topic | Doc |
|---|---|
| Runtime contract and implementation order | [docs/en/roadmap.md](docs/en/roadmap.md) |
| Web viewer structure, session protocol and acceptance gates | [Web viewer architecture](docs/en/web-viewer.md) |
| Versioned source model (schema, identifiers, styles, tokens) | [docs/en/source-model.md](docs/en/source-model.md) |
| Module ownership, versioning and maturity evidence | [docs/en/modules.md](docs/en/modules.md) |
| Code structure, patterns, crate boundaries, verification | [docs/en/architecture.md](docs/en/architecture.md) |
| Supported stacks and versions | [docs/en/supported-frameworks.md](docs/en/supported-frameworks.md) |
| Discussions, issues, labels, milestones, board, PRs, approvals | [docs/en/workflow.md](docs/en/workflow.md) |
| Translation rules and glossary | [docs/i18n.md](docs/i18n.md) |
| DCO, clean-room, licenses | [CONTRIBUTING.md](CONTRIBUTING.md) |

Do not guess specs, terms, versions, or API names. Check the docs. If the docs do not answer, add `needs-decision` to the issue with the question and a recommendation.

## Working across agents

- Read the [runtime contract](docs/en/roadmap.md) and the assigned issue. Check the current base, branch, open PRs and board before starting. Identify the files and case IDs you own. Coordinate shared schema or generator changes first. Keep unrelated work intact.
- Use the [issue template](.github/ISSUE_TEMPLATE/task.md) and [PR template](.github/pull_request_template.md). Use one branch per deliverable. Record the exact revision, command, observed result, gaps and next step so another agent can resume.
- For a support change, update the fixture, runnable example, model or rule, tests, [generated matrix](docs/en/support-matrix.md) and three-language docs together. Run `npm run support:matrix -- --check`. Never hand-edit generated verdicts. Until a case can be generated, record the missing link and keep the verdict unverified.
- Measure support through the shipped path. Keep SDK declarations, runtime observations, conversions, rendering, independent comparisons and regression tests separate. A successful helper or a matching screenshot alone cannot establish full support.

## Release gate

Product publication is paused. No nightly, release candidate, stable tag, package upload or tap update until one entire platform qualifies under the [release gate](docs/en/roadmap.md#release-gate). Web is first. No platform is certified at this baseline. Milestone closure and green CI alone cannot authorize release. Local packaging and CI dry runs may continue. Keep the approval rules below.

Every platform requires [production behavior for everything that decides the UI of a state](docs/en/roadmap.md#ui-scope). dui shows the UI of each state and is not an app runner. Give an API that an app only needs to start the smallest truthful answer. Do not build behavior that no state shows, or a feature that shows but has [no evidence of use](docs/en/roadmap.md#evidence-of-use). List both as not supported, with evidence. Difficulty is never a reason. Removing existing code on this rule needs the maintainer’s decision each time. After each platform’s visual work, [demonstrate two distinct, widely used open-source projects per framework](docs/en/roadmap.md#framework-demos). Demos are for illustration only. Never derive scope, coverage, verification or release decisions from them. Track incomplete cases as work in progress. No partial Web support claim is allowed. A release claim names every feature left out for lack of use. An unavailable environment, missing test or sandbox limitation leaves a gap in the inventory.

## Repo settings

| Item | Value |
|---|---|
| Languages | Docs in en (source of truth), zh-CN, ko. Code identifiers, comments, issues, and PRs in English |
| area labels | `area:core`, `area:ports`, `area:adapters`, `area:app`, `area:rules`, `area:canvas`, `area:docs`, `area:tooling` |
| Checks | [Architecture §6.2](docs/en/architecture.md#62-automated-checks-ci-fails-on-any-violation) plus the touched crates' tests and `insta` snapshots. |
| PR evidence | Rendered images or CLI / MCP output for behavior changes |
| Milestone due dates | Only when the maintainer sets one |
| Merge | Checks pass + no conflicts + no review blockers → the lead may merge. Merge commit, not squash. A [temporary exception](docs/en/workflow.md#7-pull-requests) decided by the maintainer is in the pinned plan issue |
| Board | One Projects board, `Status`: Todo / In progress / Done. No extra fields |
| Branches | `feat/` `fix/` `refactor/` `chore/` `docs/` + short name, target `main` |
| Commits | Conventional Commits, every commit signed off (`git commit -s`, DCO) |

## Product constraints

1. **Official-compiler-dependent.** When type information is used, it comes only from each language's official compiler / toolchain already in the user's project (TypeScript: `tsc` 7.0+). Never reimplement type checking. Unofficial compilers are `unsupported`. Syntax-only extraction may proceed without types.
2. **Latest stable major only.** Older majors are `unsupported` (a project-level status, not a cell status; excluded from coverage).
3. **Deterministic combinations.** States and combinations come from rules, not from AI. AI only fills gaps, marked as inferred.
4. **Rendering limits are stated, not hidden.** A cell that cannot be drawn is `unrenderable (reason)`, separate from `unverified`.
5. **No audience declaration.** Do not add "who it's for" or similar audience lines to any doc.
6. **No other products' names or trademarks** in dui product or package names, and none in the positioning line.
7. **No memory-heavy rendering on the default path.** See [Never](#never).
8. **Renderers read only the versioned model.** They contain no model or business logic, so a renderer can be replaced. See [Architecture](docs/en/architecture.md#swappable-renderers).
9. **Execute, don't simulate (decided 2026-12-04; default swap decided 2026-12-05).** On the web, the concrete element tree for a selected state comes from executing the app's own built client JS in dui's browserless runtime. The runtime is a JS engine with a minimal DOM. It is sandboxed and deterministic: fixed clock, seeded randomness, no network, a memory cap and a timeout. The clock of a running server's page stands at the `Date` of the answer that brought its document, which the result records and a repeated run uses again; a build has 2025-01-01. Fetches and resource loads answer only from the selected state or environment. Static analysis enumerates the state space (slots, branches, item schemas, environment facts) and keeps source provenance. It does not re-implement in syntax rules what the code computes at runtime. Stacks that cannot run without a simulator or emulator keep static analysis; native stacks aim for execution through an official toolchain host that needs no simulator or emulator ([#1495](https://github.com/de-novo/dui/issues/1495)). On the default viewer path the static result appears immediately, bounded background execution replaces it only after success, failure keeps the labelled static fallback, and `--no-execute` selects static only. See [#762](https://github.com/de-novo/dui/issues/762), [#795](https://github.com/de-novo/dui/issues/795) and the [roadmap](docs/en/roadmap.md#execute-built-js).
10. **Web styles only from compiled CSS.** Style declarations come only from compiled or built CSS artifacts mapped into the source-model schema. Never parse a styling library's source or treat source CSS such as `src/styles.css`, `globals.css`, `@import "tailwindcss"`, `@theme`, or `@apply` as the built sheet. Runtime class lists and other runtime-computed values come from executing the app's built client JS under constraint 9, not from library-specific syntax rules. Missing values stay unresolved. See [Web style extraction](docs/en/style-extraction.md).
11. **The model expresses everything shown (decided 2026-12-18).** Every platform's style input (web CSS, Android, iOS, Flutter, desktop toolkits) converts into the dui model. Renderers and the viewer read only the model. The style vocabulary is the union of on-screen concepts across platforms, not their common subset. A feature with [no evidence of use](docs/en/roadmap.md#evidence-of-use) is the one exception: it is not added, and a page that uses it says so. A concept is added once by its on-screen meaning, from specification or official API data, never as a per-app or per-property special case. A winner the model cannot express yet stays in `unmodeledStyle` as a tracked gap; nothing applies its raw text. A renderer that cannot draw a concept reports it as unsupported. See [#1491](https://github.com/de-novo/dui/issues/1491) and the [support matrix](docs/en/support-matrix.md) and [#2040](https://github.com/de-novo/dui/issues/2040).
12. **One GPUI renderer and viewer.** Target one GPUI application, native on desktop (`dui desktop` in `apps/desktop`) and single-threaded WebAssembly in the browser (`adapters/render-gpui`, served by `dui.sh/demo/` and `dui open`). Verify both entry points independently before claiming feature parity. It reads only the model. GPUI paints model content at `dui-layout` geometry and text positions and does not lay it out again. Per-platform toolkit renderers are optional verification. Release binaries (`DUI_EMBED_GPUI_WASM=1`) embed the GPUI WebAssembly viewer; the legacy React viewer `apps/canvas` was removed on 2026-12-21. See [#1493](https://github.com/de-novo/dui/issues/1493), [#2039](https://github.com/de-novo/dui/issues/2039), and [#1611](https://github.com/de-novo/dui/issues/1611).

## Never

The default path for `dui map`, `dui open`, hot reload, and drawing cards **must not** launch Chromium or any other memory-heavy renderer: no headless browser, no live browser session, and no emulator or simulator. Empty or incomplete cards stay empty or show a placeholder. A heavy renderer is allowed only as an explicit opt-in for pixel verification (`--capture`, `dui run`, or a render machine). It is never a fallback that fills cards on the default path.

The browserless execution runtime in product constraint 9 is not a memory-heavy renderer. It starts no browser, emulator, network or app server, and it runs under a memory cap and a timeout, so it is allowed on the default path. The 2026-12-05 background execution swap does not weaken this rule: Chromium and emulators remain forbidden on that path.

This rule is non-negotiable. Do not add a default-path feature that starts a browser or emulator "just this once," or "until the approximate renderer is ready." The same rule is recorded in [Architecture §3](docs/en/architecture.md#never-default-path) and the [roadmap](docs/en/roadmap.md#never).

## Code rules

For viewer UI changes, choose the skill for the stage of work:

- **Design** with [Uizze anti-ui-slop](.agents/skills/anti-ui-slop/SKILL.md). Use real dui captures to decide layout, hierarchy and empty states.
- **Implement** with [shadcn/ui](.agents/skills/shadcn/SKILL.md). Reuse viewer tokens and shared controls.
- **Review** with [Vercel Web Interface Guidelines](.agents/skills/web-design-guidelines/SKILL.md). Check keyboard access, focus, navigation, responsive layout and themes.
- **Self-dogfood before shipping**: verify every viewer (`adapters/render-gpui`, `apps/desktop`) or `site/` change across both mobile (`390x844`) and desktop (`1440x920`) viewports (zero horizontal overflow, zero clipped primary controls, zero broken images, and non-blank `renderTree` captures via `npm run verify:pages-demo` for demo builds).
- **UI merge evidence**: For work that displays or changes a UI, attach real desktop (1440×920) and mobile (390×844) screenshots to both the PR body and the completion report. For a UI behavior change, also attach a short video demonstrating the behavior in both places. Before merging, verify that the required attachments open and show the current change. Hold the PR until the evidence is present.

The [viewer contract](docs/en/web-viewer.md) defines archive evidence, capture status and map behavior.

1. **Use Rust for every internal implementation that Rust can handle.** Use Rust 2024 for product code, runtime behavior, adapters, development tools, generators, verification, tests and fixtures. Use Rust compiled to WebAssembly where feasible. One product binary, `dui`. Only a host or official toolchain that cannot load Rust may require a minimal foreign-language entry point. Document that requirement in the PR and keep logic in Rust. Prefer generated bindings. Handwritten JavaScript at such a boundary must be TypeScript. Add no `.mjs` file. Existing non-Rust code is migration work, never precedent. Port everything that is needed, even if the code gets longer. Delete what is unused instead of porting it. Verify parity before retiring it. Preserve the developer's own build languages and artifacts. See the [decision](docs/en/architecture.md#rust-policy).

   [Implement Web behavior in Rust by default](docs/en/architecture.md#web-dependencies). Keep existing dependencies. Routine work needs no external survey. Consider a new dependency only for an exceptionally costly, independent component with standardized inputs and outputs. Keep Web API bindings, DOM and event lifecycles, state transitions, CSS conversion, layout and rendering models, build and hot reload integration, determinism and execution control in dui. Require dated links showing reliable upstream support and lower long-term integration, update and compatibility costs than maintaining our own code. Otherwise implement in Rust. Verify licenses, performance, isolation and resource limits.
2. **Functional core, imperative shell.** `dui-core` has no I/O, no async, no clock, no randomness; same input, same output.
3. **Three primary integration ports**: `TypeOracle`, `Host`, `Renderer` in `dui-ports`. No `if framework == …` in the core.
4. **Dependency direction** ([Architecture §6](docs/en/architecture.md#6-dependency-direction-and-enforcement)):
   - `dui-core` depends on nothing in the workspace.
   - `dui-ports` depends only on `dui-core`.
   - `dui-css` depends only on `dui-core` and has no I/O, clock, or randomness.
   - Each adapter depends only on `dui-ports` / `dui-core`, never on another adapter; language adapters may additionally use `dui-css` and `dui-built-css` as specified in Architecture §6.
   - `dui-app` depends on no concrete adapter.
   - Only the `dui` CLI crate wires concrete adapters and produces a binary.
5. Denied lints: `unwrap_used`, `wildcard_enum_match_arm`; `iter_over_hash_type` in the core. Do not loosen a lint or a check to make it pass; fix the code.
6. New stacks: a language adds `dui-lang-<x>`, a dev server `dui-host-<x>`, a renderer `dui-render-<x>`; most frameworks add only a rule pack + fixture + `stacks.toml` entry.
7. **Dependencies: permissive licenses only** (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, CC0-1.0, 0BSD), enforced by `npm run check:licenses`. See [Architecture §6.2](docs/en/architecture.md#62-automated-checks-ci-fails-on-any-violation) for the narrow MPL-2.0 exceptions: build-only `lightningcss`, and unmodified `option-ext` and build-only `cbindgen` for GPUI, and for the BlueOak-1.0.0 packages used only to build `site/`. dui is Apache-2.0.
8. **Clean-room.** Ideas only from other projects; never copy or paraphrase their code. See [CONTRIBUTING §2](CONTRIBUTING.md#2-clean-room-rule).

## Workflow rules

Full rules: [docs/en/workflow.md](docs/en/workflow.md).

1. **Flow**: Discussion (`Ideas` or `RFC`) → conclusion written into the English doc → Issue → milestone + board → branch → PR (`Closes #N`, evidence) → merge. Small changes: Issue → PR. [No work without an issue](docs/en/workflow.md#43-keep-issues-current).
2. **Issues**: one task + done criteria (checklist) + doc links. Labels: exactly 1 type (`bug` `feature` `refactor` `chore` `docs`), 1 priority (`P0` `P1` `P2`), 1 area. Apply one [platform label](docs/en/workflow.md#42-labels) to every issue and PR. Helpers: `needs-decision`, `blocked` only. Every open issue has a milestone and is on the board.
3. **State lives on the board**, never in labels or issue bodies. Decisions live in docs, never only in Discussions or chat. [Update the issue](docs/en/workflow.md#43-keep-issues-current) when its scope, owner, PR or a decision changes, not later.
4. **Milestones** are `vX.Y.Z`, at most 2 open.
5. **Three-language docs**: change English first; in the same PR update zh-CN and ko or add the "outdated" banner. Keep numbers, links, code, tables, and diagrams identical; keep headings and tables aligned.
6. **PR body**: summary, `Closes #N` + doc links, checks run and results, evidence, docs changed (or why not), approval quote for irreversible steps.

## Approvals

Do reversible work directly and report it. These need the maintainer's explicit approval first; an agent's agreement is not approval:

- making the repository or any artifact public;
- release candidate or release tags, publishing packages;
- force-push, rewriting `main` history, skipping checks (`--no-verify`);
- deleting labels, milestones, Discussions, or other GitHub objects;
- spending money or adding paid services.

Never write secrets, tokens, one-time codes, or private data into the repo, issues, PRs, or Discussions.
