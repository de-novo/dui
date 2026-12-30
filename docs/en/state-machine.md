# Extracting and replaying application state

English | [简体中文](../zh-CN/state-machine.md) | [한국어](../ko/state-machine.md)

**Design decided 2026-12-28.** The target is a platform-independent extended finite state machine (EFSM) with hierarchy and parallel regions. Given a build revision and controlled inputs, explain how a screen was reached, which actions are available next and what remains unknown. This is a target contract. [Web implementation order](roadmap.md#web-implementation-order) and the [release gate](roadmap.md#release-gate) still apply.

<a id="visual-milestones"></a>

## Rust state machine milestones

Use Rust 2024 for graph decisions in `dui-core`, exploration and cancellation in `dui-app`, platform integration and verification. Keep live objects in the adapter. Where a host cannot load Rust directly, limit TypeScript to the binding. Compare results, failures and resource limits before retiring each legacy implementation.

- **v0.0.1 · Web.** Replay keyboard, pointer and touch actions on visible controls. Preserve navigation, controlled session and response variants and timed events that change the screen or next action ([#2219](https://github.com/de-novo/dui/issues/2219)–[#2224](https://github.com/de-novo/dui/issues/2224)). Distinguish candidate, observed, blocked and unvisited actions. Preserve distinct histories even when screens look identical.
- **v0.0.1 · Verification.** Restore a selected path in both GPUI viewers ([#2228](https://github.com/de-novo/dui/issues/2228)). Compare a real project's actions, next choices and final paint against an independent trace at 390×844 and 1440×920 ([#2229](https://github.com/de-novo/dui/issues/2229)). After rapid saves and recovery, compare the latest revision with a clean run and reject stale results. Report unknowns and missed updates.
- **v0.0.2–v0.0.5.** Add Flutter, React Native, iOS and Android adapters in order. Verify one real transition and its next action independently on each platform using the common model.
- **v0.1.0.** Stabilize source conditions and effects ([#2225](https://github.com/de-novo/dui/issues/2225)), nested and parallel regions ([#2226](https://github.com/de-novo/dui/issues/2226)) and reuse of proven equivalent paths ([#2227](https://github.com/de-novo/dui/issues/2227)). Bring forward only the parts required by a concrete screen or next action. Missing evidence stays explicit in the viewer.
- **v0.2.0.** Apply the same replay checks to desktop apps.

## 1. Model and semantics

A **control state** names a mode of behavior. A **configuration** records the active states, known variable values and environment at one step. Finite control states can describe an unbounded set of configurations. Each run records a finite graph with explicit gaps.

- An atomic state has no children. A compound state selects one active child in its region. A parallel state activates all its regions, each with its own selection. A final state completes its region. Record unknown selections explicitly. Require evidence for nesting, independence and completion.
- A transition rule relates source and target states through an event, an optional guard on the preceding configuration and ordered effects. Preserve event order across regions. Leave unresolved conflicts and unknown guards or effects explicit. A missing guard of unknown meaning cannot authorize an action.
- An observed edge references the starting and resulting configurations, action, ordered external inputs and evidence. Keep observation identity separate from control state identity. Preserve an executed action with no visible change. A disabled control alone supplies no executed edge.

For example, carts with 1 and 2 items can share a nonempty control state. Removing an item from each yields different configurations. These two runs alone cannot establish a general rule for all quantities.

## 2. Extraction and ownership

Follow the [engine boundaries](architecture.md#engine-boundaries). Source adapters provide candidate domains, branches, dependencies and locations. Only the project's official compiler supplies types. Preserve candidates without execution. When an executable build is available without sources, retain observations and mark missing source links.

The existing Host supplies build or server inputs. Platform adapters retain live handles, callbacks and queues. Record supported operations and missing capabilities per run. Preserve platform event details alongside common action meanings. Keep the three existing ports.

Rust in dui-core owns pure graph decisions and versioned facts. dui-app coordinates exploration and cancellation. The CLI wires adapters. GPUI reads the model. Coordinate schema changes with [the source model](source-model.md) before adding serialized fields. Add a crate only for an independent consumer or dependency boundary.

## 3. Exploration and replay

Start with [controlled inputs](https://github.com/de-novo/dui/issues/1753) and [bounded Web actions](https://github.com/de-novo/dui/issues/2186). Restore the same revision, entry point, environment, sample storage, clock, seed and response schedule. Replay the ordered prefix before trying a sibling action. Record focus, input, timers, responses and the observation boundary. Keep secrets out of evidence.

Explore shortest paths first with a stable action order. Bound depth, steps, time and memory. Record pending branches and the stopping reason. Keep failed attempts separate from successful observations. Never merge paths on pixels, tree equality or a digest alone. Retain both histories when equivalence is unknown.

## 4. Verification and delivery

1. First [project recorded steps](https://github.com/de-novo/dui/issues/2192) into the common model. Test an unchanged first click followed by divergent second clicks, a disabled action and a missing response. Preserve both histories, the unvisited branch and the gap. Reject dangling references and mixed revisions.
2. For [the first Web replay](https://github.com/de-novo/dui/issues/2043), compare fresh executions including next actions and input order. Record replay verification separately from candidate origin and observation. Check the shipped path at 390×844 and 1440×920 in both viewers.
3. [After a save](https://github.com/de-novo/dui/issues/1931), reject stale results. Recompute affected paths or rerun fully when dependencies are uncertain. Compare identity, evidence, layout and paint with a clean run. Report input size, time, peak memory and repeated work.
4. Exercise hierarchy and parallel regions on evidenced cases. Validate each additional platform independently. Enumerate finite domains for qualification and check rules, boundaries and invalid values for open domains. Sampling alone cannot establish completeness.

## 5. Testing the projection

Run `cargo test --locked -p dui-core state_machine`. The pure Rust function `dui_core::state_machine::project` borrows recorded traces for one revision. Each successful step creates a visit keyed by replay and visit number, even when it reuses an observation. A gap stays at the current visit. A missing observation reference invalidates the projection. The tests use synthetic traces and establish no worker execution, serialized schema, viewer or support matrix result.

## 6. Replay a Web build

Run from the repository root after `npm ci`. The [client](../../fixtures/state-replay/client.ts) reads a labelled sample session. The [inputs](../../fixtures/state-replay/inputs.json) focus the search field, replace its text, click twice and retry after a 503. The first click leaves the markup unchanged. The second displays a failure. Retry displays `Recovered`.

```sh
cargo build --locked -p dui
app=$(mktemp -d)
cp fixtures/state-replay/index.html fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/client.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --inputs fixtures/state-replay/inputs.json --execute --width 390 --height 844 --out "$run/search.json"
jq '.executedDocument.replay.steps[] | [.kind, .targetId, .outcome]' "$run/search.json"
```

Use the selected state's [execution.replay plan](web-viewer.md#replay-example). Supply a case `id` and 1–16 `steps`. Each step has a `kind` and a `targetId` naming a document element by ID or [tree address](#target-scope). Only `input` accepts a `sampleId` and a synthetic `value` of at most 512 UTF-16 code units. It replaces the text and dispatches `input` and `change`. Use synthetic data only. The application can echo its inputs into the page or logs.

Each operation settles in the same bounded worker before the next target lookup. The [model](source-model.md#action-replay) records an outcome for every command. `disabled` and `readOnly` skip that command. `missing`, `ambiguous` and `unsupported` leave the remaining commands `unvisited`. A skipped command creates no edge. DOM dispatch alone cannot establish keyboard, trusted pointer or hit-test behavior.

Run `cargo test --locked -p dui --test browserless_expand_cli --test exploration_deadlines exploration::` for guest and sample sessions at 390×844 and 1440×920, request variants, failure and recovery.

## 7. Explore the next actions

Continue from the build in §6. Stop the explicit plan after the outage and try two choices from that screen.

```sh
jq '.states.default.execution.replay.steps |= .[:4]' fixtures/state-replay/inputs.json > "$app/outage.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$app/outage.json" \
  --explore --explore-depth 1 --explore-runs 3 --out "$run/graph-replay.json"
jq '.replays[] | [.id, .forkedAt, .trace.replay.steps[-1].targetId, .trace.pages[-1].requests]' "$run/graph-replay.json"
```

The first path (`r0`) ends at visit 4 after the 503 response. Both children repeat the prefix. `r1` clicks Search again and `r2` clicks Retry, which receives 200. Omit `execution.replay` to start discovery at the initial page. To run as a guest, remove the sample session storage and its provenance.

To archive this plan with the build, put `{"sourceInputs":"outage.json"}` in `dui.json` next to the built `index.html` and `outage.json`. Run `dui map` again and use the new archive for both `--explore` and `--replay`. Omit `--inputs` on both commands to read the saved inputs. Changing the saved sample invalidates the recorded path.

`--explore` writes a version 1 graph to `--out`. Each path preserves its checked replay in `trace.replay` when present. `trace.pages` starts with the initial observation and adds one per dispatched action. Configuration IDs pair a replay with a visit number. Step and page references are relative to that trace. Markup equality never merges visits. Source slots and branch arms stay candidates with pointers into the original model. Each configuration’s `regions` records the observed control modes and focus together. For example, an enabled text field can be editable or read-only. The focus path stays unknown if none of the recorded controls has focus. The graph does not infer application guards, effects, hierarchy or parallelism from DOM nesting.

- Discovery records up to 128 buttons, text controls, checkboxes, radio buttons, selects and regions with [gesture listeners](#pointer-replay) in tree order. It uses literal IDs or [scoped addresses](#target-scope). Each visit keeps its omissions and the reasons for them.
- The explorer tries buttons and choices, then text field focus or editing, then focus on the other controls in document order within each group. Generated edits use the synthetic text `sample`. The graph records a reference to the sample. Each sibling starts in a fresh worker and must reproduce every preceding observation. A second execution must also match. The last group tries [keyboard actions](#keyboard-replay) on the focused form control.
- `--explore-depth` defaults to 4 additional steps, up to 16. `--explore-runs` defaults to 12 attempts including the initial plan, up to 64. The search permits 16 total steps per path, 256 planned steps across attempts including prefixes, 30 seconds and 8 MiB of retained serialized traces. Worker time and memory limits still apply. The CLI summary reports elapsed time and worker measurements separately.
- Within an offline search of a build, also in follow mode, the first run of a path measures each control check of the host in the document of that visit. No boxes carry over from another path. If the application also reads geometry, the path starts again, and its second run measures the checks. So do the later paths of the search. A check that gets no layout, for example after the address changes, is answered by a second run with the settled boxes. An independent run must reproduce the result. Restoring a path with `--replay` measures the same way. Served pages measure as a single replay does.
- `gaps` records blocked steps and their untouched suffixes. `unvisited` lists choices skipped by the policy or a limit. `unresolved` lists pending responses and omitted controls. `failed` lists failed attempts and divergent repeats. At the search deadline, an interrupted attempt is `failed` and each queued choice is `unvisited`. Both carry `time-limit`. The report contains no raw request URLs or response bodies. `httpStatus` is included when observed. Ledger references are local to that execution.
- The search checks the model, archive snapshot, selected inputs and files consumed across all paths before replacing the report. Remap when the source model changes. Use §10 to follow the same archive and build. [#1931](https://github.com/de-novo/dui/issues/1931) tracks viewer publication.

To turn a path into an expanded screen, pass its ID with the original inputs.

```sh
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$app/outage.json" \
  --replay "$run/graph-replay.json" --replay-id r2 --out "$run/recovered.json"
jq '.executedDocument.replay.steps[-1]' "$run/recovered.json"
```

The CLI reruns the build and checks the model and input digests, the files consumed by the selected path, the environment and every step before replacing the output. A changed sample or even a whitespace-only change to the built script invalidates the path. A graph saved before [#2767](https://github.com/de-novo/dui/issues/2767) can hold wrong positions of controls that moved. Such a path is refused too. After a `replay-mismatch`, search again with `--explore`. The graph contains digests of the inputs. Use synthetic data even when sharing only the graph.

<a id="cached-replay"></a>

### Replaying cached stylesheets

A linked stylesheet can move a control without changing the DOM. During exploration and restoration the shell looks up the initial document’s external stylesheets, their imports and font sources in the existing resource cache. It uses the same URL, MIME, request mode, integrity and byte limits as offline execution. It sends no request to fill the cache. Explicit asset prefixes keep their local resolution rules.

A hit, a refusal and a missing response are distinct inputs. A change in the response bytes or headers, or a newly available import, invalidates the saved path. The graph stores the combined digest. The live session retains the lookup keys privately to recheck a saved path. An unplaced import still leaves the cascade unresolved. Unknown geometry during a control probe leaves pointer access unknown. When the application itself reads an unproven rectangle, the model also records `layout-read-unknown`.

The [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/cached.rs) seeds an isolated cache for the [built entry](../../fixtures/state-replay/cached.html). It checks a 128×48 button at 390×844 and 1440×920 and compares the restored model and boxes with clean execution. [#2309](https://github.com/de-novo/dui/issues/2309) tracks this boundary.

```sh
cargo test --locked -p dui --test browserless_expand_cli exploration::cached::
```

<a id="replay-cases"></a>

## 8. Replay cases and evidence

The [case file](../../fixtures/state-replay/cases.json) selects action indices from the [example](../../fixtures/state-replay/inputs.json). The [Rust matrix](../../rules/support-matrix.v1.json) indexes `web.catalog.<id>.<width>x<height>` under `replayCases` with the fixture digest, reference revision and [regression](../../crates/dui/tests/browserless_expand_cli/exploration.rs). Run `npm run support:matrix -- --check` and the test in §6. The 21 cases at 390×844 and 1442×920 give 40 expectations. None establishes Web qualification.

| ID | Session | Expected output |
| --- | --- | --- |
| `focus` | guest | `Ready`, query focused |
| `cached` | guest | `Focused`, cached control geometry |
| `edit` | guest | `Ready`, value changed |
| `disabled` | guest | `disabled` → `focus query` |
| `armed` | sample | `Ready`, unchanged markup |
| `guest` | guest | `Guest` |
| `loading` | sample | `Loading`, pending |
| `empty` | sample | `Empty`, 200 |
| `success` | sample | `Found`, 200 |
| `failure` | sample | `Failed`, request rejected |
| `outage` | sample | `Failed`, 503 |
| `retry` | sample | `Recovered`, 200 |
| `live` | guest | `r1` → `Guest` |
| `refresh` | guest | `r1` → `Details` → `Blue` |
| `choices` | guest | `accept express plus green` |
| `keyboard` | guest | `invalid shortcut go cancelled send` |
| `targets` | guest | `first right shadow slot frame` |
| `pointer` | guest | `open close grab release grab cancel drop touch scroll resize done` |
| `history` | guest | `Cart` |
| `variants` | sample | `Ready` |
| `schedule` | sample | `tick tick timeout abort retry left right feed news offline feed restored socket update closed socket online` |
| `graph` | sample | `tick tick timeout abort retry left right` |

The [built sheet](../../fixtures/state-replay/catalog.built.css) exercises asymmetric corners, inherited text, clipping and disabled controls. `caret-animation: manual` stays in `unmodeledStyle`. The [style matrix](support-matrix.md) counts style evidence separately. Root font size, button text metrics, trusted input, complete interaction coverage and other platforms remain unverified.

## 9. Replay a served page

Use the build and archive from §6. Point an existing local HTTP server at `$app` and set `origin` below to its loopback origin. The server must return the same files on repeated reads. The guest plan ends with the unchanged click. Path `r1` clicks Search again and shows `Guest`.

```sh
origin=http://127.0.0.1:5173
jq '.states.default.execution |= (del(.sessionStorage) | .replay.steps |= .[:3])' \
  fixtures/state-replay/inputs.json > "$run/guest.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --server "$origin" --width 390 --height 844 --inputs "$run/guest.json" \
  --explore --explore-depth 1 --explore-runs 2 --out "$run/live.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --server "$origin" --width 390 --height 844 --inputs "$run/guest.json" \
  --replay "$run/live.json" --replay-id r1 --out "$run/guest-model.json"
```

Both commands use the same origin and route (`/` by default, or `--execute-route`). Each path runs in fresh workers. The graph binds the page, scripts, styles and other observed responses to their byte digests. It omits raw addresses and response bodies. Before replacing the output, dui checks these resources again. A refused response, a change during search or a mismatch on replay preserves the previous file. Even a change to an unused handler in a loaded script invalidates the path.

For this one-shot check, the initial document and final resource verification each have a separate deadline of 10 seconds by default (`--execute-timeout-ms`, at most 30 seconds) and a 32 MiB limit per HTTP response including headers. The check samples a running server and cannot guarantee an atomic snapshot between requests.

## 10. Refresh after a save

Run from the repository root after building dui as in §6. The [client](../../fixtures/state-replay/refresh.ts) loads [details](../../fixtures/state-replay/details.ts) only when the first button is activated. To follow a served build, supply `--server "$origin"` as in §9 and serve the same output directory.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/refresh.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/refresh.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
printf 'app=%s\n' "$app"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --explore --follow --explore-depth 1 --explore-runs 3 \
  --out "$run/following.json"
```

After the first report, copy the printed `app=…` assignment into a second terminal and run the edit there.

```sh
sed 's/Details/Blue/' "$app/details.js" > "$app/details.new"
mv "$app/details.new" "$app/details.js"
```

The first line with `"status":"ok"` reports 3 executed paths. The next reports `refresh.executedPaths` of 1 and `refresh.reusedPaths` of 2. The entry and the summary path still match. Editing `refresh.js` invalidates all 3. Counts of unvisited choices are separate. Use §7 to restore `r1` from the latest graph. Stop the follower with Ctrl+C.

The follower checks once per second after each pass. It checks the model, archive, selected inputs, environment and the files or served responses read along each prefix. Reuse stays in one process. Missing proof or more than 8 MiB of dependency evidence forces fresh work. A path that fails does not hold back the others: the graph is published and lists it under `failed` with its reason, as a search without `--follow` does. The next pass then searches every path again, and an equal graph is not published twice. The same holds with `--server`, unless the path is refused a file that the last graph was made with, as while a build is being written: then the result is stale. The follower waits as long as the page asks for a file that stays gone. Without `--follow`, a file that is saved during the search and that only one path reads can list that path as failed once; search again. A stale result, an interrupted run or a passed deadline leaves the previous file in place. A `waiting` line reports the problem. Changes to known local inputs can cancel a worker. The final checks include server answers before replacement. The [regression](../../crates/dui/tests/browserless_expand_cli/exploration/live/refresh.rs) compares complete graphs and restored models at 390×844 and 1440×920. This measures CLI publication. [#1931](https://github.com/de-novo/dui/issues/1931) tracks the final painted frame.

<a id="native-choices"></a>

## 11. Native choices

After §6, build the [choice client](../../fixtures/state-replay/choices.ts) and use the [ordered plan](../../fixtures/state-replay/choices.json).

```sh
app=$(mktemp -d)
cp fixtures/state-replay/choices.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/choices.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/choices.json \
  --explore --explore-runs 1 --out "$run/choices-graph.json"
jq '.replays[0].trace.replay.steps[5], .transitions[5]' "$run/choices-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/choices.json \
  --replay "$run/choices-graph.json" --replay-id r0 --out "$run/choices-model.json"
```

The plan accepts delivery, selects express twice, selects Plus twice, adds Green, removes Red and applies. The result is `accept express plus green`. The sixth step changes the active selection and the available action from `select tags green` to `deselect tags green`. The markup stays the same. A repeated click on the chosen radio still fires `click`. Repeating a selection with no change fires no `input` or `change`.

Use `click` for checkboxes and radios. `select` sets one option in a single or multiple select. `deselect` clears one option only in a multiple select. Supply the select’s `targetId` and the option’s `optionId`. The worker resolves both again and checks ownership and disabled ancestors. A change dispatches `input` then `change`. The page observation covers up to 128 options across the controls. Missing, repeated, hidden, inert or excess option IDs count toward `omitted`. Disabled choices remain in the evidence. CSS hit testing and trusted input are separate checks.

The [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/choices.rs) checks discovery, restored paths and the [expected event sequence](../../fixtures/state-replay/choices-expected.json) at both sizes. To compare the compiled client independently on Linux, run `cargo test --locked -p dui --bin dui chromium::replay_reference::native_choices -- --ignored --nocapture`. Only the explicit reference test launches Chromium.

<a id="keyboard-replay"></a>

## 12. Keyboard and submitters

After §6, build the [keyboard client](../../fixtures/state-replay/keyboard.ts) and run the [12 commands](../../fixtures/state-replay/keyboard.json).

```sh
app=$(mktemp -d)
cp fixtures/state-replay/keyboard.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/keyboard.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/keyboard.json \
  --explore --explore-runs 1 --out "$run/keyboard-graph.json"
jq '.replays[0].trace.replay.steps[1].keyboard, .replays[0].trace.replay.steps[11].keyboard' "$run/keyboard-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/keyboard.json \
  --replay "$run/keyboard-graph.json" --replay-id r0 --out "$run/keyboard-model.json"
```

The empty required field receives `invalid` after Enter. `Ctrl+k` invokes the app’s shortcut. After the sample edit, Tab skips the disabled control, Shift+Tab returns to the field and Enter uses `go`. The app cancels Space on `cancel`. Space on `send` activates it after `keyup`. The final text is `invalid shortcut go cancelled send`.

Discovery lists Tab and Shift+Tab for focused form controls and attempts activation where applicable. Supply shortcuts in the plan. Keys are synthetic. Trusted input, text composition, traversal beyond the document and native image submission remain unverified. Use `input` for sample edits. See the [evidence fields](source-model.md#action-replay).

The [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/keyboard.rs) checks [event order](../../fixtures/state-replay/keyboard-expected.json), focus, available actions and the restored form at both sizes. Run `cargo test --locked -p dui --bin dui chromium::replay_reference::native_keyboard -- --ignored --nocapture` for the independent browser check.

### Live form state and focus

The [focus fixture](../../fixtures/state-replay/focus.ts) checks the clock and form fields used by the keyboard and choice cases. It removes a frame while a focus check is pending and disables the focused input. Within the document the recorded sequence is `delivery@0 delivery@15 page@16`. Each document keeps the first pending check. A destroyed document cannot receive it. A check alone does not advance the clock or offer a new state.

Rust owns the [timeline](../../adapters/browserless-execute/rules/instants.rs), [field selection and origin](../../adapters/browserless-execute/rules/document/fields.rs), [tab order](../../adapters/browserless-execute/rules/document/traversal.rs) and [submitter choice](../../adapters/browserless-execute/rules/document/keyboard.rs). The Node and jsdom host retains live handles, reads properties, parses markup, compares strings and dispatches events. An edited `value` attribute is compared with the current markup. The fixture reports `saved` from `markup`, the changed selection from `property`, and no file value.

Run the [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/choices.rs) at 390×844 and 1440×920 with the [input](../../fixtures/state-replay/focus.json). It checks the existing observations and adds no release verdict.

```sh
cargo test --locked -p dui --test browserless_expand_cli deferred_focus_and_changed_markup
cargo test --locked -p dui-check --example worker-rules
```

<a id="target-scope"></a>

## 13. Targets across DOM trees

After §6, build the [target client](../../fixtures/state-replay/targets.ts) and run the [five commands](../../fixtures/state-replay/targets.json).

```sh
app=$(mktemp -d)
cp fixtures/state-replay/targets.html "$app/index.html"
cp fixtures/state-replay/targets.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/targets.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/targets.json \
  --explore --explore-runs 1 --out "$run/targets-graph.json"
jq '.replays[0].trace.pages[0] | {controls,omissions}' "$run/targets-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/targets.json \
  --replay "$run/targets-graph.json" --replay-id r0 --out "$run/targets-model.json"
```

The first button replaces itself. Its address changes from `@1.2.1.1~1` to `@1.2.1.1~2`. Reusing the old address returns `missing`. The plan chooses the second of two `clone` buttons, activates a button in the open root, a slotted child and a button in an accessible child document. It yields `first right shadow slot frame`. The document listener sees `panel` for the shadow button and `slotted` for the light child.

Each visit separates `access.focus` and `access.pointer`. The point probe tests the center of a measured box after viewport and rectangular overflow clipping. A sibling that covers the point can leave a control focusable. The `off` button lies outside 390×844 and inside 1440×920. An unknown box, unsupported stacking order or unmeasured child tree leaves an explicit gap. `click` requests DOM activation independently of a pointer hit.

The walk visits at most 4096 elements, 48 address segments and 128 controls. `omissions` distinguishes hidden, inert and unassigned content, inaccessible frames, closed roots, unsupported controls, ambiguous addresses and exhausted bounds. A boundary counts once. Its contents are never enumerated. See the [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/targets.rs) and [native observations](../../fixtures/state-replay/targets-expected.json). Run `cargo test --locked -p dui --bin dui chromium::replay_reference::targets::native_targets -- --ignored --nocapture` for the independent browser check. The browser checks point hits before moving focus because focus can scroll a clipped ancestor.

<a id="pointer-replay"></a>

## 14. Pointer capture, drag, touch and viewport changes

After §6, build the [gesture client](../../fixtures/state-replay/pointer.ts). The [11 commands](../../fixtures/state-replay/pointer.json) open and close an option, release a captured pointer over another element, cancel a second press, drop an item, touch a control and scroll the list. Resizing the window enables the final button.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/pointer.html "$app/index.html"
cp fixtures/state-replay/pointer.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/pointer.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/pointer.json \
  --explore --explore-runs 1 --out "$run/pointer-graph.json"
jq '.replays[0].trace.replay.steps[] | [.targetId,.gesture,.outcome,.motion]' "$run/pointer-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/pointer.json \
  --replay "$run/pointer-graph.json" --replay-id r0 --out "$run/pointer-model.json"
```

At both 390×844 and 1440×920 the list moves from 0 to 48 CSS pixels. The final 640×720 window shows `open close grab release grab cancel drop touch scroll resize done`. The [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/pointer.rs) checks the six points, 20 application events and available actions on a fresh replay. To compare with [native observations](../../fixtures/state-replay/pointer-expected.json), run `cargo test --locked -p dui --bin dui chromium::replay_reference::pointer::native_pointer -- --ignored --nocapture`.

Exploration can propose `hover`, `leave`, `press`, `release`, `cancel` and `touch` from direct listeners and the active pointer. A drag destination, wheel delta and new window dimensions come from the input plan. The worker dispatches synthetic events. The case checks acceptance of a drop without data. File transfers (#2152), CSS hover paint, continuous device motion, page zoom and restoration of every scroll offset (#315) remain unverified. Window resize records the size visible to the client and its media queries. It does not certify the resulting layout.

<a id="history-replay"></a>

## 15. History within one document

After §6, build the [router](../../fixtures/state-replay/history.ts) and replay [11 actions](../../fixtures/state-replay/history.json). The app handles the products link with `pushState`. The details link follows a fragment. Use `back` and `forward` with `targetId` set to `history`.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/history.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/history.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/history.json \
  --explore --explore-runs 1 --out "$run/history-graph.json"
jq '.replays[0].trace.replay.steps[] | [.targetId,.kind,.outcome,(.navigation|map(.kind))]' "$run/history-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/history.json \
  --replay "$run/history-graph.json" --replay-id r0 --out "$run/history-model.json"
```

The third action replaces the query and keeps entry 3. The fourth action pushes the same address and creates entry 4. Back and forward now change which actions are available even when the text still reads `Catalog`. After returning from `Details`, `cart` pushes and replaces in one click, discards the forward entry and shows `Cart`.

The [CLI test](../../crates/dui/tests/browserless_expand_cli/exploration/history.rs) compares the restored model to fresh execution of the same build and an explicit loopback server at both sizes. The [independent comparison](../../crates/dui/src/chromium/replay_reference/history.rs) reads browser history and checks [entry order and text](../../fixtures/state-replay/history-expected.json). Run `cargo test --locked -p dui --bin dui chromium::replay_reference::history:: -- --ignored --nocapture` with the browser configured as in §11.

Only same-document history is observed. A blocked destination, an unavailable document or a traversal outside the known list stops the path and leaves the tail unvisited. The server never fetches another document on behalf of the link. See [history evidence](source-model.md#action-replay).

<a id="replay-departure"></a>

### Steps that leave the screen

A replay belongs to one screen of the map. The page before the first step must prove the requested component. A later step never makes up for a first page without it. After each step the [route rule](../../crates/dui-expand/src/replay_route.rs) compares the addresses that the page had with the map. It reads the model and plain addresses only, so any page host can use it.

| Page after the step | Result |
| --- | --- |
| The route or route pattern of another screen | A transition to that screen, even while a shared layout keeps the source component mounted |
| The same screen with another query, fragment or path parameter | A state of the same screen |
| No screen, and the page still proves the source component | A state of the same screen with another address |
| No screen, and the page no longer proves the component | An unresolved destination, `unmapped` |
| Several matching screens | An unresolved destination, `ambiguous` |
| Another origin, or an address with credentials | An unresolved destination, `external`. The address stays blocked and nothing is fetched |
| The same address without the component | A state of the same screen with the diagnostic `replay-left-component` |

A redirect ends at its last screen. The addresses passed on the way stay in `via`, and declared redirects of the map are followed too. A link to another document of the application is named in the same way. The runtime holds one document, so the step keeps its outcome `documentUnavailable`.

The step that leaves the screen is recorded as `departure`:

```json
{
  "step": 2,
  "route": "/orders/42",
  "to": { "kind": "screen", "screen": "route:/orders/:id" },
  "via": ["/old-orders"],
  "inputs": { "queryKeys": ["page"], "storage": [], "sessionStorage": ["token"], "cookies": [] }
}
```

`step` is the zero-based index in `steps`, which names the action. All later steps are `unvisited`: they belong to a run of the destination. The source keeps the model of its own page before that step. dui runs the steps up to there again and rejects the result when they do not repeat. A graph trace has no page for the step and lists it as a gap with the reason `departure`. Exploration does not continue from it. An archive of all screens keeps the step in [`Screen.departures`](#saved-departures) and names the destination in the diagnostic `browserless-replay-departure`.

`inputs` holds only names. To run the destination with the same values, replay the same steps from `initialState`. `route` and `via` are paths without query or fragment. An external `route` is an origin and path, or only the scheme of an address such as `mailto:`. A path can hold a private value itself, so review it before sharing a model or graph. Coverage reports show [reviewed paths only](web-viewer.md) and do not copy `departure`.

<a id="saved-departures"></a>

**In an archive of all screens.** `dui expand --all-screens` writes each such step into the optional list `departures` of its screen:

```json
{
  "state": "signed-out", "replay": "open-orders", "step": 1, "action": "click",
  "element": "src/Login.tsx#Login/4",
  "route": "/orders",
  "to": { "kind": "screen", "screen": "route:/orders" },
  "inputs": { "queryKeys": [], "storage": [], "sessionStorage": [], "cookies": [] }
}
```

- `state` is the state in which the run began the step that left, also when it is `default`. The names of states are only in `source-inputs.json`, not in the model. The model check therefore asks for a name and doesn't claim that such a state exists. After a state is renamed, the old name stays until the next `dui expand`.
- `element` is the element of this screen that the step acted on. When there is none, `elementReason` says why: `treeAddress` (the step names its target by its place in the page), `history` (a step back or forward), `missing` or `several` (no element, or more than one, has that ID).
- `replay` is the name you gave the replay, written as it is. Don't put private data in it.
- If the run can't tell the state, there is no entry, and the diagnostic stays with its reason.

The viewer marks a link as observed only for the state that the card shows. A step seen in another state leaves the link as it is, and the details name that state. If one element led to different places, all of them are listed. A screen that no replay left has no list. An archive from before keeps only the diagnostic, and its text is never read as data.

Run `cargo test --locked -p dui --test browserless_expand_cli replay_navigation::` for these cases at 390×844 and 1440×920.

<a id="input-variants"></a>

## 16. Response and session samples

Build the [catalog](../../fixtures/state-replay/variants.ts) after §6. The [input file](../../fixtures/state-replay/variants.json) supplies one `load` action. First try the waiting, empty and outage samples together. Select `r3` to reopen the outage.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/variants.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/variants.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
jq '.states.default.execution.variants |= .[0:3]' fixtures/state-replay/variants.json > "$run/samples.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$run/samples.json" \
  --explore --explore-depth 1 --explore-runs 4 --out "$run/variants-graph.json"
jq '{variants, next: [.configurations[] | {id,availableActions}]}' "$run/variants-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$run/samples.json" \
  --replay "$run/variants-graph.json" --replay-id r3 --out "$run/variants-model.json"
```

The control shows `Ready` and offers `open`. Waiting shows `Loading` and offers no button. An empty result offers `refresh`. HTTP 503 offers `retry`. Use `.[3:5]` for HTTP 403 and a failed request, or `.[5:8]` for the guest, missing cookie and editor paths. Use `.[2:3]` and `--explore-runs 5` to follow the retry into `Ready`. The [CLI regression](../../crates/dui/tests/browserless_expand_cli/exploration/variants.rs) also discovers `load` without a plan.

A variant can start after the control actually requests its exact same-origin path or reads all its selected storage keys. A cookie read establishes access to the jar only. `waiting` and `failure` select the existing whole-request mode for that run. `response` overrides one declared resource. A `session` entry can supply or remove keys with strings or `null`. Use synthetic values only. Every branch starts fresh with the same action prefix. A follow session with variants recomputes the search and suppresses identical results.

Compare [controlled HTTP and browser storage](../../crates/dui/src/chromium/replay_reference/variants.rs) with the [observed actions](../../fixtures/state-replay/variants-expected.json) using `cargo test --locked -p dui --bin dui chromium::replay_reference::variants:: -- --ignored --nocapture`. See [evidence and limits](source-model.md#action-replay).

<a id="ordered-deliveries"></a>

## 17. Order, cancellation and reconnection

After §6, build the [client](../../fixtures/state-replay/schedule.ts) and try the [schedule](../../fixtures/state-replay/schedule.json). The application starts its own interval and aborts a stale request from a timeout. After the retry, the last of two responses determines which result can be inspected.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/schedule.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/schedule.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --explore --explore-runs 1 --out "$run/schedule-graph.json"
jq '.replays[0].trace.pages[] | {timeMs, deliveries}' "$run/schedule-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --replay "$run/schedule-graph.json" --replay-id r0 --out "$run/schedule-model.json"
```

At 12 ms the application aborts the request. At 30 ms the screen offers `inspect-right` and `listen`. Exchange `delayMs` values 6 and 14 in a copy of the input and explore again to see `inspect-left`. `listen` reconnects an EventSource and opens a second WebSocket after the first closes. At 48 ms the next action is `done`. The first interval’s cancelled third tick and an unopened channel remain distinct. The [regression](../../crates/dui/tests/browserless_expand_cli/exploration/schedule.rs) also checks that an incompatible schedule preserves the last verified screen.

Run `cargo test --locked -p dui --bin dui chromium::replay_reference::schedule:: -- --ignored --nocapture` with Chromium and `openssl` available. The [opt-in loopback origin](../../crates/dui/src/chromium/replay_reference/schedule.rs) releases the second reply after observing the first. It checks [application events and next actions](../../fixtures/state-replay/schedule-expected.json) independently of the worker’s virtual timestamps. See [evidence and limits](source-model.md#action-replay).

<a id="replay-visit"></a>

## 18. Reopen a visit

The [same two-action client](../../fixtures/state-replay/schedule.ts) provides three visits on `r0`. After §6, build the client, record the whole path and reopen visit 1 at the recorded revision. Run both commands with the same viewport.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/schedule.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/schedule.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --explore --explore-runs 1 --out "$run/schedule-graph.json"
revision=$(jq -r .revision "$run/schedule-graph.json")
jq '.transitions[] | {from, action, to, guard, effects}' "$run/schedule-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --replay "$run/schedule-graph.json" --replay-id r0 \
  --replay-revision "$revision" --replay-visit 1 --out "$run/visit.json" | jq .visitResult
```

Visit 0 offers `start`. Visit 1 shows `tick tick timeout abort retry left right` with `inspect-right` and `listen`. Visit 2 offers `done`. The [selected visit expectation](../../fixtures/state-replay/graph-expected.json) points to the input component in `index.html`, line 2, column 1. The link identifies the component. The handler, guard and inferred effects remain unknown. Source paths resolve inside the mapped application in the recorded checkout. A matching file at the repository root or in another checkout cannot substitute for a missing source.

The CLI validates the recorded path and its build, then executes a shorter prefix on a fresh page when needed. Only dependencies already observed on that path are eligible. A changed input, unknown visit, altered edge, stale build or failed comparison leaves the previous model in place. Omitting both selection options restores the whole path as before. Run the [selected visit regressions](../../crates/dui/tests/browserless_expand_cli/exploration/graph.rs) with `cargo test --locked -p dui --test browserless_expand_cli exploration::graph::`. This checks the [viewer input](source-model.md#action-replay). Desktop and WebAssembly display, focus and paint require their own comparisons.

<a id="replay-view"></a>

### Inspect recorded visits in both viewers

Use the build and `run` above. Point `DUI_GPUI_WEB_DIR` to the [built viewer](web-viewer.md) and `DUI_DESKTOP_BIN` to the matching native build. Keep the original run and the two local views separate. Close the desktop window before starting the WebAssembly viewer.

```sh
views=$(mktemp -d)
export DUI_REPLAY_VIEWS="$views"
export DUI_BIN="$PWD/target/debug/dui"
for size in 390x844 1440x920; do
  record="$views/$size.json"
  "$DUI_BIN" --offline expand "$run/source-model.json" --component 'index.html#document' \
    --execute --width "${size%x*}" --height "${size#*x}" --inputs fixtures/state-replay/schedule.json \
    --explore --explore-runs 1 --out "$record"
  revision=$(jq -r .revision "$record")
  "$DUI_BIN" --offline expand "$run/source-model.json" --component 'index.html#document' \
    --execute --width "${size%x*}" --height "${size#*x}" --inputs fixtures/state-replay/schedule.json \
    --replay "$record" --replay-id r0 --replay-revision "$revision" --replay-visit 1 \
    --replay-view --replay-source --out "$views/$size/graph.json"
done
"$DUI_BIN" desktop --replay-view "$views/390x844" --width 390 --height 844
"$DUI_BIN" --offline serve "$views/1440x920" --viewer gpui --no-execute
```

The CLI checks the build and all recorded paths, then replays the prefix for each preview. Each local `graph.json` contains a version 1 `replayView` and its `replaySha256` checksum. The checksum detects edits and cannot authenticate a sender. The limits are 32 previews and 64 MiB per archive. If either limit is exceeded, reduce the run or depth budget and record again. A failed check leaves the previous graph intact.

The viewer opens the selected revision, replay and zero-based visit at the recorded viewport. Arrow keys move between previews. Tab and Shift+Tab move between controls. Enter selects a visit or toggles the source line. Both viewers use the same models and run no application code to switch visits. The inspector separates observed states and actions from source candidates, blocked actions, failures and unvisited branches. Missing guard and effect evidence stays unknown.

For a scheduled replay, **Scheduled events** shows the virtual time and the last delivery for the selected visit. Delivered and cancelled events are counted since the previous visit. Queued events have a deadline. Unclaimed events belong to a request or connection that has not started. Visit 1 has 6 deliveries, 2 cancellations and 12 unclaimed events. Fetch 4 arrives last at 30 ms. With the two delays reversed, Fetch 3 arrives last and `inspect-left` becomes available.

`--replay-source` includes one verified local source line. Omit it to keep that line out of the archive. The inspector identifies missing, stale and unsupported locations. A saved excerpt describes its recorded revision and does not read later edits. Treat the archive and captures as local project data.

Run the [native check](../../apps/desktop/src/snapshot/replay_tests.rs) and the [WebAssembly check](../../crates/dui/src/chromium/replay_reference/viewer/visits.rs) independently. The latter requires an explicit local Chromium installation for verification. Both exercise the [fixture](../../fixtures/state-replay/graph-expected.json) and save pictures at 390×844 and 1440×920.

```sh
DUI_REPLAY_PICTURES=$(mktemp -d) cargo test --locked --manifest-path apps/desktop/Cargo.toml \
  -- navigate_verified_visits --ignored --test-threads=1
DUI_REPLAY_WEB_PICTURES=$(mktemp -d) cargo test --locked -p dui --bin dui \
  -- visit_tour --ignored --test-threads=1
```

<a id="project-replay"></a>

## 19. Compare replay with independent observations

The [case file](../../fixtures/state-replay/projects.json) fixes the build revision, lockfile, sessions, action order, expected results and a 2 CSS pixel tolerance for each component of the last control rectangles. Run on a machine with the [viewer build tools](web-viewer.md), a desktop GPU or supported software backend, Chrome and pnpm 10.34.10. Set `DUI_CHROMIUM` if Chrome is outside the usual paths. Only `--reference` launches a browser. Keep the output directory private. It contains local archives, built files and screenshots.

Use the [catalog](../../fixtures/state-replay/client.ts) for guest and failure recovery runs. The dashboard input is a compiled build. Its source compiler supplies no types to this test. Both engines get the same pinned, comment-only remote stylesheet. The reference drives native focus, typing and clicks and reads the accessibility tree and control geometry. The CLI records bounded execution and restores every visit from the beginning. At each visit the check compares the displayed result or selected tab, control names, roles, selection, availability and focus. It checks the exact action history even when the text stays the same. It compares the final layout with a clean run, then rejects a stale revision and an edited edge.

```sh
npm ci
root=$(mktemp -d)
git clone https://github.com/satnaing/shadcn-admin.git "$root/project"
git -C "$root/project" checkout --detach e16c87f213a5ba5e45964e9b67c792105ec74d26
(cd "$root/project" && pnpm install --frozen-lockfile && pnpm run build)
cargo build --locked --manifest-path apps/desktop/Cargo.toml
(cd adapters/render-gpui && trunk build --release --locked --cargo-profile release-wasm --public-url ./ --dist target/web)
export DUI_DESKTOP_BIN="$PWD/apps/desktop/target/debug/dui-desktop"
export DUI_GPUI_WEB_DIR="$PWD/adapters/render-gpui/target/web"
cargo run --locked -p dui-check -- replay-project --reference "$root/project" "$root/evidence"
cargo run --locked -p dui-check -- replay-project --check "$root/evidence"
cp -R "$root/evidence" "$root/wrong"
case_dir="$root/wrong/web.replay.project.guest.390x844"
cp "$case_dir/invalid-edge.json" "$case_dir/graph.json"
cargo run --locked -p dui-check -- replay-project --check "$root/wrong"
```

The first two checks should succeed. The last command should fail on the modified copy. `--check` compares the retained evidence with `project-replay.json` again without rebuilding. Missing observations, changed inputs and mismatched reports fail. Check the file hashes, attempts, search and restore times, retained graph bytes and peak worker RSS in each row. Each viewer must reproduce its own cold render. Compare control positions and issue counts separately. Five successive saves per size provide median and nearest-rank p95 times to a numbered WebAssembly paint. A missing update fails the comparison.

Read `knownGaps` beside the issue totals. The catalog can show one Web-only [system font substitution](web-viewer.md#system-ui-line-break). The viewer records the first short report entry in `firstUnrenderable`. The check requires the exact property, value and reason from `catalogWebFont` whenever that difference appears. A count alone, a different fallback or another failure fails the comparison. The dashboard gets no such exception.

`web.replay.project` indexes 3 paths at 390×844 and 1440×920. A disabled attempt has no outgoing edge. An unchanged action can still change the next choice. The CLI uses a fixed clock and seed. The independent observations cover only the specified steps. The total number of possible actions remains unknown. These results do not certify Web or establish pixel parity between viewers.
