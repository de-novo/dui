# Continuous corners from SwiftUI on macOS

SwiftUI clips a solid black rectangle on white with a literal `.continuous` or
`.circular` style. The uniform rectangles also use the SDK default. Uneven
rectangles exercise four different radii, with and without room for their
curves to extend. The constrained rectangle is 380 × 336 points. Its left
radii sum to 322 points, leaving less room than the full continuous curves
require.

The [host](../../../scripts/platforms/swiftui-corners.swift) uses SwiftUI
`ImageRenderer` on macOS, including for the narrow viewport. Neither viewport
uses an iOS simulator. The [fixture](../../../rules/controls/measured/swiftui-corners.v1.json)
contains the frame, background and clip calls. The comparator converts those
arguments through the macOS native map, expands the versioned model and draws
it with GPUI. Only the comparison reads the reference pixels. No host path or
bitmap enters the model.

## Reading the captures

[390 × 844](390x844) and [1440 × 920](1440x920) contain original 1× PNGs.
Each video starts with the GPUI circular control, then shows GPUI with all
four continuous corners. Each of the next four pairs removes one declaration
and restores it, in top left, top right, bottom left, bottom right order.
The final frame is SwiftUI. These are controls on the same renderer build.
Use the PNG comparisons for measurements because the videos are compressed.

[Counts](counts.tsv) reports the original comparator's marked pixels in each
quadrant. A pixel is marked when a channel is more than 24 outside the other
image's 3 × 3 neighbourhood in either direction. The limit is eight pixels.
The last two columns separately count pixels with any RGB channel differing
by more than two and pixels with unequal alpha at identical coordinates.
A value of zero in the marked column does not imply identical RGB. All
images are opaque.

## Reproduce on Apple silicon

Run from the repository root with the workspace dependencies, macOS 26 SDK,
Rust's wasm32-unknown-unknown target and Node 26. Use a fresh host output
directory. The commands below keep the shared verdict ledger untouched.

```sh
set -eu
P=adapters/render-gpui
D=target/swiftui-corners
mkdir -p target
mkdir "$D"
O=$(mktemp -d "$PWD/target/corner-check.XXXXXX")
xcrun --sdk macosx swiftc -target arm64-apple-macos26.0 -parse-as-library \
  scripts/platforms/swiftui-corners.swift -o "$O/corners"
"$O/corners" "$D"
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path "$P/tools/draw-models/Cargo.toml" --target-dir "$P/target"
(
  export CARGO_TARGET_DIR="$O/wasm"
  npm run build:native-map
  for scale in 1 2; do
    node "$P/scripts/compare-platform-pictures.mjs" --host swiftui-corners \
      --scale "$scale" --out "$O/${scale}x" --json "$O/$scale.json" --proofs "$O/verdicts.json"
  done
  cargo run --locked -q -p dui-check --example gpui-pictures -- corners "$O" "$D" > "$O/counts.tsv"
)
```

The checker identifies each omission by matching the complete expanded model
with exactly that cell removed. It requires an equal full rendering, a visible
change in the intended quadrant only, and agreement with SwiftUI's circular
control there. It checks the implicit and literal continuous pictures for
pixel identity on each side, including after the corresponding omissions in GPUI. Two scales give independent observations of
the same four model values.

## Recorded run

The host and GPUI captures came from commit
`3324be70a35253d94dd7770c80fe2b254c7a57e2` on macOS 26.5 (25F71), SDK 26.5.
The isolated native map WebAssembly binary had SHA-256
`a93f855c2c8960731d2c9a8d80053cb0ad84b61e2be3fdf616e168be5dfdfb68`.
The checker produced the table from these captures.

All 20 intact pictures had zero marked pixels. The 32 distinct single
removals changed 48–2,898 marked pixels against GPUI and missed SwiftUI by
56–2,700. Each change stayed in its own quadrant under the host rule.
For the constrained case at 1×, the changes against GPUI were 78, 48,
103 and 50 in video order. The intact 1× mobile and desktop continuous
pictures had 1,140 and 2,732 pixels respectively with an RGB channel
differing by more than two. Alpha agreed everywhere.
