# CSS, SwiftUI and Compose expressions in the dui source model

[English](../en/source-expression-crosswalk.md) | [简体中文](../zh-CN/source-expression-crosswalk.md) | [한국어](../ko/source-expression-crosswalk.md)

The baseline is main at `0234313`. Schema v1 describes source declarations and their provenance. The tables distinguish a valid encoding, evidence of a production writer, and a renderer capable of replay. Research measurements describe their named fixtures. [JSON Schema](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/schemas/source-model.v1.schema.json) · [Rust](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/mod.rs) · [v1](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/en/source-model.md)

**Product decision · 2026-11-29.** Keep JSON (schema v1) for storage and interchange for now. Current latency work focuses on resident Rust types, accurate invalidation, incremental updates and refreshing affected cards. Binary formats are candidates for consideration after v2. A Web/iOS/Android framework is a post-v2 challenge whose schedule may be brought forward. The motion and state design below is a preparation note for that work.

- [Design for a platform UI mapping registry](platform-mapping-rules.md)
- [Field and node inventory](../../experiments/schema-crosswalk/schema.md)
- [CSS extraction, tests and losses](../../experiments/schema-crosswalk/css.md)
- [SwiftUI and Compose production paths, tests and losses](../../experiments/schema-crosswalk/native.md)

## What the three renderers can share

Columns describe feasible target mappings. “Partial” requires a platform rule or loses a named semantic. Native examples are proposed lowering targets unless the native inventory identifies a tested writer.

An unqualified platform entry supports the named primitive directly. “Partial” denotes a candidate approximation for the described case. The last column states the loss when crossing platforms.

| v1 concept | Web / CSS | iOS / SwiftUI | Android / Compose | Boundary or loss |
|---|---|---|---|---|
| element / children / text | HTML / JSX | Text, stacks | Text, Row, Column | Ordered declared children and literal text translate. Inline fragments, baselines, modifier order and accessibility semantics require more context. |
| width / height / padding / margin | CSS box | frame, padding (partial) | size, padding (partial) | Content vs border box, proposals vs constraints and modifier order affect the result. pt, dp and CSS px retain their units. Compose sp and font scale need an explicit policy. |
| display / direction / gridColumnMinimum | block, inline, flex, grid (partial) | HStack, VStack, Grid (partial) | Row, Column, LazyVerticalGrid (partial) | An axis and a minimum track size cannot reconstruct float/inline formatting, arbitrary tracks, lazy realization or intrinsic negotiation. |
| position / order / zIndex | position, order, z-index | ZStack, offset, zIndex (partial) | Box, offset, zIndex (partial) | Visual order, reading order, paint stacking and hit testing are distinct. Sticky and containing-block behavior need their layout context. |
| overflowX / clips | overflow-x (partial) | clipped, ScrollView (partial) | clip, horizontalScroll (partial) | A clip, a scrollable axis and scroll progress have different semantics. v1 has no generic scroll-progress binding. |
| fontFamily / fontSize / lineHeight | font, line-height (partial) | Font, lineSpacing (partial) | TextStyle, lineHeight (partial) | Extra line spacing, line-box height, fallback face and optical size are separate. Resolve defaults in the target environment. |
| element.tag / props / children | img, select, option | Image, Picker (partial) | Image, dropdown (partial) | Preserve options and assets. Renderers derive intrinsic size from the bytes, labels, fonts and native appearance; platform affordances differ. |
| slot / branch / condition / edge | state, conditional JSX, link | State, conditional view, navigation (partial) | state, conditional composable, navigation (partial) | Declared branch arms and destinations translate when proven. Runtime effects, bindings and data values may remain opaque. |

## Post-v2 framework notes on motion, state and replay

The following rows define candidate semantics. Current v1 can identify nodes, state predicates and visual endpoints for supported properties. Its style vocabulary has no transform list, timeline, gesture stream or scroll driver. The platform columns rate possible playback with the proposed data. None establishes a three-platform production implementation.

