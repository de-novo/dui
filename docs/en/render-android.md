English | [简体中文](../zh-CN/render-android.md) | [한국어](../ko/render-android.md)

# Android render adapter

`adapters/render-android/` is the dui 0.4 G3 adapter scaffold for platform id `android`. It reads a versioned source model and draws it with Jetpack Compose. It does not extract a model from Android source code.

## Status

The official-renderer proof has been run on the Android emulator using native Compose layout. **217 of 1,447 cells are supported**: 211 of 1,422 style cells, all 5 `when` cells, and the single `node.layer` cell. No role or motion cell is proven. The remaining 1,230 cells are unsupported because no complete native-layout semantic probe is implemented.

The measured renderer environment is the `dui-compose-api37` AVD, emulator device `emu64a16k`, model `sdk_gphone16k_arm64`, Android 17/API 37 `arm64-v8a`; physical panel 1080x2400 at density 420; capture viewports 390x844 and 1440x920 with density override 160 (scale factor 1.0); font scale 1.0, plus 1.3 for `sp` cells. Capture artifacts and `proof-report.json` are generated under `adapters/render-android/build/captures/` and are not committed.

## Pieces

| Path | Purpose |
|---|---|
| `tools/cells.py` | Derives the complete cell list programmatically from `schemas/source-model.v1.schema.json` and the `accepts` table in `crates/dui-core/src/source_model/validate.rs`. The current list has 1,447 unique cells. |
| `tools/generate_fixtures.py` | Writes `fixtures/cells.json`, one schema-v1 model with an independently addressable component per cell, and `fixtures/expectations.json`. |
| `tools/generate_column.py` | Writes the honest bootstrap column and verifies that it stays in sync with the derived cell list. |
| `tools/model-validator/` | A small Rust command that validates a fixture through `dui_core::source_model::SourceModel::from_json`. It has its own workspace table and lock file. |
| `app/` | A Gradle Android project. `MainActivity` loads the model path and component id from intent extras; the Compose renderer resolves declarations, tokens, conditions, lengths, flex/grid-like placement, paint order, text, transforms and deterministic motion inputs. This implementation is a scaffold, not proof of support. |
| `tools/check.py` | Validates the column and fixtures, then refuses the heavy proof when the boot volume has less than 20 GiB free. With enough disk and a booted emulator it builds the APK, installs it and runs the capture loop. Semantic probe implementation is explicit in the harness; PNG existence is never proof. |
| `rules/render/android.json` | The platform column. Platform differences are data here, not branches in `dui-core`. |

## Schema v1 painting catch-up

The Compose renderer consumes the additive schema-v1 painting fields directly:

- intrinsic `svg` elements keep their intrinsic viewport size when no explicit size is declared, scale `viewBox` content into that viewport, and paint bounded `path`, `circle`, `ellipse`, `line`, `polygon`, `polyline` and `rect` geometry; unsupported SVG paint or geometry stays unrendered with the unresolved-property marker;
- placeholder nodes prefer the additive `subject` as their short label, falling back to `placeholder`; placeholder fill, border, hatch, glyph and ink colors follow the explicit caller scheme, then the expanded document scheme, then light;
- `fillLayers` paints in bottom-to-top layer order in `drawBehind`. Solid fills, non-repeating linear gradients, bounded circular or centered farthest-corner elliptical radial gradients, and conic gradients map to Compose shaders. Exact tile size, alignment position, `repeat`/`noRepeat`, and border/padding/content origin and clip boxes are applied where Compose can express them.

Compose has no exact general repeating or space/round tile mode for arbitrary shader paints, no intrinsic gradient ratio for cover/contain sizing, and no offline image bytes for project or URL image references in the expanded-model renderer. Those inputs are not approximated: the layer stays unrendered and the owning element keeps the dashed unresolved-property outline and count badge.

## Commands

```sh
python3 adapters/render-android/tools/cells.py
python3 adapters/render-android/tools/generate_fixtures.py --check
python3 adapters/render-android/tools/check.py --structure-only
python3 adapters/render-android/tools/check.py
```

The full command is the check string recorded in the column. It first performs the structural checks. It stops with `no-official-renderer-proof` when the disk floor is not met.

For a dui-core validation binary after building the small validator:

```sh
cargo build --locked --manifest-path adapters/render-android/tools/model-validator/Cargo.toml
DUI_MODEL_VALIDATOR=adapters/render-android/tools/model-validator/target/debug/dui-render-android-model-validator \
  python3 adapters/render-android/tools/check.py --structure-only
```

## Renderer environment to record after proof

A passing proof must record the actual environment in `rules/render/android.json` and in the pull request: Android OS and API level, SDK build-tools, Kotlin, Android Gradle Plugin, Compose BOM, emulator image, device definition, density, capture scale factor and font scale. The `sp` proof requires captures at font scale 1 and at a non-1 font scale. Capture uses `adb exec-out screencap -p`; it is an explicit pixel-verification path, never a default-path fallback.

## Known source-model validator boundary

Four derived common-rule cells cannot currently be represented in a validating fixture:

- `style.gridTemplateColumns=inherit`
- `style.gridTemplateRows=inherit`
- `style.transform=inherit`
- `style.fillLayers=inherit`

The design rule says `inherit` is accepted for every property. The merged `accepts` implementation returns early for the two grid track properties, `transform`, and `fillLayers` without admitting the `inherit` keyword. Because this platform thread must not edit `crates/`, the generator leaves those four target declarations out of the fixture and the cells remain unsupported. This is a core validator mismatch to resolve outside this PR; it is not hidden by the adapter.

## Proof discipline

A cell can move to `supported` only when all of these are true:

1. its fixture validates as a dui source model v1 through `dui-core`;
2. the adapter draws it in Jetpack Compose on the Android emulator;
3. the capture comes from that emulator with `adb exec-out screencap -p`;
4. an automated assertion derived from the meaning sentence passes, with RGB channel tolerance at most 2 and exact geometry at the capture scale;
5. the column records the mapping, fixture and exact check command.

Agent claims, analysis tables, PNG existence, placeholder counts, JSON trees, `dui model` exit status and visually similar screenshots are not evidence.
