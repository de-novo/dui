# Logical text decoration insets

Chrome for Testing 161.0.8219.4, macOS arm64. The two sizes were 390×844 and
1440×920. Captures use the installed browser for explicit verification only.

## Results

The 37 drawable forms for each logical edge passed the web check. The two
unresolved cells still show labelled placeholders. At each size the ordinary
GPUI comparison scored zero differing pixels on all 74 inputs. All 94
distinct control models passed against Chrome too. The verdict files at both
sizes agree. The comparison keeps the default channel limit of 24, the
one-pixel neighbourhood and the maximum of eight differing pixels.

[Measurements](measurements.tsv) report the ordinary score alongside exact
RGBA differences. The raw pictures differ at 482–488 pixels per window,
including 6–12 in the union of the red line pixels. The remaining 476 are
outside the line. The two renderers do not produce identical PNGs.

Removing the value or using its contrast changed only the red line in each
renderer and scored 26–160 against the correct value. Zero and omission were
pixel-identical. The GPUI boxes and text runs did not move. Negative values
extended the expected side and RTL switched the physical edge. Each clamp
operand won in a separate model with the same 24px result. Changing the
winner to 16px changed the line. Automatic insets require the coupled pair,
so the two auto cells exercise a single CSS keyword. A solitary auto
remains unsupported.

## Original frames

Each clip advances from zero through the tested value to omission. The
standalone [Chrome measurements](chrome/measurements.json) use nine CSS
declarations and no renderer serialization. In both windows the 28px start
and end examples changed 112 and 116 pixels respectively. Removing the
declarations restored the full original image. The GPUI frames use the
generated start-edge 30% cell with 60% as its contrast. The small upper-left
scene occupies the original 160×100 fixture stage inside the full viewport.

| Capture     | Before                           | After                          | Omitted                            | Reference                      | Clip                     |
| ----------- | -------------------------------- | ------------------------------ | ---------------------------------- | ------------------------------ | ------------------------ |
| Chrome 390  | [before](chrome/390-before.png)  | [after](chrome/390-after.png)  | [removed](chrome/390-omitted.png)  | direct CSS                     | [video](chrome/390.mp4)  |
| Chrome 1440 | [before](chrome/1440-before.png) | [after](chrome/1440-after.png) | [removed](chrome/1440-omitted.png) | direct CSS                     | [video](chrome/1440.mp4) |
| GPUI 390    | [zero](gpui/390-before.png)      | [30%](gpui/390-after.png)      | [removed](gpui/390-omitted.png)    | [Chrome](gpui/390-chrome.png)  | [video](gpui/390.mp4)    |
| GPUI 1440   | [zero](gpui/1440-before.png)     | [30%](gpui/1440-after.png)     | [removed](gpui/1440-omitted.png)   | [Chrome](gpui/1440-chrome.png) | [video](gpui/1440.mp4)   |

## Replay

Run in a clean checkout with the web adapter dependencies installed, Node 26,
a graphical macOS session, and DUI_CHROME set to the browser executable.
The shell script uses a fresh output directory and copies the ledger there.

```sh
export CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
e=.github/pr-evidence/web-decoration-insets
g=adapters/render-gpui
npm --prefix adapters/render-web run generate
cargo test --locked -p dui-css decoration_inset
cargo test --locked -p dui-expand --test cascade text_decoration::
export CARGO_TARGET_DIR="$PWD/target"
cargo test --locked --manifest-path "$g/Cargo.toml" --lib decoration::tests
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml"
out=$(mktemp -d)/replay
bash "$e/replay.sh" "$out" "$PWD/target/debug/draw-models"
cmp "$out/measurements.tsv" "$e/measurements.tsv"
cmp "$out/ledger-390.json" "$g/fixtures/picture-verdicts.json"
bash "$e/clips.sh" "$out/chrome"
bash "$e/clips.sh" "$out/gpui"
```

The compiled stylesheet test checks the source of both split winners, the
cascade, the singleton, auto, a spaced clamp expression and omission. The
renderer examples also exercise model inputs such as tokens and inheritance.
A picture match supplies no dedicated CSS input count.
