# dui roadmap · Reviewing an app as a UI map

English · [한국어](../ko/roadmap.md) · [简体中文](../zh-CN/roadmap.md)

## Goal

dui aims to let product planners, designers and QA reviewers see the screen a user will see and see it update as soon as the code changes. Reviewing the shipping code directly shortens the handoff from design through implementation to QA and gives teams faster feedback on AI-generated changes.

<a id="never"></a>

**Never.** The default path for `dui map`, `dui open`, hot reload, and drawing cards must not launch Chromium or any other memory-heavy renderer: no headless browser, no live browser session, and no emulator or simulator. Heavy renderers are allowed only as explicit opt-in pixel verification (`--capture`, `dui run`, or a render machine). They are never a fallback that fills cards. This rule is also in [AGENTS.md](../../AGENTS.md#never) and [Architecture §3](architecture.md#never-default-path).

**Current focus.** Close the loop: generate the map from code, and write UI edits back into that code (the code-based canvas work planned for v0.3.0). Broader platform coverage and packaging can wait. The default path is source parsing (AST) to a versioned model to dui's own approximate renderer, with no browser or platform build required ([decision](architecture.md#4-finalized-decisions-2026-11-20)). Optional capture stays available for pixel verification.

[2026-12-12 · #1036](https://github.com/de-novo/dui/issues/1036) Preview one literal from the source map, apply it explicitly, then rebuild the map from disk to prove persistence. Live `save` archives evidence only.

dui maps the screens an app actually renders so a reviewer can follow a task from start to finish. Screens are the landmarks. Each screen opens into its states and viewport widths. A connection records the action that leads to another screen or state.

**A review should answer a concrete question.** After cancelling an order on a phone, where does the user land? The reviewer follows the path from order details through confirmation, opens the result at mobile width and records what feels unclear. An agent fixes the code. The reviewer returns to the same point on the map and compares the two worktrees.

Capture a pickup board with `dui map .`, inspect its dialog, compare a heading change and open the same run on the native desktop. [Run the Dispatch example](../../examples/dispatch/README.md)

## v0.0.1 · Capture baseline complete

Chromium renders the app with its project types and mock data. The local gallery shows captured states at each width, and the history viewer compares snapshots under `~/.dui/` by project, branch and worktree. The npmgraph example starts at one URL, discovers the search screen and produces four verified cells across two widths. [Reproduce the example](../../examples/npmgraph/README.md)

The M0 review screen passed at 375, 768 and 1280 px. Five states produced 15 verified cells and 15 distinct PNGs. The checks covered a local dialog state, the intercepted response body and the production client and server bundles. All 15 cell IDs remained in the report when Chromium disconnected.

A verified cell establishes that the observed state passed its checks. The reviewer judges whether the layout, wording and next action make sense. The roadmap below builds the map and the review workflow on that evidence.

## v0.0.2

**Open the map, then inspect a live state.** Start with one node per discovered screen. Expand a node to see its states and widths, then open the one that needs attention. On a screen with two menus, an agent can open one, check its contents and close it while the other menu keeps its state.

[Web viewer stack and interaction rules](design-v0.md#web-viewer) · [Web viewer architecture](web-viewer.md)

| Work | Acceptance evidence |
| --- | --- |
| [Screen map](https://github.com/de-novo/dui/issues/7) | On npmgraph, show two screens with two widths each. Preserve the selection when moving between overview and live inspection. Mark the discovered home link with its source. |
| [Typed element states](https://github.com/de-novo/dui/issues/1) | Test a boolean and an enum. CLI and MCP return the owner, instance, source, type, current value and editability. An ambiguous element or invalid value returns a reason and leaves state intact. |
| [Live rendering](https://github.com/de-novo/dui/issues/2) | Start the host and browser once. Set and reset a value in the running app. Check both the value read back and the visible DOM or accessibility result. |
| [Edit speed and capture](https://github.com/de-novo/dui/issues/3) | Measure 30 warm edits from request acceptance to a verified visible update. Report p50 and p95 in milliseconds, cold startup separately, and zero host rebuilds or browser restarts during the edits. Save a chosen state with its evidence under `~/.dui/`. |
| [Domain model](https://github.com/de-novo/dui/issues/9) | Document each entity's ID, fields and mutability with a diagram. Core types live in `dui-core` with no storage dependency and cover the map, saved captures, cache and comments. |
| [SQLite storage](https://github.com/de-novo/dui/issues/10) | Store metadata in SQLite through Drizzle migrations, keep images as content-addressed files and import existing `~/.dui/` history without loss. Keep the schema portable to a future remote Postgres server; sync through the API. |
| [Locale capture](https://github.com/de-novo/dui/issues/12) | Capture each screen in every supported language and flag missing translations and overflowing text. |
| [M1 coverage](https://github.com/de-novo/dui/issues/4) | Run the existing deterministic planning and coverage gates. Compare CLI and MCP results and report missing evidence for each unverified cell. [M1 gates](architecture.md#7-m0-and-m1-gates) |

The first benchmark establishes the latency baseline on a recorded machine and fixture. A cross-project latency target remains open.

## v0.0.3

**Native screens on the map.** Render one real GPUI screen at a known width with two typed states. Reuse the same inspect, set, read-back and reset contract. Record the OS, renderer and toolchain with the images. A matching value and independent semantic evidence are required for verification. Missing semantic evidence leaves the cell unverified. A missing render environment produces an unrenderable cell with its reason.

Baseline verified on `fixtures/gpui-kit` (`gpui-kit 0.10.0`, `gpui-pre 0.3.12`, `rustc 1.100.0`, macOS Metal offscreen renderer at 480 px, `elementTreeAvailable: true` via AccessKit / `TestQueryExt`; missing-render-env path reports `unrenderable` with `no-render-env`). Reproduce with `npm run check:gpui`. Live native session round-trip verified through the shared `dui live` / MCP `live` contract across 30 warm edits (**3.65 ms p50 / 4.23 ms p95**, 0 host rebuilds, 0 native restarts, independent second view instance state preserved, missing semantic evidence reported as `unverified` with `missing-semantic-evidence`). Reproduce with `npm run check:gpui-live`.

Implementation · [#5](https://github.com/de-novo/dui/issues/5) · [#6](https://github.com/de-novo/dui/issues/6)

**Render only what changed.** Reuse cells whose inputs are unchanged and store each image once ([cache](https://github.com/de-novo/dui/issues/8)). Compare two captures by listing only the changed cells ([diff](https://github.com/de-novo/dui/issues/11)).

## Later milestones

Existing paths include local web URLs, native route discovery and captures on selected runtimes. The [capability table](supported-frameworks.md) records their scope. Additional platforms and packaging follow the goal above. Prebuilt binaries and Homebrew ([#176](https://github.com/de-novo/dui/issues/176)) wait until the product is stable. The next step that does serve the goal is writing UI edits back into the code (v0.3.0).

| Version | Outcome |
| --- | --- |
| v0.0.4 | Follow an action from one screen or state to the next. Each edge shows whether it was extracted from code, inferred, or verified by replay. Replay from the initial state and check the destination before marking the edge verified ([#31](https://github.com/de-novo/dui/issues/31), `dui transitions` / MCP `transitions`, `npm run check:transitions`). |
| v0.0.5 | Open the project map in the GPUI and gpui-kit desktop viewer (`apps/desktop`, `dui desktop`, [#40](https://github.com/de-novo/dui/issues/40), `npm run check:desktop`). Attach a comment to a screen, state, width or transition. An agent reads the location through MCP. The reviewer reopens it on the updated worktree and compares before and after ([#38](https://github.com/de-novo/dui/issues/38), `dui comment` / MCP `comment_*` / viewer `/api/comments`, `npm run check:comments`). |
| v0.0.6 | Audit the map on the reference screens against the 99% coverage goal. Publish verified and renderable cell counts, missing branches and reasons for gaps. Keep unresolved review comments visible alongside the evidence ([#44](https://github.com/de-novo/dui/issues/44), `dui audit` / MCP `audit` / viewer `/api/audit`, `npm run check:audit`). |
| v0.0.7 | Priority 2 declarative rule packs (Zustand 5, Redux Toolkit 2, Jotai 3, XState 5, React Hook Form 7, valibot 1, React Router 8, TanStack Start 1), optional `hybrid`/`live` real-API mode with read-only mutation guard, branch-name diff (`dui diff --base main`), loop-free multi-hop BFS with dynamic ID collapsing (`/orders/:id`), greedy pairwise covering array, `<select>` real option discovery, visual-change witness verification, 2D canvas inline diff (`Elements` render-tree diff with lazy `Pixel` fallback), and `linksTo` edges on all captures ([#56](https://github.com/de-novo/dui/issues/56), [#63](https://github.com/de-novo/dui/issues/63), [#66](https://github.com/de-novo/dui/issues/66), [#70](https://github.com/de-novo/dui/issues/70), [#74](https://github.com/de-novo/dui/issues/74), [#76](https://github.com/de-novo/dui/issues/76), [#80](https://github.com/de-novo/dui/issues/80), [#82](https://github.com/de-novo/dui/issues/82), [#84](https://github.com/de-novo/dui/issues/84), [#86](https://github.com/de-novo/dui/issues/86), [#88](https://github.com/de-novo/dui/issues/88)). |
| v0.0.8 | **Multi-surface platform architecture & Universal Web + TUI.** Formalize `SurfaceRegistry`, `NoopOracle`, and the unified `RenderNodeSnapshot` IR so every surface shares one `CaptureEngine` pipeline without duplicating caching, SQLite, diffing, or canvas review ([#99](https://github.com/de-novo/dui/issues/99)). Ship the Universal Web Host (`static` / `url` / `command`, [#100](https://github.com/de-novo/dui/issues/100)) for any HTML/JS app and the Universal TUI Adapter (`pty` + VT100 cell grid -> `RenderNodeSnapshot` + monospace PNG, [#101](https://github.com/de-novo/dui/issues/101)). |
| v0.0.9 | **Android, Desktop, Design-Defect Detection & DevTools Element Inspector.** Add the Android adapter (`adb screencap` + `uiautomator`/Semantics -> `RenderNodeSnapshot`, [#102](https://github.com/de-novo/dui/issues/102)), Electron 45 host + GPUI AccessKit render-tree diff ([#103](https://github.com/de-novo/dui/issues/103)), Radix UI / shadcn rule packs + Next.js 16 host ([#104](https://github.com/de-novo/dui/issues/104)), multi-tab parallel capture + automatic design-defect & a11y lint over `renderTree` (overflow, overlap, clipping, contrast, touch target size, spacing/alignment drift — shown visually on the canvas for humans and as structured JSON via CLI/MCP for AI, [#105](https://github.com/de-novo/dui/issues/105)), and the DevTools-style element inspector with box-model measurements (width, height, margin, padding, gap, spacing redlines, [#106](https://github.com/de-novo/dui/issues/106)). |
| v0.1.0 | **Cross-platform Mobile Capture & Compiler-Oracle Foundations.** Add iOS Simulator (`xcrun simctl` + XCUI) capture, universal authenticated sessions (`storageState.json` / `POST authFlow`), PR Markdown diff output, React Native / Expo Router / Ink `tsc` rule packs, shared compiler-oracle IR, and `dui toolchains` probing 6 official compilers (`tsc`, `rustc`, `go`, `swiftc`, `kotlinc`, `dart`). |
| v0.2.0 | **Universal Routing Tree, Full-Page True-Aspect Nodes, Modal Auto-Capture & Fact-Only Core.** Capture full-page screen heights (including nested app-shell scroll containers) and size canvas/desktop nodes to each screen's real aspect ratio without cropping or overlap ([#147](https://github.com/de-novo/dui/issues/147)), discover framework-agnostic navigation trees via WAI-ARIA disclosure expansion + official compiler route registries with zero-config `dui scan` & multi-host `dui map` ([#149](https://github.com/de-novo/dui/issues/149), [#153](https://github.com/de-novo/dui/issues/153)), align GPUI desktop UX with native macOS `TitleBar` and obstacle-free gutter edge routing ([#155](https://github.com/de-novo/dui/issues/155), [#159](https://github.com/de-novo/dui/issues/159)), auto-discover and capture modals/dialogs/drawers via WAI-ARIA as child overlay nodes ([#157](https://github.com/de-novo/dui/issues/157)), and remove hardcoded global design-defect heuristics and premature iframe live-mount so `dui` reports strictly objective rendering evidence ([#163](https://github.com/de-novo/dui/issues/163), [#169](https://github.com/de-novo/dui/issues/169)). |
| v0.3.0 | **Pluggable Design-System Conformance (`DESIGN.md` / Plugins) & Code-Based Canvas Rendering.** Keep `dui-core` strictly fact-only while adding an opt-in plugin architecture in `dui.json` so projects can attach their own `DESIGN.md`, W3C Design Tokens, or custom checker plugins ([#167](https://github.com/de-novo/dui/issues/167)). The default picture of the canvas is dui's approximate renderer of the versioned model, not a bitmap capture. That renderer is a minimal TypeScript/DOM implementation behind a small interface, so it can be replaced. Web styles come only from the app's compiled CSS ([compile level](#compile-level)). |

<a id="default-pipeline"></a>

**Default pipeline (decided 2026-11-27).** The goal is a map of screens and their relations, not a live demo of business logic. The default path must run on any OS and must not depend on a particular render engine. Source is parsed into an abstract syntax tree, reassembled into a versioned JSON model, and drawn by dui's own approximate renderer. The model holds screens, components and their props, navigation edges, code locations, data slots, declared state and the UI branches that depend on it, item schemas, field-to-UI bindings, neutral style properties, and a token layer that keeps token names (for later Figma variables). Values that are only known at runtime stay placeholders. The reviewer can change slot, state, and list-count values in the UI without running handlers or talking to a network. Saved value sets can later become Figma variants.

<a id="compile-level"></a>

**Compile level (locked 2026-11-30).** v0.3.0 continues at compile level only. Compile level covers the app's own TypeScript and bundler compile, the production web build, CSS compilation, and the emitted JS, CSS, HTML and SVG artifacts. Web styles come only from the CSS the app build actually emitted, or from `--built-css` pointing at that artifact. Class names are matched against selectors in that compiled CSS. Library-specific style, class-name and icon parsers are removed ([#530](https://github.com/de-novo/dui/issues/530)), and so are source-CSS paths (`@apply`, `@theme`, `@utility`, and source `styles.css` or `globals.css` read as the built sheet). No replacement parser is written for another library, for source CSS, or for a new special case. When compiled CSS is missing, the style stays unresolved. The docs carry this rule through [#529](https://github.com/de-novo/dui/issues/529). The default picture stays dui's own renderer, capture stays opt-in verification, and the model stays schema version 1. The three production screens and the 66 ms hot-reload goal are verified in [#502](https://github.com/de-novo/dui/issues/502).

<a id="execute-built-js"></a>

**Execute built server output for server-rendered routes (decided 2026-12-07, extends the 2026-12-04 execute decision).** When the client build has no usable HTML shell but the framework emitted a server request handler, dui may invoke that emitted handler in process inside the same browserless worker family and feed the returned HTML into client execution. This starts no application server or listening socket. The built output closure stays read-only, writes stay temporary, network access stays denied/declared-only, and nonmatching routes or unresolved request inputs are rejected with explicit `execution-*` reasons ([#875](https://github.com/de-novo/dui/issues/875), [#905](https://github.com/de-novo/dui/issues/905)).

**Execute built JS, don't simulate (decided 2026-12-04).** This amends the default pipeline above. On the web, values that only the running code computes come from executing the app's own built client JS under the selected state. These include class lists, package components, conditional UI, settled data from declared responses, and the language. The execution happens in dui's browserless, sandboxed, deterministic runtime. They are no longer re-implemented as syntax rules. The runtime starts no browser, emulator, network or app server, and it has a memory cap and a timeout. Static analysis still provides the state space and provenance. Values that need real layout measurement, and states the runtime cannot reach, stay placeholders. Simulator-bound native stacks keep static analysis ([#762](https://github.com/de-novo/dui/issues/762)).

**Static and dynamic on every stack (decided 2026-12-18).** Static analysis from official compilers, parsers and build output gives the state space and provenance. Execution gives the concrete tree for a selected state. Native stacks aim for execution too, through an official toolchain host that needs no simulator or emulator and runs under the same sandbox limits. Until such a host is verified for a platform, that platform stays static ([#1495](https://github.com/de-novo/dui/issues/1495)).

**Built server output may render the initial document (decided 2026-12-07, extends the execute decision).** When a framework build emits a server request handler but no prerendered HTML for a dynamic route, `dui expand --execute` may invoke that built handler in the same browserless worker model and use the returned document as input to client execution. The helper contract is framework-neutral: build output root, built server entry, request URL, and selected state in; status, headers, HTML, and diagnostics out. Framework adapters only locate the emitted entry, handler metadata, and official compiled route matcher in framework build manifests. The worker starts no server process and opens no listening socket or network connection. Node's permission boundary allows reads only in the build output and declared dependency closure, writes only in the worker temporary directory, and no child processes, workers, addons, or WASI; the environment is scrubbed, and the existing timeout, memory, and output caps apply. Cookies, headers, search parameters, session values, and server fetches must come from the selected state. Mocked or type-derived values keep `mock` provenance; unknown inputs stay unresolved with a reason. dui does not reimplement a framework renderer ([#905](https://github.com/de-novo/dui/issues/905)).

A new language needs one adapter that maps that language onto this model: layout elements, declared state and data, navigation, and style syntax. The model, the approximate renderer, hot reload, and Figma export are reused.

The engine targets accurate primitive rendering. The fixed web inventory diagnoses changes to the shared engine. Evaluate Taffy or Yoga for layout, a CSS parser and cascade library under the dependency policy, and a real font engine for measurement. Ship changes by engine. Each engine PR records before/after fidelity and visible reload counts, median and p95, with desktop and mobile comparisons. Then compare pinned applications and SwiftUI and Compose examples against their platform references.

dui’s platform-independent build and hot reload system translates source into a shared model without requiring a Vite or Next.js development server. Thin framework adapters translate into boxes, layout, text, styles and images. The engine aims to draw these primitives as users see them. Compare them with Chrome on the web and with the actual platform on native targets. Record raw differences first, then propose tolerances. Unknown inputs retain their source and unresolved status.

<a id="swappable-renderers"></a>

**Renderers are swappable.** The durable asset is the AST extraction and the versioned model. A renderer only reads that model and contains no model or business logic, so it can be replaced without changing the extractors or the schema.

**Style and design tokens.** The model's style properties are defined by on-screen meaning. Since 2026-12-18 they cover the union of style concepts across supported platforms, not only the concepts every platform shares ([#1491](https://github.com/de-novo/dui/issues/1491)). The set started from spacing, color, typography, radius, size and layout. Each adapter maps its own style syntax onto them and keeps token names in the token layer. Coverage per concept, input platform and renderer is tracked in a generated support matrix ([#1490](https://github.com/de-novo/dui/issues/1490)).

- Proven source facts, inline styles, and standard CSS declarations map directly.
- On the web, style values come only from compiled or built CSS artifacts. Source CSS is not the built sheet.
- Runtime class lists and other runtime-computed values come from executing the app's built client JS in the browserless runtime under #762. No styling library receives a parser, palette, or special case; unproven values stay unresolved.

Unresolved styles stay placeholders. They must not be filled by launching a browser.

Capture, HTML snapshots, live browser sessions, and simulator or emulator recordings are kept as optional pixel verification. They are no longer the default map, a fallback that fills cards, or the intermediate for Figma export or code edits. The first language is TypeScript/TSX, then Swift with syntax only (any OS). A compiler index or type checker is an optional accuracy upgrade, not a requirement for a card to appear.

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

**Phases toward the default pipeline.**

| Phase | When | Goal | Exit criterion |
| --- | --- | --- | --- |
| 1. Schema | v0.2.x | Freeze a versioned JSON model for screens, components, edges, code locations, slots, declared state and branches, item schemas, field-to-UI bindings, neutral style properties (spacing, color, typography, radius, size, layout), and a token layer that keeps token names. | One example validates against the schema, including style properties and token names. Done: [source model, schema version 1](source-model.md). |
| 2. Browserless default map | v0.2.x | `dui map` and `dui open` no longer start a browser by default. `--capture` and `dui run` stay for verification. | A browserless CI run shows screens and edges, and existing capture checks still pass. On the same example, measure end-to-end map time for the capture path and the AST path, both cold and incremental, and record the numbers. The AST default must be clearly faster. Do not publish target times before that measurement. |
| 3. AST extractors | v0.2.x–v0.3.0 | Extract the model from source. First TypeScript/TSX, then Swift syntax only, on any OS. A type checker or compiler index is optional. Each adapter maps layout, state, navigation, and style onto the model. On the web, style comes from the app's compiled CSS ([compile level](#compile-level)). | Extract every fixed [web JSX/CSS basics fixture](https://github.com/de-novo/dui/issues/441) through the default browserless AST path and record model assertions per fixture. |
| 4. Approximate renderer | v0.3.0 | Draw cards from the model only, including its style properties, with a minimal TypeScript/DOM renderer behind a small renderer interface. Label them as approximate. Put no model or business logic in the renderer. | Measure the model-only card against Chrome at 1440×920 and 390×844. A fixture passes when every required probe passes at both sizes. Publish the full-suite pass rate and propose a target after the first baseline. Chrome runs only for verification. |
| 5. Hot reload | v0.3.0 | Watch files (in the same spirit as Vite), re-parse only what changed, patch only affected model nodes, and redraw with the approximate renderer. Track the import graph so screens that depend on a changed file update too. No app rebuild and no browser. | Measure from completed file write to the first frame showing the expected change on the affected card. Report median, p95 and missed updates at both sizes alongside visual fidelity. |
| 6. Slots, state, and lists | v0.3.0 | Toggle slot values, declared state, and list counts (0, 1, many) in the UI. Auto-generate mock items from the item schema. Hidden or unknown types stay placeholders. | Toggling `isOpen` or list count changes the picture with no network and no handlers. Saved value sets persist. |
| 7. Optional render machine | v0.3.x | A common verification job: surface, cell, state, size in; frame, render tree, and fidelity out. Issues about a long-lived render server and concurrent browser work ([#343](https://github.com/de-novo/dui/issues/343), [#344](https://github.com/de-novo/dui/issues/344)) belong on this track, not the default map. | Fidelity is recorded when a job runs. Default map CI stays browserless. |
| 8. Figma export | after v0.3.0 | Build frames and variants from the model only. Token names map to Figma variables when possible. | A read-only export needs no snapshot. |
| 9. GPUI viewer | shipped 2026-12-20 ([#1493](https://github.com/de-novo/dui/issues/1493), [#1494](https://github.com/de-novo/dui/issues/1494), [#1611](https://github.com/de-novo/dui/issues/1611)); headless PNG tracked separately | One GPUI application is the whole viewer (map, cards, sidebars, inspector), native on desktop (`dui desktop` in `apps/desktop`) and single-threaded WebAssembly in the browser (`adapters/render-gpui`, decided 2026-12-18, [#1493](https://github.com/de-novo/dui/issues/1493)). It paints model content only at `dui-layout` geometry and text positions. | Switch gates: GPUI 0.3 upgrade with the license check passing; a single-threaded stable-Rust web build served without COOP/COEP headers; one model drawn on desktop and web with the pixel difference recorded; bundle size, tab memory and first-frame time on a 40-card map recorded against the React viewer; keyboard access, focus, Korean IME, text selection and find, accessibility (DOM overlay if needed), themes and both viewports verified; headless PNG output. 2026-12-20 spike result: steps 1–5 pass and step 6 (headless PNG) is not met; the interactive viewer switch is shipped on `main` (`dui.sh/demo/`, landing pages `site/index.html`, `site/ko.html`, `site/zh-CN.html`, `dui open`, release binaries with `DUI_EMBED_GPUI_WASM=1` omitting `apps/canvas`, `DUI_SKIP_CANVAS=1`, `dui desktop` rendering `expanded-model.json` via `dui-layout` multi-root geometry and the GPUI painter, and `.github/workflows/gpui-viewer.yml` running the 11-script GPUI WebAssembly viewer verification suite), with `apps/canvas` deprecated as an opt-in compatibility fallback and step 6 (headless PNG) tracked separately ([result](#gpui-spike-result)). App boundary (decided 2026-12-20, [#1611](https://github.com/de-novo/dui/issues/1611)): see [GPUI app boundary](#gpui-app-boundary). |

**Phase 2 measurement (2026-11-27).** `dui map --build-dir` on one laptop, release build, end to end, each run twice in the same home ([#368](https://github.com/de-novo/dui/issues/368)). A second run of an explicit target renders every cell again, so the capture path gains nothing from it. True incremental updates after a file change belong to phase 5.

| Example | Browserless default, first / second run | `--capture`, first / second run |
| --- | --- | --- |
| Synthetic static site, 301 pages, 602 cells | 2.3 s / 2.4 s | 312 s / 325 s |
| dui's site, 4 pages, 8 cells | 0.23 s / 0.19 s | 11.3 s / 9.9 s |

**TSX source maps ([#405](https://github.com/de-novo/dui/issues/405)).** End-to-end milliseconds, fresh / reused dui home, debug build on Apple M1 Pro. OS caches were retained. The fixture row gives medians of seven runs per condition. The other rows give one run per condition.

| Project | AST (ms) | HTML (ms) | `--capture` (ms) | Screens / directed relations in AST, HTML and capture order |
| --- | ---: | ---: | ---: | --- |
| Runnable source-model fixture | 28.7 / 21.1 | 37.7 / 26.7 | 6312 / 434 | 2/2 · 1/0 · 2/2 |
| dui canvas | 144 / 112 | 72 / 57 | 4219 / 2822 | 0/0 · 1/0 · 1/0 |
| Synthetic 33-route app | 421 / 402 | 305 / 302 | 48297 / 44951 | 33/1089 · 33/1056 · 33/1056 |

The fixture adds a Vite runtime and static orders. Its built HTML contains only the SPA shell. Warm capture restored four cached cells. After a TSX text edit the cache also returned stale evidence, so this measures unchanged-input retrieval. The canvas AST read 35 files and 37 components but could not resolve its conditional root. The synthetic build exposes every route through static links. Its shared navigation produces 33 self-links that only the AST graph retains. Explicit build-directory capture rendered all cells again on the warm runs (2 canvas, 66 synthetic).

**Out of scope for the default path.** Running business logic, calling APIs, or reproducing exact native or web pixels. Those stay on the verification track.

**Pixel verification and the render server (optional, v0.3.x).** A long-lived official-engine render server is optional pixel verification, not the default map ([decision](architecture.md#4-finalized-decisions-2026-11-20)). The default `dui map` and `dui open` do not start a browser. When used, the server is a job dispatcher for `--capture`, `dui run`, and later other surfaces. Work described in [#343](https://github.com/de-novo/dui/issues/343) and [#344](https://github.com/de-novo/dui/issues/344) belongs on this track. It can still grow out of the shared live session owner ([#333](https://github.com/de-novo/dui/issues/333)), but only behind an explicit opt-in.

**dui approximate renderer (v0.3.0).** The default picture of the code-based canvas is dui's approximate renderer of the versioned model, including style properties. It is a minimal TypeScript/DOM implementation that only reads the frozen model, with no model or business logic inside the renderer, and it sits behind a small renderer interface so it can be replaced. It needs no browser and no platform build. Frames are labeled as approximate. Matching official-engine frames for optional fidelity remains research on the verification track; until then, those frames are verification evidence, not the default card.

**Figma export (after v0.3.0).** After the code-based canvas loop is in place, export the screen map into Figma as a read-only view generated from the code. The code stays the single source of truth. Edits made in Figma are not written back; syncing those edits into the code would split the source again and is not a goal for now.

1. **Screens as frames.** Export screens from a `dui map` run into Figma: turn the versioned model (layout, text, and style properties) into editable layers, one frame per screen, so the map is immediately visible in Figma. Token names in the model map to Figma variables when possible.
2. **Components and variants.** Read component information from the code (for example a React component and its props), render the relevant prop combinations, and create Figma component sets with those props mapped to variant properties. Place the matching elements on each screen as instances of those components.

Open questions include which prop combinations to render when the set grows large, how to capture states such as hover, disabled, and focus, and whether colors and typography should map to Figma variables or styles.

The first proof of concept uses a few obora design-system components (Button, Input, Badge) and a couple of obora screens.

**GPUI viewer (decided 2026-12-18, revising the 2026-11-27 GPUI canvas trial).** One GPUI application is the whole viewer: map, cards, sidebars and inspector. The same code runs natively on desktop and as WebAssembly in the browser. In-app search, selection and shortcuts are built once and shared by desktop and web. This is an application the user opens, not a headless browser, and it does not change the [Never](#never) rule for the default map path ([#1493](https://github.com/de-novo/dui/issues/1493)).

The 2026-11-27 preconditions have moved. GPUI now lives in its own repository as version 0.3.0 under Apache-2.0. Its web backend draws with WebGPU and falls back to WebGL2. A single-threaded web build on stable Rust exists, so a static host such as GitHub Pages needs no cross-origin isolation headers. Headless rendering exists, so cell proofs and CLI images need no screen capture. Still to verify, in the spike ([#1494](https://github.com/de-novo/dui/issues/1494)):
- Whether the web backend exposes an accessibility tree. If it does not, a DOM overlay covers accessibility, text selection and find.
- Fonts must be bundled.
- Whether the web backend supports more than one canvas window. The 2026-11-27 review found a single window.
- Bundle size and tab memory must be measured against the React viewer. A published reference is Zed's Delta web bundle, about 23 MB; that is not a dui measurement or a target.

<a id="gpui-spike-result"></a>
**GPUI spike result (recorded 2026-12-20, [#1494](https://github.com/de-novo/dui/issues/1494)).** Evidence: [GPUI renderer](render-gpui.md#viewer-switch-gates), [render evidence](../../adapters/render-gpui/evidence/render-evidence.md) and [map viewer measurements](../../adapters/render-gpui/evidence/map-viewer.md).

| Step | Result |
|---|---|
| 1. Upgrade | Pass. `gpui 0.3.0` + `gpui_platform 0.3.0`, and the license audit passes. The cell-proof inventory was 377 supported before and after the upgrade. 349 of those 377 strict proofs passed under both GPUI 0.2 and 0.3. |
| 2. Web build | Pass. Single-threaded stable-Rust WebAssembly: one unshared memory, `crossOriginIsolated=false`, served with no COOP or COEP headers. WebGPU is the default and the WebGL2 fallback is exercised. |
| 3. Model-only drawing | Pass on geometry. Cards are painted only at `dui-layout` boxes and text positions. WebGPU and WebGL2 differ only in text antialiasing: 837 pixels, 0.254% at 390×844 and 0.063% at 1440×920. A desktop-to-web pixel difference is not recorded because desktop captures use a 2× backing scale. |
| 4. Many cards | Measured. On the 40-card City Guide, the first frame is 316 ms at 1440×920 and 278 ms at 390×844. Initial resources are 7,283,805 gzip bytes, 5,457,305 of them WASM; the React viewer's built assets are 352,727. The WASM linear memory is about 31–34 MB. React first-frame time and memory on the same map were not measured. |
| 5. Viewer gates | Pass at 1440×920 and 390×844 for keyboard and focus, Korean IME (search and comments), text selection and copy, find, the accessibility DOM overlay, light and dark themes, `?view=compare` deep links, and live `dui open` comments. |
| 6. Headless image | Not met. GPUI 0.3 offers headless capture only behind its `test-support` feature, which would add test and benchmark dependencies to the adapter lockfile. CLI images and cell proofs keep the real-window capture path. |

**Recommendation: Go** to switch the interactive viewer surfaces (`dui open` and `dui.sh/demo/`) to the GPUI application, with step 6 tracked separately. Steps 1–5 pass, and no viewer path needs a headless PNG. The costs are the larger first download and the missing React memory and first-frame comparison. CLI PNG output stays on its current path until a headless renderer exists without test-only dependencies.

**Shipped status (2026-12-20, [#1611](https://github.com/de-novo/dui/issues/1611)).** The single GPUI viewer is shipped on `main`: `dui.sh/demo/` runs the single-threaded GPUI WebAssembly viewer (`adapters/render-gpui`), the landing pages (`site/index.html`, `site/ko.html`, `site/zh-CN.html`) display real GPUI captures, `dui open` serves GPUI WebAssembly by default when available, release binaries (`DUI_EMBED_GPUI_WASM=1`) embed only GPUI WebAssembly and skip building and embedding `apps/canvas` (`DUI_SKIP_CANVAS=1` also omits Canvas), `dui desktop` (`apps/desktop`) renders `expanded-model.json` using the shared `dui-layout` multi-root geometry and GPUI painter, and [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml) runs the 11-script GPUI WebAssembly viewer verification suite on pull requests. Legacy `apps/canvas` is deprecated and kept only as an opt-in compatibility fallback while remaining references are retired. Headless GPUI PNG output (step 6) remains tracked as a separate follow-up.

GPUI paints model content at the geometry and text positions that `dui-layout` computes. It never lays model content out again, because its web backend measures text through the browser canvas and its macOS backend through the platform text engine. Per-platform toolkit renderers stay optional verification columns.

<a id="gpui-app-boundary"></a>
**GPUI app boundary (decided 2026-12-20, [#1611](https://github.com/de-novo/dui/issues/1611)).** Only the static `dui.sh` landing and documentation pages stay static HTML: `site/index.html`, `site/ko.html`, `site/zh-CN.html`, `site/architecture.html`, `site/cli.html` and `site/examples.html`. Every interactive dui feature runs on the single GPUI application (native on desktop, single-threaded WebAssembly in the browser) and paints directly from the versioned source model at `dui-layout` geometry. That covers the `dui.sh/demo/` showcases, `dui open`, `dui desktop` cards, the 2D screen map, state, slot and width switching, the element inspector, diff and comparison, comments, and search. Deprecated and replaced targets:
- The legacy HTML approximate renderer in `apps/canvas` (`ApproximateModelFrame.tsx`, `directCss.ts`) and the React/DOM map around it (omitted from release binaries built with `DUI_EMBED_GPUI_WASM=1` and from `DUI_SKIP_CANVAS=1` builds; kept only as an opt-in compatibility fallback while remaining references are retired).
- Default captured-PNG cards: `CaptureCard.tsx`, the earlier PNG `RenderImage` cards in the desktop viewer, and the PNG archives of the Pages demo.

`--capture` PNGs stay only as optional pixel-verification evidence and never fill a default card. Headless GPUI PNG output (step 6 of [#1494](https://github.com/de-novo/dui/issues/1494)) remains tracked as a separate follow-up; the single-viewer decision is [#1493](https://github.com/de-novo/dui/issues/1493).

**Hosting direction.** A Sentry-like model is under consideration: the core CLI (`dui map`, diff, local rendering, and JSON export) would stay open source, while a later hosted service could store CI uploads with code-location mapping, show screen comparisons on each pull request, sync with the Figma plugin, and link design comments back to the code, with team access. This is a direction to explore, not a commitment.

**Portable source preview (experimental).** From a checkout with Node 26 and Swift 6 or Kotlin 2/JDK, run one of the commands below on trusted local source. The exporter compiles and runs the selected entry against portable layout, text and Boolean-switch primitives. The standalone HTML replays the observed transitions offline. It labels the result as a source preview. Native appearance, platform services and runtime verification require a separate native run.

The prototype takes one self-contained file and a parameterless entry. State must be deterministic, Boolean and declared in a stable order. It explores up to 32 reachable states and 16 switches per state. Unsupported APIs or exceeded limits fail the export. The standalone HTML opens in a browser. Project-declared entries also open in the [screen map](web-viewer.md#portable-source-map).

```sh
node scripts/source-preview.mts fixtures/source-preview/Settings.swift Settings swift.html
node scripts/source-preview.mts fixtures/source-preview/Settings.kt example.Settings compose.html
```

<a id="swiftui-screen-discovery"></a>
**SwiftUI screen discovery (experimental).** The default path finds SwiftUI screens from syntax alone and runs on any OS ([decision](architecture.md#4-finalized-decisions-2026-11-20)). Joining a compiler index from an official macOS build remains an optional accuracy upgrade; it is not required for a card to appear. Rules: an `App` scene root (`WindowGroup`, `DocumentGroup`) is the entry; `NavigationLink`, `.navigationDestination` (matched by value type) and `TabView` children are screens; `.sheet`, `.fullScreenCover` and `.popover` content are overlays. A SwiftUI view that UIKit shows through `UIHostingController(rootView:)` is a screen. `NavigationStack`, `NavigationView` and `Group` wrappers are looked through, and so are modifier chains and `#if` postfix blocks. A view type at a `NavigationStack` or `NavigationView` root is a screen. A reference to a project property or function (`root`, `view(for:)`) is followed into its body with the same rules. A destination chosen at runtime is marked dynamic with its condition or reported as a limitation. A card's path is `Target/File.swift#TypeName`. UIKit `UIViewController` subclasses are listed without edges in v1. Set `"scheme"` in `dui.json` when the project has more than one scheme. Check: `npm run check:swift-map`. Native images come from simulator recordings through `dui map attach` and stay unverified. Linux and Windows use the syntax-only default. The upstream fixture is [home-assistant/iOS](https://github.com/home-assistant/iOS) (Apache-2.0), pinned to a commit; [NetNewsWire](https://github.com/Ranchero-Software/NetNewsWire) (MIT) follows for UIKit edges.

## Multi-surface architecture & evolution

dui targets four surfaces—**Web**, **Desktop App**, **Mobile App (Android & iOS)**, and **TUI**—using one shared architecture designed to be equally effortless for **both humans and AI agents**, built on **objective rendering evidence** with pluggable design-system conformance:

1. **Three ports (`TypeOracle`, `Host`, `Renderer`)**: official compiler analysis when available (Level 2), or `NoopOracle` for universal capture on any app (Level 1).
2. **Unified `RenderNodeSnapshot` IR**: DOM, AccessKit, VT100 terminal cells, Android `uiautomator`/Semantics, and iOS `XCUI` trees all normalize into one platform-neutral scene graph carrying geometry, box model (`margin`, `padding`, `border`, `gap`), typography, colors, and attributes.
3. **Single template-method `CaptureEngine`**: caching, SQLite persistence, render-level diff, lazy pixel diff, visual-change witness verification, coverage audit, and CLI/MCP parity live once in the shared core/shell.
4. **Dual human + AI ergonomics**: humans scan the 2D canvas with instant visual highlights, box-model measurements, and diffs; AI reads the exact same `renderTree`, box metrics, diffs, and comment anchors as structured JSON via CLI/MCP without guessing from raw screenshots.
5. **Fact-only core → Pluggable design-system specs & code-based rendering**: `dui-core` never imposes hardcoded aesthetic opinions; teams opt into conformance checks against their own `DESIGN.md`, token definitions, or custom audit plugins (`v0.3.0`, [#167](https://github.com/de-novo/dui/issues/167)), while future canvas milestones move from bitmap screenshots to direct code-based rendering.

[GitHub milestones](https://github.com/de-novo/dui/milestones) · [Changelog](../../CHANGELOG.md)

The [Compose fixture](../../fixtures/android-compose) mounts two independent instances of the same settings row. The [emulator check](../../scripts/check-compose.mts) reads their names, bounds and checked states from fresh dui captures at 720 and 1080 px. It taps one row, checks its sibling, then taps again to verify reset. To reproduce, build dui, install the fixture debug APK on a disposable emulator, set `ANDROID_SERIAL`, and run `node scripts/check-compose.mts`. The [CI workflow](../../.github/workflows/android-compose.yml) includes the build and emulator commands.
