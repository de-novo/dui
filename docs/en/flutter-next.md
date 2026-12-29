English | [简体中文](../zh-CN/flutter-next.md) | [한국어](../ko/flutter-next.md)

# Flutter decisions for the next version

[Assessment](flutter-audit.md) · [Evidence by topic](flutter-topics.md) · [Scenario register](flutter-scenario-index.md) · [First comparison](flutter-evidence.md) · [Beyond the style list](flutter-public-inputs.md)

**Keep Flutter static by default.** Follow the [roadmap](roadmap.md) order, Web first and Flutter next. Resolve the official host boundary before starting integration. Leave release on hold. The SDK review supplies source evidence and test design. The execution, integration and qualification decisions remain open.

Earlier results retain their own source revision. Confirm the [inventory](flutter-audit.md), [font selection](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/crates/dui-core/src/font_matching.rs) and [image metadata](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/crates/dui-core/src/image_header.rs) on the candidate before using a prior result.

<a id="first-screen"></a>

## Start with one visible change

This update uses [dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3). Follow the [visual priority](roadmap.md#visual-priority) and [module boundaries](modules.md). Use the [real entry](flutter-screen-replay.md), record the first useful frame and check the next action before increasing scope. Retain only prerequisites to that screen, its accessibility or the next action. Standalone nonvisual behavior stays deferred.

| Question | Start here | Stop on this discrepancy |
| --- | --- | --- |
| Which argument? | [Find the exact call](flutter-widget-roles.md#lookup) in 697 entries. Check actual package resolution, omission, null, condition, direct example and [missing supply](flutter-widget-runs.md#no-supply). | Another constructor, a name-only join, an inherited value without a winning source or a different SDK. |
| Can the user continue? | [`FR10–17`](flutter-replay-order.md#fr10) · On the same form add a guest, submit and reach a specific card. Confirm which handler ran, what changed and which element can accept the next input. | A callback without a committed change, an unseen target, an obsolete handler or an unconfirmed accessible action. |
| Where does it break? | Trace [receiver and model](flutter-paint-evidence.md#other-starts), then compare the [shared layout](flutter-replay-geometry.md) and each presented GPUI frame independently. | A missing unit, unsupported value, changed baseline, wrong clipping, unreported substitution or second layout. |
| Can the result be trusted after change? | Compare [theme, text size and recovery](flutter-replay-saves.md) with the same inputs in a [fresh replay](flutter-evidence.md#three-checks). | A stale paint in either viewer, lost state without explanation or a reported success that cannot be repeated. |

Only the source joins and proposed controls are available here. The app comparison remains **Planned**. Follow [the register](flutter-scenario-index.md#supplements) for the distinction between cases, controls and executions. After visual support, [2 projects per framework](https://github.com/de-novo/dui/issues/2247) demonstrate the result separately. No sample selection, platform qualification or publication follows from this study.

## Order of work and exit criteria

| Order | Decision | Evidence required to advance |
| --- | --- | --- |
| 1 · [#1495](https://github.com/de-novo/dui/issues/1495) | Can an official host run a selected UI safely? | Resolve isolation and license scope. Measure a reproducible process tree with real limits. If any condition fails, retain labelled static discovery and record why. |
| 2 · [#2033](https://github.com/de-novo/dui/issues/2033) | Which facts and operations can be compared? | Freeze project inputs, occurrence and decision identities, applicable branches, provenance, unknowns and units. This source work can proceed independently. Refuse coverage percentages until the applicable set is closed. |
| 3 · [#2038](https://github.com/de-novo/dui/issues/2038) | Does one real project reach both viewers? | Preserve the [app sequence](flutter-screen-replay.md), versioned model, shared layout, visible unsupported case and independent reference through the shipped CLI. |
| Later · [#2048](https://github.com/de-novo/dui/issues/2048) | Has Flutter qualified in full? | Separately require all applicable cases, examples, guides, matrix and independent current results. Rerun qualified Web evidence on the same candidate. Unresolved required evidence blocks full approval. |

## What blocks execution

The [official host study](flutter-host.md) distinguishes a debug test entry from an [Android or iOS build](flutter-builds.md). A widget test can mount a selected subtree, inspect elements, render objects, geometry and semantics, and sample frames without an emulator or simulator. A fresh test entry can bypass startup and native dependencies. Record all substitutions. A release archive cannot supply a live tree on its own.

| Condition | Current finding | Recommendation |
| --- | --- | --- |
| Time and randomness | The automated binding starts at UTC `2015-01-01`. Other clocks, async work, isolates and unseeded values remain open. | Hold all inputs fixed across fresh processes, then vary each alone. Compare events, timers, state, geometry and frame output. |
| Network | Default `HttpClient` returns `400`. The standard tool still uses a loopback listener and WebSocket. Discovery can retry dependency restore online. | Keep the no-network rule. Require independent evidence for preparation and all descendants. Do not assume a loopback exception. |
| Resources | M1, 16 GB timing and memory are unmeasured. Test timeouts do not establish total wall time or peak memory. | Agree limits first. Record cold and warm preparation, first frame, interaction, export, cancellation, peak process-tree memory, deadline and cleanup. Preserve failures and every sample. |
| Licenses | Framework and engine sources use BSD 3-Clause. Tool artifacts, plugins, fonts and fixtures still need separate checks. | Record the license and origin of each actual dependency. Leave unreviewed files outside distributable inputs. |

## First model and verification work

Start with a controlled state change on the same occurrence. Trace one writer and its actual consumer before adding another property. Use this order for the first comparison and then the wider review.

| # | Question | Proposed decision and rejection case | Cases |
| --- | --- | --- | --- |
| 1 | Which project and frame produced the value? | Join [build facts](flutter-builds.md) to [live observations](flutter-observations.md) by revision, occurrence and frame. Preserve initial, loading, ready and error separately. Reject a substituted root presented as the full app. | [B01](flutter-builds.md#case-b01) · [O01](flutter-host-scenarios.md#case-o01) · [O16](flutter-host-scenarios.md#case-o16) · [O17](flutter-host-scenarios.md#case-o17) · [O18](flutter-host-scenarios.md#case-o18) |
| 2 | What was declared and what took effect? | Resolve package, [public argument](flutter-argument-cases.md), omission, override, state and [field consumer](flutter-consumers.md). Keep debug assertions distinct from release outcomes. Reject a getter used as proof of a write. | [D02](flutter-argument-cases.md#case-d02) · [D03](flutter-argument-cases.md#case-d03) · [Q03](flutter-guard-cases.md#case-q03) · [T01](flutter-traces.md#case-t01) · [T02](flutter-traces.md#case-t02) |
| 3 | Who accepted the change? | Connect [control state](flutter-transitions.md), focus, callback, owner and next frame. Keep exposed semantic actions apart from handler registration. Reject a tap inferred from appearance or a callback mistaken for a commit. | [PS01](flutter-search-scenarios.md#case-ps01) · [PS03](flutter-search-scenarios.md#case-ps03) · [PS04](flutter-search-scenarios.md#case-ps04) · [PS05](flutter-search-scenarios.md#case-ps05) · [T03](flutter-traces.md#case-t03) · [T04](flutter-traces.md#case-t04) |
| 4 | Did the same UI survive an update? | Check [identity](flutter-identity.md), inherited theme, actual text scaler, logical units, constraints, font and line boxes. Reject a second scale, an old frame or GPUI recomputing shared geometry. | [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) · [PS15](flutter-search-scenarios.md#case-ps15) · [PS16](flutter-search-scenarios.md#case-ps16) · [O20](flutter-host-scenarios.md#case-o20) |
| 5 | Which gaps affect the comparison? | Retain a [missing splash](flutter-search-model.md), missing units and a platform-owned surface separately. Stop scoring if source or state changed. Preserve the independent negative evidence. | [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) · [PS24](flutter-search-scenarios.md#case-ps24) · [O19](flutter-host-scenarios.md#case-o19) · [X48](flutter-native-scenarios.md#case-x48) |
| 6 | Which remaining effects should be checked next? | Check caret reveal, selection, text geometry and view insets across [mobile selectors](flutter-platform-choices.md) and [editing](flutter-editing.md). Verify native IME and accessibility separately on the actual platform. Reject a mock as proof of system behavior. | [H03](flutter-style-gaps.md#case-h03) · [H06](flutter-style-gaps.md#case-h06) · [H07](flutter-style-gaps.md#case-h07) · [O04](flutter-host-scenarios.md#case-o04) · [AP31](flutter-adaptive-scenarios.md#case-ap31) · [Y41](flutter-edit-scenarios.md#case-y41) |

<a id="shared-conversion"></a>

## One migration check for an existing screen

For [#2272](https://github.com/de-novo/dui/issues/2272), locate [`FX16`](flutter-context-scrolling.md#fx16) in the [operation table](../evidence/flutter/3.50.4/effects/operations.tsv). The [stored `SC101` example](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/fixtures/native-surroundings/flutter.json#L104) has available width 400, maximum 150 and spacing 10. It expects 3 tracks and 7 style entries. The [input reader](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/adapters/native-map/scroll-facts.mjs#L131) selects the width and gap. The [Rust calculation](https://github.com/de-novo/dui/blob/5c0f16d450b5668a46a3187ec2321cdb0edb21a3/crates/dui-native-map/src/placement/viewport/mod.rs#L112) returns the count. The [220 and 221 comparison](flutter-widget-runs.md#no-supply) is a separate proposed boundary with maximum 100.

At this revision [74 operations](flutter-screen-fields.md) have 40 direct Rust entries, 25 script entries that delegate calculations and 9 with adapter calculations. Count each operation once. Before crediting a migrated caller, compare the entire ordered result, units, missing width, omitted gap, invalid values, elapsed time, peak memory and cancellation on the same inputs. Also require an independent screen and next action for visual credit. No migration, execution or performance comparison was performed here.

## Decisions that need an owner

| Open question | Recommendation and reason |
| --- | --- |
| What counts as an applicable Flutter input? | Freeze [SDK entry points](flutter-mobile-scope.md), package locks, generated files, plugins, target, mode, features and screen branches. Record exclusions with evidence. Keep the historical 3,269 total separate until row IDs are recovered. Its missing entry is still unidentified. |
| How should an unrepresentable native winner be recorded? | Agree a versioned source identifier for [`unmodeledStyle`](flutter-traces.md). The current `cssProperty` requirement blocks a faithful native record. Keep the input, source, reason and selected state. Never invent CSS or draw raw text. |
| How should shared Rust decisions be counted? | Keep the [dispatch identity](flutter-migration.md), [caller and calculation](#shared-conversion), production reach and visible comparison separate. |
| What makes a host result independent? | Capture the original with the actual app entry and the same inputs, without using the candidate converter. Mark mocks, absent native surfaces, fonts and semantics. Reserve physical-device behavior for explicit independent verification. Keep [historical archive pairs](flutter-host-evidence.md) as controls. |
| What must match before accepting a scene? | Agree on [per-stage criteria](flutter-evidence.md) before the run. Use separate verdicts for structure, units, state, geometry, pixels, action delivery, focus, reading order and error recovery. A missing required channel blocks the case. |

## Open evidence by layer

| Layer | Outstanding evidence |
| --- | --- |
| [Declarations](flutter-roles.md) | Preserve 20,698 historical open roles. The [decision review](flutter-decisions.md) found body paths for 18,634 and other evidence for 2,064. Verify the selected branch before asserting its effect. |
| [Source paths](flutter-missing-paths.md) · [Effects](flutter-screen-effects.md) | Keep 22 fields and 1 setter with no exact public style key. All 905 entries now have an inspection choice, including 14 deferred. Recheck the actual winner, branch and units. |
| [Model and renderer](flutter-model.md) | Of 200 destinations, 5 lack a supported concrete GPUI example. Start with `lineStrutFontWeight`, `lineStrutFontStyle`, `caretCornerRadius`, `selectionHandles` and `selectionHandleColor`. For 38 mixed and 157 positive-only groups, test the exact value, state and producer. |
| [Product reach](flutter-migration.md) | Discovery reports empty `cells`. The proof bridge reaches a separate Rust path. Require a current CLI result for the same occurrence and a model-only GPUI replay. Check the failure path with execution disabled and with an unavailable host. |
| [Independent results](flutter-host-evidence.md) | The 316 stored path pairs include repeated image content. A pixel match can coexist with a wrong target or missing action. Use [849 case IDs](flutter-scenario-index.md) to select explicit variants. Track proposed, applicable, executed, verified and blocked counts independently. |
