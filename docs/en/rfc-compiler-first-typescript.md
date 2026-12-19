# RFC: compiler-first TypeScript extraction

English | [简体中文](../zh-CN/rfc-compiler-first-typescript.md) | [한국어](../ko/rfc-compiler-first-typescript.md)

> Status: **decided 2026-12-04** (see [§12 Decision](#12-decision)). Research spike for [#748](https://github.com/de-novo/dui/issues/748); the prototype stays on branch `research/748-compiler-first` and is not merged.
> Measurements are from the Obora login screen and the `/demo` canvas viewer on the spike branch. The spike is compiled in but is inert unless `DUI_TS_COMPILER_SPIKE=1` is set.

## 1. Question

Can the official TypeScript 7 compiler replace the syntax-only tree-sitter resolution layer in `dui-lang-typescript`, and should it?

The measured alternative is narrower than “replace everything”: keep the syntax tree as the scaffold for JSX, styles, branches and locations, then ask the official checker for symbols, aliases, slot types, object shapes and literal domains. This is the only architecture compatible with the product constraint that type information must come from the official compiler while syntax-only extraction remains available.

## 2. What TypeScript 7 exposes

TypeScript 7.0.2 is Apache-2.0. Projects already install it as a native binary package. Its public npm exports include `typescript/unstable/sync`, `typescript/unstable/async`, `typescript/unstable/fs`, `typescript/unstable/proto` and `typescript/unstable/ast`. The `unstable/` path is part of the evidence: 7.0 does not provide a stable programmatic API contract. TypeScript 7.1 exposes the compiler service through the stable subpaths `typescript/sync`, `typescript/async`, `typescript/fs`, `typescript/proto` and `typescript/ast`, without the `unstable/` prefix. The production adapter resolves the installed package's `exports` map: it uses `./sync` and `./ast` when declared, and `./unstable/sync` and `./unstable/ast` for 7.0. It does not select packages or behavior by a version-number switch.

One shared discovery implementation locates the compiler package before the exports map is read, and every consumer (the semantic service, the scan fact extractor, the Vite syntax fallback, native screen discovery and `dui check-ts`) uses it. A direct `typescript` installation at a stable 7.x version wins. Otherwise the project's own declared dependencies whose spec is an npm alias of `typescript` (`npm:typescript@…`) are the candidates: each alias directory is resolved through Node resolution from the project root and accepted only when the installed package manifest declares `"name": "typescript"` at a stable 7.x version. Identity comes from the installed package, never from the alias name, so no alias name is hard-coded. More than one valid candidate fails closed with an ambiguity diagnostic instead of an arbitrary pick, and every rejection names the candidate and the reason. The compiler provenance recorded with compiler facts names the resolved package directory, so evidence from an aliased install is distinguishable from a direct installation.

The API is not a conventional in-process JavaScript object graph. It runs the native compiler as a service. Symbols, types and AST nodes are protocol objects; checker requests are sent to that service. The sync API exposes project snapshots, programs, source files, diagnostics and checker queries including `getTypeAtLocation`, `getSymbolAtLocation`, `getAliasedSymbol`, `getPropertiesOfType` and `typeToString`. The snapshot shape changed inside the 7.x line: 7.0 creates and updates snapshots through `API.updateSnapshot` and looks up `snapshot.getProject`; 7.1 creates the first snapshot through `API.createSnapshot`, applies later changes through `snapshot.update`, and looks up `snapshot.getConfiguredProject`. File invalidation changes with it: 7.0 accepts `fileChanges`, while 7.1 accepts `fileNotifications` and updates dirty programs only when the snapshot operation requests `ensurePrograms`. The adapter feature-detects these methods on the official surface and translates the change notification shape at that capability boundary.

A Rust adapter can therefore use the checker through Node without reimplementing type checking. It cannot treat the API as zero-cost: every query crosses the client/server protocol unless batched, and a new program/snapshot is far too expensive for the 66 ms hot-reload target. A production design needs a long-lived compiler service and snapshot updates, not one compiler startup per file save.

Two measured integration hazards:

- Calling `getAliasedSymbol` without first proving that a symbol is an alias crashed the 7.1 beta compiler service in the spike probe. The production adapter must guard symbol flags and treat service failure as unavailable type evidence, never as a map failure.
- TypeScript 7 uses platform-specific optional binary packages. Copying a macOS `node_modules` tree to Linux left `@typescript/typescript-linux-x64` absent. Real installs normally select the right package, but dui must diagnose and degrade cleanly when the project tree is copied across operating systems.
- TypeScript 7.1 lazily caches many API, program and checker methods through prototype getters. Reading such a property from the prototype during feature detection permanently binds it to the prototype instead of an instance, after which official-service calls fail inside the protocol layer. Feature detection must inspect property descriptors (`value` or `get`) without invoking the getter.

## 3. Prototype

The spike adds no default-path behavior. With `DUI_TS_COMPILER_SPIKE=1`:

1. `dui map` reuses the existing official-compiler `typeQueries` call instead of starting a second compiler.
2. In addition to the existing runtime-input candidates, it queries every slot binding (capped at 1024) by exact UTF-8-byte-to-UTF-16-position range.
3. Checker shapes are translated into schema-v1 facts: primitive types, closed literal enums, arrays, and bounded object shapes as compiler-origin item schemas. Prop types never become defaults. Only a singleton literal type may become a runtime-owned slot value; unions remain domains, not values.
4. Facts are marked `origin: "compiler"`. Missing, non-singleton, recursive, oversized or unsupported shapes remain unknown.

The prototype does not evaluate JavaScript. It does not treat a type as a value except when the checker proves a singleton literal type.

## 4. Measurements

Values are matches / wrong / unresolved / not-comparable / missing from `audit-chrome-oracle.mts`; geometry is the all-axis within-4px share from `compare-geometry.mts`; map time is wall time of `dui map` in the harness, debug binary on the same Boat VM.

| Screen | Extractor | Audit values | Wrong | Within 4px | `dui map` |
|---|---|---:|---:|---:|---:|
| Obora login default, 1440px | main | 590 / 0 / 15 / 152 / 50 | 0 | 4.3% (1/23) | 191.6 s |
| Obora login default, 1440px | compiler spike | identical component subtree; same audit rows | 0 | same as main | 187.1 s |
| `/demo` viewer, 1440px | main | 7182 / 0 / 218 / 1996 / 618 | 0 | 16.2% (46/284) | 75.9 s |
| `/demo` viewer, 1440px | compiler spike | identical component subtree; same audit rows | 0 | same as main | 56.0 s |

Semantic coverage is separate from rendered style coverage. On `/demo`, the spike translated 88 slot types, reduced unknown slot types from 322 to 291, and added 64 compiler-origin item schemas. On Obora it translated 251 slot types, reduced unknown slot types from 2510 to 2364, and added 362 compiler-origin item schemas. No singleton values were proven. This distinction matters: better type facts do not automatically resolve rendered CSS values.


Expanded-component diff (`model_diff.py`) was exactly zero for both apps: `newlyResolved 0`, `newlyUnresolved 0`, `changed 0`, `onlyBefore 0`, `onlyAfter 0`. Therefore the spike inherits the same audit and geometry rows as main for these targets; running the renderer twice would measure noise, not a semantic difference. The audit and geometry rows above are for the default login state, not the richer bag-object review state.

| Semantic coverage | Slots | Unknown slot types | Compiler-origin slots | Item schemas | Compiler-origin schemas |
|---|---:|---:|---:|---:|---:|
| Obora main | 5003 | 2510 | 0 | 595 | 0 |
| Obora spike | 5003 | 2364 | 251 | 957 | 362 |
| `/demo` main | 598 | 322 | 0 | 98 | 0 |
| `/demo` spike | 598 | 291 | 88 | 162 | 64 |

Single-file hot reload was measured with the existing controlled fixture harness after relaxing only its unrelated strict parsed-file assertion in a temporary copy. Median latency was 27.0 ms and p95 was 28.5 ms (10 samples, debug binary, file write completion to changed in-memory revision visible over HTTP). The spike does not change the hot-path extraction code at all, so main and spike have the same hot-path cost by construction. This also exposes a design limitation of the spike: production compiler semantics must be inside the incremental path, not only initial `dui map`, or hot reload will lose them.

One prototype regression is important. On Obora the richer compiler shapes increased mock-generation work and, under the existing 512-unit work budget, reduced generated source-input states from 710 to 411; `mock:LoginPage.bag-object` disappeared. No rendered value became wrong, but this shows that compiler richness needs explicit prioritization and budgeting rather than simply asking for more facts.

The two `/demo` map times are not a statistically meaningful speed claim. They were single cold runs on a shared 4-vCPU VM while other measurement processes ran. They do show that reusing one already-started oracle and adding bounded queries did not create an order-of-magnitude slowdown in this prototype.

## 5. What the numbers mean

The dominant unresolved style rows are not TypeScript resolution failures. They are built-CSS cascade proofs (`Cannot prove the winning built CSS cascade`, `Cannot determine style value from built CSS`, and unsupported CSS values). A TypeScript checker cannot close them because they concern selector specificity, cascade order, custom-property substitution and the element environment.

The compiler layer does close a different class of gaps:

- import, re-export and alias targets;
- slot and prop types that syntax spells through aliases or generics;
- closed literal unions and boolean domains;
- object shapes for runtime input mocks, including shapes hidden behind hook return types;
- singleton literal values when the checker type itself proves the only possible value.

It does not close:

- effects or asynchronous completion (#743): the type of a promise/query is not its settled value;
- settled data (#746): runtime responses still need explicit inputs or captures;
- runtime-measured values: element geometry, media, clocks and viewport-dependent values are not static types;
- browser CSS cascade gaps, which are the dominant rendered-value unresolved family in these measurements;
- business logic: dui still must not execute application code on the default path.

## 6. Option B: emitted JavaScript plus source maps

Option B is weaker for this purpose. Example: a hook such as `useLoginController()` may return an object whose type is a large structural object. The checker can expose that object shape directly at the call expression. The emitted JavaScript contains only a call and property accesses. Source maps can correlate the call or property token with original locations, but they do not carry the generic instantiation, the object type, the literal union domain, or the alias target. Recovering values would require executing the emitted JavaScript or reimplementing inference over it. Execution is nondeterministic and outside the default path; inference would violate the official-compiler constraint.

Emitted artifacts remain useful for what they genuinely prove: compiled CSS, bundler output, route artifacts and source-map correlation during opt-in verification. They are not a replacement for checker semantics.

## 7. Migration path if adopted

1. Keep tree-sitter as the syntax scaffold and fallback. It owns JSX structure, branches, style syntax, source locations and recovery in broken files.
2. Introduce a compiler semantic overlay behind `TypeOracle`, not inside the pure core. Start with slot/prop types, object schemas and literal domains because they are already representable in schema v1.
3. Batch queries. Cache byte-to-code-unit conversion per file. Never walk the whole program once per query.
4. Run the compiler as a long-lived service for `dui open`/hot reload. Use snapshot updates once the stable TypeScript API supports them. A cold program per save is not acceptable.
5. Preserve unknowns. Type queries time out, fail, or return non-singleton/compound shapes → the existing syntax fact or unknown stays.
6. Only after the service is stable, replace syntax-only import/re-export resolution for projects with a supported compiler. Keep the syntax path for missing compilers, broken installations and unsupported versions.
7. Measure correctness before deletion: wrong must remain 0, proven values must not decrease, and hot reload must stay within budget on the production screens.

## 8. What would be deleted

`dui-lang-typescript` currently has about 43.5k lines of adapter source and 14.8k lines of Rust tests. A full compiler-first type/name layer would not delete most of it because most code models JSX, state rules, routes, CSS, fonts, images, framework rules and render expressions.

Realistic deletion after migration is small and concentrated:

- import/export binding and re-export chasing in `syntax.rs` and `lib.rs`;
- syntax-only `type_ref`/object-schema chase logic;
- parts of constant and local-symbol resolution where the checker can answer exactly;
- associated tests and fixtures.

Estimate: roughly 1k–2.5k adapter source lines plus tests, not tens of thousands. The large built-CSS, render-expression, routing and framework-analysis families stay regardless of the compiler decision.

## 9. Risks

| Risk | Evidence / consequence | Mitigation |
|---|---|---|
| Projects do not build or have type errors | Program creation can still produce partial types, but missing dependencies make facts unknown | Never fail `dui map`; keep syntax facts and unknowns |
| Speed | Cold project/program creation cannot fit 66 ms; protocol objects add per-query overhead | Persistent service, snapshots, batching, strict query caps |
| API stability | 7.0 exposes `unstable/`; 7.1 API is still beta in this research | Pin supported majors, feature-detect exports, isolate behind `TypeOracle` |
| Cross-platform binaries | Native optional packages differ by OS/architecture | Detect missing platform package and degrade; document reinstalling dependencies |
| Wrong semantic translation | A type is an upper bound, not a runtime value | Only singleton literal types may become values; props never acquire defaults from annotations |
| Recursive/large object shapes | Schema bloat or nontermination | Depth/field/count caps; unknown beyond the cap |
| Windows/macOS/Linux path and encoding differences | Source-model locations are UTF-8 bytes; compiler positions are UTF-16 code units | Central conversion tests with non-ASCII text before every target range |

## 10. Recommendation

Recommendation: **compiler-first semantic overlay with a syntax fallback; do not fully switch.**

Use the official compiler where it is available for names, aliases, types, literal domains and object schemas. Keep tree-sitter as the extraction scaffold and as the complete fallback. Do not delete broad syntax extraction families. The measured benefit is real but concentrated in semantic coverage and type-derived input mocks; it does not solve the dominant rendered-CSS unresolved rows, and a cold compiler cannot meet hot-reload timing.

## 11. Decision questions for the maintainer

1. Is the TypeScript 7.0 `typescript/unstable/*` API acceptable inside the `TypeOracle` boundary, and how must the adapter also admit the TypeScript 7.1 stable subpaths?
2. Should compiler evidence remain an overlay in `dui` (current architecture) or move into `dui-lang-typescript` behind an adapter interface?
3. Is a persistent TypeScript compiler service acceptable for `dui open`/hot reload? If yes, what lifetime and memory cap apply?
4. What query budget should be guaranteed per map and per hot update (1024 slot queries in the spike is arbitrary)?
5. Should compiler-derived item schemas use declaration locations instead of the use-site locations used by this spike, even though that requires additional symbol queries?
6. Does the measured improvement in type-derived input states justify migration before the stable API, or should the first production step be limited to documentation and service infrastructure?

## 12. Decision

The maintainer decided on 2026-12-04, answering the questions in §11:

| Question | Decision |
|---|---|
| Direction | **Compiler semantic overlay with a syntax fallback.** Do not fully switch. Projects without a supported compiler, or with a broken installation, keep the syntax-only path. |
| TypeScript 7 API subpaths | **Use the official 7.x API, but only behind `TypeOracle`.** Resolve `sync` and `ast` from the installed package's `exports` map, accepting the stable subpath and the 7.0 `unstable/` subpath. Feature-detect each export and method without invoking lazy prototype getters. Any absence, error or crash of the compiler service is unavailable type evidence that falls back silently. It never fails `dui map`. |
| Persistent compiler service | **Allowed for `dui open` and hot reload only, with a memory cap.** When the cap or a health check fails, the service stops and the syntax path continues. The default `dui map` path does not keep a service alive. |
| Priority | **Built-CSS cascade proofs first.** They are the dominant unresolved family in the measurements in §4–§5. The overlay follows, starting with slot types and object shapes for type-derived input states. A mock-state prioritization rule must land with it so richer shapes cannot crowd out existing review states (the spike dropped Obora `mock:LoginPage.bag-object` under the 512-unit budget). |

Corollary for adapter work: new syntax-shape rules that simulate application behavior are accepted only when a measured screen exercises them. Values that depend on runtime behavior are offered as selectable states (type-derived inputs, project-declared states) rather than simulated. **Amended 2026-12-04 ([#762](https://github.com/de-novo/dui/issues/762)):** on the web, such values are computed by executing the app's built JS under the selected state in dui's browserless runtime. The compiler overlay still supplies types for the state space and for input mocks.


## 13. Implementation outcome

Measured on Obora with the production release build at the TypeScript 7.0.2 input (2026-12-05):

- Compiler overlay: 463 compiler-origin slot types and 520-plus compiler-origin item schemas in the stored source model; one measured run produced 580 item schemas after whole-props object properties were resolved correctly. Examples include `LoginPage.bag` as an object schema, `LoginPage.consent` as `false | true`, `LoginCard.step` as `"email" | "otp"`, and `AppShell.session` as the named session property rather than the whole props object.
- Review states: 710 total states, 668 single-input type-derived states, and the existing `mock:LoginPage.bag-object` state is preserved byte-for-byte against the 2026-12-05 main baseline. The default state is unchanged.
- Static-site cost: `dui map` on the static HTML dui site remains 0.11 s with a main release binary versus 0.12 s with the overlay build; the TypeScript service does not engage there.
- Memory: TypeScript project open plus the 1024-position batch peaks at about 892–924 MiB in the service process tree. The production default memory cap is therefore 1024 MiB (`DUI_TS_ORACLE_MEMORY_MB`); exceeding it remains unavailable evidence and falls back to syntax.
- Service batch shape: the official checker's batched position API answers all 1024 Obora positions in one request. Direct binding positions avoid materializing and traversing AST node objects; whole-props object positions are resolved through checker property symbols.

Performance closure (2026-12-05, Obora production release build):

- One-shot `dui map`: the compiler project is opened while syntax extraction runs. A measured end-to-end map completed in 110.8 s internal wall time (111.7 s process real time); syntax extraction accounted for 107.5 s, the post-extraction 1024-position semantic batch for 1.6 s, overlay application for 14 ms, and service startup for 114 ms overlapped with extraction. This removes the earlier serialized service-open cost; residual post-extraction compiler cost is about 1.6% of extraction time in that run.
- Hot reload: 10 controlled saves of `apps/obora-web/src/routes/login-card.tsx` re-parsed only that file in every case. Median/p95 edit-to-visible-model latency was 1983.5/2216.7 ms with the main release binary, 2539.7/2671.6 ms with the overlay service healthy, and 2428.0/2534.0 ms with compiler evidence forced unavailable. The same-binary healthy-versus-fallback overlay delta is therefore +111.7 ms median (+4.6%) and +137.6 ms p95; syntax extraction remains the dominant cost at roughly 2.3–2.4 s per save. Changed-file compiler snapshots are warmed while extraction runs.
- Correctness gates: Obora and `/demo` source-model and source-inputs outputs are byte-identical before and after the performance changes. Harness v2 audit counts and geometry alignments are unchanged in both static and executed modes, with zero wrong values and no proven-match regression. The geometry-summary comparison additionally shows one static-site row outside the 2 px band on each page in both modes, plus one static-only `/demo` 390 px background-clip mismatch relative to the stored baseline; these are not compiler-overlay evidence changes. The overfit scan reports zero hits.