| Proposed declaration | Web / CSS | iOS / SwiftUI | Android / Compose | Information to preserve and remaining loss |
|---|---|---|---|---|
| state change → property | transition | withAnimation (partial) | animate*AsState (partial) | Bind a slot/predicate change to target node, property, start/target values and transaction scope. Carry delay, easing and interruption policy. CSS reversal shortening, transaction propagation and spring retargeting differ. |
| grouped tracks / clock | animation / @keyframes | keyframeAnimator (partial) | Transition / keyframes (partial) | Keep ordered offsets, per-segment easing, duration, repetition, direction, fill and concurrent targets. A Compose Transition coordinates state-dependent children; a CSS keyframe name alone omits their dependencies. |
| ordered transforms | transform / transform-origin | scaleEffect, rotationEffect, offset (partial) | graphicsLayer / transforms (partial) | Preserve list order, pivot, reference box, units and layout vs paint effect. Nonmatching transform lists, 3D perspective and matrix decomposition need explicit capability handling. |
| presence / lifetime | mount/exit via host + CSS (partial) | transition + insertion/removal | AnimatedVisibility | Record pre-enter, present and exiting states, enter/exit tracks, identity and disposal rule. CSS needs an owner to retain the exiting node. Layout occupancy and event eligibility can differ during exit. |
| paired geometry | View Transitions or measured endpoints (partial) | matchedGeometryEffect | shared element/bounds (partial) | Pair source and destination by scoped key; keep coordinate space, selected properties, anchor and which endpoint supplies geometry. Cross-tree snapshots, clipping and unmatched pairs require fallback. |
| gesture progress | pointer/touch events (partial) | DragGesture + gesture state (partial) | pointerInput / draggable (partial) | Declare recognizer, axis, threshold, coordinates, normalized progress and release/cancel behavior. Pointer samples, velocity and gesture arbitration belong to replay; opaque handlers cannot be reconstructed. |
| scroll / view progress | scroll() / view() timelines | scroll geometry / scrollTransition (partial) | ScrollState / LazyListState (partial) | Identify scroll source, axis, range, insets, coordinate space and mapping to track progress. Virtual lists may expose item indices rather than a stable total extent. Preserve unknown ranges and reduced-motion overrides. |

