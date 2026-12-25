# dui architecture

English | [简体中文](../zh-CN/architecture.md) | [한국어](../ko/architecture.md)

> Status: decided 2026-11-20 · source of truth for code structure. Design context: [design v0](design-v0.md). Domain entities and storage port: [domain model](domain-model.md). Supported stacks: [Supported frameworks](supported-frameworks.md).

This document fixes how dui's Rust code is shaped: the architectural style, the patterns we use and ban, the module and crate boundaries, and the gates for M0 and M1. Where it overlaps with [design v0](design-v0.md), this document wins for code structure.

## 1. Style: Functional Core + Imperative Shell

dui is one Rust binary. Finding, combining, and judging states is done by **pure functions over immutable data** (the functional core). Asking official compilers, starting dev builds, driving browsers, reading files, and talking to the AI over CLI / MCP is done by **thin code at the edges** (the imperative shell).

Rules for the core (`dui-core`):

- **Zero I/O**: no file system, network, process, environment, clock, or randomness.
- **Zero async**: no `async fn`, no runtime, no futures in its API.
- **Same input, same output**: every function is deterministic. Inputs that come from the world (source snapshot, compiler answers, render observations, AI-inferred facts) are passed in as values.

Effects are pushed to the edges: the shell (`dui-app`) runs them through port traits and feeds the results back to the core as plain values.

```mermaid
flowchart LR
  AI[AI agent] -->|CLI / MCP| CLI[dui-cli<br/>composition root]
  H[Human] -->|views, comments| Canvas[GPUI viewer<br/>adapters/render-gpui, apps/desktop]
  Canvas -->|cell comments| CLI
  CLI --> App[dui-app<br/>imperative shell]
  App -->|values in, values out| Core[dui-core<br/>pure functional core]
  App -->|calls| Ports[dui-ports<br/>TypeOracle / Host / Renderer]
  Ports -.implemented by.-> Adapters[crates/adapters/*]
  Adapters -->|official compilers, dev servers, browsers| World[(outside world)]
```

Share rendering and measurement at the platform boundary. Web apps that run in Chromium use one browser host for navigation, captures and layout evidence. Add router or compiler rules where source declarations supply facts the browser cannot observe. Adapters emit the same screen graph so cards, storage and coverage keep the same meaning across frameworks.

## 2. Patterns we use

### 2.1 Functional Core + Imperative Shell

| Role | Rust form |
|---|---|
| Keep all logic testable without compilers or browsers | `dui-core` has only pure `fn`s over owned / borrowed data. The shell gathers inputs, calls the core, executes the returned effects |
| Keep effects visible | Effects are values (`Effect` enum, §2.6), never hidden calls inside analysis |

### 2.2 Ports & Adapters

The pipeline has three primary I/O contracts in [`dui-ports`](../../crates/dui-ports/src/lib.rs).

| Contract | Operations | Implementation |
|---|---|---|
| `TypeOracle` | `facts` supplies facts. `type_service` can open a `TypeOracleSession` for compiler queries. Dropping the session ends its lifetime. | `TypeScriptSemanticOracle` |
| `Host` | `start` returns an adapter-specific `Session` for a development build. Source transforms belong to the language adapter. | `ViteHost` returns `RunningHost` |
| `Renderer` | `execute_browserless` and `execute_browserless_with_resize` run built code. `capture` and `capture_batch` are separate operations. | `BrowserlessRenderer` handles execution. `AdbRenderer` handles device capture. |

The [binary](../../crates/dui/src/surface.rs) registers concrete implementations of `SurfaceAdapter`. `SurfaceRegistry::prepare_run` selects an adapter from the manifest and checks its environment before capture. A plan with `capture: false` skips the environment check. The adapter still receives the plan and must keep it free of heavy rendering. The CLI writes a rejection report only if selection or preflight fails. Once `run` starts, the adapter owns its report.

Persistence has a separate contract. `AppStore` extends the five repositories in §5 of the domain model with archive and blob operations. `SqliteStore` implements it. `npm run check:deps` checks workspace dependency direction. Runtime tests cover selection, environment checks and report ownership.

