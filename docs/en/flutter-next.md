English | [简体中文](../zh-CN/flutter-next.md) | [한국어](../ko/flutter-next.md)

# Flutter decisions for the next version

[Assessment](flutter-audit.md) · [Evidence by topic](flutter-topics.md) · [Scenario register](flutter-scenario-index.md) · [First comparison](flutter-evidence.md)

**Keep Flutter static by default.** Follow the [roadmap](roadmap.md) order, Web first and Flutter next. Resolve the official host boundary before starting integration. Leave release on hold. The SDK review supplies source evidence and test design. The execution, integration and qualification decisions remain open.

This synthesis uses [dui `3b73d728c`](https://github.com/de-novo/dui/tree/3b73d728c11e19465c09014ff8276f44bfafede6) and the [frozen inventory](flutter-audit.md). Each linked measurement keeps its own revision. Recheck shared [font selection](https://github.com/de-novo/dui/blob/3b73d728c11e19465c09014ff8276f44bfafede6/crates/dui-core/src/font_matching.rs) and [image metadata](https://github.com/de-novo/dui/blob/3b73d728c11e19465c09014ff8276f44bfafede6/crates/dui-core/src/image_header.rs) on the target revision. Those sources changed since the [model comparison](flutter-model.md).

## Order of work and exit criteria

| Order | Decision | Evidence required to advance |
| --- | --- | --- |
| 1 · [#1495](https://github.com/de-novo/dui/issues/1495) | Can an official host run a selected UI safely? | Resolve isolation and license scope. Measure a reproducible process tree with real limits. If any condition fails, retain labelled static discovery and record why. |
| 2 · [#2033](https://github.com/de-novo/dui/issues/2033) | Which facts and operations can be compared? | Freeze project inputs, occurrence and decision identities, applicable branches, provenance, unknowns and units. This source work can proceed independently. Refuse coverage percentages until the applicable set is closed. |
| 3 · [#2038](https://github.com/de-novo/dui/issues/2038) | Does one real project reach GPUI through the shipped CLI? | Compare [Compass search](flutter-evidence.md) or a pinned equivalent. Require the official entry, current state, versioned Rust model, shared layout, GPUI and an independent original. Keep one intentional conversion failure visible. |
| 4 · [#2048](https://github.com/de-novo/dui/issues/2048) | Are all applicable cases supported on the candidate? | Require runnable examples, matrix entries, current independent results including reload, negative and accessibility cases, aligned guides and the same-commit regression required by the roadmap. Any unsupported, unknown, missing or stale required evidence blocks approval. |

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

## Decisions that need an owner

| Open question | Recommendation and reason |
| --- | --- |
| What counts as an applicable Flutter input? | Freeze [SDK entry points](flutter-mobile-scope.md), package locks, generated files, plugins, target, mode, features and screen branches. Record exclusions with evidence. Keep the historical 3,269 total separate until row IDs are recovered. Its missing entry is still unidentified. |
| How should an unrepresentable native winner be recorded? | Agree a versioned source identifier for [`unmodeledStyle`](flutter-traces.md). The current `cssProperty` requirement blocks a faithful native record. Keep the input, source, reason and selected state. Never invent CSS or draw raw text. |
| How should shared Rust decisions be counted? | Use one [dispatch identity](flutter-migration.md) per table and operation. Track paths, options, implementation, product wiring and comparison separately. Context alone has 74 operations across 427 paths. The 40 Rust and 34 script entries do not establish 74 completed migrations. |
| What makes a host result independent? | Capture the original with the actual app entry and the same inputs, without using the candidate converter. Mark mocks, absent native surfaces, fonts and semantics. Reserve physical-device behavior for explicit independent verification. Keep [historical archive pairs](flutter-host-evidence.md) as controls. |
| What must match before accepting a scene? | Agree on [per-stage criteria](flutter-evidence.md) before the run. Use separate verdicts for structure, units, state, geometry, pixels, action delivery, focus, reading order and error recovery. A missing required channel blocks the case. |

## Open evidence by layer

| Layer | Outstanding evidence |
| --- | --- |
| [Declarations](flutter-roles.md) | Keep all 20,698 open inventory roles. Use [field consumers](flutter-use-gaps.md) and [additional readers](flutter-effect-checks.md) to select the next concrete branch. An unused name in one snapshot cannot establish exclusion. |
| [Source paths](flutter-style-gaps.md) · [Effects](flutter-missing-effects.md) | For 22 fields and 1 setter without an exact public path, establish consumer, predicate, unit, value form and resolved winner. Separately trace the 905 registered spellings with an unconverted reason. Overlap must be checked at the declaration level. |
| [Model and renderer](flutter-model.md) | Of 200 destinations, 5 lack a supported concrete GPUI example. Start with `lineStrutFontWeight`, `lineStrutFontStyle`, `caretCornerRadius`, `selectionHandles` and `selectionHandleColor`. For 38 mixed and 157 positive-only groups, test the exact value, state and producer. |
| [Product reach](flutter-migration.md) | Discovery reports empty `cells`. The proof bridge reaches a separate Rust path. Require a current CLI result for the same occurrence and a model-only GPUI replay. Check the failure path with execution disabled and with an unavailable host. |
| [Independent results](flutter-host-evidence.md) | The 316 stored path pairs include repeated image content. A pixel match can coexist with a wrong target or missing action. Use [849 case IDs](flutter-scenario-index.md) to select explicit variants. Track proposed, applicable, executed, verified and blocked counts independently. |
