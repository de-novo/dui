English | [简体中文](../zh-CN/flutter-scenario-index.md) | [한국어](../ko/flutter-scenario-index.md)

# Flutter scenario register

[Constructor-specific scenarios and direct SDK calls](flutter-widget-runs.md)

[Assessment](flutter-audit.md) · [Next decisions](flutter-next.md) · [Comparison record](flutter-evidence.md) · [Find a widget](flutter-widget-lookup.md)

**`849` distinct case IDs in `31` groups across `33` documents.** Each ID is a question or proposed comparison. A case may cover many controls, branches, environments and negative inputs. These counts measure the plan. This review ran no Flutter app or widget tests.

<a id="supplements"></a>

## Overlapping comparisons

The 849 IDs use the counting rule below. The other units answer different questions. Match them by occurrence, state and revision. Do not add these counts or turn them into a coverage percentage.

| Unit | Choose the appropriate evidence |
| --- | --- |
| [`WC`](flutter-widget-runs.md) · 697 | Constructor entry or framework scope. Select one [position](flutter-widget-roles.md#lookup) out of 7,526 and its comparison protocol from 75 choices. |
| [`FX01–74` · `FI01–65`](flutter-screen-effects.md) | Follow a context operation or affected part. 216 and 689 respectively partition 905 registry inputs. Only 62 context operations participate in this partition. |
| [`FP01–17`](flutter-paint-cases.md) | Check the [actual value form](flutter-paint-values.md) and compare active text, selection, effects and clipping independently. |
| [`FR01–23`](flutter-replay-order.md) · [`RA01–13`](flutter-replay-actions.md) | Start at the actual entry and repeat the prefix for alternate input, route, timing or error conditions. |
| [`RB01–04`](flutter-replay-results.md) · [`RG01–05`](flutter-replay-geometry.md) | Control row identity, counts, clipping, paint and actual target. |
| [`RE01–04` · `R0–4`](flutter-replay-saves.md) | Distinguish app data, environment changes and code saves. Together the [journey](flutter-screen-replay.md) has 54 checkpoints and controls. They include observations and failure probes. |

## Where to start

| Question | Cases | Decision |
| --- | --- | --- |
| What can the official host actually run? | [B01](flutter-builds.md#case-b01) · [B02](flutter-builds.md#case-b02) · [O01](flutter-host-scenarios.md#case-o01) · [O16](flutter-host-scenarios.md#case-o16) · [O17](flutter-host-scenarios.md#case-o17) · [O18](flutter-host-scenarios.md#case-o18) | Verify entry, dependencies, reproducibility and process limits before admitting any default execution. |
| Can one screen move from disabled to submitted? | [PS01](flutter-search-scenarios.md#case-ps01) · [PS02](flutter-search-scenarios.md#case-ps02) · [PS03](flutter-search-scenarios.md#case-ps03) · [PS04](flutter-search-scenarios.md#case-ps04) · [PS05](flutter-search-scenarios.md#case-ps05) | Keep the same occurrence. Record the first eligible action, save result and route request. |
| Do style changes preserve state? | [PS13](flutter-search-scenarios.md#case-ps13) · [PS14](flutter-search-scenarios.md#case-ps14) · [PS15](flutter-search-scenarios.md#case-ps15) · [O11](flutter-host-scenarios.md#case-o11) · [O12](flutter-host-scenarios.md#case-o12) | Compare the in-place change, restored baseline and cold rebuild. |
| Do independent input paths agree? | [PS18](flutter-search-scenarios.md#case-ps18) · [A12](flutter-input.md#case-a12) · [T03](flutter-traces.md#case-t03) · [T04](flutter-traces.md#case-t04) | Check pointer, keyboard and semantic dispatch. Record accepted state separately from a callback. |
| Can a plausible frame hide a gap? | [T01](flutter-traces.md#case-t01) · [T02](flutter-traces.md#case-t02) · [PS21](flutter-search-scenarios.md#case-ps21) · [PS22](flutter-search-scenarios.md#case-ps22) · [PS24](flutter-search-scenarios.md#case-ps24) · [O20](flutter-host-scenarios.md#case-o20) | Reject a missing effect, value or unit and stale evidence even if the final image looks similar. |

Each range below opens at the first case. To cite another, use its document with `#case-` followed by the lowercase ID, as in [`PS18`](flutter-search-scenarios.md#case-ps18). Keep the same ID across languages. Append the platform, variant, state and evidence revision in the comparison record.

## Build, host, navigation and project · 70

| ID | Count | Compare |
| --- | --- | --- |
| [B01–B06](flutter-builds.md#case-b01) | 6 | Build entry, mode, assets, flavor and reload |
| [O01–O20](flutter-host-scenarios.md#case-o01) | 20 | Entry, mounted structure, frames, limits and freshness |
| [N01–N20](flutter-route-scenarios.md#case-n01) | 20 | Project discovery, routing, redirects and screen identity |
| [PS01–PS24](flutter-search-scenarios.md#case-ps01) | 24 | Compass search, submit, theme, scaling and rejection |

## Controls and widget selection · 200

| ID | Count | Compare |
| --- | --- | --- |
| [C01–C82](flutter-scenarios.md#case-c01) | 82 | Control families. Use the paired [transition rows](flutter-transitions.md). |
| [W01–W55](flutter-widget-scenarios.md#case-w01) | 55 | Other exported widgets and valid hosts |
| [S01–S10](flutter-state.md#case-s01) | 10 | Combined states, precedence and environment |
| [WL01–WL21](flutter-widget-comparisons.md#case-wl01) | 21 | Widget lookups, forwarding, getter exceptions and route owners |
| [AP01–AP32](flutter-adaptive-scenarios.md#case-ap01) | 32 | Platform selectors, adaptive controls and branch changes |

## Inputs, conditions and consumers · 143

| ID | Count | Compare |
| --- | --- | --- |
| [D01–D16](flutter-argument-cases.md#case-d01) | 16 | Omission, argument identity, resolved values and accessors |
| [V01–V43](flutter-boundaries.md#case-v01) | 43 | Ranges, defaults, units and exceptional inputs |
| [Q01–Q20](flutter-guard-cases.md#case-q01) | 20 | Constructor conditions and assertion-only failures |
| [J01–J16](flutter-callback-scenarios.md#case-j01) | 16 | Function signatures, invocation, builders and async outcomes |
| [UC01–UC24](flutter-use-scenarios.md#case-uc01) | 24 | Actual readers, dispatch and field dependencies |
| [EC01–EC24](flutter-effect-scenarios.md#case-ec01) | 24 | Opposite accessors, state publication, clips and host-only references |

## Geometry, drawing, environment and assets · 138

| ID | Count | Compare |
| --- | --- | --- |
| [G01–G10](flutter-layout.md#case-g01) · [G11–G20](flutter-scroll.md#case-g11) · [G21–G30](flutter-text.md#case-g21) | 30 | Box constraints, [scroll and slivers](flutter-scroll.md), [text geometry](flutter-text.md) |
| [P01–P20](flutter-paint.md#case-p01) | 20 | Draw order, clipping, paths, gradients and compositing |
| [M01–M20](flutter-motion.md#case-m01) | 20 | Timelines, curves, controllers, interruption and simulation |
| [E01–E32](flutter-environment-scenarios.md#case-e01) | 32 | Theme precedence, colors, density, media and text scaling |
| [R01–R36](flutter-resource-scenarios.md#case-r01) | 36 | Asset selection, images, fonts, icons and shaders |

## Language and package versions · 79

| ID | Count | Compare |
| --- | --- | --- |
| [L01–L05](flutter-packages.md#case-l01) | 5 | Locale and compatibility variants of control cases |
| [Z01–Z48](flutter-locale-scenarios.md#case-z01) | 48 | Locale changes, delegates, messages, formats and calendars |
| [PK01–PK26](flutter-package-scenarios.md#case-pk01) | 26 | Standalone packages, theme bridges and changed consumers |

## Lifetime, input and native boundaries · 196

| ID | Count | Compare |
| --- | --- | --- |
| [U01–U36](flutter-lifecycle-scenarios.md#case-u01) | 36 | Keys, element reuse, lifecycle, restoration and process loss |
| [A01–A20](flutter-input.md#case-a01) | 20 | Hit testing, semantics, actions and accessible target checks |
| [I01–I48](flutter-interaction-scenarios.md#case-i01) | 48 | Pointer, gesture, drag, keyboard, shortcuts and focus |
| [Y01–Y44](flutter-edit-scenarios.md#case-y01) | 44 | Editing, selection, IME, formatters, forms and autofill |
| [X01–X48](flutter-native-scenarios.md#case-x01) | 48 | Channels, plugins, embedded views, textures and unavailable results |

## Model, conversion and evidence · 23

| ID | Count | Compare |
| --- | --- | --- |
| [H01–H12](flutter-style-gaps.md#case-h01) | 12 | Public style candidates missing a receiver path |
| [K01–K07](flutter-conversion.md#case-k01) | 7 | Conversion units, limits, missing context and model values |
| [T01–T04](flutter-traces.md#case-t01) | 4 | Presentation, readback, controlled interaction and accessible action |

## Count once

1. Take one primary row per ID in the tables above. For `V` and `L` take the ID before the dot. For `H` use the comparison rows. Keep the `23` related declaration rows as scope. For `T` count the four section headings. For `G` join the three disjoint ranges.
2. Control bindings, transition rows, layout coverage, package changes and their consumers reuse IDs. Count [`F001–F334`](flutter-signatures.md) as signature identities. Keep the connected flows, data variations, [official test sources](flutter-search-tests.md), [stored examples](flutter-bindings.md) and [image comparisons](flutter-host-evidence.md) outside this count.
3. A single ID can require several runs. Expand finite choices, valid intersections, boundaries and negative controls per applicable platform. Record why any outside-scope comparison is excluded. Keep unknown applicability open. A matching case count cannot establish [qualification](https://github.com/de-novo/dui/issues/2048).
