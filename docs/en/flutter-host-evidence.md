English | [简体中文](../zh-CN/flutter-host-evidence.md) | [한국어](../ko/flutter-host-evidence.md)

# Flutter reference hosts and stored comparisons

At [dui 0fe27945f](https://github.com/de-novo/dui/tree/0fe27945f940c353290b38ff82fcdfd32a3bd306) the repository contains 17 test files in the [host package](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/pubspec.yaml) and 9 Flutter evidence directories. These are selected test scenes. They supply useful controls for [#2038](https://github.com/de-novo/dui/issues/2038). They cannot establish execution or reload of an arbitrary app through the CLI. No Flutter test, renderer, app or build ran during this independent file review.

## What the main probe records

- [Runner](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-controls.mjs#L34) limits ordinary control runs to `material3` when `SFNS.ttf` is missing. Style runs take a separate branch. Record filters and the resolved packages. The [host](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L100) explicitly loads fonts and conditionally loads Cupertino families. A fixture skipped for lack of a font is missing evidence.
- [Setup](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L113) fixes view density at 1, sets traditional focus highlights, enables actual shadows and freezes the cursor for style cases. [Cropped pictures](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L85) at 1× and 2× change output sampling. They cannot substitute for changing the device pixel ratio. Preserve which boundary, part, margin and transform define the crop.
- [State sets](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L126) enter the scene builder. A case can perform an action or hold a gesture. Check each event separately. The [theme loop](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L133) visits light then dark with new keys. It assigns [frame and labels](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L152) on each pass and stores [one geometry and parts record](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L187) after the loop. The final values come from dark. Per-theme measurements and pictures survive, but equality of the two geometries cannot be inferred. Capture both independently, then change brightness on the same mounted subtree.

## Test files and scope

| File | Probe | `DUI_` suffixes in file |
| --- | --- | --- |
| [caret_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/caret_controls_test.dart) | Focused insertion rectangle and authored settings | `CARET_OUT`, `DRAW_FONTS` |
| [caret_layers_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/caret_layers_test.dart) | Editable layer by view density | `CARET_LAYERS_OUT`, `DRAW_FONTS` |
| [drawing_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/drawing_test.dart) | Rounded superellipse path samples | `FLUTTER_OUT` |
| [focus_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/focus_controls_test.dart) | Lens offset, cursor corners and controls | `DRAW_FONTS`, `FOCUS_OUT` |
| [host_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart) | Control and style facts, pictures and states | `CUPERTINO_ICONS`, `FLUTTER_FONTS`, `FLUTTER_KINDS`, `FLUTTER_LOOKS`, `FLUTTER_OUT`, `FLUTTER_STYLES` |
| [layer_blend_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/layer_blend_test.dart) | Clipped saved layer, blend and input paint | `FLUTTER_BLEND_OUT` |
| [line_metrics_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/line_metrics_test.dart) | Paragraph line heights and leading | `FLUTTER_FONTS` |
| [material_caret_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/material_caret_test.dart) | Material field width and disabled control | `CARET_METRICS_OUT`, `DRAW_FONTS`, `FLUTTER_FONTS`, `MATERIAL_CARET_OUT` |
| [metric_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/metric_controls_test.dart) | Scrollbar, lens and caret in known fonts | `DRAW_FONTS`, `METRIC_OUT` |
| [metric_lengths_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/metric_lengths_test.dart) | Width and height steps with font contexts | `DRAW_FONTS`, `METRIC_OUT` |
| [motion_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/motion_test.dart) | Arcs, simulations and sampled widget transitions | `MOTION_OUT` |
| [physics_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/physics_test.dart) | Scroll physics after release | `PHYSICS_OUT` |
| [routes_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/routes_test.dart) | Android Material route push and pop samples | `ROUTES_OUT` |
| [sparkle_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/sparkle_test.dart) | Ink sparkle pixel samples | `SPARKLE_OUT` |
| [stretch_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/stretch_test.dart) | Impeller stretch shader samples | — |
| [strut_resets_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/strut_resets_test.dart) | Paragraph updates, restoration and fresh controls | `DRAW_FONTS`, `RESET_FIRST`, `STRUT_RESETS` |
| [theme_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/theme_test.dart) | Ambient theme roles and chip label metrics | `FLUTTER_FONTS`, `FLUTTER_SEED`, `FLUTTER_THEME` |

## Independent archive check

The 1,267 files include 770 PNGs, 451 JSON files, 2 JSONL files and 10 MP4s. Parsed JSON and nonempty JSONL records, checked PNG chunks and decompression, decoded images with libpng 1.6.59 and read video stream metadata. No replay of video content. The table links each folder's original method and revision. For the digest, sort relative paths by path component, concatenate each POSIX path, a tab, the lowercase SHA-256 of the file and a newline in UTF-8, then take the first 16 hexadecimal digits of the combined SHA-256.

Each pair compares an archived reference with a candidate of the same dimensions at original coordinates. **Exact** requires all decoded RGBA8 values to agree. **RGB ≤ 2** includes exact pairs and allows an absolute difference of at most 2 in every RGB channel. Check alpha separately. No rescaling, alignment search, crop adjustment or neighborhood tolerance. These criteria have no implied acceptance threshold for the product.

| Archive | Files | PNG | Pairs | Exact | RGB ≤ 2 | Peak RGB gap | Alpha differs | SHA-256 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [flutter-caret](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret/README.md) | 21 | 12 | 4 | 4 | 4 | 0 | 0 | `2eede678fdde9e7b` |
| [flutter-caret-proof](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret-proof/README.md) | 56 | 24 | 12 | 12 | 12 | 0 | 0 | `ebcf70fb677767b0` |
| [flutter-chip-avatar](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-chip-avatar/README.md) | 38 | 30 | 10 | 0 | 0 | 116 | 6 | `9e772e67f3a43367` |
| [flutter-focus-controls](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-focus-controls/README.md) | 231 | 160 | 92 | 60 | 60 | 176 | 0 | `52e84e7c69ed42a7` |
| [flutter-layer-blend](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-layer-blend/README.md) | 63 | 44 | 20 | 0 | 20 | 2 | 0 | `74dae746bec3d244` |
| [flutter-metric-lengths](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-metric-lengths/README.md) | 283 | 164 | 48 | 40 | 40 | 176 | 0 | `3a8859016365f83a` |
| [flutter-strut](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut/README.md) | 69 | 48 | 16 | 0 | 0 | 210 | 0 | `b7c5409adc23888e` |
| [flutter-strut-resets](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut-resets/README.md) | 496 | 280 | 112 | 0 | 0 | 210 | 0 | `2fe13028f7a657dc` |
| [flutter-theme](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-theme/README.md) | 10 | 8 | 2 | 0 | 0 | 176 | 0 | `fb9b08d17390abb9` |
| Total | 1267 | 770 | 316 | 116 | 136 | 210 | 6 | — |

These comparisons use 580 distinct PNG paths. The other 190 include old candidates, unpaired inputs, order controls and composite examples. The 316 path pairs reduce to 202 distinct ordered pairs by image size and decoded pixels, 86 of them identical across sides. They are correlated observations across versions, with different fonts, views and scoring rules. Dividing the total exact count by pairs would misstate coverage.

## Pair selection and diagnostics

| Folder suffix | Reference and candidate | What to retain |
| --- | --- | --- |
| `caret`, `caret-proof` | `sdk` → `after`, `row-sdk` → `row-after`. Match the same path below `sdk` and `dui` in the proof. | Empty fields can match. The [text case](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret/README.md) reports remaining differences with glyphs. |
| `chip-avatar`, `theme` | `-flutter` or `-official` → `-gpui` with the same stem. | Alpha also differs in 6 chip samples. Separate icon slot, glyph and compositing. Only 2 theme pairs here. The original 134-picture report uses a broader set. |
| `focus-controls` | Use [case names](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus/controls.mts#L12) and [pairing](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus/measure.mts#L49). Compare supplied, changed and absent to direct, changed and omitted. Also compare absent to control except for thickness. | All 92 RGB counts, counts over 2 and peaks agree with [stored values](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-focus-controls/direct.json). Lens X and caret height agree throughout. Caret width and scrollbar thickness differ after removal. Rounded caret variants still differ. |
| `layer-blend`, `strut` | Same name below `native` and `dui`. | Reproduced both file hashes and window RGB counts for 20 layer and 16 strut pairs from `history.tsv` and `windows.tsv`. All layer pairs have a small error greater than 0. Keep paragraph line metrics separate from glyph pixels. |
| `metric-lengths` | Same name from `native` or `controls` to `dui` plus [three deletion controls](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus.test.mts#L44) at each size and scale. | The 8 differences use `caretNoWidth` and `leftNoWidth`. Do not infer deletion behavior from an explicit setting. |
| `strut-resets` | [Comparisons](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/strut-resets/measure.mts#L138) use `before` and `given` by name, `cold` → `given`, `absent` → `omitted`. | All 490 [file hashes](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut-resets/results.json) agree. Stable file identity permits comparison even when layout and paint differ. Retain fresh and updated runs separately. |

Use these as regression examples with their own revisions. A [new host comparison](flutter-host-scenarios.md) must freeze its own inputs. Keep reference geometry, pictures and scores out of conversion and layout.