Platform references · [CSS transitions](https://drafts.csswg.org/css-transitions/) · [scroll timelines](https://drafts.csswg.org/scroll-animations-1/) · [SwiftUI transactions](https://developer.apple.com/documentation/swiftui/withanimation(_:_:)) · [matched geometry](https://developer.apple.com/documentation/swiftui/view/matchedgeometryeffect(id:in:properties:anchor:issource:)) · [Compose state animation](https://developer.android.com/develop/ui/compose/animation/value-based) · [visibility](https://developer.android.com/develop/ui/compose/animation/composables-modifiers)

For example, a drag-to-dismiss panel needs both a gesture binding and a presence transition. Bind the panel’s stable ID to vertical translation during the drag. On release, a declared threshold chooses the visible or dismissed state; cancellation returns to visible. The renderer uses the supplied gesture trace and release velocity, then disposes the exiting panel when its track completes. If the release decision depends on a server callback, preserve the opaque predicate and use an explicitly selected mock outcome for preview. The source model alone cannot establish which outcome occurred.

## Measured causes and the responsible layer

- **documentStyle / cascade** — The document matcher recovered :root in a list containing bare :host. Style-stage passes rose from 4/8 to 8/8; final passes stayed 0/8. Shadow-tree host matching remains unverified. [Evidence](../../experiments/root-selector-parity/README.md)
- **order / display** — At 390 px the homepage header gained a spurious row. Stable CSS order reduced hero maximum box error from 37.46 to 0.05 CSS px. Preserve source child order for traversal. [Evidence](../../experiments/home-source-layout/followup/README.md)
- **image / props** — The asset was available at paint time but its predicted height was zero. Decoding 3200×2000 gave the correct height of 652.5 / 201.25 CSS px at 1440 / 390. [Evidence](../../experiments/home-source-layout/followup/README.md)
- **form / lineHeight** — The widest option plus native indicator and insets produced the 88 px mobile select. Native appearance added 20 px in 9/9 Linux Chrome controls. Font ascent/descent improved normal line height. Together the sizing fixes took mobile mismatch from 2.571% to 1.989% with prior paint. [Evidence](../../experiments/home-source-layout/controls/README.md)
- **overflow / paint** — Making overflow containers visible in the intact mobile browser control raised mismatch from 0.09% to 1.11%. The later nested painter also changed stacking, native controls and text. Its combined 0.654% homepage result cannot isolate clipping. [Evidence](../../experiments/route-ablation/README.md)
- **font / opsz** — On M1/iOS 26.5, requesting optical size at point size matched the SwiftUI reference on 0/10,687 differing foreground pixels per width. Fixed 21 produced up to 27 px of edge error. Use target font resolution; the fixture covers two Latin strings in four sizes. [Evidence](../../experiments/swift-opsz-followup/README.md)
- **motion / timeline** — The sidecar sampled CSS curves, a first reversal and compatible ordered transforms. Native SwiftUI/GPUI windows replayed one linear track with independent clocks. Synchronized three-platform motion and Compose replay remain unverified. [Evidence](../../experiments/motion/curves/README.md)

## Extension and compatibility decisions

- Keep selector matching, stable order, intrinsic measurement from archived assets, platform indicator metrics and font resolution in the extracting or rendering layer. Store declared aspect ratio, appearance or font-axis overrides only when source evidence distinguishes them from platform defaults. Add explicit vertical overflow and richer track sizing only for declarations that the present vocabulary cannot preserve.
- For native layout, preserve ordered modifier operations and their source ranges when flattening changes the result (padding then background versus background then padding). Preserve target units, font scale and environment-dependent defaults as distinct inputs. A platform-specific operation needs a capability flag and a documented static fallback.
- Use an optional motion section with node/state references, typed ordered transform operations, timelines and bindings. A binding selects a state change, presence, gesture or scroll driver. Record source location, interruption/retarget behavior, reduced-motion alternative and unsupported reason. A fixture can supply state values or a timestamped input trace. Live API responses, gesture velocity and the current animation clock belong to the playback environment.
- Keep proposals in a research sidecar until an additive schema change, Rust validation and reader capability negotiation are reviewed together. Old documents must still validate; existing strict readers can reject unknown fields. Test per-target fallback with the motion section omitted, stable IDs, ordered offsets including ties, and unsupported units. The existing schema and mainline card contract stay authoritative.

## Model efficiency and the 66 ms save-to-visible budget

**Keep schema-v1 JSON as the canonical exchange and review format. Keep the typed Rust model and browser graph resident, and send revisioned changes.** The measured product already uses this architecture. A first or stale client gets a snapshot. A current client receives an entity patch and any graph delta. The server converts changed entities to JSON values while computing the diff and encodes the outgoing envelope once. The client parses the response and applies entity updates. HTML and Astro still extract a full source model on a save; the TSX paths use parse caches and dependency invalidation. A fresh CLI map, a full snapshot read, and a warm wire patch have different costs. [Rust](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui/src/viewer/hot_reload.rs) · [TS](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/features/model/useSourceModelHotReload.ts)

**Mounted edits on Boat Linux x86-64.** The clock starts after a real file write completes and stops at the second animation-frame callback after the changed marker is visible on the selected card. This is a display proxy. Times below are medians unless marked p95. Percentages are medians of per-edit stage time divided by the same edit’s total. JSON covers the server’s final UTF-8 encoding and client JSON.parse, excluding diff-time JSON-value construction, transport and DOM paint. Extraction includes building the new model; it is a full reread only for the indicated adapters. The sources are pinned to the production snapshot examined in the crosswalk (0234313).

| App / viewport | Paired / attempts | Visible median / p95 ms | Encode / parse ms | JSON % | Extraction ms / % |
|---|---:|---:|---:|---:|---:|
| shadcn-admin 1440 | 10/10 | 173.3 / 722.5 | 0.03 / 0.20 | 0.12% | 26.2 / 15.2% |
| shadcn-admin 390 | 10/10 | 58.0 / 272.7 | 0.02 / 0.20 | 0.28% | 22.1 / 34.6% |
| shadcn-store 1440 | 5/5 | 485.6 / 600.7 | 0.39 / 1.10 | 0.29% | 240.6 / 49.8% |
| shadcn-store 390 | 5/5 | 325.2 / 635.4 | 0.35 / 1.00 | 0.42% | 257.2 / 78.6% |
| AstroPaper 1440 | 5/5 | 1379.6 / 3133.3 | 0.07 / 0.30 | 0.03% | 501.8 / 35.4% |
| AstroPaper 390 | 5/5 | 568.2 / 604.0 | 0.10 / 0.50 | 0.10% | 483.2 / 85.0% |
| dui.sh 1440 | 10/10 | 182.2 / 888.1 | 2.28 / 1.70 | 1.96% | 24.3 / 13.8% |
| dui.sh 390 | 10/10 | 95.6 / 115.2 | 1.54 / 1.50 | 3.43% | 27.5 / 30.1% |

**66 ms gate.** All 60 final edits reflected, with seven at or below 66 ms. Subtracting the measured encode and parse durations from each edit still gives 7/60. This arithmetic holds other stages constant; an alternate end-to-end transport was not deployed. AstroPaper and HTML are full re-extractions. TSX/Next extraction shares represent incremental paths. An initial AstroPaper run missed one desktop deadline and is retained separately. At five or ten samples per cell, nearest-rank p95 is the maximum. [AstroPaper / Store](../../experiments/model-efficiency/trace/mounted-sites.md)

**Full snapshot alternatives.** Archive bytes below are the real on-disk model before the edit. JavaScript full-payload medians use Node 24, fresh codec workers, 25 timed iterations after warm-up, equivalent named-field data and verified round trips. The last column is a separate generic RFC 6902 prototype for a one-literal edit; its diff scans the whole document. Neither its compact patch size nor its application time describes the production entity-patch envelope.

| App | Archive B | JSON / MessagePack B | gzip JSON / MP B | Decode JSON / MP ms | Patch B / diff ms / apply ms |
|---|---:|---:|---:|---:|---:|
| shadcn-admin | 3,771,971 | 1,556,814 / 1,299,151 | 163,855 / 168,715 | 10.53 / 17.72 | 241 / 5.54 / 0.040 |
| shadcn-store | 7,581,348 | 2,964,818 / 2,440,037 | 346,155 / 351,859 | 20.22 / 32.35 | 203 / 14.31 / 0.037 |
| AstroPaper | 15,642,613 | 4,860,153 / 4,018,784 | 418,375 / 422,994 | 21.44 / 39.56 | 359 / 21.42 / 0.050 |
| dui.sh | 4,246,536 | 1,153,690 / 893,748 | 76,730 / 75,494 | 8.59 / 11.02 | 296 / 5.62 / 0.052 |

The named-field MessagePack payload was smaller before compression but decoded more slowly in every V8 test. Gzip JSON was smaller on three of four apps. Gzip is an offline size control. Improve full regeneration, patch scope or rendering wherever a paired trace shows the largest time. Budget any cache against retained heap, old-reader support and snapshot recovery; a binary encoding cannot remove source extraction or guarantee a 66 ms frame. This recommendation adds zero product dependencies.

**Priorities with JSON retained.** (1) Limit AstroPaper/HTML extraction to affected screens and styles, verifying incremental results against fresh full models. (2) Reuse the resident Rust model and viewer entities; reduce reserialization and copying of large component upserts while retaining snapshot recovery for missed revisions. (3) For desktop, profile post-parse DOM updates and frame waits separately and refresh affected cards. Verify changes against paired 66 ms pass counts and missed edits.

- [Seven formats across TS, Rust, Swift and Kotlin](../../experiments/model-efficiency/formats.md)
- [Full snapshots, memory and patch microbenchmarks](../../experiments/model-efficiency/codec/README.md)
- [Rust typed snapshot measurements](../../experiments/model-efficiency/rust/README.md)
- [Paired mounted traces](../../experiments/model-efficiency/trace/README.md)

## Feasibility of one schema for three platforms

A shared declaration model is feasible for component identity, tree shape, conditional state, basic layout and bounded time-based tracks. Current v1 covers the static subset unevenly across writers. A general cross-platform framework remains unproven. It would need conforming target adapters for text, controls, layout negotiation and motion lifecycle, plus explicit fallbacks. Before claiming portability, replay the same model and input trace on Web, SwiftUI and Compose at matched logical viewports, and compare event order, lifecycle, box geometry and sampled frames. Treat unsupported behavior as an observable result.
