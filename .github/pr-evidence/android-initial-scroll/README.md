# Initial scroll offsets in Android XML

The [horizontal](../../../scripts/platforms/android-host/app/res/layout/scroll_initial_x.xml) and [vertical](../../../scripts/platforms/android-host/app/res/layout/scroll_initial_y.xml) layouts each clip an oversized strip inside a 120 × 84 dp `FrameLayout`. The Android converter supplies `overflowX` or `overflowY` and `initialScrollOffsetX` or `initialScrollOffsetY`. At 2×, the first color boundary moves left by 54 pixels for `scrollX="27dp"` and up by 82 pixels for `scrollY="41dp"`.

## Before and after

Before means the matching zero-offset XML control. After means the nonzero attribute. These light-scheme excerpts show the 240 × 168 pixel content at original scale, excluding only the surrounding window margin. The measurements include that margin.

| Axis | Android before | GPUI before | Android after | GPUI after |
|---|---|---|---|---|
| X | ![Android at 0 dp](x-android-zero.png) | ![GPUI at 0 dp](x-gpui-zero.png) | ![Android at 27 dp](x-android-offset.png) | ![GPUI at 27 dp](x-gpui-offset.png) |
| Y | ![Android at 0 dp](y-android-zero.png) | ![GPUI at 0 dp](y-gpui-zero.png) | ![Android at 41 dp](y-android-offset.png) | ![GPUI at 41 dp](y-gpui-offset.png) |

[Raw counts and original PNG hashes](scroll.tsv) cover both themes, both axes and their zero controls. The standard comparator assigns the verdict. The independent check counts a pixel when any RGB channel differs by more than 2 at the same coordinate in the full 272 × 200 layoutlib picture, starting at the top left of the GPUI screen. It uses no neighborhood tolerance or masks.

At `51aaa4b26bb8e3c4b96b1c56db58f0749feb182d`, all 35 layout pairs (70 pictures) passed the standard comparison. All eight scroll pictures also matched RGB byte for byte. The host proved 25 of 38 forms per axis, one direct `dp` measurement and 24 equivalent pictures each.

The redraw removes only the offset declaration from the model, keeping clipping. Its pixels match the zero control. In each theme, the change affects 23,856 pixels horizontally and 35,040 vertically on both sides, and zero pixels in the controls. In a separate layoutlib run, omitting the XML attribute also gave byte-identical PNGs to the zero controls. The zeros show that removing a value with no visible effect earns no direct proof.

This result applies to `FrameLayout` on Android 17, SDK 37.2, build CLR4.261002.059, layoutlib 17.1.1. In separate inflation probes, `HorizontalScrollView` and `ScrollView` produced the same image with these nonzero offsets as with zero. Their `scrollTo` implementations require a child, which has yet to be attached when the view reads the XML attributes. The comparison does not establish behavior after inflation or for Flutter controllers.

## Reproduce

Use the repository's Node and Rust toolchains, JDK 21 in `JAVA_HOME` and a fresh output directory on macOS. Run from the repository root. The last step uses Python 3 and FFmpeg.

```sh
npm ci
npm run build:native-map
scripts/platforms/android-host/setup.sh target/android-host
node scripts/platforms/android-controls.mjs --layouts
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
run=target/initial-scroll
mkdir -p "$run"
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host android-layouts \
  --out "$run/draw" --json "$run/results.json" --proofs "$run/proofs.json"
evidence=.github/pr-evidence/android-initial-scroll
python3 "$evidence/verify.py" target/android-host/layouts/pictures "$run" > "$run/scroll.tsv"
diff -u "$evidence/scroll.tsv" "$run/scroll.tsv"
```

The scratch proof file isolates this host. To regenerate the repository records, use `--proofs` without a file, then run `npm run generate:column`, `npm run docs:column` and `npm run support:matrix`.
