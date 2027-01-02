# dui architecture

English | [简体中文](../zh-CN/architecture.md) | [한국어](../ko/architecture.md)

Read the [runtime contract](roadmap.md) first. This file defines crate boundaries, constraints and verification. See the [domain model](domain-model.md) and [supported inputs](supported-frameworks.md).

<a id="rust-policy"></a>

**Use Rust for every internal implementation that Rust can handle.** This includes product code, runtime behavior, adapters, developer tools, generators, verification, tests and fixtures. Use Rust compiled to WebAssembly where feasible. Prefer generated bindings. When the host or official toolchain requires another language, keep only the entry point and value transfer there. Explain the requirement in the PR. Existing non-Rust code remains a migration target. Port everything that is needed on any platform, even if the code gets longer, and delete unused code instead of porting it (decided 2026-12-30). Verify equivalent results before retiring it and test known discrepancies against the platform. The developer's application still runs its own build output.

Run `cargo run --locked -p dui-check -- rust-policy origin/main` to compare the current commit with the base. The PR check rejects new `.mjs` paths, including renames. A change that removes `.mjs` files must move the logic directly to Rust and cannot add executable `.mts` files. Type declarations (`.d.mts`) are allowed. Moving logic into an existing TypeScript file does not count as a migration. Reviewers still check whether a host binding is necessary and whether the logic belongs in Rust.

After `npm ci --prefix fixtures/toggle`, run `npm run check:capture` to verify the production and instrumented Vite builds and route discovery. The Rust driver compiles the adapters with the repository’s TypeScript compiler before loading the generated imports. Run `cargo test --locked -p dui-check --example vite-probes` to check pending timers with the real browser runtime in the Node VM.

<a id="web-dependencies"></a>

**Implement Web behavior in Rust by default (decided 2026-12-28).** Keep existing dependencies. Routine Web API work needs no search for external alternatives. dui owns Web API bindings and behavior, DOM and event lifecycles, state transitions, CSS interpretation and conversion to the model, layout and the rendering model, build and hot reload integration, determinism and execution control.

Consider a new dependency only for an independent component that would be exceptionally costly to implement and maintain and has standardized inputs and outputs. Examples include GPU and shader processing, font shaping, codecs, internationalization and JavaScript engines. A GPU backend may perform drawing operations while dui owns the WebGL and WebGPU bindings, state, validation, errors and readback behavior.

Adopt a dependency only when its maintainers provide reliable support and integration, upgrades and compatibility work will cost less over time than maintaining our own implementation. Link dated evidence in the PR, such as supported releases or maintenance branches, responses to major bugs and security issues, and toolchain and platform compatibility. Popularity or a single recent commit is insufficient. Apply no fixed recency cutoff. If support is weak, evidence is missing or local maintenance is easier, implement in Rust.

