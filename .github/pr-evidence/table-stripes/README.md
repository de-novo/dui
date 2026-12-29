# Alternating table rows on macOS

The [offscreen host](../../../scripts/platforms/table-stripes/main.swift) uses
AppKit and SwiftUI on macOS 26.5 (25F71), SDK 26.5. It reads the real table's
row frames and background and records the inputs in declaration order.
The native map converts those facts to a versioned model. GPUI receives
the expanded model. No image supplies a model value. Both viewport sizes
are Mac windows. Neither is a simulated phone.

## AppKit

[24 full comparisons](appkit-values-stripes.tsv) of a plain NSTableView
passed. No pixel had a channel difference above two at identical coordinates
or an alpha difference. The light and dark comparisons use the same rule.
Five rows at 390 × 844 and six at 1440 × 920 test both parities. The checker
compares every pixel of the enabled versus disabled difference to the
expected 48 pt bands, including the margins and continuation after the rows.

Setting `usesAlternatingRowBackgroundColors` to true then false leaves
`auto` then `none` in the model. The result matches the separately captured
false control. Removing just `none` restores the true control and changes
148,104 pixels at 390 × 844 and 615,168 at 1440 × 920 at 1×, four times those
counts at 2×. Only the reset demonstrates the effect of `none`. Neither
input sets a stripe color, so the explicit color cell stays unproven.

## SwiftUI gaps

The [16 SwiftUI comparisons](swiftui-stripes.tsv) retain the unfitted table
frames. Both sides alternate at the centres of the same data rows. Neither
state matches the complete SwiftUI picture.

- All eight `.disabled` cases are near. SwiftUI shows separators below the
  rows. At 1× these account for 1,710 pixels at 390 and 8,352 at 1440.
  No differing pixel occurs below the data rows.
- All eight `.enabled` cases differ. SwiftUI rounds and insets its stripe
  edges. Its empty rows advance by 24 pt where the last populated row was
  40 pt. The frame-only model has no inset or corner facts and continues
  the last populated height. At 390 × 844 in light mode at 1×, 105,888 of
  107,640 differing pixels are below the data rows. The tables include that
  breakdown for each scale, width and appearance. All alpha values agree.

The macOS totals combine observations of the same value. The ledger keeps
SwiftUI's unequal findings separately from AppKit's direct evidence.

## Captures and replay

The [390 × 844](390x844) and [1440 × 920](1440x920) folders hold the original
1× PNGs and a ten-second clip each. Each clip shows the native and GPUI
frames in pairs, first in light mode and then dark. The pairs show AppKit
enabled, AppKit reset, SwiftUI enabled and SwiftUI disabled, in that order.
The disabled AppKit frame is a uniform background. The pictures contain
no row text. The PNGs supply the counts.

The captures come from `1d0a75474fdc68c1635d0bb111455c432a9ecb88`.
The isolated converter's SHA-256 was
`a93f855c2c8960731d2c9a8d80053cb0ad84b61e2be3fdf616e168be5dfdfb68`.
Run in Bash on Apple silicon from the repository root with the workspace
dependencies and a fresh output directory.

```bash
set -eu
P=adapters/render-gpui
F=scripts/platforms
mkdir -p target
O=$(mktemp -d "$PWD/target/table-check.XXXXXX")
xcrun --sdk macosx swiftc -target arm64-apple-macos26.0 "$F/table-stripes/main.swift" \
  "$F"/host-shared/{Edge,Mark,Runs}.swift "$F"/appkit-host/{Capture,Facts,Layers,Staged}.swift -o "$O/host"
"$O/host" target
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path "$P/tools/draw-models/Cargo.toml" --target-dir "$P/target"
export CARGO_TARGET_DIR="$O/wasm"
npm run build:native-map
for h in appkit-values-stripes swiftui-stripes; do
  for scale in 1 2; do
    node "$P/scripts/compare-platform-pictures.mjs" --host "$h" --scale "$scale" \
      --out "$O/$h-${scale}x" --json "$O/$h-$scale.json" --proofs "$O/$h.json"
  done
  ln -s "$PWD/target/$h" "$O/$h"
  cargo run --locked -q -p dui-check --example gpui-pictures -- stripes "$O" "$h" > "$O/$h.tsv"
done
```

The checker returns 0 for AppKit and 2 for the recorded SwiftUI differences
after writing all comparisons. Assertion failures are separate errors.