- **`TypeOracle`** asks the project's own official compiler (same exact version) for symbols and types. Each answer carries its query ID and `Known | Unknown(reason)`. The AST finds candidates; the compiler decides types; AI only fills gaps and is recorded as `Inferred`. For TypeScript this is a semantic overlay on the syntax extraction, never a replacement: the syntax path stays complete for projects without a working compiler. The official TypeScript 7 API is used only behind this port. The adapter resolves `sync` and `ast` from the installed package's `exports` map, accepting the stable 7.1 subpaths and the 7.0 `unstable/` subpaths, and feature-detects exports and methods without invoking lazy prototype getters. A persistent compiler service is allowed only during `dui open`/hot reload under a memory cap ([RFC §12](rfc-compiler-first-typescript.md#12-decision)). The production adapter batches at most 1024 non-internal slot/prop locations per map or reload. It asks the checker by position rather than walking every project AST; broad binding spans are interpreted from their source range, and a whole-props object position is resolved to the named prop through the checker. `dui map` starts and drops that batch in one shot; `dui open` may reuse the service across snapshot updates. The service memory cap defaults to 1024 MiB (`DUI_TS_ORACLE_MEMORY_MB`) and its operation timeout to 120 seconds (`DUI_TS_ORACLE_TIMEOUT_MS`). Exceeding the cap, a failed health check, a timeout, a crash, or a missing export is unavailable evidence: the service is dropped and syntax facts remain authoritative.
- **`Store` ports** ([domain model §5](domain-model.md#5-storage-ports)) split persistence by bounded context (`WorkspaceRepository`, `RunRepository`, `ArtifactStore`, `CacheRepository`, `CommentRepository`, composed into `Store`) in `dui-core::storage` over pure `dui-core::model` aggregates and value objects. Concrete storage backends (local file archives, SQLite via `rusqlite` / Drizzle, or a future remote API) sit behind these ports as adapters; `dui-core` has zero storage dependencies.
- Port traits may be `async` because adapters talk to processes and browsers. Async stops at `dui-ports`; `dui-core` never sees it.
- Framework knowledge is **never** code in the core: no `if framework == …`, no per-stack plugin hierarchy. It lives in rule packs (§2.5) or in one adapter crate.

Mapping example: React and TanStack Query are rule packs; Vite is a `Host`; Chromium over CDP is a `Renderer`; TypeScript is a `TypeOracle` plus an injection transform. Rust web apps reuse the same Chromium renderer.

### 2.3 Immutable data and a stage-typed pipeline

Each stage has its own type, so a later stage cannot receive an earlier stage's data by mistake:

```rust
queries(&SourceSnapshot) -> Vec<TypeQuery>
facts(&SourceSnapshot, &CompilerAnswers, &[InferredFact]) -> Facts
model(&Facts, &[RulePack]) -> StateModel
plan(&StateModel, &PlanBudget, &BranchFeedback) -> Plan
jobs(&Plan, &[Width]) -> Vec<RenderJob>
verify(&[RenderJob], &OutcomesByCellId) -> Vec<Verification>
coverage(&[Verification]) -> Coverage
```

- **Newtypes** for IDs and units: `CellId`, `SymbolId`, `StateId`, `Width(u32)`.
- **Smart constructors**: outside input is parsed once with `TryFrom` / `Result` at the boundary (parse, don't validate). Private fields make invalid values impossible to build.
- **Algebraic data types** for statuses: `Evidence = Extracted | Inferred`; `CellStatus = Verified | Unverified(reason) | Unrenderable(reason)`; project-level `Support = Supported | Unsupported(reason)`. Every `match` on our own enums is exhaustive.
- **Workspace lints** (root `Cargo.toml`, `[workspace.lints.clippy]`): `unwrap_used = "deny"`, `wildcard_enum_match_arm = "deny"`. The wildcard lint protects our internal enums; a match on a foreign `#[non_exhaustive]` enum at a port boundary may use a local `#[expect(clippy::wildcard_enum_match_arm, reason = "…")]`.

### 2.4 Deterministic transforms

- IDs are **content hashes of canonical (normalized) data**, never counters or addresses.
- Outputs use `BTreeMap` / `BTreeSet` or explicit sorting. Clippy `iter_over_hash_type` is denied in `dui-core`.
- No timestamps, random values, or concurrency completion order inside facts, plans, IDs, or verdicts. Run metadata (time, tool versions, OS) is recorded beside results, not inside them.
- Reports are a `fold` over cells.

### 2.5 Declarative `RulePack` data, separate from execution

- A rule pack says what a resolved symbol means: **package + original symbol + type condition → slots, states, representative-value hints**. Aliases and re-exports match the same original symbol because the compiler resolved them.
- Format: a **versioned small JSON schema** (`rules/schema/rule-pack.v1.schema.json`). There is **no ast-grep YAML syntax layer**: matching is on compiler-resolved symbols, not on syntax shapes.
- Loading a pack parses it into a typed `RulePack` (parse, don't validate). A bad pack fails at load time with a clear error.
- Packs contain **no scripts, loops, or shell commands**. A new operation needed by several stacks is added as a tested pure Rust function in `dui-core::rules`.
- A `RenderJob` is also plain data: what to inject, what to intercept, what to assert.

### 2.6 Decider pattern + `Effect` enum

Analysis stays a pure pipeline (§2.3). **Run orchestration and interactive canvas sessions** (run started → cell captured → verdict → human highlight / comment → AI redraw → file change invalidation) use the Decider pattern:

```rust
pub fn decide(cmd: &Command, state: &SessionState) -> (Vec<Event>, Vec<Effect>);
pub fn evolve(state: SessionState, event: &Event) -> SessionState;
```

- `Command`, `Event`, `Effect`, `SessionState` are enums / structs in `dui-core::session`. No library is needed.
- `Effect` describes side effects as values, e.g. `QueryTypes`, `StartHost`, `RenderCell`, `StopHost`, `PersistSnapshot`, `PublishCanvas`, `NotifyAgent`. The core never performs them.
- `dui-app` is the **effect interpreter**: it executes each `Effect` through a port or the store and turns the result into the next `Command`.
- Tests are given-when-then: given events, when a command, then expected events and effects. Sessions can be replayed from their event log.

### 2.7 Typestate

Order mistakes are compile errors:

- `Host<Stopped>::start(self, …) -> PortResult<Host<Running>>`; `Host<Running>::stop(self) -> PortResult<Host<Stopped>>`. Only `Host<Running>` exposes its `Target`.
- `Cell<Planned>::capture(self, …) -> Cell<Captured>`; `Cell<Captured>::judge(self, …) -> Judged`, where `Judged` is an enum holding `Cell<Verified>` or the other statuses. A `Cell<Planned>` can also become `Unrenderable` directly.
- Coverage only accepts judged cells, so it cannot be computed from unjudged ones.
- Typestate wrappers live where the state lives: cell states in `dui-core::model`, host / session handles in `dui-app`. Port traits stay simple.

### 2.8 RAII guards with explicit `close(self)`

- Dev-server processes, Chromium sessions / tabs, and temporary injection directories are owned by guard types.
- The normal path is an **explicit, fallible** `close(self) -> PortResult<()>` / `stop(self)` that reports errors.
- `Drop` is the **fallback** for panics and cancellation: best-effort cleanup, no panics in `Drop`, a warning is recorded. `Drop` is never the only cleanup path.
- The shell also cleans up the hosts and sessions it started on failure paths.

## 3. Anti-patterns we ban

| Banned | Why | Instead |
|---|---|---|
| Hidden I/O in analysis (calling a compiler or reading a file inside the core) | Cannot cache, snapshot-test, or replay | Shell gathers inputs; `Effect` values |
| `async` or runtime types in `dui-core` | Couples logic to a runtime | Async only in ports / adapters / shell |
| `if framework == …` or version branches (`if react_18`) in the core | Grows with every stack; old majors are unsupported anyway | Rule packs; one adapter crate |
| Stringly-typed states (`"loading"`) | No exhaustiveness | Enums and newtypes |
| `unwrap()` in non-test code; `_ =>` on our own enums | Hides failures and new variants | `Result` + `?`; exhaustive `match` (lints deny both) |
| Iterating hash maps into outputs | Flaky snapshots | `BTreeMap`, sorting |
| A rule format that grows into a language | Untestable logic in data | Pure Rust function + test |
| Deep trait-object plugin hierarchies | Hard to follow and change | Plain data + free functions; traits only at the 3 ports |
| Adapters depending on other adapters | Hidden coupling between stacks | Shared code goes to `dui-core` or `dui-ports` |
| Concrete adapters inside `dui-app` | Shell becomes stack-aware | Wire adapters only in `dui-cli` |
| Accepting snapshots blindly in CI | Silent regressions | Reviewed snapshot diffs |
| An adapter or rule pack without a fixture | Untested support | No fixture, no merge |
| Copying code from other projects; non-permissive dependencies | License and clean-room rules | Ideas only; allowlist (§6.2) |
| Chromium, a headless browser, a live browser session, or an emulator/simulator on the default `dui map` / `dui open` / hot-reload / render path, or as a fallback that fills cards | Ties the product to one engine, uses large amounts of memory, and is slow | Approximate renderer of the versioned model; heavy renderers only behind `--capture`, `dui run`, or a render machine |


<a id="never-default-path"></a>

### Never: memory-heavy rendering on the default path

The default path for `dui map`, `dui open`, hot reload, and drawing cards **must not** launch Chromium or any other memory-heavy renderer: no headless browser, no live browser session, and no emulator or simulator. Empty or incomplete cards stay empty or show a placeholder. A heavy renderer is allowed only as an explicit opt-in for pixel verification (`--capture`, `dui run`, or a render machine). It is never a fallback that fills cards on the default path.

This rule is non-negotiable. It is also recorded in [AGENTS.md](../../AGENTS.md#never) and the [roadmap](roadmap.md#never).

<a id="swappable-renderers"></a>

### Renderers are swappable

The durable asset is the AST extraction and the versioned model. A renderer only reads that model and contains no model or business logic. The v0.3.0 approximate renderer is a minimal TypeScript/DOM implementation behind a small renderer interface, so it can be replaced. The target (decided 2026-12-18) is one GPUI renderer inside one GPUI viewer. The whole viewer (map, cards, sidebars and inspector) is a single GPUI application: native on desktop and WebAssembly in the browser. GPUI paints model content at the geometry and text positions that `dui-layout` computes and does not lay that content out again. The TypeScript/DOM renderer and the React viewer stay the shipped default until the GPUI viewer passes the switch gates ([#1493](https://github.com/de-novo/dui/issues/1493), [#1494](https://github.com/de-novo/dui/issues/1494)). See the [roadmap](roadmap.md#swappable-renderers).

## 4. Finalized decisions (2026-11-20)

| Topic | Decision | Reason |
|---|---|---|
| Rule packs | Versioned small JSON schema. No ast-grep YAML syntax layer | Matching is on compiler-resolved symbols and types, not syntax shapes |
| WASM plugins | Deferred past M0 / M1. In-process Rust crates + typed JSON compiler sidecars first. Revisit only when outside contributors must ship code that rule-pack data cannot express | The current boundaries are met by built-in adapters and data packs; compilers and browsers are processes anyway |
| Version tracking bot | Renovate, **as an external service only**. It updates the dependency catalog (exact npm fixture versions) and the lockfiles in the same PR. Never bundled in dui. Raising a support baseline still happens only in a dui major release | It can track custom files such as `stacks.toml`. Renovate is AGPL-3.0, so its code never ships with dui |
| Chromium for golden renders | Golden CI pins an **exact stable build**. Normal runs record the Chromium version used | Separates browser changes from app changes. Golden runs also fix OS, fonts, clock, randomness, and animations; update PRs review the diffs |
| salsa | Deferred until profiling shows recomputation unrelated to the change is the main bottleneck (e.g. in the MCP edit loop). Content-hash cache first, keyed by stage inputs plus tool and pack versions | The core is pure, so incremental queries can be added later without a rewrite |
| SwiftUI screen discovery (decided 2026-11-25, revised 2026-11-27) | The default path uses syntax only and runs on any OS. Joining a compiler index from an official macOS build remains an optional accuracy upgrade; it is not required for a card to appear. Declarations, not captures, follow the [roadmap rules](roadmap.md#swiftui-screen-discovery) | A screen map should appear without Xcode or a simulator. Types from the compiler can refine edges later, but syntax is enough for structure and most destinations |
| HTML screen snapshots (decided 2026-11-26, revised 2026-11-27) | A web capture may still save a script-free HTML snapshot next to the PNG and record fidelity. The snapshot is verification evidence, not the default card and not the intermediate for Figma export or code edits. The default map uses the versioned model and the approximate renderer. Native captures keep PNGs only | A copy of a real render is useful when comparing pixels. It still requires running the app, so it does not belong on the default path |
| Render server (decided 2026-11-27, moved to the verification track) | A long-lived official-engine render server is optional pixel verification, not the default map. When used, it is a job dispatcher for `--capture`, `dui run`, and later other surfaces. The default `dui map` and `dui open` do not start a browser | Default mapping must stay fast, platform-independent, and light on memory. Parallel official-engine work still helps optional verification |
| dui renderer (revised 2026-11-27) | The v0.3.0 default picture is a minimal TypeScript/DOM approximate renderer of the versioned model, including style properties, behind a small renderer interface. It reads only the model. Frames are labeled approximate. Matching official-engine frames within a fidelity limit, including a GPU-drawn incremental renderer, remains research on the verification track | The canvas should show screens and relations without a browser. The renderer is a swappable part, not the durable asset. A redraw that claims to be official-engine evidence must still pass a fidelity gate |
| Default map pipeline (decided 2026-11-27) | The default path is AST parse on any OS, a versioned JSON model (screens, components, edges, code locations, slots, declared state and branches, item schemas, field-to-UI bindings, style properties, token names), and dui's approximate renderer. After a file change, only affected model nodes are re-parsed and redrawn (hot reload), with no app rebuild or browser. Reviewers change slot, state, and list values in the UI without running business logic. The first language is TypeScript/TSX, then Swift syntax only. Capture and official-engine renders are optional pixel verification, never a fallback that fills cards | The goal is screens and relations, not a live demo of logic, and must not depend on a particular OS or render engine. Capture is slow because it builds and loads the app; the AST path is expected to be faster, and phase 2 records the measurement |
| Browserless execution of built server output (decided 2026-12-07) | When a framework build emits a server request handler but no prerendered client HTML shell, dui may execute that built handler in process in the bounded browserless worker, then hydrate and settle the returned document through the unchanged client execution path. The helper contract is generic: build output root, built server entry, request URL and selected state in; status, headers, HTML and diagnostics out. Framework-specific code only locates the emitted entry/handler. No server process, listening socket, network, browser or emulator starts; the build closure is read-only and writes are temporary. Wrong routes, non-HTML/error responses and undeclared server inputs are not accepted ([#875](https://github.com/de-novo/dui/issues/875), [#905](https://github.com/de-novo/dui/issues/905)) | Server rendering is already part of the built application artifact. Invoking its emitted request handler is exact execution, while reimplementing templates or framework data flow in dui would be simulation. The confinement boundary remains the browserless worker rather than a server |
| Browserless execution of built JS (decided 2026-12-04, amends the default map pipeline) | On the web, the concrete element tree for a selected state comes from executing the app's own built client JS in dui's sandboxed runtime: a JS engine and a minimal DOM, fixed clock, seeded randomness, no network, a memory cap and a timeout. Fetches and resource loads answer only from the selected `sourceInputs` state or environment; unknown requests stay pending. Event handlers run only when a state explicitly selects an interaction. Static analysis still enumerates screens, states, branches, slots and item schemas, keeps source provenance, scopes hot reload, and remains the full path for stacks that cannot run without a simulator. Layout and drawing stay with dui-layout and the renderers. No browser, emulator or app server starts | Simulating runtime computation with syntax rules was an open-ended chase: class lists, package components, settled data and environment-dependent UI all needed new rules, and the measured gaps were exactly those computations. The app's own code computes them exactly. The memory-heavy-renderer ban is unchanged ([#762](https://github.com/de-novo/dui/issues/762)) |
| Built server output execution (decided 2026-12-07, extends browserless execution) | If a production build has a server request handler for a route but no prerendered HTML document, the explicit execute path may invoke that emitted handler in process in the confined worker and feed only the returned HTML into the unchanged client execution. The generic host contract is `{ build output root, built server entry, request URL, state }` → `{ status, headers, html, diagnostics }`; framework-specific code is limited to locating the emitted entry/handler and official compiled route matcher from framework build manifests. The OS-level launcher uses Node permissions: reads limited to the build output and declared dependency closure, writes limited to the worker temporary directory, no child processes, workers, addons or WASI, and a scrubbed environment. JS-level blocking of network and process builtins is a second layer. No server process, listening socket or network access is created; timeout, memory and output caps are unchanged. Request-time inputs come from the selected state, mocked/type-derived inputs keep `mock` provenance, and unknown inputs reject the document with explicit unresolved diagnostics | Dynamic server-rendered routes otherwise fall back to static syntax even though the project build already contains the exact route computation. Running the emitted handler is evidence execution, not a reimplemented framework renderer, and it preserves the Never rule ([#905](https://github.com/de-novo/dui/issues/905)) |
| Browserless execution default swap (decided 2026-12-05) | Source-model cards in `dui open` paint the static expansion immediately. The embedded viewer then schedules browserless execution in the background with bounded parallelism, swaps in the executed expansion only when it succeeds for the current hot-reload revision, and otherwise keeps a static expansion labelled `execution-failed (reason)`. Every card states the shown result and provenance. `--no-execute` keeps the static-only path. The worker remains Node plus jsdom with no network, browser, emulator or app server, a timeout and the 512 MB cap | Interactive use cannot wait for an uncached exact-tree expansion, but static output is measurably worse where execution is available. Static-first display preserves responsiveness while successful execution improves the same card without hiding failure or mixing provenance silently ([#795](https://github.com/de-novo/dui/issues/795)) |
| Style and design tokens (decided 2026-11-27, web input rescoped 2026-12-05, scope widened 2026-12-18) | The model's style vocabulary is the union of on-screen concepts across supported platforms (web CSS, Android, iOS, Flutter and desktop toolkits), not their common subset. It started from spacing, color, typography, radius, size and layout. Each property is defined once by its on-screen meaning, and a token layer keeps token names for later Figma variables. Each adapter converts its platform's proven style evidence into these properties. A concept that only one platform has still gets a model property. A renderer that cannot draw it reports it as unsupported. `unmodeledStyle` holds winning declarations the model cannot express yet. It is a tracked gap ([#1490](https://github.com/de-novo/dui/issues/1490)), and no renderer or viewer applies its raw text. Concepts and conversions come from specification and official API data, never per-app or per-property special cases ([#1491](https://github.com/de-novo/dui/issues/1491)). On the web, that evidence is compiled/built CSS plus runtime values proven by executing the app's built client JS under #762. No styling library's source, palette, class-token meaning, parser or special case is a supported input. Runtime CSS-in-JS remains runtime evidence or unresolved | Approximate rendering and Figma export need proven style evidence, not browser fallbacks. Unproven styles stay placeholders. Renderers and the viewer read only the model, so anything it cannot express can never be shown |
| Language adapters (decided 2026-11-27) | A new language needs one adapter that maps layout elements, declared state and data, navigation, and style syntax onto the shared model. The model, approximate renderer, hot reload, and Figma export are reused | Platform dependence disappears on the default path once structure lives in the model; adding a language should not require a new renderer or a browser |
| Swappable renderers (decided 2026-11-27, target revised 2026-12-18) | Renderers only read the versioned model. They contain no model or business logic. The v0.3.0 approximate renderer is a minimal TypeScript/DOM implementation behind a small renderer interface. The target is one GPUI renderer inside one GPUI viewer. The whole viewer, not only the canvas, is a single GPUI application: native on desktop and WebAssembly in the browser (single-threaded on stable Rust, WebGPU with WebGL2 fallback). GPUI paints model content at `dui-layout` geometry and text positions and never lays it out again. Per-platform toolkit renderers (`render-android`, `render-ios`, `render-gtk`, `render-macos`) become optional verification columns. The React viewer stays the shipped default until the GPUI viewer passes the roadmap switch gates ([#1493](https://github.com/de-novo/dui/issues/1493), [#1494](https://github.com/de-novo/dui/issues/1494)) | Building a TypeScript renderer for the web and a separate GPUI renderer for desktop would duplicate work. When the browser lays out the model translated back to CSS, the web viewer and a native renderer can show the same model differently. One renderer that reads only model geometry gives one picture on every target. The extractors and the model should outlast any one renderer |
| Rust source base (decided 2026-12-25) | dui's own code is Rust: the product and the development tools. Tools live in crates that do not ship with `dui`. JavaScript of our own remains only where another program can load nothing else, and it is written in TypeScript: the Vite plugin entry, snippets sent into a page, and the website. Entry code that a platform's official toolchain must compile stays in Dart, Kotlin or Swift and only hands values to Rust. The browserless runtime embeds the V8 engine to run the web app's own JavaScript. The minimal DOM around it moves to Rust part by part, each part with results equal to the present ones. Existing `.mjs` files are ported, replaced or deleted; no new one is added | One language for the model, converters, renderer and the tools that prove them. A converter that only our tools can call does not serve a real project |
| Build and hot reload results drive dui (decided 2026-12-25) | dui shows the result of the build or hot reload that the developer already runs. After a save it takes the new result and redraws the affected screens and states, all of them and not only the one open in the app. Web: the JavaScript modules and compiled CSS that the running dev server emits, or the build output when no server runs. No bundler gets an adapter: dui loads the served page as any web client does, by the web standards (HTML, modules, CSS, fetch, WebSocket), so the server's own update client delivers each change. Compiled CSS from a dev server counts as built CSS. Flutter, Android and Compose, Apple: the output of the platform's official build and hot reload. dui connects only to a local server or process that the developer started and starts no browser, emulator or simulator itself. The source reading runs beside it: it lists screens, states and code locations, and shows a first picture until the result arrives. Style facts from every platform become the model in the pure crate `dui-native-map`, whose foundation knows no platform. Order: web, Flutter, then the others. Missing data is declared or sample data and labelled so, and unknown values stay unresolved. For each platform, what its hot reload gives to another process is proven first ([#1495](https://github.com/de-novo/dui/issues/1495)) | The developer wants to see how the change looks. The build result already holds the computed look. The converted styles and measured controls exist to draw it |

The current default versus the target default (optional pixel verification stays off the default path):

```mermaid
flowchart TD
  subgraph current [Current default]
    CS[Source] --> CD[Route and type facts]
    CD --> CP[Plan cells]
    CP --> CC[Load pages in a browser to read links]
    CC --> CV[Viewer]
    CV --> CL[Live frames or HTML snapshots]
  end
  subgraph target [Target default]
    TS[Source] --> TAST[AST parse on any OS]
    TAST --> TM[Versioned model]
    TM --> TR[Approximate renderer]
    TR --> TV[Map of screens and relations]
    TV --> TSlot[Toggle slots, state, and list counts]
    TSlot --> TR
    Watch[File watcher] --> TAST
    TM --> TF[Figma export after v0.3.0]
  end
  subgraph opt [Optional pixel verification]
    TM --> OJ[Render job]
    OJ --> OW[Web]
    OJ --> OA[Android]
    OJ --> OI[iOS]
    OJ --> OD[Desktop]
    OW --> OE[Frame and fidelity]
    OA --> OE
    OI --> OE
    OD --> OE
  end
```

Phases and exit criteria: [Default pipeline](roadmap.md#default-pipeline).

## 5. Monorepo layout

The target layout is a **polyglot monorepo**: a Cargo workspace for Rust, a pnpm workspace for the TypeScript parts, plus data, fixtures, docs, and tooling. In this proposed layout, `stacks.toml` would describe adapter and rule-pack mappings. The [current capability table](supported-frameworks.md) links to the implementation and checks in this repository.

For the current npm packages, edit [dependency-catalog.json](../../dependency-catalog.json) and run `npm run deps:sync`. CI runs `npm run deps:check` to check manifests and lockfiles. Rust crates inherit dependency requirements from the root `[workspace.dependencies]`. The catalog controls dui’s own dependencies and fixtures. Support baselines are a separate release decision.

```text
dui/
├── Cargo.toml                 # Cargo workspace root: members, [workspace.lints], shared versions
├── clippy.toml                # disallowed methods / types for the core (§6.2)
├── dependency-catalog.json    # exact npm versions for tooling, apps and fixtures
├── pnpm-workspace.yaml        # JS workspace: packages/*, apps/*
├── package.json
├── stacks.toml                # single source of truth: supported stacks, baselines, adapter + pack mapping
├── renovate.json              # config for the external Renovate service
├── crates/
│   ├── dui-core/              # pure functional core
│   │   └── src/
│   │       ├── model/         # immutable IR, newtypes, ADTs, typestate cells
│   │       ├── pipeline/      # queries → facts → model → plan → jobs → verify → coverage
│   │       ├── rules/         # RulePack parsing (TryFrom) + symbol matching
│   │       ├── session/       # Decider: Command, Event, Effect, SessionState, decide, evolve
│   │       └── hash.rs        # canonical content hashing, ordering helpers
│   ├── dui-css/               # pure CSS parsing, values and cascade evidence tables
│   ├── dui-built-css/         # imperative built-CSS artifact discovery, ordering evidence and cascade assembly
│   ├── dui-loopback/          # HTTP client for servers on this computer
│   ├── dui-ports/             # TypeOracle, Host, Renderer + typed request / response contracts
│   ├── dui-app/               # imperative shell: Effect interpreter, content-hash cache, store, shared CLI / MCP use cases
│   ├── dui-cli/               # the only binary `dui`: composition root, CLI, MCP server, embedded canvas server
│   └── adapters/
│       ├── dui-lang-ts/       # TS 7 TypeOracle (talks to packages/ts-sidecar) + oxc parsing / injection
│       ├── dui-host-vite/     # Vite dev-server Host
│       └── dui-render-chromium/ # Chromium over CDP Renderer (chromiumoxide)
├── packages/
│   ├── ts-sidecar/            # Node sidecar on the project's own TS 7 (typed JSON over stdio)
│   └── schemas/               # shared JSON Schemas (IR, results, sidecar protocol) for Rust and TS
├── apps/
│   └── desktop/               # native GPUI viewer (`dui desktop`); the browser build is `adapters/render-gpui`
├── rules/
│   ├── schema/rule-pack.v1.schema.json
│   └── packs/                 # react.json, tanstack-query.json, zod.json, …
├── fixtures/                  # one golden fixture per stack + insta snapshots
├── docs/                      # en (source of truth) / zh-CN / ko
└── xtask/                     # repo tooling (Rust): generation and boundary checks (§6.2)
```

| Unit | Responsibility | May depend on (workspace) |
|---|---|---|
| `dui-core` | Pure functional core: `model`, `pipeline`, `rules`, `session`, `hash` | nothing |
| `dui-css` | Pure CSS stylesheet parsing, value parsing, cascade-evidence table construction, and multi-file combining; no I/O, clock, or randomness | `dui-core` |
| `dui-built-css` | Build-output stylesheet discovery, ordering evidence, file reading, and cascade-model assembly shared by web inputs | `dui-core`, `dui-css` |
| `dui-loopback` | The one HTTP client for servers on this computer: the developer's own server, and `dui` for the desktop window; it asks no other address | nothing |
| `dui-layout` | Pure shared layout computation for expanded models: boxes in, boxes out; text measurement is supplied by the caller through a narrow trait | `dui-core` |
| `dui-layout-reads` | Decides which layout values an executed page may read (`getBoundingClientRect`, `client*`, `offset*`, `scroll*`): a value is answered only when `dui-layout` proves it, otherwise it stays unknown; no I/O, clock, or randomness | `dui-core`, `dui-css`, `dui-layout` |
| `dui-ports` | The 3 port traits + typed contracts (`TypeQuery`, `CompilerAnswers`, `DevBuild`, `Target`, `RenderJob`, `Observation`, `PortResult`) | `dui-core` |
| `crates/adapters/*` | One concrete port implementation each | `dui-ports`, `dui-core` (types) — **never another adapter** |
| `dui-lang-typescript`, `dui-lang-html` | Browserless language/source-model adapters; shared facts belong in `dui-core`, shared CSS evidence in `dui-css` and `dui-built-css`, never in another language adapter | `dui-core`, `dui-ports`, `dui-css`, `dui-built-css` — **never another adapter** |
| `dui-app` | Effect interpreter, cache, store, use cases shared by CLI and MCP; works against port traits only | `dui-core`, `dui-ports` — **no concrete adapters** |
| `dui-cli` | Single binary `dui`; wires concrete adapters (composition root); CLI (JSON output, stable exit codes, no prompts), MCP server, embedded canvas server | everything above |
| `xtask` | Generates the 3-language framework tables and the CI matrix from `stacks.toml`; enforces dependency boundaries and the license allowlist | not linked into `dui` |
| `packages/ts-sidecar` | Answers type queries with the project's official `typescript` 7 | `packages/schemas` |
| `adapters/render-gpui`, `apps/desktop` | Human-viewable GPUI viewer (WebAssembly and native) that reads only the model; cell comments go back to the AI over MCP | `dui-core`, `dui-layout`; `apps/desktop` also `dui-loopback` |

New stacks follow the same shape: a new language adds `crates/adapters/dui-lang-<x>`; a new dev server adds `dui-host-<x>`; a new renderer adds `dui-render-<x>`; most frameworks and libraries add only `rules/packs/<x>.json` + a fixture + a `stacks.toml` entry.

A `[[stack]]` entry in `stacks.toml` may also declare an optional `[stack.build_config]` table naming its build configuration files (`files`) and the JSON paths used to read declared projects, default project, build targets, options/configurations, skipped project types (`excluded_project_types`), builder schemas (`builder_paths`, `builder_manifest_keys`), client output path (`output_path`, `output_base_path`, `client_output_keys`), HTML shell (`index_path`, `index_input_path`, `index_output_path`, and `index_output_default` when neither the configuration nor the builder schema names the output file; with none of these the shell stays unresolved), global setup modules (`setup_modules_path`), and locale settings (`i18n_path`, `source_locale_path`, `source_locale_code_path`, `locales_path`, `localize_path`). The CLI and route-inventory adapter consume this data table generically rather than hard-coding framework config names or JSON layouts.

## 6. Dependency direction and enforcement

### 6.1 Direction

```mermaid
flowchart BT
  core[dui-core]
  css[dui-css] --> core
  builtcss[dui-built-css] --> css
  builtcss --> core
  layout[dui-layout] --> core
  reads[dui-layout-reads] --> layout
  reads --> css
  reads --> core
  ports[dui-ports] --> core
  lts[dui-lang-typescript] --> builtcss
  lts --> css
  lts --> core
  lhtml[dui-lang-html] --> css
  lhtml --> core
  hv[dui-host-vite] --> ports
  rc[dui-render-chromium] --> ports
  app[dui-app] --> ports
  app --> core
  cli[dui-cli] --> app
  cli --> builtcss
  cli --> reads
  cli --> lts
  cli --> lhtml
  cli --> hv
  cli --> rc
```

Arrows point from the user to the provider. Adapters have no arrows between them. Only `dui-cli` knows concrete adapters.

Maintainer decision (2026-12-05): dui follows the computer language, like a browser. Expansion language precedence is explicit CLI `--language`, authoritative input-state `environment.language` (including explicit `null`), the operating system's preferred UI language, then unknown. Reading the OS is imperative-shell behavior in the CLI and is injectable in tests; the functional core receives only the resolved language and records provenance (`cli`, `state`, `os`, or `unknown`) without I/O or guessing.

Maintainer decision (2026-12-03): `dui-css` is a core-level shared library, not an adapter. The TypeScript and static HTML web adapters must use one CSS parser and cascade-evidence implementation because otherwise every CSS improvement diverges between web inputs. JSX/TSX or HTML source evidence remains in the language adapters. Build-output discovery, file reading and the bounded remote stylesheet and font intake (`dui-built-css::remote`, [#935](https://github.com/de-novo/dui/issues/935)) live in the imperative `dui-built-css` shell crate so non-Rust web extractors can receive the same evidence; evaluation of the versioned cascade evidence remains in `dui-expand`.

Maintainer decision (2026-12-03): `dui-layout` is the shared platform-neutral layout library. It is pure, depends only on `dui-core` in the workspace, and converts the expanded model plus viewport into a node-id-keyed box tree. Renderers paint those boxes and pass in platform text measurement through a narrow trait; this is not a new port. The phase-1 engine evaluation and rollout are in [layout](layout.md).

### 6.2 Automated checks (CI fails on any violation)

1. **Workspace lints**: `unwrap_used` and `wildcard_enum_match_arm` denied everywhere; `iter_over_hash_type` denied in `dui-core`.
2. **Core purity**: `clippy.toml` `disallowed-methods` / `disallowed-types` block `std::fs`, `std::net`, `std::process`, `std::env`, `SystemTime::now`, `Instant::now` and similar in `dui-core`.
3. **Dependency graph** (`npm run check:deps`, reading `cargo metadata`):
   - `dui-core` has no workspace dependencies and no async / I/O crates (e.g. async runtimes, HTTP, process, file-watching crates) — checked against an allowlist of pure crates;
   - `dui-css` depends only on `dui-core` inside the workspace, has only pure parsing/hashing direct dependencies, and uses no filesystem, network, process, environment, clock, or randomness APIs;
   - `dui-loopback` depends on nothing inside the workspace;
   - `dui-built-css` depends only on `dui-core` and `dui-css` inside the workspace; it is the imperative filesystem shell for built stylesheet evidence and does not replace the pure parser;
   - `dui-layout` depends only on `dui-core` inside the workspace, has only pure layout/serialization direct dependencies, and uses no filesystem, network, process, environment, clock, or randomness APIs. Text measurement is a caller-supplied trait, not a fourth port; see [layout](layout.md);
   - `dui-layout-reads` depends only on `dui-core`, `dui-css` and `dui-layout` inside the workspace, has no other direct dependency than `serde_json`, and follows the same purity rule. It receives the cascade's decisions as plain input and does not know expansion or execution;
   - `dui-ports` depends only on `dui-core` inside the workspace;
   - each adapter depends only on `dui-ports` / `dui-core` inside the workspace; language adapters may additionally depend on `dui-css` and `dui-built-css`;
   - `dui-app` depends on no adapter;
   - only `dui-cli` produces a binary.
4. **Licenses** (`npm run check:licenses`, decided 2026-12-18, [#1502](https://github.com/de-novo/dui/issues/1502), [#1503](https://github.com/de-novo/dui/issues/1503)): the check reads `cargo metadata --filter-platform` for every committed Cargo workspace outside `fixtures/` and `examples/` across each platform dui or its renderers build for (macOS, Linux and Windows on x86_64 and aarch64, plus `wasm32-unknown-unknown`), and every installed production and development package in every committed `package-lock.json` outside `fixtures/` and `examples/`. Direct and transitive dependencies must be MIT, Apache-2.0, BSD-2-Clause / BSD-3-Clause, ISC, Zlib, Unicode-3.0, CC0-1.0 or 0BSD. Rust exceptions, only for unmodified crates.io copies: `option-ext` (MPL-2.0), reached at runtime through `dirs-sys` by GPUI font loading and gpui-kit assets; and `cbindgen` (MPL-2.0), a GPUI build script dependency that must not be reachable at runtime. An unused required exception fails the check. npm exceptions, only for unmodified npmjs registry copies: build-only `lightningcss` (MPL-2.0) and its official platform binaries (`lightningcss-*`) may be installed transitively as dev dependencies by Vite and Tailwind to process CSS, and are checked to stay absent from runtime dependencies, browser assets, `crates/dui/build.rs`, and release archives (`scripts/package-release.mts`); and `lru-cache` (BlueOak-1.0.0), a transitive dev dependency of `jsdom` scoped to the root lockfile. All other dependencies follow the allowlist. The same build-only rule covers the unmodified BlueOak-1.0.0 packages `sax`, `lru-cache` and `common-ancestor-path`, transitive development dependencies of the Astro build in `site/` (decided 2026-12-24). `site/` replaces the optional `sharp` with an empty local package because `sharp` installs LGPL binaries.
5. **Generated files are current**: `cargo xtask gen` output (framework tables in 3 languages, CI matrix) must match the committed files.
6. **Fixtures**: every `stacks.toml` entry has a fixture and reviewed snapshots.
7. **Web and tooling sources**: Oxlint checks TypeScript, React hooks and JSX accessibility. Oxfmt checks TypeScript and CSS formatting. Local and PR checks use `npm run check:style`. Apply formatting with `npm run format`.
8. **Rust workspace tests** (`Rust workspace tests` workflow): when a Rust crate or any repository input its build scripts, `include_str!`/`include_bytes!` or tests read changes (`Cargo.toml`, `Cargo.lock`, `crates/**`, `adapters/**`, `fixtures/**`, `packages/**`, `rules/**`, `schemas/**`, `scripts/source-preview.mts`, `stacks.toml`, `package.json`, `package-lock.json`, or the workflow itself), an `ubuntu-latest` job installs Node.js and the root and `fixtures/large-router` npm dependencies (`npm ci`, `npm ci --prefix fixtures/large-router`), then runs the tests of the workspace in three jobs side by side: the `browserless_expand_cli` test binary, the other targets of the `dui` crate, and every other crate. Together they run what `cargo test --locked --workspace` runs, and a check of that name is green only when all three are. Because `dui` depends on the other workspace crates, the full-workspace run covers every test target of the `dui` crate whenever any workspace crate changes. Rust build artifacts are cached with `Swatinem/rust-cache`, and each job has a 30-minute timeout.

### 6.3 Project-owned design audit

The CLI runs project code only when the caller explicitly supplies a trusted manifest with `dui audit RUN_DIR --design MANIFEST`. Add these fields to the capture manifest.

```json
{ "designSpec": "./tokens.json", "plugins": ["./token-check.mjs"] }
```

Paths resolve inside the manifest directory. The CLI uses Node.js to invoke each plugin once per verified cell with a non-empty render tree, in manifest order. It runs `.mjs` files with Node.js and other executables directly. Plugins have the caller's local permissions. Each receives one JSON object on stdin and writes one JSON object to stdout.

- Input fields are `version` (1), `index` (zero-based cell position), `path`, `width`, `state`, `locale`, `scenario`, `renderTree`, `keyboard`, `dismissal` and `designSpec`. `keyboard` is the Tab walk of a web screen, recorded only when the manifest sets `"keyboardEvidence": true` or `DUI_KEYBOARD_EVIDENCE=1` because it costs a browser round trip per focus stop: the keyboard targets, each focus stop with whether a focus indicator is painted, and whether the walk returned to its start. `dismissal` records whether a trusted Escape closed an overlay and returned focus to its trigger. A header trigger with the same label and rectangle is opened once per width by each capture browser in a run. Later screens reuse that overlay, including its `dismissal`, marked `"probe": "reused"`. In a Vite project the compiler finds dialogs instead, and nothing is clicked. A Radix `Dialog`/`AlertDialog`/`Popover` root, a React Native `Modal`, a native `<dialog open={…}>`, or a component with an `open`/`isOpen` prop becomes an `overlay` fact. The host passes that prop through the probe, so a capture can set the dialog open. Each dialog the first screen renders gets one open state per run. Its capture becomes the `<path>#overlay:<slug>` node with the fact's source location, `overlay.method: "compiler"`. Runtime trigger probing is used only for projects without compiler facts (`static`, `url` and `command` hosts). The report's `overlayDiscovery` says which method ran and how many dialogs were declared, rendered and captured. Either is `null` without that evidence. The spec contains its configured `path` and `content`, parsed as JSON for `.json` files or read as UTF-8 text for files such as `DESIGN.md`.
- Output contains `findings` and optionally `unverified`, a list of reasons. Each finding carries `rule`, `severity` (`info`, `warning`, or `error`), `nodeId`, `rect`, `summary`, `measured`, `expected` and an optional `specRef`. The node ID and rectangle must match the same captured node.
- The coverage report gains a `designAudit` object with cell locations and plugin paths. A clean check returns 0. Any finding or missing evidence returns 5. Invalid configuration returns 2. A failed plugin, malformed response or 30-second plugin timeout returns 3.

The [reference checker](../../examples/design-audit/token-check.mjs) reads its tag, computed-style property and token from the [project spec](../../examples/design-audit/tokens.json). It accepts computed-style strings and six-digit sRGB hex colors.

```sh
dui run examples/design-audit examples/design-audit/dui.json ./capture
dui audit ./capture --design examples/design-audit/dui.json
```

## 7. M0 and M1 gates

**M0 — prove the real render path with hand-picked states.** One obora-web review screen, after obora meets the TS 7 baseline.

1. The single `dui` binary renders 5 hand-picked states at 3 widths: 15 distinct cell IDs and 15 images.
2. At least one local state is injected from outside with oxc and its actual value is read back and matches. CDP Fetch is shown to have returned the mock response for a chosen request.
3. The injected dev build passes the project's official `tsc` check, and the production build contains 0 occurrences of `__dui`. In tests with injected failures, no planned cell ID disappears.

**M1 — compute states and coverage automatically for the same screen.**

1. From React, TanStack Router, TanStack Query, and zod fixtures, screens, slots, representative values, and target branches are extracted automatically. The original import, an alias, and a re-export must produce the same facts. At least one case gets real type answers from the official stable TS. Beta APIs or AI inference alone cannot pass this gate.
2. With the same snapshot, compiler answers, packs, inferred inputs, and budget, facts, IR, plan, and cell IDs are identical even when execution order changes. Checked with `insta` snapshots; `proptest` checks budget compliance and that uncovered valid value pairs are reported.
3. For the review screen, JSON output gives **executed target branches / all target branches** and **verified cells / captured renderable cells** separately, plus branches found at runtime outside the denominator, the not-captured and unverified-after-capture lists, and unrenderable reasons. The fill-in loop stops on no improvement or at the configured limit.
4. CLI and MCP return the same plan and verdicts for the same input.

Reproducible M1 gate inputs, commands, and verified outputs live in [M1 gates](m1-gates.md) (`npm run check:m1`).

Use the [roadmap](roadmap.md) for release order and the [web viewer architecture](web-viewer.md) for the v0.0.2 implementation contract.

## 8. Remaining risks

1. How much structured type information TS 7 stable exposes is `unconfirmed`. M0 tests symbol / type queries on fixtures; unanswered queries stay `Unknown`.
2. Branches the analyzer misses can also be missing from cell coverage. From M1, runtime branch lists are compared and out-of-denominator branches are reported separately.
3. GPUI capture and semantic-tree access are `unconfirmed`. M2 tests both on a pippip screen; a captured cell whose semantic assertions cannot be checked stays `unverified`.
