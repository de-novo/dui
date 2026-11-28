# Research protocol for platform style wrappers

[English](../en/style-wrapper-study.md) · [한국어](../ko/style-wrapper-study.md)

Astra 6.2 owns the hypotheses, test design and adoption decision. Grok 4.7 Fast collects source evidence and executes the specified checks. The existing [mapping inventory](platform-mapping-rules.md) and dispatch prototype establish the vocabulary. This protocol governs subsequent implementation. Looking up an operation demonstrates dispatch only.

## Hypotheses and decision criteria

| Hypothesis | Accept when | Reject or leave open when |
|---|---|---|
| A neutral meaning can preserve an authored style across adapters. | Equivalent declarations yield the expected typed facts, units, parent references, ordering and source locations. Each target either expresses the facts or reports the specific loss at its source. | Reject the row on silent coercion, lost modifier order or an unsupported input accepted as exact. Leave untested targets open. |
| Those facts improve visual fidelity. | Against each platform’s own reference, the candidate corrects the prespecified semantic assertion and reduces the primary geometry or pixel error beyond reference repeat variation. Previously passing controls still pass. | Reject a regression or an improvement obtained by dropping content. Differences within repeat variation are inconclusive. |
| Rule-based invalidation can improve save-to-visible latency. | Against the same extractor and renderer with full invalidation, more paired saves meet the existing 66 ms target, all changed markers appear and each full snapshot agrees. Report median and p95 by fixture and viewport. | Reject stale cards or model disagreement. Record a tail regression separately. Equal pass counts give no evidence of an increased pass rate. |

The earlier route experiment met 66 ms on 0/80 full saves and 45/80 route-scoped saves. It covered targeted text or title edits. It cannot attribute any gain to style wrapping. [Baseline and raw data](../../experiments/incremental-routes/README.md)

## Method

1. Freeze the row and fixture manifest before coding. For each of the 16 meanings, record the source expression, platform and version, expected neutral fact or loss, proposed target operation, one discriminating assertion and primary metric. Include a counterexample. For example, a percentage width retains its containing-block reference. If a target lacks that reference, expect a diagnostic.
2. Read HTML/CSS declaration winners with a standards-based cascade. Preserve SwiftUI modifier order, UIKit setter and constraint context, Compose modifier order and View theme resolution. Compare extracted facts before drawing. Keep opaque runtime expressions and their provenance.
3. Render a frozen model with the baseline and candidate. Give both the same font files, locale, state, pixel scale and viewport. Use Chrome at 390 and 1440 CSS px and native simulator or emulator references at recorded logical sizes and densities. Record line breaks, baselines and box edges for text and layout. Record both whole-frame and region pixel counts. Repeat the reference to estimate variability. A blank or missing element fails the semantic check.
4. After row verification, test local styles, inherited styles and shared-file changes against full invalidation. Time from file save through the visible marker and two animation frames. Compare on the same machine with the same edit order and distinguish first saves from warm saves. Archive per-edit times, misses, reference hashes and comparison images.

## Scope

Start with the inventory’s layout, text, image, control, list, scroll, navigation and style-resolution meanings. Keep the established JSON v1 interchange contract. Native pixels require their own measured evidence. Whole-screen percentage targets, application-specific fixes, framework implementation, production integration and schema migration are deferred.

## Risks and controls

Similar API names can hide different sizing or inheritance rules. Use asymmetric fixtures such as reversed padding and background order. Font substitution, device scale and runtime defaults can mask a correct mapping. Pin inputs and report any missing dependency. Large uniform backgrounds can hide missing controls. Pair pixels with element and text assertions. A global cache can improve timings while leaving a card stale. Require both mounted-marker and full-snapshot checks. Publish inconclusive cases with their missing evidence before expanding the supported set.

## Desktop scope

Apply the same 16 meanings to macOS SwiftUI and AppKit, Windows WinUI and WPF, Linux GTK, and GPUI. A platform contributes a data file containing read keys, draw operations, losses, primary references and a measurement plan. Electron and Tauri can reuse the web column for HTML/CSS inside their webviews. Native windows, menus, OS chrome and bridge-driven runtime state need their own evidence. Capture macOS on M1 with the backing scale, coordinate orientation, fonts and window state recorded. Windows, Linux and GPUI entries initially describe mappings and verification plans; pixel acceptance requires a future native run.

## Paired saves after fixture verification

Use the four pinned workloads and the same ten edits per app and viewport as the [route-scoped baseline](../../experiments/incremental-routes/README.md). Run three lanes on the same host with the same extractor, renderer, edit order, initial application state and mounted cards. The full-invalidation lane redraws every mounted card. The existing route-scoped lane keeps its original invalidation policy. The neutral-fact lane invalidates consumers of changed facts and their inherited or shared dependencies. All timed lanes use the same renderer and visible-marker observer. Compare the neutral lane with full invalidation for H3 and with the contemporary route-scoped lane to isolate the contribution of neutral facts. The historical 35 misses describe the original run.

For every save, record the source edit, mounted card IDs, expected changed cards, actual renderer calls, first visible marker, second animation frame, and canonical full-model agreement with a fresh extraction. Derive the expected set independently by rendering each mounted card from full before/after snapshots. Preserve a separate count for repeated calls to the same card. Reject stale, extra or missed updates even when the timing target is met. Report paired improvements and regressions across the 66 ms boundary, total misses, median and nearest-rank p95 by workload and viewport, with the first save identified. Exercise a local style, an inherited style, a shared file and an unrelated edit separately. Keep these controls outside the 80-save historical population.

The historical trace inventory identifies the first save as the nearest-rank p95 in every best-lane group. Record cold and warm results separately. At 390, full invalidation on the two static apps already called a single mounted renderer, so the redraw-count hypothesis predicts no reduction on those rows. [Trace inventory](../../experiments/style-wrapper-round2/invalidation-inputs/README.md)
