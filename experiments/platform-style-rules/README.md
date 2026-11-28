# Platform style rule registry

The research registry takes syntax facts from a platform front end and returns a neutral fact with provenance. A second lookup selects a target drawing operation and emits diagnostics. Both indexes are derived from the same [rule table](table.mjs). Its 16 meanings match the [design inventory](../../docs/en/platform-mapping-rules.md). The active columns cover web, iOS SwiftUI and UIKit, Android Compose and View, and macOS SwiftUI and AppKit. Each column supplies 16 cells. The read key selects a declared operation, the draw key names an adapter operation, and the loss field names a semantic boundary to check during cross-platform lowering.

For example, a front end may supply `{platform:'web',operation:'css-length',values:{value:50,unit:'%',reference:'parent-content-width'},location:{file:'card.css',line:4}}`. Call `compile().extract(fact)` and pass its result to `lower(result,'swiftui')` on the compiled registry. The target plan retains the percentage and reference and selects the point-proposal handler. A drawing adapter still needs the parent proposal to resolve the physical size. The registry preserves platform-specific arguments for same-platform replay and reports their source location when no neutral field accepts them.

Operation keys describe normalized syntax facts. A successful dispatch identifies a candidate operation; executability depends on the target adapter, available environment and source values. The registry neither parses complete platform programs nor implements the platform drawing engines. In particular the native entries are proposed adapter contracts. The JSON v1 archive stays independent of the experiment. Tests cover dispatch, preservation of source information, unsupported reads, target boundaries and collisions. Run with `node --test registry.test.mjs` from this directory.

## Desktop columns

The loader scans the JSON files directly in [platforms](platforms/). Both [macOS SwiftUI](platforms/macos-swiftui.json) and [AppKit](platforms/appkit.json) include primary sources and a capture plan. The [staged desktop data](platforms/next/) describes WinUI, WPF, GTK and GPUI. Electron and Tauri refer to the web column for their document content. Their measurement plans identify native window and bridge behavior separately. Staged aliases resolve when tested in a directory together with `web.json`. The [four-platform checklist](../../docs/en/style-mapping-v1-checklist.md) records the pixel evidence.

## Project independence

Install the web experiment's locked parser dependencies once with `npm ci --prefix experiments/wrapper-followup/web --ignore-scripts` at the checkout root. Run `node --test experiments/platform-style-rules/independence-check.test.mjs` and `node experiments/platform-style-rules/independence-check.mjs`. The guard inventories the reusable rule columns, web adapters, test oracles and generic fixtures. It rejects a named-project branch or a known fixture-only selector in reusable code and reports the file and line. Timing workloads have a separate role because their app identities describe benchmark inputs. [Audit and scope](independence-audit.md)

Lowering an unresolved source preserves its original diagnostic and location. Lowering a resolved source for an unknown target retains any unsupported source fields alongside the target diagnostic.
