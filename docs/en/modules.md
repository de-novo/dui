# Module boundaries and versions

English | [简体中文](../zh-CN/modules.md) | [한국어](../ko/modules.md)

Each row names a responsibility. A crate can serve several rows. Follow the [dependency rules](architecture.md#engine-boundaries) and keep the three interfaces in `dui-ports` (`TypeOracle`, `Host`, `Renderer`). Create a crate only for an independent consumer or dependency boundary.

| Module | Implementation | Responsibility and test |
|---|---|---|
| Core | `dui-core`, `dui-expand` | Validate facts and expand models deterministically. Reject invalid references. |
| Source analysis | `dui-lang-html`, `dui-lang-typescript` | Extract candidates and locations. Test missing types and keep candidates distinct from observations. For TypeScript, Rust groups the first 2048 valid queries by file and restores caller metadata. It plans snapshot updates, maps UTF-8 and UTF-16 offsets, merges type-only spans over parser errors, and selects module resolutions and JSX origins. Rust converts checker answers into bounded value shapes, follows constant aliases, verifies JSON proofs and records storage and fetch facts. Only the project’s official compiler determines types. The Node host holds live snapshots and compiler objects, exposes their handles for one request, and supplies ECMAScript Unicode properties, locale ordering and process samples. Rust totals memory and enforces one deadline across each request. `dui scan` reads its facts in Rust too. Its host, `adapters/typescript/compiler-host.mts`, only holds the live compiler and answers calls by handle. After `npm ci`, run `cargo test --locked -p dui-lang-typescript --lib semantic_oracle` and `cargo test --locked -p dui-lang-typescript --test compiler_parse_resolve --test route_outlets`. [#2271](https://github.com/de-novo/dui/issues/2271) |
| Execution runtime | `dui-render-browserless`, `adapters/browserless-execute` | Own live DOM, events and queues. Test bounded execution, failure and cancellation. After a refused import, check that a new version of the same module restores the latest result. Other scripts retain their errors. Rust checks the response type and tracks unresolved imports. The host binds each exception to its generation. On Unix, the Rust CLI owns each worker in a separate process group. Check that killing the CLI ends a busy built server entry and a page whose server stops during startup within two seconds. When `TMPDIR` contains a symlink, the server worker’s `HOME` must resolve to the same physical path as its private write grant. Rust orders server timers by deadline and registration, pauses virtual time during host work and limits recurring callbacks. Node retains live callbacks, asynchronous contexts and codec hooks. Run `cargo test --locked -p dui-render-browserless --lib server` to check the rules and built entries. Both workers sample V8 across three host turns. Rust requests collection under pressure and on the last turn. Only a final heap plus external total above the cap fails the check. Both reports keep the first sample at the peak. When updates consume 50% of the space left at opening, the document worker waits for 2 seconds of quiet before restarting. At 75% it restarts immediately. Rust generates the four compression codec pairs. The host tracks pending writes and flushes so a timer between reads can still run. The server, document and optional reference capture use the same Rust rules for the initial time and seeded values. Each host keeps its own cursor and installs the native bindings. Rust writes the final method, headers, cookies, query replacements, provenance and recorded route matcher for both server interfaces. Node applies the built regular expression and binds the URL, request, response and streams. Rust prepares the construction contract and classifies declared server resources. An unanswered absolute URL still takes precedence over a pathname answer. Rust decides which paths, open flags and asset names stay inside the confined roots. Rust decodes source maps, decides which files the developer wrote and labels where each element came from. Node reads the files, and the host keeps the live elements. Node resolves links, loads the live exports and binds host I/O. Rust selects declared resource answers, checks request and GraphQL evidence, and bounds inline loads. A running page can request local build assets and scoped updates. An unanswered fetch never opens an external connection. Node binds live responses, signals and page events. |
| State machine | `dui-core::state_machine`, `dui-app::explorer` | Project transitions in core and schedule exploration in app. Replay divergent histories with identical screens. |
| Style engine | `dui-built-css`, `dui-css`, `dui-remote-cache` | Resolve compiled declarations. Test cascade winners and unresolved values. |
| Layout engine | `dui-layout`, `dui-layout-reads` | Compute geometry and text positions. Compare layout reads with a clean run. |
| Renderer | `adapters/render-gpui` | Paint model geometry without relayout. Compare pixels and report unsupported drawing. |
| Platform adapters | `dui-native-map`, `dui-loopback`, `adapters/native-map` | Translate native inputs or obtain local responses. Check provenance and host restrictions. |
| Browser connection | `dui-chromium` | Find, start and command a Chromium for opt-in captures and development checks. Test lost connections, partial answers and refused commands. |
| Viewer | `apps/desktop`, `adapters/render-gpui/src/viewer`, `crates/dui/src/viewer` | Manage selection and revisions. Verify latest paint on desktop and WebAssembly independently. |
| Storage | `dui-storage` | Persist runs and cache entries. Test upgrades and reopening old runs. |
| CLI / MCP | `dui`, `dui-app` | Wire adapters in the CLI and coordinate use cases in app. Check command and tool outputs. |
| Verification | `tools/check`, `tools/live-check` | Compare independent evidence. Test deliberate mismatches and stale results. |

Before running the measured look generators, run `npm run build:native-map` with the Rust `wasm32-unknown-unknown` target installed. The Rust `look-tools` example reads Apple probes, checks color tokens and infers tints. It builds the UIKit page dots, page indicator, refresh indicator, scrollbar and text cursor from the recorded measurements. It also builds UIKit segments, AppKit boxes, row selection, image frames, text areas, status items, sliders, progress bars and rings, and expands inactive colors and motion conditions in both tables. Rust also orders the UIKit panel builders, selects opaque system colors and builds alerts, action sheets, menus, popovers, dictionary and font panels, the paste button, the share sheet, the file picker and the document launch screen. Rust builds the remaining bottom sheet, color picker and text formatting entries, then applies measured split views, navigation backgrounds and phone and tablet tab styles. Rust also selects Apple control size overrides and assembles measured glyph layers. It derives AppKit shadow profiles, button states and color proofs, and builds UIKit row and stepper styles. Its TypeScript binding passes tables and measurements to Rust as JSON. The [`apple-looks`](../../crates/dui-native-map/examples/apple-looks.rs) example builds the whole UIKit and AppKit tables in Rust, including the merge of the iPhone and Mac Catalyst cases, the line heights and the shades of the tint. On a Mac it also draws the cases of the hosts with other tints and records the colors that change. It needs neither Node nor the Wasm build. Run `cargo run -p dui-native-map --example apple-looks -- uikit` to compare the generated table with the recorded one without writing it. The [`gtk-looks`](../../crates/dui-native-map/examples/gtk-looks.rs) example builds the `adwaita` and `gtk` tables the same way, and records what the GTK host measured: its facts, what its pictures show and the curves of the animations.

Rust builds the AppKit column browser, ruler and scrubber from the recorded probes. Run `cargo run -p dui-native-map --example apple-looks -- appkit` to compare the complete table without writing it.

The Rust AppKit builders derive disclosure marks, path arrows and rule editor buttons from the measured bounds. Tests compare the 13 glyphs with the recorded AppKit table.

The Rust `android-looks` example builds the Android framework controls, both Material Components designs (Material 3 and the one before it) and the look of Jetpack Compose from the recorded measurements. Run `cargo run -p dui-native-map --example android-looks --` with `android-views`, `android-material`, `android-material2` or `compose` to compare a table with the recorded one without writing it. The tests of the `native-map-tools` example run every platform converter against the recorded toolkit measurements. They call its Wasm build through one Node process, `adapters/native-map/widget-proofs.mts`. Build it with `npm run build:native-map`, then run `cargo test -p dui-native-map --example native-map-tools`.

Run `cargo run --locked -p dui-check -- borrowed-controls` to list controls inherited from a parent look. Add `--write` to refresh `scripts/platforms/borrowed-controls.json`. A newly unchecked control blocks the write. CI compares the entire inventory with the recorded file.

Run `cargo test --locked -p dui-check --example apple-proofs` to check the recorded symbol modes and AppKit and Catalyst metric lengths. The live comparison still needs the SDK evidence and the existing Node model converter.

The Rust `gpui-pictures platform` example compares what dui paints of platform controls with the recorded pictures of each host. It judges the texts, their colors and places, and writes what the pictures prove with `--proofs`. `--metric-lengths` replays lengths written in other units. `gpui-pictures sizes MODELS` checks the size an AppKit control takes by itself, on macOS only. The converters of native inputs still run in Node through `adapters/native-map/widget-proofs.mts`. Rust builds the trees for measured widget facts. The scripts in `adapters/render-gpui/scripts` still serve Android layout checks, recorded evidence, other platform scripts and Pages verification.

The Rust `motion-host` example records small measurements of Apple's own frameworks. On macOS with Xcode, run `cargo run --locked -p dui-check --example motion-host -- record NAME --write` with `copy-delay`, `tile-fade`, `glass-joins`, `continuous-corners`, `swiftui-shapes` or `appkit-frames` to refresh one fixture. `appkit-frames` writes without the flag. `uikit-names` compares the content table with UIKit and writes nothing.

For opt-in iOS panel references, run `cargo run --locked -p dui-check --example ios-panels -- capture` on macOS with Xcode. Set `DUI_SIMULATOR` to the UDID of an already booted simulator with English as its first language before capture. The Swift host presents UIKit panels. Run `cargo run --locked -p dui-check --example ios-panels -- measure` offline to replace the crops and update the iPhone and iPad tables. A missing light or dark picture keeps the previous measurement. The tables retain their historical source identifier.

Rust uses the recorded form and radio group frames to place titles, controls and card rows. Token fields measure each style against the plain text baseline at the same size.

Rust checks the recorded scroller orientation, knob position and opacity before generating the two axes. The stepper preserves the separate divider colors at each limit.

Rust derives list and section geometry from the four recorded styles. The tests compare separator positions, joined selections, sidebar ink and badge placement.

Rust uses the same column measurements for table headers and rows. Recorded checks include filling columns, outline indentation, selection joins and sort arrows.

Split panes and tab sidebars share the measured glass rim and shadow profile. The comparison also checks the separate shadow of the font panel.

The AppKit panel checks cover the find and replace rows, sheet sizes, font tools and the drawing commands of a critical alert.

Menu measurements determine shortcut columns, state marks, palette spacing and popover arrow placement. Off-center arrows remain an explicit measurement error.

The AppKit gauge reads the recorded tick sizes, tests both threshold directions and shares accessory shapes with the other Apple host.

Rust builds AppKit segmented controls, split buttons and tab views from shared size measurements. Recorded cases cover combo arrows, window lighting and page insets on each side.

The AppKit look builder derives drawer bevels, swipe actions and suggestion lists from the recorded cases. Compare the full table with `cargo run -p dui-native-map --example apple-looks -- appkit`.

Compare native renderer bounds from the repository root. Use `dui layout-boxes` for a model. The SwiftUI comparison reads files only and reports differences over 2 pixels. These diagnostics do not establish pixel fidelity.

```sh
dui layout-boxes MODEL.json --component ID --width 390 --height 844 --color-scheme light --tree-out tree.json --out web.json
cargo run --locked -p dui-check --example platform-bounds -- compare web.json SwiftUI.json --out report.json
```

## Version decisions

Ship one `dui` product version. The root workspace and desktop package align with [Cargo.toml](../../Cargo.toml). Separate build manifests such as [GPUI](../../adapters/render-gpui/Cargo.toml), fixtures and internal tools do not define product releases. Consider independent SemVer only when a component gains an external consumer and needs a separate release cycle. Document its public API, owner and compatibility tests first.

[Source model](source-model.md) v1 and the [exploration graph](state-machine.md) v1 evolve separately. Keep compatible additions in the current format. For breaking changes, version the affected format, retain old fixtures and test old readers, migration or explicit rejection. A product bump alone leaves these formats unchanged.

Use ordered [database migrations](../../crates/dui-storage/src/migrations.rs) and the [MCP protocol date](../../crates/dui/src/mcp.rs). Track tool payload compatibility separately. Before changing viewer messages, saved archives or independently consumed adapter APIs incompatibly, document producer and reader versions, introduce an explicit discriminator where missing and test mixed versions. Internal Rust ports evolve together.

## Evidence per module

Record the module, platform, case, revision, command, result, gaps and next step in PR evidence. Use the following levels only for that scope. Keep task status on the board, generated verdicts in the matrix and publication under the [release gate](roadmap.md#release-gate).

- **Planned** — Defined case
- **Experimental** — prototype
- **Implemented** — shipped path with regression test
- **Verified** — independent comparison
- **Stable** — repeated verification across supported revisions and recovery cases.

Implement in Rust 2024. Keep only necessary host bindings outside Rust. Before removing legacy implementations compare outputs, failures, resource limits and performance. Run the applicable checks below and tests for the touched crates.

For observed GraphQL requests, `crates/dui/src/graphql_shape` scans project artifacts, compares schemas and proves response shapes in request order. The existing `adapters/graphql-shape/proof.mts` binding loads the bundled GraphQL library for parsing, introspection and validation. The `dui` supervisor runs all three phases as direct children sharing a 10-second CPU budget. Equivalent JSON spellings of `__schema` supply the same evidence, even beside deep extension data. If valid schemas disagree, the response remains unproven. Check with `cargo test --locked -p dui --test browserless_expand_cli graphql_mocks`.

```sh
npm run check:version
npm run check:deps
npm run support:matrix -- --check
```

State probes are written into the sources by `crates/dui-lang-typescript/src/instrument`, at positions from the project’s official compiler. A source that no longer matches those positions is refused. The Vite host receives the finished text and parses nothing. `crates/dui/src/host/build.rs` prepares the build and the staged Nitro copy, and the loopback server in `crates/dui/src/universal_web` serves a static result. `adapters/vite/host.mts` hands the build and its plugin to the project’s Vite.

```sh
cargo test --locked -p dui-lang-typescript --lib instrument
cargo test --locked -p dui --bin dui -- host:: universal_web::
npm run check:capture
```

Vite route discovery is owned by `crates/dui/src/vite_routes`. It selects the files, reads the declarations and assembles the capture manifest. The binding `adapters/vite/discover.mts` parses the named files with the project’s Vite and lists the nodes. Vite 7 has no parser, so `crates/dui/src/vite_typescript.rs` asks the project’s official TypeScript and gives its nodes the same names. `crates/dui/src/vite_package.rs` finds the installed Vite and checks its version. Vue routes and models are read by `crates/dui/src/vue`, with the project’s Vue compiler behind `adapters/vue/model.mts` and its official TypeScript for scripts and expressions.

```sh
cargo test --locked -p dui --bin dui -- vite_routes::
```

Vue route selection, template conversion and table evidence live in `crates/dui/src/vue`. The project compiler binding supplies syntax trees. Node supplies the installed locale order for route names. `crates/dui/src/route_inventory/navigation` resolves declarative Svelte and Angular links and records dynamic calls as opaque syntax evidence. The rest of `crates/dui/src/route_inventory` finds the route table and writes the model. `adapters/vite/route-bridge/src/table.rs` reads the live route objects inside the confined worker as WebAssembly. One small TypeScript file in `adapters/route-inventory` remains: `bundle.mts` calls the esbuild that the project has installed, because esbuild is a Node package.

```sh
npm ci --prefix fixtures/web-frameworks/vue
cargo test --locked -p dui --bin dui -- route_inventory::navigation:: vue::tests:: --include-ignored
cargo test --locked -p dui --test framework_route_inventory
```

Astro page models come from `crates/dui/src/astro_map`. It reads the static build in Rust, matches each route with its page source and applies an edit only when exactly one static text changed. Other edits hide the affected pages until the next build. No Node process runs.

```sh
cargo test --locked -p dui --bin dui -- astro_map
```

<a id="web-worker-evidence"></a>

## Verify Web worker decisions

Run `cargo test --locked -p dui-check --example worker-rules` to test the Rust decisions directly. Run `cargo test --locked -p dui-render-browserless` to check how the bundled workers apply them.

**Browser interfaces in Rust.** `XMLHttpRequest` and `fetch` are written in Rust in the [page crate](../../adapters/browserless-execute/page) and run as WebAssembly inside Node. The page calls them through a `Proxy` or a function. Both share the facts of a request, the answers of the state, the stored files and the record. The live `Request` and `Response` objects stay with the engine. Objects, errors and responses belong to the realm of the page, and values of the page that can refer back to a request stay in a `WeakMap`, so that requests are collected. The crate also finds what stands at an address of the page: a file of the build, an answer of the state or a recorded copy. A panic or a trap ends the run with `host-code-failed`, and the page cannot catch it. The [generator](../../tools/check/examples/page-objects.rs) writes `bindings.js` and `compiled.json`. Run `cargo run --locked -p dui-check --example page-objects` to compare them byte for byte, with `-- --test` to check collection and every way to fail, and with `-- --write` after a change. Run `cargo test --locked -p dui-render-browserless --test page_network` to check what a page sees.

**Document worker on a DOM in Rust.** `crates/dui-dom` is the start of a DOM in Rust for [#2749](https://github.com/de-novo/dui/issues/2749), and `adapters/rust-dom` is its JavaScript side. [Its design](rust-dom.md) is binding. The shipped worker uses jsdom and contains none of it. Set `DUI_RUST_DOM=1` while building `dui-render-browserless` to run pages on it. That build uses the files of `adapters/browserless-execute` as they are, except those that work inside jsdom. The tables in `crates/dui-render-browserless/build.rs` name these files and what stands in for them. A page that uses an API that is not built fails with the name of that API. The document and the browser interfaces of the page crate are one WebAssembly module there: the build compiles the page crate with its feature `dom` and commits nothing of it. It needs the Rust `wasm32-unknown-unknown` target and `wasm-bindgen` 0.2.130 (`cargo install --locked wasm-bindgen-cli --version 0.2.130`), and stops with one line when one of them is missing.

```sh
cargo test --locked -p dui-dom
DUI_RUST_DOM=1 cargo test --locked -p dui-render-browserless --lib rust_dom
cargo run --locked -p dui-check --example rust-dom -- suites target/dom-suites
cargo run --locked -p dui-check --example rust-dom -- check target/dom-suites
cargo run --locked -p dui-check --example rust-dom -- compare fixtures/large-router/dist
```

The `suites` command runs the tests of the document worker on both DOMs and lists the missing APIs by name. The last command compares the first screen of a built app on both and fails if anything but time and memory differs. Build the app first: `npm ci --prefix fixtures/large-router && npm run build --prefix fixtures/large-router`.

The `check` command runs them on the DOM in Rust alone. It fails unless exactly the tests in [`rust-dom-failing.txt`](../../crates/dui-render-browserless/tests/rust-dom-failing.txt) fail. The workflow `rust-dom.yml` runs it. When a test newly passes, take its line out in the same pull request, by hand or with `check --write target/dom-suites`. Add a line by hand only, and give the reason in the pull request. A test that asks on purpose for something that is refused has its line in the second section of the file, and has to pass.

**Import maps.** The [Rust rules](../../adapters/browserless-execute/rules/import_maps.rs) merge document maps, select scopes and specifiers, reject escaping addresses and retain successful resolutions per worker. The host supplies JSON parsing, URL serialization and script events. Run `cargo test --locked -p dui-render-browserless --test import_maps` after regenerating the client worker.

**Canvas recording.** The [canvas rules](../../adapters/browserless-execute/rules/canvas) validate drawing state and path arguments, calculate affine transforms and select frame rejection reasons. The worker owns live objects, performs observable JavaScript conversions and records commands without rasterizing. Run `cargo test --locked -p dui-render-browserless --test canvas_records` to check state and error order through the bundled context.

**HTTP bodies and answers.** The [exchange rules](../../adapters/browserless-execute/network/exchange/mod.rs) limit and decode request body evidence, choose which recorded fields the page sees, select default content types and decide the redirects and headers of live updates. The host resolves live bodies, header lists and responses and passes their bytes and strings. Run `cargo test --locked -p dui-render-browserless --test http_exchange` to check body kinds, streams, encodings, errors and aborts through the bundled worker.

**Storage and page requests.** The [storage rules](../../adapters/browserless-execute/rules/storage.rs) track first reads, cookie boundaries and key comparisons. The [event stream parser](../../adapters/browserless-execute/rules/event_stream.rs) retains incomplete lines and reconnection state. [HTTP rules](../../adapters/browserless-execute/rules/http.rs) classify request methods, headers, response bodies and cache directives. The worker holds live objects, dispatches events and reads local responses. Run `cargo test --locked -p dui-render-browserless --test page_network` with Node and OpenSSL for the original document worker and loopback fixtures. These checks do not establish parity with the bundled worker under forced collection.

**Seeded keys.** The [key rules](../../adapters/browserless-execute/key-rules/lib.rs) decide which keys, signatures and encrypted messages of an application are replaced, and compute them from the seed. A rule pauses when it needs a primality check, a digest or a curve point from OpenSSL. The host answers, applies the RSA power and keeps the live key objects. Run `cargo test --locked -p dui-render-browserless --test document_worker seeded_keys` to compare the bytes with the recorded digests.

**Dedicated workers.** The [worker rules](../../adapters/browserless-execute/rules/dedicated.rs) order the lifecycle and ports, check the source of each script and give the reason when there is none, list the global operations and decide whether the worker is a secure context. They choose the words for a rejection without running its code. The host keeps the VM context, the messages and the promises. Start a worker from a blob on an HTTPS page and on a plain HTTP page, and compare `isSecureContext` with the page. Run `cargo test --locked -p dui-render-browserless --test dedicated_workers`.

**Application errors.** The [stack filter](../../adapters/browserless-execute/application_stack.rs) removes worker frames from document and server traces. Only the loader can confirm a missing dependency. Compare a failed import with an application exception that has the same message. The [document rules](../../adapters/browserless-execute/rules/error.rs) keep their origins distinct.

**Run inputs.** The [document options](../../adapters/browserless-execute/rules/options.rs) select the first occurrence of a repeated argument. Verify the selected viewport and execution mode with missing and repeated values. The host resolves paths and converts numbers in the original runtime.

**Layout reads.** Open a page, measure a child, replace it at the same path and save again. Compare the new report with a clean run. The [read history](../../adapters/browserless-execute/rules/readback.rs) keeps the original order of unknown reads and drops obsolete lookups. A path can request a measurement. The [snapshot rules](../../adapters/browserless-execute/rules/rectangles.rs) require evidence from the current document before reusing coordinates. A measured zero, a missing box and an unreadable reply have different consequences.

**Geometry and observers.** The host holds live elements and calls their getters and callbacks in order. Rust selects the [rectangle or metric](../../adapters/browserless-execute/rules/geometry.rs), computes [text estimates and supported SVG bounds](../../adapters/browserless-execute/rules/measurement.rs) and checks [scroll positions](../../adapters/browserless-execute/rules/scroll.rs). Curved path commands without measured extrema leave the bounds unknown. Compare [intersection](../../adapters/browserless-execute/rules/intersection.rs) and [resize](../../adapters/browserless-execute/rules/resize.rs) deliveries before and after a scroll, a style change and a callback that replaces a target. A pending measurement cannot prove an observed transition.

**Recorded times.** The [time choices](../../adapters/browserless-execute/rules/moments.rs) exclude any instant with unfinished work and every later instant. When a completed run exceeds the choice limit, check that the final observation survives. For an incomplete run check the earliest completed observations and the truncation report.

**Virtual queue.** The [Rust queue](../../adapters/browserless-execute/rules/tasks.rs) orders work by deadline, priority and insertion order. The [driver](../../adapters/browserless-execute/rules/tasks/drive.rs) selects the next callback, focus check or snapshot. It requeues an interval under its original handle before invoking the callback. A promise continuation can cancel that handle. Each document’s focus check uses one recurring slot and one slot in the total budget. The default limits per pass are 512 recurring operations and 8192 operations overall. A listener can request another check. The queue keeps its deadline and reports pending work when either limit stops the pass. The [delivery journal](../../adapters/browserless-execute/rules/delivery/batch.rs) separates completed and cancelled events from pending references. It keeps time and occurrence numbers without exposing request paths or payloads. The worker host retains live callbacks, objects and observers, performs conversions in the caller’s realm and runs each requested operation. Run the promises queued during a focus check before choosing the next timer, even when a listener restores the original focus. An earlier focus check can still cancel a timer that has reached the chain limit. The check does not advance the clock. Mutations by its listeners and promise continuations after settlement remain time-dependent in the combined document. If a snapshot fails after the timer leaves the queue but before its callback starts, the journal is unusable for replay. Check timer scripts in a page and a frame, channel order and recovery after replay.

When focus changes at an observed time, the last focus check finishes that same picture after the listener’s promises. Reopening the recorded time must show the same change. A separate observer stays attached to shadow roots across checks and timers. Mutation records from a detached shadow tree do not postpone settlement. The observer counts changes again after the host reconnects. A blur listener can explicitly abort a waiting request while a recorded response runs or during the subsequent focus check. Both paths reject with the supplied reason. A late timer that expires an unanswered request leaves it pending. See the [focus cases](../../crates/dui-render-browserless/src/tests/scheduling/focus.rs).

**Replay between actions.** Start a timer, then close a message port before its queued event runs. Compare the next visible action with a fresh run. The [message rules](../../adapters/browserless-execute/rules/posting.rs) check the receiving port again at delivery. The [settling rules](../../adapters/browserless-execute/rules/settling.rs) let host callbacks and timers finish between steps and keep the last completed observation if a step fails. A probe can drive at most 128 actions.

**Replay targets.** The [survey rules](../../adapters/browserless-execute/rules/document/survey.rs) bound one walk over the live trees, decide which ids name a target and count what is left out by reason. The [style rules](../../adapters/browserless-execute/rules/document/painted.rs) read visibility, clipping and covering from computed values, and the [gesture rules](../../adapters/browserless-execute/rules/document/gesture.rs) select each event and its traits. The host walks the trees, measures boxes and dispatches events. Add a second element with the same id to a page and check that its target changes from that id to a place in the tree.

**Opened and followed pages.** The [page rules](../../adapters/browserless-execute/rules/page.rs) order the startup steps and their failures, attribute scripts to served files, recognize the messages of an update client and decide whether a sign-in form can be submitted and what came of it. The host keeps elements, promises and form values. Fail one startup step and check that the report names it and that no later script ran.

**Timing and animation.** [Timing queries](../../adapters/browserless-execute/rules/user_timing.rs) read the latest surviving mark. A page getter can change the entries during a query. [Script animation rules](../../adapters/browserless-execute/rules/effects.rs) compute offsets, emit keyframes and decide which effects survive completion. [Track rules](../../adapters/browserless-execute/rules/effects/track.rs) convert opacity keyframes to numbers for sampling. Finish an animation early, then revisit the earlier picture. Check that the recorded start time of the earlier picture stayed unchanged. Live promises, getters, signals and event targets stay in their original JavaScript realm.