When proposing a dependency, document the boundary and cost, measure performance and check [clean-room provenance](../../CONTRIBUTING.md#2-clean-room-rule) and [direct and transitive licenses](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation). Preserve fixed inputs, isolation, network blocking, resource limits, browserless defaults and the single-binary goal without external Node. Verify behavior through the shipped CLI and independent browsers. [Full Web acceptance](roadmap.md#web-qualification) still applies. A library or demo cannot establish support. These examples grant no approval or license exception.

<a id="layout-text-data"></a>

**Layout text data.** The [Rust generator](../../tools/check/examples/text-data/main.rs) checks each input against its [pinned digest](../../tools/check/examples/text-data/pins.rs). `dui-layout` reads the packed word dictionaries and hyphenation patterns under `rules/text`. Only the generator can download these inputs. To verify local copies, put the original `<script>dict.txt` and `hyph-<name>.tex` files in `DIR` and run both commands below. Omit `--from DIR` to fetch the pinned files over HTTPS. Omit `--check` to regenerate the selected group and its license notices after validation.

```sh
cargo run --locked -p dui-check --example text-data -- words --from DIR --check
cargo run --locked -p dui-check --example text-data -- hyphenation --from DIR --check
```

[Module boundaries and versions](modules.md)

<a id="engine-boundaries"></a>

**Reusable engine boundaries** ([implementation order](roadmap.md#web-implementation-order), [#2180](https://github.com/de-novo/dui/issues/2180)). Today, `dui-core` owns pure decisions and versioned data, `dui-ports` defines the integration interfaces, `dui-css` resolves style and `dui-layout` computes geometry. The Web worker still uses Node and jsdom alongside Rust rules compiled to Wasm. The following contracts guide migration. Extract a tested Rust module when a real screen needs it. Create a crate only when an independent consumer or dependency boundary warrants one.

| Responsibility | Contract |
|---|---|
| JS execution | Run the supplied build under a budget. Report completion, failure or cancellation for that revision. |
| DOM and events | Retain live nodes, callback identity, focus and event queues in the runtime. Expose observations and their origins as values. |
| Resources and state | Supply time, random seed, input actions, recorded responses and scoped storage through replaceable runtime bindings. Keep defaults deterministic, network blocked and resources bounded. |
| CSS | Resolve compiled declarations against observed facts. Carry missing values and provenance forward. |
| Layout and text | Produce shared box geometry, line breaks and text positions from model inputs and explicit metrics. |
| Rendering | Paint the versioned model at the supplied positions. Report unsupported drawing separately. |

The existing `Host` port represents the developer’s build or server. Runtime bindings stay inside the adapter. Keep `TypeOracle`, `Host` and `Renderer`, the one-way dependencies in §6 and one `dui` binary. Keep candidate extraction, exploration policy, cards and reports outside the live engine. A future browser or editor could reuse the same contracts. This decision adds no new runtime mode.

Start with controlled inputs and their provenance ([#1753](https://github.com/de-novo/dui/issues/1753)). Convert execution observations into replayable transitions ([#2043](https://github.com/de-novo/dui/issues/2043)). Reject superseded results before publishing a revision ([#1931](https://github.com/de-novo/dui/issues/1931)). Compare incremental updates with a clean run of the same revision and inputs, including state identity, evidence, geometry and painted result. Test each boundary in isolation and in the shipped path. Record input size, elapsed time, peak memory and work repeated per update. Keep unmeasured stages explicit.

[State extraction and replay](state-machine.md) defines the shared model, exploration rules and acceptance cases.

## 1. Style: Functional Core + Imperative Shell

dui is one Rust binary. Finding, combining, and judging states is done by **pure functions over immutable data** (the functional core). Asking official compilers, starting dev builds, driving browsers, reading files, and talking to the AI over CLI / MCP is done by **thin code at the edges** (the imperative shell).

Rules for the core (`dui-core`):

- **Zero I/O**: no file system, network, process, environment, clock, or randomness.
- **Zero async**: no `async fn`, no runtime, no futures in its API.
- **Same input, same output**: every function is deterministic. Inputs that come from the world (source snapshot, compiler answers, render observations, AI-inferred facts) are passed in as values.

Effects are pushed to the edges: the shell (`dui-app`) runs them through port traits and feeds the results back to the core as plain values.

```mermaid
flowchart LR
  AI[AI agent] -->|CLI / MCP| CLI[dui<br/>composition root]
  H[Human] -->|views, comments| Canvas[GPUI viewer<br/>adapters/render-gpui, apps/desktop]
  Canvas -->|cell comments| CLI
  CLI --> App[dui-app<br/>imperative shell]
  App -->|values in, values out| Core[dui-core<br/>pure functional core]
  App -->|calls| Ports[dui-ports<br/>TypeOracle / Host / Renderer]
  Ports -.implemented by.-> Adapters[CLI and adapter crates]
  Adapters -->|official compilers, dev servers, browsers| World[(outside world)]
```

On the default path the CLI runs built web modules in a bounded worker. Browser capture is an explicit verification operation. Both paths retain source and state identity.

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

- **`TypeOracle`** asks the project's own official compiler (same exact version) for symbols and types. Each answer carries its query ID and `Known | Unknown(reason)`. The AST finds candidates; the compiler decides types; AI only fills gaps and is recorded as `Inferred`. For TypeScript this is a semantic overlay on the syntax extraction, never a replacement: the syntax path stays complete for projects without a working compiler. The official TypeScript 7 API is used only behind this port. The adapter resolves `sync` and `ast` from the installed package's `exports` map, accepting the stable 7.1 subpaths and the 7.0 `unstable/` subpaths, and feature-detects exports and methods without invoking lazy prototype getters. A persistent compiler service is allowed only during `dui open`/hot reload under a memory cap ([RFC §12](https://github.com/de-novo/dui/blob/33208a58fedeb9f14931c2b1e2dc2177e41d93f2/docs/en/rfc-compiler-first-typescript.md#12-decision)). The production adapter batches at most 1024 non-internal slot/prop locations per map or reload. It asks the checker by position rather than walking every project AST; broad binding spans are interpreted from their source range, and a whole-props object position is resolved to the named prop through the checker. `dui map` starts and drops that batch in one shot; `dui open` may reuse the service across snapshot updates. The service memory cap defaults to 1024 MiB (`DUI_TS_ORACLE_MEMORY_MB`) and its operation timeout to 120 seconds (`DUI_TS_ORACLE_TIMEOUT_MS`). Exceeding the cap, a failed health check, a timeout, a crash, or a missing export is unavailable evidence: the service is dropped and syntax facts remain authoritative.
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
- **Lints**: `unwrap_used` and `wildcard_enum_match_arm` are not allowed in product code. [6.2](#62-automated-checks-ci-fails-on-any-violation) says where CI enforces this. The wildcard lint protects our internal enums; a match on a foreign `#[non_exhaustive]` enum at a port boundary may use a local `#[expect(clippy::wildcard_enum_match_arm, reason = "…")]`.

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
| Concrete adapters inside `dui-app` | Shell becomes stack-aware | Wire adapters only in `dui` |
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

The renderer consumes the versioned model and shared geometry. Only GPUI supplies the default viewer. Platform hosts provide optional comparisons.

## 4. Finalized decisions (2026-11-20)

| Topic | Decision | Reason |
|---|---|---|
| Rule packs | Versioned small JSON schema. No ast-grep YAML syntax layer | Matching is on compiler-resolved symbols and types, not syntax shapes |
| Chromium for golden renders | Golden CI pins an **exact stable build**. Normal runs record the Chromium version used | Separates browser changes from app changes. Golden runs also fix OS, fonts, clock, randomness, and animations; update PRs review the diffs |
| SwiftUI screen discovery (decided 2026-11-25, revised 2026-11-27) | The default path uses syntax only and runs on any OS. Joining a compiler index from an official macOS build remains an optional accuracy upgrade; it is not required for a card to appear. Declarations, not captures, follow the [roadmap rules](roadmap.md#swiftui-screen-discovery) | A screen map should appear without Xcode or a simulator. Types from the compiler can refine edges later, but syntax is enough for structure and most destinations |
| HTML screen snapshots (decided 2026-11-26, revised 2026-11-27) | A web capture may still save a script-free HTML snapshot next to the PNG and record fidelity. The snapshot is verification evidence, not the default card and not the intermediate for Figma export or code edits. The default map uses the versioned model and the approximate renderer. Native captures keep PNGs only | A copy of a real render is useful when comparing pixels. It still requires running the app, so it does not belong on the default path |
| Render server (decided 2026-11-27, moved to the verification track) | A long-lived official-engine render server is optional pixel verification, not the default map. When used, it is a job dispatcher for `--capture`, `dui run`, and later other surfaces. The default `dui map` and `dui open` do not start a browser | Default mapping must stay fast, platform-independent, and light on memory. Parallel official-engine work still helps optional verification |
| Browserless execution of built server output (decided 2026-12-07) | When a framework build emits a server request handler but no prerendered client HTML shell, dui may execute that built handler in process in the bounded browserless worker, then hydrate and settle the returned document through the unchanged client execution path. The helper contract is generic: build output root, built server entry, request URL and selected state in; status, headers, HTML and diagnostics out. Framework-specific code only locates the emitted entry/handler. No server process, listening socket, network, browser or emulator starts; the build closure is read-only and writes are temporary. Wrong routes, non-HTML/error responses and undeclared server inputs are not accepted ([#875](https://github.com/de-novo/dui/issues/875), [#905](https://github.com/de-novo/dui/issues/905)) | Server rendering is already part of the built application artifact. Invoking its emitted request handler is exact execution, while reimplementing templates or framework data flow in dui would be simulation. The confinement boundary remains the browserless worker rather than a server |
| Browserless execution of built JS (decided 2026-12-04, amends the default map pipeline) | On the web, the concrete element tree for a selected state comes from executing the app's own built client JS in dui's sandboxed runtime: a JS engine and a minimal DOM, fixed clock, seeded randomness, no network, a memory cap and a timeout. Fetches and resource loads answer only from the selected `sourceInputs` state or environment; unknown requests stay pending. Event handlers run only when a state explicitly selects an interaction. Static analysis still enumerates screens, states, branches, slots and item schemas, keeps source provenance, scopes hot reload, and remains the full path for stacks that cannot run without a simulator. Layout and drawing stay with dui-layout and the renderers. No browser, emulator or app server starts | Simulating runtime computation with syntax rules was an open-ended chase: class lists, package components, settled data and environment-dependent UI all needed new rules, and the measured gaps were exactly those computations. The app's own code computes them exactly. The memory-heavy-renderer ban is unchanged ([#762](https://github.com/de-novo/dui/issues/762)) |
| Built server output execution (decided 2026-12-07, extends browserless execution) | If a production build has a server request handler for a route but no prerendered HTML document, the explicit execute path may invoke that emitted handler in process in the confined worker and feed only the returned HTML into the unchanged client execution. The generic host contract is `{ build output root, built server entry, request URL, state }` → `{ status, headers, html, diagnostics }`; framework-specific code is limited to locating the emitted entry/handler and official compiled route matcher from framework build manifests. The OS-level launcher uses Node permissions: reads limited to the build output and declared dependency closure, writes limited to the worker temporary directory, no child processes, workers, addons or WASI, and a scrubbed environment. JS-level blocking of network and process builtins is a second layer. No server process, listening socket or network access is created; timeout, memory and output caps are unchanged. Request-time inputs come from the selected state, mocked/type-derived inputs keep `mock` provenance, and unknown inputs reject the document with explicit unresolved diagnostics | Dynamic server-rendered routes otherwise fall back to static syntax even though the project build already contains the exact route computation. Running the emitted handler is evidence execution, not a reimplemented framework renderer, and it preserves the Never rule ([#905](https://github.com/de-novo/dui/issues/905)) |
| Browserless execution default swap (decided 2026-12-05) | Source-model cards in `dui open` paint the static expansion immediately. The embedded viewer then schedules browserless execution in the background with bounded parallelism, swaps in the executed expansion only when it succeeds for the current hot-reload revision, and otherwise keeps a static expansion labelled `execution-failed (reason)`. Every card states the shown result and provenance. `--no-execute` keeps the static-only path. The worker remains Node plus jsdom with no network, browser, emulator or app server, a timeout and the 512 MB cap | Interactive use cannot wait for an uncached exact-tree expansion, but static output is measurably worse where execution is available. Static-first display preserves responsiveness while successful execution improves the same card without hiding failure or mixing provenance silently ([#795](https://github.com/de-novo/dui/issues/795)) |
| Style and design tokens (decided 2026-11-27, web input rescoped 2026-12-05, scope widened 2026-12-18) | The model's style vocabulary is the union of on-screen concepts across supported platforms (web CSS, Android, iOS, Flutter and desktop toolkits), not their common subset. It started from spacing, color, typography, radius, size and layout. Each property is defined once by its on-screen meaning, and a token layer keeps token names for later Figma variables. Each adapter converts its platform's proven style evidence into these properties. A concept that only one platform has still gets a model property, unless a search found [no use](roadmap.md#evidence-of-use) of it. A renderer that cannot draw it reports it as unsupported. `unmodeledStyle` holds winning declarations the model cannot express yet. It is a tracked gap ([#1490](https://github.com/de-novo/dui/issues/1490)), and no renderer or viewer applies its raw text. Concepts and conversions come from specification and official API data, never per-app or per-property special cases ([#1491](https://github.com/de-novo/dui/issues/1491)). On the web, that evidence is compiled/built CSS plus runtime values proven by executing the app's built client JS under #762. No styling library's source, palette, class-token meaning, parser or special case is a supported input. Runtime CSS-in-JS remains runtime evidence or unresolved | Approximate rendering and Figma export need proven style evidence, not browser fallbacks. Unproven styles stay placeholders. Renderers and the viewer read only the model, so anything it cannot express can never be shown |
| Language adapters | Discover source locations, possible states and navigation. Obtain runtime facts from supported builds or hosts. | A source declaration alone cannot prove a rendered state. |
| Rendering | GPUI consumes versioned model data and shared geometry on desktop and WebAssembly. Keep capability checks for each entry. | Platform captures are independent evidence. |
| Rust migration target (decided 2026-12-25) | Apply the [Rust implementation rule](#rust-policy). Keep tools in crates separate from the shipped `dui`. Any unavoidable handwritten JavaScript entry point uses TypeScript. Add no `.mjs` file. Node keeps running the web app's own JavaScript. A DOM in Rust replaces jsdom in independently verified steps (decided 2026-12-30, [#2749](https://github.com/de-novo/dui/issues/2749)). It is off by default. Making it the default and removing jsdom each need the maintainer's approval. Embedding V8 is parked ([#2037](https://github.com/de-novo/dui/issues/2037)). | One language for the model, converters, renderer and the tools that prove them. A converter that only our tools can call does not serve a real project |
| Build and hot reload target (decided 2026-12-25) | dui shows the result of the build or hot reload that the developer already runs. After a save it takes the new result and redraws the affected screens and states, all of them and not only the one open in the app. Web: the JavaScript modules and compiled CSS that the running dev server emits, or the build output when no server runs. No bundler gets an adapter: dui loads the served page as any web client does, by the web standards (HTML, modules, CSS, fetch, WebSocket), so the server's own update client delivers each change. Compiled CSS from a dev server counts as built CSS. Flutter, Android and Compose, Apple: the output of the platform's official build and hot reload. dui connects only to a local server or process that the developer started and starts no browser, emulator or simulator itself. The source reading runs beside it: it lists screens, states and code locations, and shows a first picture until the result arrives. Style facts from every platform become the model in the pure crate `dui-native-map`, whose foundation knows no platform. Order: web, Flutter, then the others. Missing data is declared or sample data and labelled so, and unknown values stay unresolved. For each platform, what its hot reload gives to another process is proven first ([#1495](https://github.com/de-novo/dui/issues/1495)) | The developer wants to see how the change looks. The build result already holds the computed look. The converted styles and measured controls exist to draw it |

<a id="5-monorepo-layout"></a>

## 5. Workspace

Use the root Cargo manifest for workspace members and each crate manifest for dependencies. The CLI package is `dui`. The native viewer lives in `apps/desktop`, the GPUI renderer and web entry in `adapters/render-gpui`. Development checks live under `tools/`. Existing Node-based tools and workers still need the locked npm dependencies. See [migration gates](roadmap.md).

## 6. Dependency direction and enforcement

### 6.1 Direction

Inspect the active workspace with `cargo tree --locked -p dui -e normal`. The CLI wires implementations. Keep adapters independent. The native converter depends on the core and still needs a production input path. Check the viewer manifests separately because they build outside this workspace.

Maintainer decision (2026-12-05): dui follows the computer language, like a browser. Expansion language precedence is explicit CLI `--language`, authoritative input-state `environment.language` (including explicit `null`), the operating system's preferred UI language, then unknown. Reading the OS is imperative-shell behavior in the CLI and is injectable in tests; the functional core receives only the resolved language and records provenance (`cli`, `state`, `os`, or `unknown`) without I/O or guessing.

Maintainer decision (2026-12-03): `dui-css` is a core-level shared library, not an adapter. The TypeScript and static HTML web adapters must use one CSS parser and cascade-evidence implementation because otherwise every CSS improvement diverges between web inputs. JSX/TSX or HTML source evidence remains in the language adapters. Build-output discovery, file reading and the bounded remote stylesheet and font intake (`dui-built-css::remote`, [#935](https://github.com/de-novo/dui/issues/935)) live in the imperative `dui-built-css` shell crate so non-Rust web extractors can receive the same evidence; evaluation of the versioned cascade evidence remains in `dui-expand`.

Maintainer decision (2026-12-03): `dui-layout` is the shared platform-neutral layout library. It is pure, depends only on `dui-core` in the workspace, and converts the expanded model plus viewport into a node-id-keyed box tree. Renderers paint those boxes and pass in platform text measurement through a narrow trait; this is not a new port. The phase-1 engine evaluation and rollout are in [layout](layout.md).

### 6.2 Automated checks (CI fails on any violation)

1. **Lints** (job `style-lints` of `Source style`): Clippy checks every crate of the workspace with its tests and examples, and every warning fails. `unwrap_used` is denied in all product code, and `iter_over_hash_type` in `dui-core`. `wildcard_enum_match_arm` is denied in the crates whose root names it. Not enforced yet: this lint in the crates of [#2996](https://github.com/de-novo/dui/issues/2996), and any lint in the separate Cargo workspaces such as `apps/desktop` and `adapters/render-gpui`. The job uses a written-down Rust version, which a pull request raises. Locally, run `cargo clippy --locked --workspace -- -D warnings -D clippy::unwrap_used` and `cargo clippy --locked --workspace --all-targets -- -D warnings`.
2. **Core purity** (`npm run check:deps`): the sources of `dui-core` must not name `std::fs`, `std::io`, `std::net`, `std::process`, `std::env`, `SystemTime`, `Instant::now`, `thread_rng` or `rand::`, also not in unit tests. The check reads the text, so it does not see a call through another crate.
3. **Dependency graph** (`npm run check:deps`, reading `cargo metadata`):
   - `dui-core` has no workspace dependencies and no async / I/O crates (e.g. async runtimes, HTTP, process, file-watching crates) — checked against an allowlist of pure crates;
   - `dui-css` depends only on `dui-core` inside the workspace, has only pure parsing/hashing direct dependencies, and uses no filesystem, network, process, environment, clock, or randomness APIs. Its feature `sheets`, on by default, reads whole style sheets with tree-sitter, which is C code. Without the feature, the crate has only the rules for values, properties, selectors and conditions, and it builds for `wasm32-unknown-unknown`;
   - `dui-dom` depends only on `dui-core` and on `dui-css` without its feature `sheets`, has no other direct dependency, and follows the same purity rule. It holds the web document that a JavaScript engine drives through a caller-supplied trait. Only a developer build of the document worker uses it;
   - `dui-loopback` depends on nothing inside the workspace;
   - `dui-remote-cache` depends on nothing inside the workspace. It holds the cached bodies of remote resources and has no network client, so that a program which only shows a saved run links none;
   - `dui-chromium` depends on nothing inside the workspace. It finds, starts and commands a Chromium. Only the opt-in captures of the CLI and the development checks call it, never the default path;
   - `dui-built-css` depends only on `dui-core`, `dui-css` and `dui-remote-cache` inside the workspace; it is the imperative filesystem shell for built stylesheet evidence and does not replace the pure parser;
   - `dui-layout` depends only on `dui-core` inside the workspace, has only pure layout/serialization direct dependencies, and uses no filesystem, network, process, environment, clock, or randomness APIs. Text measurement is a caller-supplied trait, not a fourth port; see [layout](layout.md);
   - `dui-layout-reads` depends only on `dui-core`, `dui-css` and `dui-layout` inside the workspace, has no other direct dependency than `serde_json`, and follows the same purity rule. It receives the cascade's decisions as plain input and does not know expansion or execution;
   - `dui-ports` depends only on `dui-core` inside the workspace;
   - each adapter depends only on `dui-ports` / `dui-core` inside the workspace; language adapters may additionally depend on `dui-css` and `dui-built-css`;
   - `dui-app` depends on no adapter;
   - the `dui` package produces the product CLI. Tool binaries are separate.
   - every dependency of a workspace crate inherits its version with `workspace = true`, in all three dependency kinds and in target tables. A notation that the check cannot read fails.
4. **Licenses** (`npm run check:licenses`, decided 2026-12-18, [#1502](https://github.com/de-novo/dui/issues/1502), [#1503](https://github.com/de-novo/dui/issues/1503)): the check reads `cargo metadata --filter-platform` for every committed Cargo workspace outside `fixtures/` and `examples/` across each platform dui or its renderers build for (macOS, Linux and Windows on x86_64 and aarch64, plus `wasm32-unknown-unknown`), and every installed production and development package in every committed `package-lock.json` outside `fixtures/` and `examples/`. Direct and transitive dependencies must be MIT, Apache-2.0, BSD-2-Clause / BSD-3-Clause, ISC, Zlib, Unicode-3.0, CC0-1.0 or 0BSD. Rust exceptions, only for unmodified crates.io copies: `option-ext` (MPL-2.0), reached at runtime through `dirs-sys` by GPUI font loading and gpui-kit assets; and `cbindgen` (MPL-2.0), a GPUI build script dependency that must not be reachable at runtime. An unused required exception fails the check. npm exceptions, only for unmodified npmjs registry copies: build-only `lightningcss` (MPL-2.0) and its official platform binaries (`lightningcss-*`) may be installed transitively as dev dependencies by Vite and Tailwind to process CSS, and are checked to stay absent from runtime dependencies, browser assets, `crates/dui/build.rs`, and release archives (`tools/check/examples/release/archive.rs`); and `lru-cache` (BlueOak-1.0.0), a transitive dev dependency of `jsdom` scoped to the root lockfile. All other dependencies follow the allowlist. The same build-only rule covers the unmodified BlueOak-1.0.0 packages `sax`, `lru-cache` and `common-ancestor-path`, transitive development dependencies of the Astro build in `site/` (decided 2026-12-24). `site/` replaces the optional `sharp` with an empty local package because `sharp` installs LGPL binaries.
5. **Generated support evidence**. Run `npm run support:matrix -- --check`. Regenerate with `npm run support:matrix` after a rule change and review the diff.
6. **Fixtures**: every `stacks.toml` entry has a fixture and reviewed snapshots.
7. **Web and tooling sources**: Oxlint checks TypeScript, React hooks and JSX accessibility. Oxfmt checks TypeScript and CSS formatting. Local and PR checks use `npm run check:style`. Apply formatting with `npm run format`.
8. **Rust workspace tests** (`Rust workspace tests` workflow): when a Rust crate or any repository input its build scripts, `include_str!`/`include_bytes!` or tests read changes (`Cargo.toml`, `Cargo.lock`, `crates/**`, `adapters/**`, `fixtures/**`, `packages/**`, `rules/**`, `schemas/**`, `stacks.toml`, `package.json`, `package-lock.json`, or the workflow itself), an `ubuntu-latest` job installs Node.js and the root and `fixtures/large-router` npm dependencies (`npm ci`, `npm ci --prefix fixtures/large-router`), then runs the tests of the workspace in five jobs side by side: three that each run a third of the `browserless_expand_cli` tests, dealt out in turn from the binary's own list, one for the other targets of the `dui` crate, and one for every other crate. Together they run what `cargo test --locked --workspace` runs, and a check of that name is green only when all of them are. Because `dui` depends on the other workspace crates, the full-workspace run covers every test target of the `dui` crate whenever any workspace crate changes. Rust build artifacts are cached with `Swatinem/rust-cache`, and each job has a 30-minute timeout. On `main` this workflow and `Source style` run together in one round (`.github/workflows/main.yml`), for every push and without path filters, so both results belong to one commit. A round is never cancelled by a merge; of the pushes that wait, only the newest runs. The jobs that sum up the parts run on pull requests only: on `main` a failed part makes the whole round red, and a skipped summary there says nothing. While a pull request is a draft, one job takes the place of the five: it tests the crates that the draft changes, without `browserless_expand_cli`, and lists what it did not test. See [workflow §7](workflow.md#7-pull-requests).
9. **Example tests**: `cargo test --workspace` builds examples without running their tests. `npm run check:style` therefore fails when a workspace example contains `#[test]` and `.github/workflows/style.yml` has no `cargo test --locked -p PACKAGE --example NAME` line for it. Run `cargo run --locked -p dui-check -- example-tests` for this check alone. A command counts only without test filters, or with one of the two reviewed filters listed in `tools/check/src/example_tests.rs`. The check does not read step conditions, test files outside an `examples` folder or separate Cargo workspaces such as `adapters/render-gpui`. Tests that need a browser, SDK or other host stay `#[ignore = "reason"]`.
10. **Desktop viewer** (`Desktop viewer` workflow): `apps/desktop` is a Cargo workspace of its own, so the Rust workspace tests do not compile it. When its files, a crate it depends on or a file these compile in changes, an `ubuntu-latest` job compiles it with its tests and runs them without a display. Mesa draws the pictures that some of the tests read, with a color emoji font for the emoji in them. The paths are listed in `.github/workflows/desktop.yml`: extend them when the desktop gets a new dependency or includes a new file.
11. **GPUI renderer** (`GPUI renderer adapter` workflow): `adapters/render-gpui` is a Cargo workspace of its own too. When its files, a crate it depends on or a file that these or its tests read changes, an `ubuntu-latest` job runs its tests and type-checks the web viewer for `wasm32-unknown-unknown`. The paths are listed in `.github/workflows/render-gpui.yml`: extend them when it gets a new dependency or reads a new file.

### 6.3 Project-owned design audit

The Rust example `cli-cases` checks real CLI output in separate temporary projects. Run `npm run check:design-audit` to compare captured nodes against the project spec and exercise checker failures. The related commands `npm run check:box-model`, `npm run check:settle`, `npm run check:query-params` and `npm run check:audit` use the same harness. For the last two, install the toggle fixture with `npm ci --prefix fixtures/toggle`. The audit also needs a built viewer in `DUI_GPUI_WEB_DIR` and Chrome in `DUI_CHROMIUM`.

The npm scripts `check:android`, `check:ios`, `check:tui`, `check:p2-rules`, `check:tsx-model`, `check:large-router` and `check:html-model` run other cases of `cli-cases` without a browser. `check:electron`, `check:universal-web`, `check:branch-diff`, `check:reliability`, `check:vite7`, `check:map-mocks`, `check:real-api`, `check:ui-sdk-primitives`, `check:radix-nextjs`, `check:auth-pr-diff`, `check:m1`, `check:i18n`, `check:transitions`, `check:fact-overlays` also need Chrome. `check:comments`, `check:diff`, `check:example`, `check:viewer`, `check:viewer-renders` and `check:map-thumbnails` need Chrome and a built viewer in `DUI_GPUI_WEB_DIR`. `check:browserless-map`, `check:hot-reload` and `check:source-inputs` need no browser, only a built viewer in `DUI_GPUI_WEB_DIR`. `check:jsx-locals`, `check:field-shape`, `check:state-attributes`, `check:factory-defaults`, `check:svg-card-geometry`, `check:shadow-host-boundaries` and `check:astro-hot-reload` open that viewer in Chrome. `check:desktop-search` needs Chrome and also builds `apps/desktop`. `check:swift-map` needs macOS with Xcode. Eleven cases have no npm script: `cargo run --locked -p dui-check --example cli-cases -- web-frameworks ASTRO_DIR` builds four framework apps and captures them in Chrome, and `-- compose` taps a switch on the disposable Android emulator in `ANDROID_SERIAL`. `-- map-url` maps running servers in Chrome, and `-- project-hot-reload --binary DUI --project DIR --entry FILE --edit-file FILE --token TEXT` times source edits of any project. `-- responsive-preview` changes breakpoints under a live renderer in Chrome, after `npm ci --prefix fixtures/replay`, and `-- native-map-viewer ARCHIVE` opens an archive of a native source map in the viewer. `-- viewer-links` follows the links of a large router with keys, clicks and taps. `-- viewer-at-rest` checks that an untouched map finishes its cards and stops drawing. `-- quickstart INSTALLED DEVELOPMENT` follows the README with two `dui` programs. `-- source-preview-map` needs Swift 6 and Kotlin 2 and opens component previews in the viewer. `-- native-map T3CODE ORCA COMPASS` maps three pinned apps from their source.

The macOS workflow runs `cargo run --quiet --locked -p dui-check -- swift-map-summary MAP GRAPH_COPY` on the pinned iOS example. Set `HA_IOS_COMMIT` to the pinned revision and `GITHUB_STEP_SUMMARY` to a private file. The check records diagnostics and copies the graph before judging discovery. The migration branch keeps both files on the runner and skips both artifact uploads. Xcode supplies the index. Screen verification requires separate simulator evidence.

`npm run check:component-preview` needs Swift 6, Kotlin 2 and a JDK, and no browser. It maps the preview fixtures and presses their switches in the stored states. `npm run capture:component` followed by `-- DIR` captures the Kotlin fixture, built with Jetpack Compose, on the disposable Android emulator in `ANDROID_SERIAL` and writes the picture and its origin to a new folder.

The CLI runs project code only when the caller explicitly supplies a trusted manifest with `dui audit RUN_DIR --design MANIFEST`. Add these fields to the capture manifest.

```json
{ "designSpec": "./tokens.json", "plugins": ["./token-check.mjs"] }
```

Paths resolve inside the manifest directory. Rust reads the manifest and the saved report. For each verified cell with a non-empty render tree it runs each plugin once, in manifest order, with that directory as the working directory. The CLI starts Node.js only for a resolved `.mjs` plugin. Other executables run directly and may have their own runtime requirements. Plugins have the caller's local permissions. Each receives one JSON object on stdin and writes one JSON object to stdout. The combined stdout and stderr limit is 8 MiB per invocation.

- Input fields are `version` (1), `index` (zero-based cell position), `path`, `width`, `state`, `locale`, `scenario`, `renderTree`, `keyboard`, `dismissal` and `designSpec`. `keyboard` is the Tab walk of a web screen, recorded only when the manifest sets `"keyboardEvidence": true` or `DUI_KEYBOARD_EVIDENCE=1` because it costs a browser round trip per focus stop: the keyboard targets, each focus stop with whether a focus indicator is painted, and whether the walk returned to its start. `dismissal` records whether a trusted Escape closed an overlay and returned focus to its trigger. A header trigger with the same label and rectangle is opened once per width by each capture browser in a run. Later screens reuse that overlay, including its `dismissal`, marked `"probe": "reused"`. In a Vite project the compiler finds dialogs instead, and nothing is clicked. A Radix `Dialog`/`AlertDialog`/`Popover` root, a React Native `Modal`, a native `<dialog open={…}>`, or a component with an `open`/`isOpen` prop becomes an `overlay` fact. The host passes that prop through the probe, so a capture can set the dialog open. Each dialog the first screen renders gets one open state per run. Its capture becomes the `<path>#overlay:<slug>` node with the fact's source location, `overlay.method: "compiler"`. Runtime trigger probing is used only for projects without compiler facts (`static`, `url` and `command` hosts). The report's `overlayDiscovery` says which method ran and how many dialogs were declared, rendered and captured. Either is `null` without that evidence. The spec contains its configured `path` and `content`, parsed as JSON for `.json` files or read as UTF-8 text for files such as `DESIGN.md`.
- Output contains `findings` and optionally `unverified`, a list of reasons. Each finding carries `rule`, `severity` (`info`, `warning`, or `error`), `nodeId`, `rect`, `summary`, `measured`, `expected` and an optional `specRef`. The node ID and rectangle must match the same captured node.
- The coverage report gains a `designAudit` object with cell locations and plugin paths. A clean check returns 0. Any finding or missing evidence returns 5. Invalid configuration returns 2. A failed plugin, malformed response or 30-second plugin timeout returns 3.

The [reference checker](../../examples/design-audit/token-check.mjs) reads its tag, computed-style property and token from the [project spec](../../examples/design-audit/tokens.json). It accepts computed-style strings and six-digit sRGB hex colors.

```sh
dui run examples/design-audit examples/design-audit/dui.json ./capture
dui audit ./capture --design examples/design-audit/dui.json
```

Run the [executable plugin test](../../crates/dui/tests/design_audit_cli.rs) with `cargo test --locked -p dui --test design_audit_cli`. It builds a Rust checker, clears `PATH` for the CLI and checks the plugin calls, reports and exit codes.
