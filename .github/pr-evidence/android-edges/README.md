# Android borders and scroll effects

Android 17 layoutlib 17.1.1 inflated the XML in a light, en-US device theme. All comparisons cover complete windows of 390×844 and 1440×920 at 1× and 2×. One differing RGB pixel fails exact equality. The control sits 8 dp from the top left. The rest of each window stays visible to catch paint outside the control.

| Case | Phone | Desktop |
| --- | --- | --- |
| Square stroke | [SDK](390x844-sdk-dash.png) · [GPUI](390x844-dui-dash.png) | [SDK](1440x920-sdk-dash.png) · [GPUI](1440x920-dui-dash.png) |
| Left thumb at 60 dp | [SDK](390x844-sdk-left_60.png) · [GPUI](390x844-dui-left_60.png) | [SDK](1440x920-sdk-left_60.png) · [GPUI](1440x920-dui-left_60.png) |
| Bottom thumb at 60 dp | [SDK](390x844-sdk-horizontal_left_60.png) · [GPUI](390x844-dui-horizontal_left_60.png) | [SDK](1440x920-sdk-horizontal_left_60.png) · [GPUI](1440x920-dui-horizontal_left_60.png) |
| Both vertical fades | [SDK](390x844-sdk-fade_60.png) · [GPUI](390x844-dui-fade_60.png) | [SDK](1440x920-sdk-fade_60.png) · [GPUI](1440x920-dui-fade_60.png) |

The [phone clip](390x844.mp4) and [desktop clip](1440x920.mp4) show the actual GPUI windows for half a second per state. First the dash gap and length change, followed by the fade length and bar thickness. Then the left, right and bottom thumbs and the two fade axes move through 0, 60 and 120 dp of scroll. These are discrete captures. The comparisons use the original PNGs.

## What changed

