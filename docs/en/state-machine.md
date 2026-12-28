# Extracting and replaying application state

English | [简体中文](../zh-CN/state-machine.md) | [한국어](../ko/state-machine.md)

**Design decided 2026-12-28.** The target is a platform-independent extended finite state machine (EFSM) with hierarchy and parallel regions. Given a build revision and controlled inputs, explain how a screen was reached, which actions are available next and what remains unknown. This is a target contract. [Web implementation order](roadmap.md#web-implementation-order) and the [release gate](roadmap.md#release-gate) still apply.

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
