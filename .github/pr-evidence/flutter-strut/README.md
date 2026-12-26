# Flutter strut and line metrics

The reference is Flutter 3.50.4 stable, framework `fd84ba6db8`, engine `9cd60c2018`, Dart 3.14.4. The two historical GPUI builds are `704afe4be919e7199e327e2ee896aa0d0cde65e5` (before) and `2489663d22656250a1f2da9d8052c4e3a6f790be` (after). [Build hashes](builds.txt) identify each converter, instrumented renderer and face. The last four hashes cover the second family spelling. No SDK fonts or executables are included.

| Viewport | Flutter | GPUI before | GPUI after | Lossless clip |
| --- | --- | --- | --- | --- |
| 390 × 844 | [1×](390x844/native/given-1.png) · [2×](390x844/native/given-2.png) | [1×](390x844/before/given-1.png) · [2×](390x844/before/given-2.png) | [1×](390x844/dui/given-1.png) · [2×](390x844/dui/given-2.png) | [Controls](390x844/controls.mp4) |
| 1440 × 920 | [1×](1440x920/native/given-1.png) · [2×](1440x920/native/given-2.png) | [1×](1440x920/before/given-1.png) · [2×](1440x920/before/given-2.png) | [1×](1440x920/dui/given-1.png) · [2×](1440x920/dui/given-2.png) | [Controls](1440x920/controls.mp4) |

Each directory also holds full windows for the omitted, changed and removed scenes. The seven one-second frames put Flutter on the left and GPUI after on the right, in this order — removed, omitted, given, changed, given, omitted, removed. They are discrete captures at 1×.

[The test](line_box_test.dart) sets real Text.rich and StrutStyle inputs. Its twelve paragraphs include proportional and even leading, different face metrics, forced and minimum struts, mixed text sizes and clipping. Flutter checks the laid-out paragraph height against TextPainter and records the widget rectangles and line metrics. The native JSON contains a separate tree of SDK fields. [Model conversion](models.mts) passes this tree through the selected revision's native converter. Only the scorer reads the measured rectangles and baselines.

## Results and limits

[Paragraph scores](scores.tsv) cover twelve cases in four scenes at both widths and scales. [Window scores](windows.tsv) include the SHA-256 hashes of the native JSON and all 48 PNG files. [Layout measurements](layout.json) retain each GPUI paragraph rectangle and its three baselines in host row order. The scorer subtracts the glyph ink offset from each fragment baseline relative to its paragraph. It compares each baseline and all four rectangle coordinates within 0.001 logical pixels.

| Overlapping sets | Boxes before | Boxes after | Baselines before | Baselines after |
| --- | ---: | ---: | ---: | ---: |
| Given scene | 36/48 | 48/48 | 72/144 | 144/144 |
| Active struts in all scenes | 88/108 | 108/108 | 116/324 | 324/324 |
| All paragraphs | 168/192 | 188/192 | 308/576 | 516/576 |

GT2 counts pixels whose largest absolute RGB channel error exceeds two. Sum adds that error across all pixels. Across the paragraph crops, GT2 fell from 255,340 to 213,870 and Sum fell from 10,128,460 to 3,069,888. Both scores improved in 36 crops and stayed unchanged in 156. The three effect columns count pixels changed from the given scene for the same case. Flutter and GPUI after agreed on whether each control changed visibly.

Glyph rasterization still differs. Twenty controls have neither a text height nor a strut. All 60 remaining baseline differences are in these controls. The four remaining rectangle differences are in mixed sizes among them. This evidence adds no renderer verdicts.

## Replay from the repository root

To check the saved images, scores and both sides of every video frame without building dui, use Python 3 with Pillow and FFmpeg on PATH. The capture environment used Pillow 11.3.0 and fontTools 4.60.2.

```sh
e=.github/pr-evidence/flutter-strut
# If the Python modules are missing, install them into an isolated environment.
python3 -m venv "$(pwd)/target/strut-python"
. target/strut-python/bin/activate
python3 -m pip install Pillow==11.3.0 fonttools==4.60.2
python3 -B "$e/verify.py"
python3 -B "$e/clips.py"
# Optional, create new clips in a fresh directory with FFmpeg's libx264rgb encoder.
python3 -B "$e/clips.py" "$(mktemp -d)"
```

For a render replay use macOS with the repository's Rust toolchain, the wasm32-unknown-unknown target, Node 26, npm, Python with Pillow and fontTools, and Flutter 3.50.4 on PATH with its material fonts cached. Use a full clone containing the historical commits for the last two commands. The scripts use the absolute SDK executable path to locate Roboto Regular. If the command is a wrapper, set FLUTTER to the SDK's bin/flutter directly.

```sh
e=.github/pr-evidence/flutter-strut
export FLUTTER="$(command -v flutter)"
export CARGO_BUILD_JOBS=4
npm ci --ignore-scripts
npm run support:matrix -- --check
# Draw the recorded SDK inputs with the checked-out commit.
bash "$e/replay.sh" HEAD dui
# Regenerate the host inputs and screenshots before drawing them.
MEASURE=1 bash "$e/replay.sh" HEAD dui
# Regenerate with the multi-word family and check against the same images and metrics.
SPACED=1 bash "$e/replay.sh" HEAD dui
# Reproduce the two historical captures independently.
bash "$e/replay.sh" 704afe4be919e7199e327e2ee896aa0d0cde65e5 before
bash "$e/replay.sh" 2489663d22656250a1f2da9d8052c4e3a6f790be dui
```

[Replay](replay.sh) creates a temporary source archive, builds the revision's own converter and draw-models, and prints a fresh output folder under target. Only the scratch copy of draw-models exposes the layout tree in its JSON report. The optional STRUT_GPUI_TARGET is an absolute path to a dedicated Cargo build cache. The [face setup](faces.py) derives three test faces from the repository's DuiTestSans, keeping the outlines and varying line metrics. The visible text uses Roboto Regular. The two family spellings DuiStrut and Dui Strut produced identical images and line measurements in the after run. The changed scene uses a separate Flutter process because switching leading in a warm process affected the first three controls.

[Verification](verify.py) compares each replay to the chosen historical side. It checks all 16 complete decoded RGB images per renderer, Flutter rows, GPUI rectangles, fragment baselines and diagnostics. Any drift fails the replay and leaves the output for inspection.
