# dui runtime contract and roadmap

[English](../en/roadmap.md) · [한국어](../ko/roadmap.md) · [简体中文](../zh-CN/roadmap.md)

Start here. The goal is to reproduce a screen after a build or save, explain the state and inputs behind it, and identify any missing evidence. English governs decisions. GitHub tracks work. A milestone sets acceptance criteria. It does not certify shipped support.

[Module boundaries and versions](modules.md)

<a id="visual-priority"></a>

## Visual reproduction across platforms comes first

**2026-12-28 · [#2238](https://github.com/de-novo/dui/issues/2238) · [#2240](https://github.com/de-novo/dui/issues/2240) · [#2250](https://github.com/de-novo/dui/issues/2250)**. Implement one platform at a time in the order below. Advance after reproducing real screens and their visible changes through the CLI, comparing both viewers independently and recording regression cases. Keep failures open. Full Web API qualification and the replacement of jsdom by a DOM in Rust are separate from this sequence.

1. **Reproduce the screen.** Record the project revision, inputs and viewport. Compare layout, text, images, colors and clipping in both viewers with independent platform output.
2. **Reproduce the change.** Repeat a user action and compare the resulting screen, focus and available actions. Where live updates are available, verify the latest save, state retention and recovery after an error. Record differences and missing evidence per case.
3. **Scope prerequisites to the case.** Bring work forward when it blocks execution, accessibility, the screen or the next action. For example, supply a controlled session value and check the signed-in screen. That case proves only the observed behavior. Keep the rest of the storage API in the backlog.

<a id="framework-demos"></a>

### Demos after each platform’s visual work

After completing visual support for a platform, demonstrate 2 distinct, widely used open-source projects for each framework on that platform. Count projects per framework. For example, SwiftUI and UIKit each get 2 projects, for 4 iOS demos. Grafana and shadcn-admin are Web candidates. [#2247](https://github.com/de-novo/dui/issues/2247)

Record the upstream revision, framework, reuse terms and attribution. Use sample data to show an initial screen and a visible change after an action. Report gaps and keep demo results out of qualification. Publication requires separate approval.

### Long term · Modular support for nonvisual APIs

Defer standalone nonvisual behavior across platforms until after the visual work. Group capabilities such as storage, permissions and background messaging into independently testable [Rust modules](architecture.md#engine-boundaries) within the existing ports and binary. Give each module controlled inputs, observable results, errors and event ordering. Verify each against independent platform behavior under the existing isolation and resource limits. Pass visible effects through the versioned model. Keep unresolved cases in the inventory without assigning a delivery version. Behavior that no state shows is not a release condition on any platform.

<a id="default-pipeline"></a>
<a id="execute-built-js"></a>
<a id="compile-level"></a>
<a id="never"></a>

## Execution and evidence

1. Read build output or follow a local server started by the developer. Use compiled CSS. Source analysis supplies locations, possible states and a labelled preview. Only official project tools supply types.

2. Run built web code with fixed time, seed, controlled resources, cancellation and memory and time limits. A page of a running server uses the time zone of the computer, as the server and the browser do. The result records the zone, and a replay of a stored map uses the recorded one. Without a server the zone is UTC. The clock stays fixed. The clock of a running server's page stands at the `Date` of the answer that brought its document, which the result records and a repeated run uses again; a build has 2025-01-01. Only a successful result for the current revision may replace the preview. Keep failures visible. Never launch a browser, simulator or emulator to fill a card. Explicit verification runs separately.

<a id="swappable-renderers"></a>
<a id="gpui-app-boundary"></a>
<a id="swiftui-screen-discovery"></a>

3. Preserve the node, part, state, unit, order, environment and origin of each observed input. Rust resolves meaning into one versioned model. Keep unrepresentable winners in `unmodeledStyle`. Shared `dui-layout` computes geometry and text positions. GPUI paints them. A discovered SwiftUI route proves a declaration only.

4. Record transitions by initial state, action, supplied responses and resulting state. Keep candidates separate from observed edges. Identical pixels alone cannot prove state identity. On save, invalidate affected states and viewports and reject stale completions.

**Flutter stays static by default.** The [official widget test host](flutter-host.md) can mount a selected Dart entry without a simulator or emulator. Its standard runner uses loopback sockets. Project-wide clock and random controls, process isolation, elapsed time and memory limits remain unverified. There are no M1 measurements with 16 GB for [#1495](https://github.com/de-novo/dui/issues/1495).

## Implementation baseline at `33208a58f`

The web workers still use Node and the client uses jsdom. A DOM in Rust is the target that replaces jsdom ([#2749](https://github.com/de-novo/dui/issues/2749)); Node keeps running the app's JavaScript. The Rust native converter runs in proof tools and is absent from the CLI dependency graph. The existing matrix counts registered cases. It cannot establish application coverage. Recheck these facts when changing the baseline.

<a id="release-gate"></a>

## Release only after complete platform support

A card says `Not supported here: HTMLFormElement.submit`, for example, when the execution host reports that the page called an unsupported operation. A feature check alone leaves no mark. Run `cargo run -p dui-check --example browser-api-marks -- MODEL.json ...` with one freshly executed model per route. The command counts each operation once per route and fails on any mark. The ten public apps and all 411 comparison routes must have zero marks before v0.0.1. A zero count covers reported operations only.

**Publication is paused. No platform has qualified yet.** Web is the first target. A milestone is a planning boundary. It cannot trigger distribution. Apply [#2046](https://github.com/de-novo/dui/issues/2046) to the exact candidate commit before any nightly, candidate or stable release.

<a id="ui-scope"></a>

**On every platform, dui supports what decides the UI of a state** (2026-12-30, [#2940](https://github.com/de-novo/dui/issues/2940)). It shows the UI that each state of an app has and runs or reads the app only to get it. This holds for Web, Flutter, React Native, iOS, Android and later desktop apps.

| Class | Meaning | Required |
|---|---|---|
| Shows | Decides what a state shows, its focus, its accessibility or its next action | Full behavior, verified as below |
| Starts | The app needs it to start and settle | Enough to reach the state, with a real answer or a truthful “not available” |
| Shows, unused | Would show, but a search found [no use](#evidence-of-use) | Not built. Listed as not supported, with the dated search. Reported on a page that uses it |
| Neither | No effect on any shown state | Not built. Listed as not supported, with evidence for the class |

Never move an API to “neither” or “shows, unused” because it is hard to support. A counterexample moves it back. When an app calls an unsupported API, name it in a diagnostic. Never invent its answer.

<a id="evidence-of-use"></a>

**A feature that shows but has no evidence of use is not built** (2026-12-30, [#2998](https://github.com/de-novo/dui/issues/2998)). Use means a real app, or a common pattern of a supported framework, that shows the feature in a state. A converter of dui that can write the feature is not use by itself. It counts when a real app or such a pattern makes it write the feature.

- **Evidence.** Search real apps on every platform, the common patterns of the supported frameworks and dui’s own converters. Record the date, what was searched and the result for each platform. Name every converter that can write the feature. A platform that was not searched leaves the feature in “shows”.
- **Report.** List the feature as not supported. A page that uses it says so. Never draw it wrong without a notice.
- **Return.** One use, in a real app or in a common pattern of a supported framework, moves it back to “shows”.
- **Existing code.** Removing it needs the maintainer’s decision each time, on a table of the features and their searches.
- **Release claim.** Name every feature left out by this rule.

1. Freeze the official platform version, the inventory of public APIs and features with the class of each, environments and interaction paths before assessment. The [classes](#ui-scope) decide what is required. Record exclusions with evidence. Never exclude an unsupported feature to reach a target. The only exclusions are “neither” and “shows, unused”, each with its evidence.
2. Every applicable input, state, unit, default, combination and value class needs a defined rule, runnable example and regression evidence. Exhaust finite sets. For open domains verify the governing rules, boundaries and invalid inputs. An unknown denominator, an unsupported case in a required class, a placeholder or missing observation blocks qualification.
3. Compare the shipped CLI, fresh build, hot reload, layout, painting, state replay and accessibility with independent platform observations on real projects. Record tolerances before testing. Require zero unresolved failures and revalidate previously qualified platforms.
4. Record the reviewed matrix, examples and three-language guides with the evidence revision. Verify installation before approval. Restore publishing only in a reviewed change with a fail-closed verification gate and explicit maintainer approval. Dry runs may continue.

<a id="web-qualification"></a>

### Long-term Web qualification for publication

**Web support requires production behavior for everything that [decides the UI of a state](#ui-scope), except features with [no evidence of use](#evidence-of-use).** The claim names those features. Demos are for illustration only. Their selection, results and screenshots have no weight in qualification. A partial implementation remains in development. No partial Web support tier exists.

Freeze the [Web inventory](platform-inventory.md#web-api) and comparison environments ([#2047](https://github.com/de-novo/dui/issues/2047)) before assessment. Reconcile standards, browser-specific extensions and differences across Chromium, WebKit and Gecko ([#681](https://github.com/de-novo/dui/issues/681)). Classify every entry, including worker and worklet contexts, storage, network, permissions and devices. A required API that is unavailable to the sandbox or a reference engine remains a tracked gap until its behavior is independently established. Preserve isolation and use controlled inputs for external effects.

For each signature and exposure context in the class “shows”, verify reads, writes, calls, return values, exceptions, event ordering, asynchronous work, persistence and cross-API effects as applicable. Exercise permission grants and denials, success, failure, cancellation and recovery. Use applicable [Web Platform Tests](https://web-platform-tests.org/) and independent cases for gaps. Check the same built scripts through the shipped path. Trace visible effects through the model, layout, both GPUI viewers and accessibility. For the class “starts”, show that the app reaches the same state as in the reference browser. Presence checks, stubs, static fallbacks and mock responses alone cannot prove behavior.

The release decision ([#2046](https://github.com/de-novo/dui/issues/2046)) requires an independent review of every applicable case and an offline install test of the same candidate ([#176](https://github.com/de-novo/dui/issues/176)). Missing, stale, skipped, inconclusive or failing evidence blocks the decision. A new specification, engine, environment or dependency revision invalidates the affected results until retested.

<a id="v030"></a>

## Platform milestones

Web first, then Flutter, React Native, iOS and Android. Verify SwiftUI and UIKit separately, and Android Views and Compose separately. For each platform compare the initial screen, a user action and a theme or text-size change. Rerun earlier cases when shared behavior changes.

| Version | Goal |
|---|---|
| v0.0.1 | Web [#1745](https://github.com/de-novo/dui/issues/1745) |
| v0.0.2 | Flutter [#2038](https://github.com/de-novo/dui/issues/2038) |
| v0.0.3 | React Native [#2241](https://github.com/de-novo/dui/issues/2241) |
| v0.0.4 | iOS [#2242](https://github.com/de-novo/dui/issues/2242) |
| v0.0.5 | Android [#2243](https://github.com/de-novo/dui/issues/2243) |
| v0.1.0 | Stabilize all five platforms |
| v0.2.0 | Extend support to desktop apps |

Check official host constraints [#1495](https://github.com/de-novo/dui/issues/1495)

### v0.0.1 · Web

Reproduce a real build or local server screen, then verify the latest save and recovery. Follow the [implementation order](#web-implementation-order).

[Rust state machine milestones](state-machine.md#visual-milestones) cover replay, restoring a selected path and checking the final screen after a save.

<a id="web-implementation-order"></a>

### What to implement first

Finish the path from a developer’s build or running local server to a reproducible screen and its next action after a save ([#2180](https://github.com/de-novo/dui/issues/2180)). Choose work by the first missing link in that path. API counts and comparison totals measure inventory work only. Use the [engine boundaries](architecture.md#engine-boundaries) below the CLI to keep these steps independently testable.

1. Remove blockers to loading the current build and running its client within the execution limits.
2. Reproduce the visible result from compiled CSS, resources, the versioned model, shared layout and both GPUI viewers.
3. Reproduce states and transitions, including keyboard input, focus, clicks and the actions available next.
4. Add specialized content and device behavior when a real case needs it.

Move any prerequisite forward as soon as it affects execution, the screen, accessibility or the next action. This includes requests, session and storage reads, workers, and indirect effects such as a service worker response or a button disabled after permission denial. Missing observations stay unverified. These steps do not change [issue priorities](workflow.md). Only the maintainer sets `P0`.

dui owns the connection between these observations, state identity, rendering and updates after a save. WebGL/WebGPU, WebRTC, Web Audio, Bluetooth/USB/NFC, WebXR, service workers and media codecs stay in the full verification inventory. Build no underlying engine, transport or device stack solely to fill that inventory. When needed, assess independent components under the [Web dependency rule](architecture.md#web-dependencies) ([#2172](https://github.com/de-novo/dui/issues/2172)). dui remains responsible for the observed effect even when a dependency supplies the mechanism.

### First replay case

Use controlled inputs from [#1753](https://github.com/de-novo/dui/issues/1753) to track the same built screen in [#2043](https://github.com/de-novo/dui/issues/2043). Qualification still requires the full review in [#2046](https://github.com/de-novo/dui/issues/2046).

- Start signed out. Supply an explicitly labelled sample session and exercise loading, empty results, success, error and retry. Never import a real session. Record the selected response and its source.
- Replay focus, input and click with a fixed clock, seed and environment. Record the starting state, control, action and result. Keep a disabled or unchanged action distinct from one never attempted. Two identical pictures must remain distinct when their next action differs. Label candidates, observed outcomes and unvisited branches separately.
- Repeat the case through the shipped CLI. Trace the same inputs through compiled styles and resources to the model, box and text positions and desktop and WebAssembly output ([#2039](https://github.com/de-novo/dui/issues/2039)) at 390×844 and 1440×920. Compare against independent observations. Record missing links separately.
- Exercise the running server ([#1745](https://github.com/de-novo/dui/issues/1745)) and bursts of saves ([#1931](https://github.com/de-novo/dui/issues/1931)). Once the latest revision is known, reject older completions. Check the final painted frame and report median, p95 and missed updates from save to paint. While a page opens or updates, check for a newer version of a loaded module after prolonged CPU work. A slow opening with unchanged files keeps its existing budget.

Freeze each case’s inputs before migrating its worker behavior to Rust ([#2037](https://github.com/de-novo/dui/issues/2037)). Compare client and server results, failures and resource limits. Keep the previous implementation until parity is demonstrated. A migrated path must work without external Node. Track CLI subprocess removal in [#2044](https://github.com/de-novo/dui/issues/2044) and compiled CSS comparisons in [#393](https://github.com/de-novo/dui/issues/393).

Stabilize the case identifiers in the Rust matrix ([#2040](https://github.com/de-novo/dui/issues/2040)) before verifying replay. Use those identifiers in runnable examples ([#2041](https://github.com/de-novo/dui/issues/2041)). Have CI ([#2042](https://github.com/de-novo/dui/issues/2042)) reject discrepancies between examples and matrix rows. Record corner radii, inherited text styles, clipping, disabled controls and one unsupported value. Publish commands and expected results in all three languages. Work on the first case can proceed while the full inventory is being assembled.

### v0.0.2 · Flutter

Start with the [Flutter assessment](flutter-audit.md) and [open decisions](flutter-next.md). The [first comparison](flutter-evidence.md) follows a search form from disabled to submitted. The [scenario register](flutter-scenario-index.md) separates planned cases from observed results.

<a id="v040"></a>

## v0.1.0 · Stabilize all five platforms

Repeat the same screen, transition and theme comparisons on all five platforms. Resolve shared regressions before extending to desktop apps.

## v0.2.0 · Extend support to desktop apps

[#2244](https://github.com/de-novo/dui/issues/2244) Fix observed gaps on the five platforms and apply the same checks to desktop apps. Verify macOS, GPUI, GTK, Qt and WinUI separately. The desktop viewer alone cannot prove desktop app support. Long-term P2 items carry no delivery commitment for this version. Full Flutter qualification and Web regression remain a separate decision ([#2048](https://github.com/de-novo/dui/issues/2048)).

## Evidence for every change

Use one issue and branch per deliverable. Identify the owning files and case IDs before editing. Link dependencies and the base commit. In the same PR update affected rules, tests, examples, matrix and documentation. Until the generator covers a case, link a runnable fixture and report the gap. Record declaration, observation, conversion, drawing, independent comparison and regression separately. Report unresolved cases and the next reproducible step.

[Architecture](../en/architecture.md) · [SDK](platform-inventory.md) · [Matrix](support-matrix.md) · [Model](source-model.md) · [Workflow](workflow.md)