The [direct results](direct.json) compare the original, alternate and omitted XML attribute in order. The baseline is [the 27 independent Android resources and SDK windows at 60eb01c56](https://github.com/de-novo/dui/tree/60eb01c563ce79ac54dc6a56b0b8051fc49624c3/.github/pr-evidence/android-lengths). All 108 original GPUI comparisons ran again, plus font-context and declaration-deletion controls. The number of exact XML comparisons went from 28 to 72. No direct, context or deletion count increased.

| XML case | Different pixels before | Different pixels after | Remaining limitation |
| --- | ---: | ---: | --- |
| Square dash gap and length | 70 | 0 | Removing one model declaration leaves the other one with an automatic partner. XML omission instead supplies zero gap or a solid stroke. |
| Rounded dash gap and length | 8,142 | 8,096 | Curved outlines still differ. |
| Left scrollbar thickness | 8,320 | 0 | An enabled bar retains the runtime position and fade diagnostic. |
| Fading edge length | 24,000 | 0 | The XML explicitly disables scrollbars. No thumb is present. |
| Horizontal and vertical initial offsets | 0 | 0 | The prior proofs are checked unchanged. |
| Text fitting step | 14,544 | 14,544 | The SDK label does not distinguish the original 7 sp from omission. No text change was made. |

Counts sum the direct differences across both sizes and densities. Square strokes use 7/3 dp with separate alternates of 12/3 and 7/8. The rounded control uses 5/4, 12/4 and 5/8. Bar thickness is 10, 6 or the measured 4 dp. Fade length is 24, 18 or the default 12 dp. [Unit trials](scores.json) and [eligible cells](findings.json) use the pinned replay unchanged. The 22 offset cells remain verified. On this baseline the missing local face on a fading view also reports unresolved font extent padding, so the original negative test stops before it can verify the fade units. The [integrated replay](../android-lengths/README.md#integrated-replay) tests that symptom separately and verifies ten more fade units. The commands below reproduce the earlier 22-cell result.

## Positions and independent controls

The [position results](positions.json) cover 31 scroll cases at four size and density combinations. All 124 match exactly, including short content, explicit opt-out, light and dark backgrounds, both scrollbar axes, left and right placement, and 60 dp gradients clipped to half an 80 dp viewport. The [host patch](scroll-after-layout.patch) is applied only to a temporary copy. XML offsets on ScrollView can be ignored before its child attaches. Both the attached view and the versioned model receive the same requested offset independently. The host checks the resulting position and records [physical pixel geometry](geometry.txt). No measured coordinates or colors are passed to the converter.

A separate flat control and four surface probes use a 96×64 dp solid view inset 48 dp on every side. The flat rectangle matches exactly. At both sizes and densities the SDK files for 6 and 12 dp elevation are byte-identical to the flat reference. See the [SDK hashes](surfaces.sha256) and the `fromFlat` counts. GPUI draws window-relative shadows, so removing them to match this host would erase the effect being tested. An independent hardware-rendered Android capture must distinguish flat, 6 dp and 12 dp before an elevation replay can establish support. Use the same padded rectangle and hold its location fixed for each window.

The SDK rounded fills at 8 and 16 dp do differ from the flat reference. GPUI differs from the SDK on 60 and 123 pixels respectively at 1×, and 123 and 231 at 2×. Comparing the fill arc in isolation separates coverage from the dash pattern. These samples do not exercise a separate clipping radius, a caret or concentric corners.

## Reproduce

Use a clean macOS checkout, Node 26 with the repository dependencies installed, JDK 21 in `JAVA_HOME`, Rust and its wasm32-unknown-unknown target. Run from the repository root. The commands write into a fresh directory under target. A local copy of the pinned proof commit is required for offline replay. The SDK setup can reuse its pre-fetched jars.

```sh
set -eu
root=$PWD
g=adapters/render-gpui
s=$g/scripts
e=.github/pr-evidence/android-edges
pin=60eb01c563ce79ac54dc6a56b0b8051fc49624c3
git cat-file -e "$pin^{commit}" || git fetch origin feat/android-control-equivalence
mkdir -p target
work=$(mktemp -d "$root/target/edge-replay.XXXXXXXX")
echo "$work"
r=$(mktemp -d "$s/edge-probe.XXXXXXXX")
trap 'rm -rf "$r"' EXIT
git archive "$pin" "$s/android-lengths" .github/pr-evidence/android-lengths | tar -xf - -C "$work"
cp "$work/$s/android-lengths/"*.mts "$r/"
archive="$work/.github/pr-evidence/android-lengths"
export DUI_ANDROID_HOST="$work/layoutlib"
sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
export DUI_DRAW_FONT_UNITS=1 DUI_DRAW_BOXES=1 DUI_DRAW_FONTS="$DUI_ANDROID_HOST/fonts"
cp "$g/fonts"/*.ttf "$DUI_DRAW_FONTS/"
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR="$work/map"
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls --target-dir "$root/target"
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
node scripts/platforms/android-look.mjs
node --test "$r/controls.test.mts"
node "$r/direct.mts" "$archive/source" "$work/draw"
node "$r/replay.mts" "$archive/source" "$work/draw"
node "$s/android-edges/check.mts" "$r" "$archive" "$work/draw"
for f in direct scores findings; do cmp "$e/$f.json" "$work/draw/$f.json"; done
probe="$work/positions"
node "$s/android-edges/positions.mts" resources "$probe"
java=scripts/platforms/android-host/src/dui/host
mkdir "$work/host"
cp "$java"/*.java "$work/host/"
for file in Studio LengthWindows;do git show "$pin:$java/$file.java" > "$work/host/$file.java";done
patch -p1 -d "$work/host" < "$e/scroll-after-layout.patch"
cpj=$(find "$DUI_ANDROID_HOST/jars" -name '*.jar' ! -name '*-resources-*' ! -name '*-runtime-*' | sort | paste -sd: -)
"$JAVA_HOME/bin/javac" -nowarn -XDsuppressNotes -d "$work/classes" -cp "$cpj" "$work/host/"*.java
"$JAVA_HOME/bin/java" -Djava.awt.headless=true -Xmx2g -cp "$work/classes:$cpj" dui.host.LengthWindows "$DUI_ANDROID_HOST/platform" "$probe/res" "$probe/sdk" "$probe/positions.tsv" > "$probe/geometry.txt"
node "$s/android-edges/positions.mts" compare "$probe" "$r"
cmp "$e/positions.json" "$probe/positions.json"
cmp "$e/geometry.txt" "$probe/geometry.txt"
(cd "$probe/sdk" && shasum -a 256 -c "$root/$e/surfaces.sha256")
```
