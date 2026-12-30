# Font synthesis on regular and complete families

The question is whether a request for a missing face can change the ink while leaving the advance intact. The two permissions in [CSS Fonts](https://drafts.csswg.org/css-fonts-4/#font-synthesis-style) and the four combinations of [Compose FontSynthesis](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/font/FontSynthesis) make independent controls for weight and style.

## Result

Only **`style.fontSynthesisStyle=auto` on Web for italic** has a clean removal proof. A child re-enables just style under a parent that disables synthesis. Both one-face families regain the browser's slant. With a real italic face the removal changes no pixels. The declared style and layout permissions agree with the browser on these rows. The Arial advance is 193.890625px in both engines. Coming Soon measures 83.25px in Chrome and 83.2421875px in GPUI.

Treat this as a candidate for the recorded fonts and browser. The [cross-machine font restriction](../../../adapters/render-web/model-validator/unproven-cells.json) still applies. These measurements change no production code, host registrations or support counts.

[Direct comparisons](contrast.tsv) give the same results at 390×844 and 1440×920. Each pair below counts pixels in the relevant 64px band whose RGB differs from Chrome by more than 24 in any channel, first with the field removed and then with it declared.

| Requested face | Only Arial Regular | Only Coming Soon | Complete Arial |
| --- | ---: | ---: | ---: |
| Italic | 2,072 → 0 | 657 → 0 | 0 → 0 |
| Bold | 637 → 1,266 | 325 → 574 | 0 → 0 |

Hold **`style.fontSynthesisWeight=auto`**. The permission works, but the synthetic strokes are too heavy on these two Web cases. A neighborhood comparison alone misses the Arial difference. The sum of absolute RGB errors also increases on both fonts. The [existing size-dependent discrepancy](../../../docs/en/render-gpui.md) and the retained SDK controls make a global change to stroke width risky.

Hold **`style.fontSynthesisStyle=oblique-only`**. Chrome 161.0.8219.4 rejects that value. It accepts the separate request `font-style:oblique`, which dui reports as unresolved. On Solo the style permission changes 2,355 Chrome pixels and zero GPUI pixels for that request. The oblique rows remain negative controls.

Neither Compose auto field qualifies independently. Removing either changes zero pixels because permission defaults to enabled. Removing explicit suppression changes ink. At 2× all eight SDK comparisons are equal under the platform comparator. At 1× six are equal, All in dark is near with 16 marks and All in light differs with 72. The frames are identical across the two replay widths for every case and scale.

## Verification

The [recorded head](head) passed the locked CLI build, the five Compose tests, strict adapter and script TypeScript checks, the render-web package tests and the CLI package component test. The recorded run includes 30 Web pages with 360 control rows and 16 SDK pictures with 32 field removals. No Linux replay was run.

To check the committed pictures independently, run `node .github/pr-evidence/text-synthesis/contrast.mjs` and compare stdout with [contrast.tsv](contrast.tsv). The script checks both italic improvements and byte equality with and without the permission when a real face is available. It reports the bold discrepancy without requiring it to persist.

## Reproduce

Use the locked npm dependencies, Rust with the wasm32 target, Node 26, macOS with the [recorded faces](fonts.json) and the retained Android host directory containing its fonts and pictures. From the repository root run

```sh
DUI_CHROME=/absolute/path/to/chrome-headless-shell \
COMPOSE_CAPTURE=/absolute/path/to/android-host/compose/drawn \
bash .github/pr-evidence/text-synthesis/replay.sh
```

The script prints a new results directory. It builds the CLI, native input converter, control expander and drawing tool in a temporary target. [Recorded assertions](check.mjs) also run with `node .github/pr-evidence/text-synthesis/check.mjs`. The replay uses the page fonts locally. No font binaries are shipped here.

## Web

[Cases](cases.json) contains the compiled CSS for each document and the ordered controls. Solo has only Arial Regular. Complete uses the same regular file plus actual bold, italic and bold italic files. Single uses the single Coming Soon face from the Compose host. The CLI maps the same local HTML that Chrome opens and expands every route at 390×844 and 1440×920. The two extra renders remove one declared auto value at a time with [the repository's cell removal](../../../adapters/render-gpui/scripts/platform-proofs.mjs) and keep all other values, including the parent's disabled permissions.

Read the twelve rows from the top down. The first three are omission, disabled synthesis and explicit auto. The next nine have synthesis disabled on the parent. They test omission, weight auto, style auto, initial, unset, oblique-only, inherit, weight initial and style initial. This separates the default from an explicit reset of inherited suppression. Each row has its own 64px band beginning at y=16. The enabled rows should match the disabled row on families with the requested face.

[Row measurements](rows.tsv) keep the browser style, declared model fields, layout permissions, y coordinates, advances, differing pixels and removal effects. Missing model entries are marked with a dash. Layout omits the synthesis field when both permissions are enabled. Effects compare against the first control with the same parent. [Whole pages](screens.tsv) count differing RGB pixels at identical coordinates and the repository's neighborhood marks at 24. Raw diffs include antialiasing. The visible root font size and color scheme fallbacks were 16px and light. The test sets text sizes explicitly.

The [phone clip](390x844/compare.mp4) and [desktop clip](1440x920/compare.mp4) show bold and italic in turn for Solo, Single and Complete. Each triplet shows the Chrome original, GPUI with the relevant auto field removed, and GPUI with the declared value. The PNGs are direct outputs. The comparison is a controlled removal with the same renderer throughout.

## Compose

The [existing SDK host](../../../scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt) asks for 20sp black italic Hamburg in a family with only Coming Soon Regular. Its [retained records](../../../rules/controls/measured/compose-styles.v1.json) identify Android 17 SDK 37.2, build CLR4.261002.059 and Compose 1.14.0-alpha01. The four official inputs are None, Weight, Style and All. No SDK recapture was needed.

[Native measurements](native.tsv) compare the retained 1× and 2× light and dark originals with GPUI after conversion and expansion. The SDK records only a tight frame on a 411×891 screen. The 390×844 and 1440×920 GPUI replays compare the same top-left frame at the recorded density. Pixels outside that SDK area have no official reference. Removal compares full GPUI images. Each official case has one entry per removed field. The verdict is the unmodified platform comparator's result. No verdict or support ledger was rewritten.
