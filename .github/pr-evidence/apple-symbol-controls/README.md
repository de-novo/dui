# Apple symbol and control replays

[SDK inputs](facts.jsonl) · [Per-draw comparisons](scores.tsv) · [Family results](results.tsv) · [AppKit variable modes](automatic.tsv) · [Frame index](frames.tsv)

This check pairs SwiftUI ImageRenderer in a Mac Catalyst process with the existing macOS GPUI renderer. Both draw full windows at 390×844 and 1440×920, each at 1× and 2×. No simulator or application window is involved. The 12 series use two examples and three states each. That gives 288 native frames, 288 model frames and 192 additional redraws after removing one declaration. The shared registry, proof ledger, renderer and model are unchanged.

## What changed on screen

Each override below needs both examples on all four surfaces. The [checker](check.mts) uses the existing [symbol comparator](../apple-symbol-modes/check.mts). The omitted and removed models must agree, and drawing each must give identical RGBA. A passing pair has no 24-level neighborhood marks and no four-point square of errors over two RGB levels. The visible effect must exceed eight joint marks and cover at least 85% of the larger effect. The independent baseline also has to pass. A passing comparison under this rule can still have different RGBA hashes.

| Series | Native change | Passing comparisons | Scope |
| --- | --- | ---: | --- |
| thermometer | Color to draw | 8/8 | High and medium thermometers at 0.4 |
| dial | Draw to color | 8/8 | Same symbols and value with the parent reversed |
| variant | Circle to rectangle | 8/8 | Plus and minus |
| flat | Gradient to flat | 8/8 | Square and circle |
| flat | Gradient to nil | 8/8 | The converted declaration is auto |
| value | No value to 0.4 | 8/8 | Wi-Fi and speaker |

The table reports the first run. The second SDK run reproduced the per-case verdicts but changed seven native images. The [repeat table](repeat.tsv) records each difference and the [second-run hashes](repeat-hashes.tsv) cover all 288 frames. The unstable images include two dial baselines at 390×844 and 1×. That excludes the dial color override, even though its first comparison passed. The four remaining keyword candidates cover draw, rectangle, flat and the gradient reset. The numeric variable value is a control. These are isolated findings, with no new support registered.

## Failures and limits

- The nil variable mode agrees with color in SwiftUI on both thermometers. It leaves the color parent unchanged and clears the draw parent. GPUI selects the other picture. AppKit's explicit automatic and omitted configurations agree across all ten alpha comparisons. Both choose draw for the thermometers and color for the Wi-Fi and speaker symbols. Changing GPUI to force color would break the AppKit reference. The pencil has no visible effect, and the Wi-Fi and speaker draw baselines differ from Catalyst.
- The empty variant leaves the parent circle in SwiftUI. The renderer removes the circle. The empty variant fails all eight comparisons.
- Medium scale passes 4/8 on the star and heart and 6/8 on square and circle. Some 1× baselines or overrides have neighborhood errors. No recorded input sets scale to auto.
- Explicit template rendering has no effect on the two badge images. Original rendering changes the native colors, while the model with tint set to none looks the same as omission. The existing [AppKit template control](../apple-symbol-modes/README.md) also distinguishes resetting tint from changing image metadata.
- An explicit nil variable value emits no declaration from the content reader. The check retains the absent declaration and gives it no credit.
- Both a plain symbol and a bordered button sit beneath a mini control size. A plain image has no size effect. For Button and Done the standard Catalyst look expands the button and changes its size, but the renderer still reports controlSize as unrenderable. The check preserves these failures for regular and extraLarge. There is no auto input in this API.
- The existing [AppKit source bindings](../apple-source-controls/README.md) compare real primary-ink references in the second and third palette slots. They do not prove SwiftUI foreground inheritance. The [macOS mode controls](../apple-symbol-modes/README.md) cover automatic, monochrome and hierarchical rendering separately.

## Replay

Build native-map WebAssembly, draw-models and the dui-core expand_controls example. Run `bash .github/pr-evidence/apple-symbol-controls/replay.sh PATH_TO_DRAW_MODELS PATH_TO_EXPAND_CONTROLS` from the repository root. A fresh run requires the complete native and GPUI score file to match byte for byte. It can fail on the observed SDK drift. Add `--recorded` to draw against the archived originals and check the retained differences, including all native and GPUI hashes. The AppKit mode and palette suites have separate replay scripts in their linked directories.

Each [390×844 1×](390x844-1x.mp4), [390×844 2×](390x844-2x.mp4), [1440×920 1×](1440x920-1x.mp4) and [1440×920 2×](1440x920-2x.mp4) clip shows the native original, GPUI before adding the declaration and GPUI after adding it. The clips include failures. They compare inputs on the same product revision. Each decoded frame must match the corresponding full PNG and hash in the score table.
