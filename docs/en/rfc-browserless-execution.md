# RFC: browserless execution of built web JavaScript

English only · zh-CN and 한국어 are **not translated** in this draft.

> Status: **decided 2026-12-05; explicit opt-in runtime implemented for [#765](https://github.com/de-novo/dui/issues/765)**. Execution remains off the default path.
> Related decision record: PR [#763](https://github.com/de-novo/dui/pull/763), “Execute, don't simulate”.

## 1. Question

Can dui replace runtime-simulation rule families with deterministic execution of the app's own built client JavaScript, while keeping static analysis responsible for the state space and provenance?

The spike answer is **yes for the concrete DOM tree**, with two important qualifications:

1. execution is not a replacement for the compiled-CSS cascade, layout engine, source provenance, or state enumeration;
2. execution cannot directly reproduce synthetic mock states that patch internal hook return values, because those values do not exist as addressable inputs in the built artifact.

## 2. Spike runtime

Prototype scripts:

- `scripts/execute-browserless.mjs` executes a built module graph in a separate Node process;
- `scripts/browserless-dom-to-source-model.mts` translates the settled DOM into a concrete schema-v1 tree so the existing `dui-expand` cascade can run over a closed class list.

Runtime facts:

- DOM implementation: **jsdom 31.0.1, MIT**;
- module execution: Node `vm.SourceTextModule` in the jsdom VM context;
- deterministic input: fixed `Date.now`, seeded `Math.random`, explicit viewport, URL, language and storage, and 8 processors in `navigator.hardwareConcurrency`; operations whose random values no seed reaches are named in `determinism.unseeded`;
- virtual application timers with a callback bound, plus microtask/task draining;
- no app server, dev server, browser, emulator, or network;
- local built files answer same-origin resource requests when their path is inside the copied artifact root;
- declared resource inputs may answer with a status, headers and a body, or fail exactly; every other fetch, XHR, module preload and external script stays pending, and `execution.requests` can let all of them wait or fail (see [Written answers](source-model.md));
- unknown browser capabilities are inert stubs, not fabricated responses;
- project-specific hydration data is supplied through an explicit `--bootstrap-js` input, never through a framework conditional in the executor.

The spike used a short real host-task yield between virtual-timer drains because the UI libraries also schedule through `MessageChannel`. Application-visible timers were virtual. One continuous timer in the 1440px `/demo` run reached the 512-callback bound; the settled tree was unchanged when compared with the earlier bounded-event-loop run.

### Boundary of the spike

The runner is a research prototype, not the production sandbox. It does not yet enforce a hard memory cap or CPU timeout itself; measurements below are process measurements. `node:vm` is not a security boundary, and `SourceTextModule` is still experimental in Node 22. Those facts shape the trust model in §6 rather than being hidden.

## 3. Measurements

Measurement inputs were the coordinator's read-only Obora login and `/demo` canvas-viewer fixtures. Baseline rows are the coordinator outputs in `~/.t3/scratch/verify759/meas/res` and were reproduced exactly by the release binary built at `38bf2de1`.

### 3.1 Concrete DOM fidelity

Before any style audit, the settled execution tree was compared with the Chrome oracle by XPath, tag, class list, attributes and direct text.

| Screen | Body elements, execution | Body elements, Chrome | Structural difference |
|---|---:|---:|---|
| `/demo` 390×844 | 578 | 578 | none |
| `/demo` 1440×920 | 365 | 365 | none |
| Obora login 390×844 and 1440×920 | 28 | 29 | one SSR/head-manager script node absent from the synthetic initial shell |

For `/demo`, every common XPath also had the same tag, classes and direct text at both widths. This is the central spike result: browserless execution can produce the real concrete element tree without Chromium.

### 3.2 Chrome-oracle value audit

Values are `match / wrong / unresolved / not-comparable / missing / dropped` from `scripts/audit-chrome-oracle.mts`. Pairing is `paired / model elements`; lower-confidence pairing noise is not hidden because the execution tree has no source xpaths.

| Screen, state | Pipeline | Audit values | Pairing | Mean confidence |
|---|---|---:|---:|---:|
| Obora login default, 390px | main | 734 / 0 / 16 / 185 / 26 / 0 | 27 / 27 | 0.73 |
| Obora login default, 390px | execution | 591 / 0 / 129 / 182 / 37 / 12 | 28 / 35 | 0.97 |
| Obora login default, 1440px | main | 734 / 0 / 16 / 181 / 26 / 0 | 27 / 27 | 0.73 |
| Obora login default, 1440px | execution | 591 / 0 / 129 / 178 / 37 / 12 | 28 / 35 | 0.97 |
| `/demo` default, 390px | main | 14675 / 0 / 655 / 3108 / 335 / 0 | 499 / 572 | 0.48 |
| `/demo` default, 390px | execution | **15509 / 0 / 2 / 3178 / 220 / 1** | **503 / 595** | **0.96** |
| `/demo` default, 1440px | main | 8954 / 0 / 168 / 2071 / 263 / 18 | 320 / 332 | 0.43 |
| `/demo` default, 1440px | execution | **10003 / 0 / 5 / 2313 / 278 / 36** | **350 / 389** | **0.96** |

The first 1440px run exposed five `border-radius: inherit` audit artifacts on one canvas. The parent had proven `border-radius: 0`, but the audit comparison honored explicit inheritance only for naturally inherited properties. This branch fixes that generalized audit bug and adds a regression test; the runtime row above is after the fix. Expansion should still resolve forced inheritance as a computed value rather than relying on audit-side comparison.

The Obora regression in `match` and `unresolved` is also not a DOM-shape regression. The exact tree removes the static extraction's local candidate evidence and sends the whole closed tree through cascade completion. Many values become unresolved custom-property or shorthand proofs (`border-*-color`, `background`, letter spacing). In other words, execution exposed how much correct-looking static output depended on extractor-attached candidate evidence rather than a complete cascade proof.

### 3.3 Geometry through render-web

Values are the all-axis within-4px share from `scripts/compare-geometry.mts`. render-web was used only as the existing model renderer; no application code ran in Chrome.

| Screen | Main | Execution | Interpretation |
|---|---:|---:|---|
| Obora login 390px | 92.0% (23/25) | 7.7% (2/26) | regression |
| Obora login 1440px | 92.0% (23/25) | 7.7% (2/26) | regression |
| `/demo` 390px | 3.0% (14/471) | **11.4% (54/475)** | improvement |
| `/demo` 1440px | 13.7% (39/284) | **19.7% (62/314)** | improvement |

The Obora regression has one root cause: the login form is the correct width but is left-aligned instead of centered. The exact classes include `place-items-center`; cascade/render-web currently does not turn that shorthand into the horizontal grid placement evidence the renderer consumes. This is a compiled-CSS/approximate-renderer gap exposed by removing the static simulation, not a browserless-execution fidelity failure.

The `/demo` improvement is real but still low in absolute terms. Exact structure alone does not fix layout: the largest remaining rows are independent canvas/SVG coordinate spaces, one stage height root cause, and panel positioning. Those belong to `dui-layout` and render-web, not to the JavaScript executor.

### 3.4 Time and memory

Execution measurements are the virtual-timer runner. Expansion measurements are `/usr/bin/time -l` on the release binary. Peak memory is maximum resident set size; the end-to-end peak is the maximum of the phases, not their sum.

| State, width | Execute built JS | Cascade expansion after translation | Static expansion on main |
|---|---:|---:|---:|
| Obora login, 390px | 0.244 s, 210 MB | 0.40 s, 62 MB | 0.54 s, 435 MB |
| Obora login, 1440px | 0.268 s, 208 MB | 0.39 s, 62 MB | same model as 390px |
| `/demo`, 390px | 0.291 s, 167 MB | 15.87 s, 207 MB | 6.26 s, 365 MB (1440px measurement) |
| `/demo`, 1440px | 0.384 s, 180 MB | 9.90 s, 155 MB | 6.26 s, 365 MB |

These timings are not production timings. The spike serialization detour copies a complete source model before discarding all but one component; a production adapter would pass the concrete tree and cascade table directly. They do show that executing JavaScript itself is small compared with the current cascade proof cost on a large exact tree.

## 4. What execution can replace

After gate coverage exists, these static simulation families should be deleted rather than kept as parallel truth:

1. finite class-expression evaluation used only to guess a settled class list;
2. conditional-branch and list-shape simulation for values that execution can settle;
3. package component expansion that exists only to reproduce ordinary DOM output;
4. package icon shape simulation when the icon is ordinary SVG output;
5. settled-data, locale and formatting rules whose inputs are declared in the selected state;
6. effect-order and mount-effect approximations that only infer what the first committed tree looks like;
7. portal/host-element placement rules when the runtime actually performs the insertion.

Static analysis must keep these responsibilities:

- enumerate screens, states and interactions;
- connect values to source locations and provenance;
- decide which environment, storage, URL, language and resource inputs are declared;
- extract the compiled CSS cascade;
- produce type and item-schema facts through the official compiler where available;
- align execution output back to source-model nodes;
- mark unknown or unproven values instead of inventing them.

## 5. What execution cannot replace

### Synthetic internal-state mocks

`mock:<Component>.<object>` states are dui-owned mocks of internal hook or object values. Built JavaScript has no stable input for “replace this hook return object”. A generic executor therefore cannot execute those states directly. The measurement target `mock:LoginPage.bag-object` is such a state.

Options, in order of preference:

1. compile the mock into declared external inputs (storage, URL, resource responses) when static analysis proves that the object is derived from them;
2. compile it into an explicit interaction script when the user flow is known;
3. keep static mock expansion for that state class and label the result as non-executed;
4. use test-only instrumentation supplied by the project, never implicit module patching by dui.

### SSR and hydration boot data

A client-only synthetic shell is not always the real first document. Obora required serialized hydration/bootstrap data before the client bundle could hydrate. The spike supplied it as explicit input. Production needs a build-manifest/artifact contract or a browserless evaluation of the app's own built server render. Guessing framework globals is forbidden.

### Browser capabilities

jsdom intentionally does not provide raster canvas, layout, real intersection/resize behavior, or complete platform behavior. For 2D canvas, the worker provides standards-shaped `CanvasRenderingContext2D` and `OffscreenCanvas` 2D recording contexts that maintain state/transforms, use deterministic text metrics (or mark unprovable fonts unresolved), return deterministic empty buffers/images for pixel exports, return `null` for unsupported context types (`webgl`, etc.), and rasterize nothing so surrounding DOM subtrees settle without crashing while every canvas is reported as `unrenderable (canvas drawing not rasterized)` with its laid-out size and recorded call summary. Inert observers are honest only when the resulting tree is labelled as not interaction/settlement complete. A stub that returns measurements would violate “unknown stays unknown”.

### Provenance

Executed DOM nodes do not automatically carry source locations. Source maps can map generated code positions, but a DOM node created by a shared library or a render function still does not prove the application component boundary. The production model needs additive provenance alignment: exact static subtrees where provable, component markers or compiler metadata where present, and explicit `unmapped-runtime` provenance otherwise.

## 6. Trust and sandbox model

Executing project code is a trust boundary change. The design must assume hostile or accidentally destructive code.

Required production controls:

- separate short-lived process per state, with CPU/time, memory, file-count and output-size limits;
- no inherited environment variables by default; never expose dui or user secrets;
- network disabled at the process or sandbox-policy layer where the platform supports it, with the fetch/resource firewall as defense in depth;
- a read-only, explicitly enumerated artifact root; no writes except a bounded scratch output directory;
- no shell execution, child processes, native addons, or dynamic `node:` imports from the guest module graph;
- deterministic clock, randomness, timers and input data recorded in the run manifest;
- execution evidence is marked untrusted input: it can describe a tree, but cannot overwrite provenance or verification status by itself.

`node:vm` plus jsdom is useful for API isolation and determinism, but it is not a complete security sandbox. If strong isolation is required before default-path use, the alternatives are a small permissively licensed JS engine embedded in Rust or an OS-level sandbox around the Node worker. That is a maintainer decision in §9.

## 7. Architecture placement

The functional core must remain pure. It should receive execution output as data and must not know how it was produced.

Recommended placement within the existing three-port rule:

- implement a **browserless DOM probe adapter behind the existing `Renderer` port** because executing code and collecting a semantic tree is an I/O effect at the render/probe boundary;
- the adapter returns the settled semantic DOM, execution diagnostics, resource ledger and timing/memory evidence;
- the existing language adapter and static model supply the target artifact, declared state, resource answers and provenance;
- `dui-expand` remains pure and consumes only the resulting concrete tree plus the compiled-CSS cascade;
- no adapter depends on another adapter. Shared value types live in `dui-core` or `dui-ports`.

The name is uncomfortable because this adapter does not paint pixels. If `Renderer` is reserved for drawing only, the alternative is a narrow reinterpretation of the port as a **runtime probe** rather than adding a fourth port. Renaming or splitting the port contract is a maintainer decision; adding a fourth port is not recommended.

Nothing in this RFC puts execution on the default path. The step-2 gate remains explicit: wrong values must be no worse than main and fidelity must be clearly better after cascade/audit artifacts are separated.

## 8. Migration plan

1. Land only measurement infrastructure behind an explicit flag or separate command. No default-path behavior.
2. Add generic fixtures for: closed class lists, pending fetch, declared fetch, storage/language/URL input, virtual timers, hydration bootstrap input, unknown API, memory/timeout bound.
3. Build a provenance alignment report. Without it the expanded tree is real but weakly attributed.
4. Fix generalized cascade gaps exposed by exact trees. Do not special-case measurement apps. Current examples: `place-items` decomposition, custom-property shorthand decomposition, forced-`inherit` computed-value resolution during expansion, and missing candidate completion for exact runtime trees.
5. Re-run the coordinator harness. Compare static, execution and hybrid rows at both widths.
6. Only then migrate the rule families in §4, one family at a time, deleting the static implementation in the same PR that proves parity or improvement.
7. Keep static fallback for unbuildable projects, missing artifacts, SSR-unsafe builds and synthetic internal-state mocks, explicitly labelled.

## 9. Risks

- **Trust:** project code execution is hostile-input execution. Sandboxing is a release blocker for default-path use.
- **Determinism:** unbounded intervals, asynchronous iteration, shared workers and platform randomness can escape simple timer control.
- **SSR mismatch:** client-only execution may render a different first tree than the real SSR document.
- **Unknown APIs:** stubs can accidentally make an app settle into a plausible but false state.
- **Resource identity:** bundlers rewrite URLs; a local-file answer must be path-contained and content-addressed in the run evidence.
- **Build coupling:** projects without a successful production build cannot use this path.
- **Cost:** exact trees are much larger than simulated trees; cascade cost grew sharply on `/demo`.
- **Provenance loss:** correct DOM with weak source mapping can make editing and diagnostics worse even when audit numbers improve.
- **Dependency risk:** jsdom 31.0.1 is MIT but requires a very recent Node 22; `vm.SourceTextModule` remains experimental.

## 10. Decision questions for the maintainer

1. Is the execution probe acceptable as a `Renderer`-port adapter, or should the port contract be renamed/split without increasing the number of conceptual ports?
2. Is Node plus jsdom acceptable for the next implementation spike, or is strong isolation a prerequisite that argues for an embeddable JS engine?
3. May dui execute the app's built server render when one exists, or is the input strictly the built client bundle plus serialized boot data?
4. Should synthetic internal-state mocks remain statically expanded indefinitely, or should they be downgraded/removed when they cannot be compiled to environment inputs or interactions?
5. What evidence is sufficient for source provenance: source-map alignment only, component markers, or a hybrid confidence label?
6. Is audit-side forced-inheritance comparison sufficient for measurements, or must expansion resolve every explicit `inherit` to a computed value before execution output is accepted?
7. What memory ceiling should be guaranteed on the default path? The spike stayed under roughly 240 MB for execution, but exact-tree cascade expansion reached 207 MB on `/demo` before optimization.

## 11. Recommendation

Proceed to a gated implementation spike, not default rollout.

The evidence is strong enough to justify the architecture: `/demo` produced a byte-for-byte-equivalent body structure at both widths and increased matched style values while reducing unresolved values by two orders of magnitude. Obora shows that execution is only one part of the system: hydration bootstrap data, cascade completeness and renderer shorthand support decide whether the exact tree becomes a better picture.

The immediate next work is therefore not “execute more apps”. It is the generalized plumbing: sandbox contract, hydration input contract, provenance alignment, direct concrete-tree expansion, and the cascade/render fixes listed above. Until those pass the coordinator gates, static simulation remains necessary as a labelled fallback.

## 12. Decision

The maintainer decided on 2026-12-05, answering §10:

| Question | Decision |
|---|---|
| Runtime | **Node plus jsdom, with isolation.** Execution runs in a separate process with no network access, a memory cap, a timeout, and a read-only view of the project. Before the default switch, re-evaluate whether stronger isolation (an embeddable engine) is required. |
| Server render | **Client only.** Execute the built client bundle and the boot data serialized into the page. Never execute the app's server render code, which may reach databases or secrets. |
| Memory ceiling | **512 MB per execution.** Exceeding the cap or the timeout marks that state as execution-failed with the reason, and the static result is used as the labelled fallback. |
| Next work | **Execution hardening first:** a layout bridge that answers measurement APIs from dui-layout, image-asset wiring for executed DOM, and the cascade gaps the exact tree exposed (Obora). Switch the default only after the coordinator gates pass. Static syntax-rule work stops except for regressions. |


Static schema HTML documents are not hydrating clients. A `<page>.html#document` artifact with no module/client-entry evidence executes its own bounded same-origin classic document scripts and therefore does not require serialized boot data; unproven scripts still fail closed.

Questions 1, 4, 5 and 6 follow the §11 recommendation until measured otherwise:
- execution is an adapter behind the existing ports (no fourth port);
- synthetic internal-state mocks stay as labelled static fallbacks;
- provenance is a hybrid of source maps and component markers, with a confidence label;
- expansion, not the audit, must resolve explicit `inherit` before execution output is accepted.


## 13. Draft per-screen default-switch proposal (2026-12-05)

This section is a proposal only. It does not flip the default.

### 13.1 Readiness evidence

The issue-779 harness compared the 14 required labels at 390×844 and 1440×920 against the Chrome oracle and the static baseline in `~/.t3/scratch/verify778/meas/res/`. “Executed” means the client tree came from the browserless runtime; “execution-failed” means the input contract was absent and the labelled static tree was used.

| Label | Execution status | wrong static → executed | unresolved static → executed | geometry within 4px static → executed |
|---|---|---:|---:|---:|
| Obora default, both widths | execution-failed: no HTML shell in the client build output | 0 → 0 | 4 → 4 | 92.0% → 92.0% |
| Obora bag-object, both widths | execution-failed: synthetic internal-state mock | 0 → 0 | 4 → 4 | 92.0% → 92.0% |
| `/demo` 390px | executed | 0 → 0 | 19 → 2 | 5.3% → 6.7% |
| `/demo` 1440px | executed | 0 → 0 | 93 → 5 | 19.0% → 82.2% |
| site index/examples/architecture/cli, both widths | execution-failed: no serialized boot-data contract | 0 → 0 | unchanged | unchanged |

No label increased `wrong`. The only screens whose concrete tree execution is proven in this harness are the two `/demo` labels. The Korean `/demo` run (`--language ko-KR`) also executed: the document used `lang="ko"`, serialized Korean UI text, kept `wrong` at 0, unresolved at 5, and reached 97.1% within 4px. `navigator.language`, `navigator.languages`, and `Intl` locale propagation are covered by an integration test.

### 13.2 Lazy images and intersections

The empty-capture cause was generic: jsdom does not implement browser image loading or meaningful intersection behavior. The executor now derives intersection rectangles from the dui-layout feedback for the selected viewport, delivers `IntersectionObserver` entries from those rectangles, and requests lazy images only when the computed intersection state is intersecting. Eager images are requested without an intersection gate. If layout geometry is unknown, the intersection and image state remain explicitly unknown rather than being treated as visible.

The image update trigger is not tied to document mutation observation. Source property and attribute writes on a connected or detached `img` enter the same tokenized request path, and answered images fire `load` or `error` on the virtual clock. A detached lazy image does not request before connection; after connection it uses the same intersection gate. `HTMLImageElement.decode()` resolves after load and rejects with `EncodingError` for failure, unavailability, or replacement of its pending request. PNG, JPEG, GIF, SVG and WebP bytes supply intrinsic dimensions; AVIF remains dimensions-unknown. `srcset` is parsed into the specification source set: pixel-density candidates participate in source order, a `src` default participates at 1x when the spec adds it, and width descriptors normalize against a proven `sizes` length. Loaded images expose density-corrected `naturalWidth` and `naturalHeight` for the selected pixel density. The executor currently proves absolute lengths, `vw`/`vh`/`vmin`/`vmax`, and simple width/height media conditions for that length. Font-relative lengths, math functions, an `auto` width that cannot be proven, `picture` source selection, and other media conditions stay `srcset-selection-unknown` rather than guessing a URL.

In the `/demo` evidence the layout bridge produced concrete rectangles for lazy-image reads. At 390px the first card intersected the viewport and later cards did not; at 1440px the archive-card images were computed as outside the selected viewport and therefore honestly remained pending. This is the correct semantic boundary, but it also exposes a remaining fidelity question: clipping and scroll-container geometry are not yet complete enough to prove every visually occupied card. Unknown must remain unknown until that geometry exists.

### 13.3 Cost on default paths

The measured release-binary end-to-end expansion cost for executed `/demo` was about 34.1s at 390px and 43.8s at 1440px; the worker itself stayed at about 188–195 MB maximum RSS, below the 512 MB cap. Most end-to-end time is cascade/layout proof on the much larger exact tree, not JavaScript execution. Failed inputs fall back in about 0.7–1.3s on the other labels.

A default switch therefore cannot be global yet. Per screen, execution is affordable only when the exact tree buys a material correctness increase and the expansion pipeline has been optimized or cached enough for interactive use. `dui map` can amortize the cost across cells and runs; `dui open` on an unexecuted run must never synchronously execute every visible screen.

### 13.4 Proposed selection rule

For each screen/state/viewport cell:

1. execute only when the artifact contract, boot-data contract, timeout, memory cap and sandbox validation all pass;
2. require a mapped execution root and provenance confidence rather than accepting anonymous DOM as success;
3. compare the executed result with the labelled static result on the coordinator harness;
4. use the executed tree for that cell only when `wrong` is less than or equal to static and the root is mapped;
5. otherwise use the labelled static result and record the failure reason;
6. cache the decision and evidence with the exact artifact/model/state/viewport inputs.

Under the current evidence this rule would select execution for `/demo` and static fallback for Obora and the site pages. It would not require any app-specific branch: the input contracts and measured outcomes make the decision.

### 13.5 User-visible behavior and rollback

Users should see the provenance/status label on each cell: `executed` with runtime evidence, or `static fallback (reason)`. An executed cell must not look like a pixel capture and must not hide unresolved geometry or missing resources. The run manifest records the worker wall time, maximum RSS, layout-bridge rounds, measurement reads, resource ledger, and input hashes.

Rollback is per cell and global:

- users can rerun or expand without `--execute` while the flag remains opt-in;
- after any future default flip, an explicit `--no-execute`/configuration escape hatch must restore the labelled static path;
- a failing execution automatically rolls back only that cell to static fallback;
- the coordinator can remove a screen from the executed set by changing its measured qualification, without editing product code.

### 13.6 Decision questions before flipping any default

1. Is `/demo`’s improvement (especially 19.0% → 82.2% within 4px at 1440px, with zero wrong) sufficient to make it the first per-screen executed default despite the 34–44s uncached expansion cost?
2. What end-to-end time budget applies to `dui map`, and must `dui open` be forbidden from performing uncached execution synchronously?
3. Must scroll-container clipping and lazy-image raster evidence be complete before even `/demo` qualifies?
4. Is source-map plus component-marker provenance strong enough for edited output, or is a higher provenance threshold required?
5. Which cache key inputs are mandatory before execution evidence can be reused across runs?
6. Does Node plus jsdom need stronger OS-level isolation before execution can be default even for one screen?

Recommendation: keep the global default static for now. Land the measurement and hardening work, then consider a narrowly scoped per-screen executed default only for cells that pass §13.4 with fresh coordinator evidence.

### 13.7 Outcome (decided 2026-12-05)

The maintainer chose **“전환, 정적 먼저 표시 (추천)”**: switch to execution, with the static result shown first. The production rule is therefore not a synchronous default execution and not a per-screen hard-coded allowlist. `dui open` paints the static expansion immediately, runs the existing Node + jsdom sandbox in the background with bounded parallelism, and swaps a card to the executed expansion only when execution succeeds for the current source-model revision. Failure keeps the static expansion with `execution-failed (reason)`; provenance and language source remain visible. Hot reload cancels or discards stale work, `--no-execute` restores the static-only path, and the no-browser/no-emulator default-path rule remains unchanged ([#795](https://github.com/de-novo/dui/issues/795)).

## 14. The page of a running local server (decided 2026-12-25)

When the developer's own dev server runs on a loopback address, the runtime can open its page instead of built files. It follows web standards only and knows no server by name: documents, scripts, modules and the server's own message connections (WebSocket, EventSource) come from that one origin. Public images loaded by elements (including SVG), icons, fonts and stylesheets may still come from other origins under the existing resource policy. Cross-origin `fetch` and `XMLHttpRequest` calls on a served page stay pending or receive declared or derived mock answers, even when an element loaded the same address.

An update that the server announces often needs one more request, for the change itself. Such a request reaches the server only when all of these hold:

1. no declared or mocked answer exists for the address; a declared answer always wins;
2. it is a `GET` without a body to the origin of the page;
3. it starts in the task in which the page takes in a message of that server, including its microtasks and the platform work they wait for;
4. its path is the page's own, or lies directly in a folder from which this document loaded a script.

It carries the headers that the page sets and no cookie. A redirect to another origin is an error. Each request is recorded in the network evidence with the source `local-server` and its address. One risk remains: an application address directly beside the scripts, asked for while an update is applied, also meets rule 4; the evidence makes it visible.

A dev server that renders on the server may itself read a real backend with `GET` when it is asked for an update, exactly as when the developer has the page open in a browser.

A document keeps every module it ever ran, as in a browser, so each applied update stays in memory. When updates have used half of the room that opening the page left below the memory cap, the page is opened afresh at the next two quiet seconds, and at three quarters without waiting. The last picture stays until the new one is there. The new page starts from the same selected state, as after a reload in a browser.

When the server ends the last open connection, the page is reported as lost: its picture may be old. The page's own attempts to connect again are not run, because its waiting times are virtual. The runtime only checks whether the address listens, without a request, and has the page opened afresh when it does. A server that restarts itself after a change of its configuration is covered by this.

A server tells a change only to the pages that listen at that time. A page loads its files first and listens a moment later, so a save in between would be lost. When a connection of a page opens, dui therefore asks the server once more for everything that the page loaded, and opens the page afresh when an answer is another one. An answer that differs each time says nothing about a save, and the same answer has a page opened afresh only once.

A screen that has its picture already is followed in one step when it is selected: the page that was loaded for the picture is opened again with the sizes that it was told, and stays open. A file that is saved while a page is being opened is named over the picture with the words that the screen is still opening. When the page takes in a change and computes for more than two seconds over it, the card says that the page is still computing, until the page is at rest or is ended at its limit. A page whose process ends in the middle of that is opened again.

A server can tell every open page that a file does not compile whenever somebody asks for that file, so dui's own questions make it speak. While such a message stands, dui looks at the other screens only after a word that says something else, or five seconds after a repeated one. Only another answer of the server is news then: a screen that finishes loading with the same answers is none.

A server that ignores such a change says nothing, to a browser or to dui. dui then says what it saw, in one quiet line that is no error: `FILE was saved, the server sent nothing. Restart it if the picture should change.` The line names the newest saved file only, three seconds after the save, and goes away with the next message of the server. When the page loaded that file under an address of its own, the line says so, because the silence is then a sign of trouble; a file inside a served bundle has no such address. Every file of the project counts that git does not ignore, by no list of names. So a change of an installed dependency, or of an ignored settings file such as a local `.env`, is not covered, and a project outside a git repository has no such line.

**Four ways to load many screens faster that were measured and are not taken (decided 2026-12-25).** The page was the settings page of a React admin app with 29 screens, on an M1 Mac; a load took 6.8 s, of which the page process took 2.9 s.

- *Compiled code of unchanged modules, kept between loads.* Compiling is about 3% of the time of a page process (0.2 of 7 s with the profiler on), so there is little to save.
- *The parsed syntax of unchanged style sheets, kept between loads.* A prototype gave the same page and saved 0.25 s of it (3.18 to 2.93 s of processor time, 7 rounds in turn at a load of 14). The syntax points at objects of the DOM engine's own parser, and the parser keeps the spelling of some values outside it. So it would take 300 to 400 lines that are bound to the inner form of one jsdom version.
- *Several screens in one process.* It would save the start of the process (about 0.16 s) and some warming up. The modules of the runtime hold the state of one page, so each of them would have to be made anew for each screen, and whatever was forgotten would carry state from one screen to another.
- *A larger young generation for the garbage collector.* Between 16 and 64 MB the processor time stays within 3%, and the peak memory grows from 273 to 389 MB. Collection takes 0.24 s of a page.

More open pages than the shown one save only the page process, for about 0.5 GB each. That is left for the screens in view, after everything that makes a load itself shorter.
