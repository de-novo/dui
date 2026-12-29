> Optional reference only. The default viewer uses GPUI. See the [runtime contract](roadmap.md).

English | [简体中文](../zh-CN/render-android.md) | [한국어](../ko/render-android.md)

# Android render adapter

`adapters/render-android/` is the adapter scaffold for platform id `android`. It reads a versioned source model and draws it with Jetpack Compose. It does not extract a model from Android source code.

## Status

> The figures below describe the earlier 1,453-cell run. The [column comparison](android-host.md#column) at `68fb2fd41` finds 1,648 entries and the same 217 supported keys. The stored fixtures still cover 1,453. Keep this optional renderer separate from Android app execution.

The official-renderer proof has been run on the Android emulator using native Compose layout. **217 of 1,453 cells are supported**: 211 of 1,428 style cells, all 5 `when` cells, and the single `node.layer` cell. No role or motion cell is proven. The remaining 1,236 cells are unsupported because no complete native-layout semantic probe is implemented.

The renderer also has an explicit shared-layout verification mode. A capture job that supplies `layoutTree` paints the `dui-layout` boxes and `textLines` fragments directly instead of asking Compose to choose the layout again. Jobs without `layoutTree` keep the legacy native-layout scaffold used by the cell fixtures.

The measured renderer environment is the `dui-compose-api37` AVD, emulator device `emu64a16k`, model `sdk_gphone16k_arm64`, Android 17/API 37 `arm64-v8a`; physical panel 1080x2400 at density 420; capture viewports 390x844 and 1440x920 with density override 160 (scale factor 1.0); font scale 1.0, plus 1.3 for `sp` cells. Capture artifacts and `proof-report.json` are generated under `adapters/render-android/build/captures/` and are not committed.

## Pieces

| Path | Purpose |
|---|---|
| `tools/cells.py` | Derives the complete cell list from `schemas/source-model.v1.schema.json` and the answers of the model validator (`adapters/render-web/model-validator/acceptance.py`). The list grows with the model; the committed column has 1,648 cells. |
| `tools/generate_fixtures.py` | Writes `fixtures/cells.json`, one schema-v1 model with an independently addressable component per cell, and `fixtures/expectations.json`. |
| `tools/generate_column.py` | Writes the honest bootstrap column and verifies that it stays in sync with the derived cell list. |
| `tools/model-validator/` | A small Rust command that validates a fixture through `dui_core::source_model::SourceModel::from_json`. It has its own workspace table and lock file. |
| `app/` | A Gradle Android project. `MainActivity` loads the model path and component id from intent extras. The legacy Compose renderer resolves declarations, tokens, conditions, lengths, flex/grid-like placement, paint order, text, transforms and deterministic motion inputs. With a `layoutTree` extra, `SharedLayout.kt` instead paints the supplied shared boxes and text fragments at their given coordinates. |
| `tools/android_measurer.py` | JSON-lines measurer bridge for `dui layout-boxes --measurer`. It forwards host port 38172 through adb to a loopback server in the already-installed debug app, so measurement uses the same `android.text` shaping, font fallback and metrics implementation as painting. This is explicit emulator verification tooling, never a default renderer path. |
| `tools/capture-expanded.py` | Installs the debug APK in the booted emulator, pushes expanded models and optional shared-layout trees, applies the deterministic 390x844 / density-160 display override, captures PNG/frame/diagnostic output, and restores the display. |
| `tools/test_glyph_coverage.py` | Emulator proof that a deliberately missing first font family still measures and paints Hangul, CJK and emoji through Android font fallback with zero missing glyphs and visible ink. |
| `tools/check.py` | Validates the column and fixtures, then refuses the heavy proof when the boot volume has less than 20 GiB free. With enough disk and a booted emulator it builds the APK, installs it and runs the capture loop. Semantic probe implementation is explicit in the harness; PNG existence is never proof. |
| `rules/render/android.json` | The platform column. Platform differences are data here, not branches in `dui-core`. |

## Schema v1 painting catch-up

The Compose renderer consumes the additive schema-v1 painting fields directly:

- intrinsic `svg` elements keep their intrinsic viewport size when no explicit size is declared, scale `viewBox` content into that viewport, and paint bounded `path`, `circle`, `ellipse`, `line`, `polygon`, `polyline` and `rect` geometry; unsupported SVG paint or geometry stays unrendered with the unresolved-property marker;
- placeholder nodes prefer the additive `subject` as their short label, falling back to `placeholder`; placeholder fill, border, hatch, glyph and ink colors follow the explicit caller scheme, then the expanded document scheme, then light;
- `fillLayers` paints in bottom-to-top layer order in `drawBehind`. Solid fills, non-repeating linear gradients, bounded circular or centered farthest-corner elliptical radial gradients, and conic gradients map to Compose shaders. Exact tile size, alignment position, `repeat`/`noRepeat`, and border/padding/content origin and clip boxes are applied where Compose can express them.

Compose has no exact general repeating or space/round tile mode for arbitrary shader paints, no intrinsic gradient ratio for cover/contain sizing, and no offline image bytes for project or URL image references in the expanded-model renderer. Those inputs are not approximated: the layer stays unrendered and the owning element keeps the dashed unresolved-property outline and count badge.

## Secondary alignment

`adapters/render-android` implements `justifyItems`, `justifySelf`, `alignSelf` and `alignContent` across both rendering modes without faking unsupported keywords:

- **Shared-layout mode (`SharedLayout.kt`)** paints precomputed `dui-layout` geometry directly for `justifyItems` (`start`, `center`, `end`, `stretch`), `justifySelf` (`auto`, `start`, `center`, `end`, `stretch`), `alignSelf` (`auto`, `start`, `center`, `end`, `stretch`) and `alignContent` (`start`, `center`, `end`, `stretch`, `spaceBetween`, `spaceAround`, `spaceEvenly`).
- **Native Compose mode (`Native.kt`, `SecondaryAlignment.kt`)** maps `justifyItems` and `justifySelf` to `GridContent` cell `Box` alignment (and `block` `Column` horizontal alignment), `alignSelf` to `RowScope`/`ColumnScope` `Modifier.align` and `DuiFlexLayout`/`GridContent` per-child placement, and `alignContent` to `DuiFlexLayout` cross-axis line distribution (`start`, `center`, `end`, `stretch`, `spaceBetween`, `spaceAround`, `spaceEvenly`).
- **Explicit unsupported / fallback markers**: `baseline` on all four properties (`style.justifyItems=baseline`, `style.justifySelf=baseline`, `style.alignSelf=baseline`, `style.alignContent=baseline`), unknown keywords, non-keyword values, native `alignContent` on non-flex containers (such as `grid`) and native `justifyItems` on `overlay` containers emit `unrenderable` issues (`platform-lacks` in `rules/render/android.json` for `baseline`). `unresolved` declarations stay `unresolved`.
- **Proof status**: fixture scenarios in `fixtures/cells.json` and pixel assertions in `tools/check.py` isolate every implemented secondary-alignment value, while those cells remain `no-official-renderer-proof` in `rules/render/android.json` until proven on an Android emulator capture.


## Shared-layout measurement and painting

Android uses approach (a) from the layout rollout: the measurer runs on the emulator and answers over adb. `dui layout-boxes --measurer adapters/render-android/tools/android_measurer.py` starts the Python bridge as the measurer process. The bridge uses `adb forward tcp:38172 tcp:38172` and starts the installed debug activity only to ensure that its application process is running. `DuiRenderApplication` owns a loopback JSON-lines server. Each request is measured with `android.text.StaticLayout` and the platform `Paint`/`Typeface` fallback stack; responses are the protocol's `width`, `height` and `ascent` fields. Because the renderer uses the same `AndroidTextMeasure` implementation to paint fragments, measuring and painting share font resolution, fallback, shaping, line metrics, weight synthesis, italics and letter spacing.

The shared painter does not re-measure line fragments for placement. For every `textLines` fragment it draws exactly `text` at fragment `x` and `baseline` inside the owning box. Compose is used only as a canvas and view tree; it does not re-wrap, re-align or perform text layout for those fragments. CSS-styled controls are CSS-painted boxes. Native Android widgets are reserved for controls whose computed appearance is unstyled `appearance: auto` (or the matching native keyword), and are never used just because the tag is `input`, `button`, `select` or `textarea`.

The 2026-12-04 emulator evidence on Obora login at 390x844 compared 25 visible elements against Chrome. All 25 were within 2px on x, y, width and height; the maximum absolute box delta was 1.3125px, caused by inherited fractional positioning while the local geometry delta was below 0.0001px. The glyph-coverage probe measured `한국어 中文 😀` at width 155.859375px, height 28px and ascent 22px with zero missing glyphs through a deliberately missing first family, and the capture assertion found non-background glyph pixels. These are explicit emulator-verification results, not a claim that every schema cell is supported.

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
