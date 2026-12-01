# iOS render adapter

The iOS render adapter is the platform pixel-verification adapter for source model schema v1. It is not part of the default `dui map` or `dui open` path. It runs only when the iOS render check is invoked explicitly, builds a small SwiftUI host, renders each fixture through UIKit/Core Graphics on an iPhone Simulator, captures the official platform output with `xcrun simctl io screenshot`, and checks pixel assertions.

## Architecture

The adapter lives in `adapters/render-ios/`:

- `app/` — the SwiftUI/UIKit host. It decodes the versioned source model, computes conditional and inherited styles, lays out boxes, draws them, and exposes file-based fixture playback inside the Simulator container.
- `tools/generate_fixtures.py` — derives the complete cell list from the checked-in schema and validator behavior, then writes one schema-valid source-model JSON fixture and deterministic pixel assertions per cell.
- `tools/check.py` — builds the app with the platform Swift compiler, boots or reuses an iPhone Simulator, installs the app, renders every fixture, captures a PNG for every cell, and evaluates the assertions.
- `tools/png.py` — dependency-free PNG decoding used by the assertions.
- `fixtures/` — generated schema-v1 fixture models and `manifest.json`.
- `validator/` — a small Rust validation/derivation helper that delegates semantic validation to `dui-core`.

The renderer reads only the versioned model. It does not contain extractor or business logic. Unsupported and lossy behavior is recorded in `rules/render/ios.json`; it is not hidden by the harness.

## Cell coverage

The generated matrix covers all 1,382 derived cells: every accepted value of the 95 schema-v1 style properties, all length units including `sp`, conditional forms, layer nodes, all element roles, motion triggers, and motion easing values. A cell without pixel proof is not counted as supported. The platform truth table is generated from actual assertions in `rules/render/ios.json`.

## Running locally

From the repository root on macOS with Xcode and an iOS Simulator runtime installed:

```sh
python3 adapters/render-ios/tools/generate_fixtures.py
python3 adapters/render-ios/tools/check.py --output adapters/render-ios/build/captures
```

`DUI_RENDER_IOS_UDID` may name an existing bootable Simulator. Without it, the check reuses the repository's reference device when present or creates a temporary iPhone 17 Pro device. Build and capture output stays under `adapters/render-ios/build/` or the chosen output directory.

## Evidence and rule data

Every cell has a generated schema-v1 fixture. Every executed cell also has a real Simulator screenshot and machine-evaluated assertion output. `rules/render/ios.json` conforms to `rules/render/schema.json` and connects each record to the schema-v1 field path, the read/draw/loss behavior, any capability requirement and static fallback, and the evidence state.

Known renderer limits must stay visible in that data. In particular, native iOS has no direct DOM, CSS grid, CSS table, or CSS box-shadow primitive; those rows are `approximate`, `lossy`, `not-implemented`, or `unrenderable` unless pixel evidence proves exact support. The v1 additive decisions are unchanged: missing `boxSizing` and `writingDirection` are not invented defaults, `direction` is not overloaded, `fontFamily` remains text, `lineSpacing` remains separate from `lineHeight`, and both shadow forms remain in schema v1 with documented precedence.

## CI

`.github/workflows/render-ios.yml` runs the same check on `macos-26` for changes under `adapters/render-ios/`, `rules/render/`, or the workflow. It uploads the capture directory and `results.json` as evidence. The workflow is verification-only and never merges or publishes anything.
