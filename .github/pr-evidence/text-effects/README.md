# End truncation and custom field masks

The two offscreen SDK hosts record the settings they actually used. The
native mapper and control expander turn those settings into a source model
for GPUI. Both hosts ran at 390 × 844 and 1440 × 920, at 1× and 2×.

The QuartzCore comparisons below are the baseline from before the
[balanced middle fit](../balanced-middle/README.md). That report retains
the same host inputs and repeats the comparison with the new model value.

## Reading the comparisons

Each row includes the platform comparator verdict and a separate count of
pixels where any RGB channel differed by more than two at the same
coordinate. That count includes glyph edges. The checker rejects unexpected
transparency, skipped pixels, unresolved styles and unrenderable properties.
It verifies the model with the named cell removed and compares the redraw
byte for byte with a separately produced GPUI control.

* [QuartzCore results](appkit-values-truncation.tsv) use macOS 26.5
  (25F71), SDK 26.5. The [CATextLayer host](../../../scripts/platforms/text-effects/truncation.swift)
  sets middle, end, or middle followed by end. The last two pictures coincide
  in each engine. Removing end from the last case restores middle. Removing
  standalone end leaves the same result because end is already the default
  for ellipsis. Only the explicit reset can demonstrate the effect.
* [Flutter results](flutter-text-mask.tsv) use Flutter 3.50.4 stable and its
  Roboto font. The [EditableText host](../../../scripts/platforms/text-effects/mask_test.dart)
  keeps the same value in three fields. One is plain, one uses stars and
  one uses number signs. The explicit character overrides the default bullet
  when obscuring is enabled. Removing the text mask reproduces the plain
  field. GPUI paints the input through the field control, so the text
  fragment column shows a dash and the comparator records the words as unread.
  The verification uses the model, the full image and the independent control.

## Results

At `98a282224`, the eight masked inputs had two unresolved declarations
each because the default bullet and the explicit character tied. At
`0e11a75ab` they have both declarations in precedence order. The four plain
controls are unchanged. All 12 Flutter comparisons passed. At 1× the stars
and number signs differed from the SDK at 43 and 70 pixels respectively,
against 1,586 and 2,159 pixels changed by omission. At 2× these counts were
77 and 116 against 5,300 and 7,247. Both widths gave the same counts.

QuartzCore had five equal, 16 near and three different comparisons. The
390-wide 1× column reset passed with four comparator pixels and 1,712
same-coordinate differences. Removing end changed 1,624 pixels and exactly
restored the middle control. Across all eight combinations of width, frame
and scale, removing standalone end changed zero pixels. Removing the reset
always restored middle. The two width settings use the available width or
space for 15 and 63 Courier characters respectively. The latter leaves
equal room on each side of a middle ellipsis.

The full-width middle cases still differ in retained character count. For
example, in the 390-wide 1× frame GPUI ends its ink at x=353 and the SDK
at x=335. Even the reset with matching text has a one-pixel vertical offset
in its ink at that size. The wider and higher-density comparisons do not
establish equality for QuartzCore. Two of eight effective resets pass. The host
ledger retains the direct 1× observations. The matrix withholds support for
end until every effective reset passes. Only one of eight middle controls
passes on macOS, so the existing GTK proof still backs middle.
The ledger's `series` groups the required controls by host
and cell across scales. The checker verifies those results against the
comparator outputs. All eight effective Flutter controls pass.
The platform verdict and the RGB count answer different questions.
No tolerance changed.

## Captures

The [390 × 844](390x844) and [1440 × 920](1440x920) directories contain
unmodified 1× SDK and GPUI pictures. The [narrow clip](390x844/comparison.mp4)
and [wide clip](1440x920/comparison.mp4) show each SDK picture followed by
GPUI. The order is middle, standalone end, end reset, column middle, column
reset, plain, stars and number signs. All measurements use PNGs.

## Replay

Use a fresh checkout on macOS with the SDK, Flutter and its offline packages
available. Install the Rust `wasm32-unknown-unknown` target and use Node 26.
Set `FLUTTER` to the Flutter SDK's absolute `bin/flutter` path.
Run from the repository root.

```sh
set -eu
P=adapters/render-gpui
F=scripts/platforms
mkdir -p target
O=$(mktemp -d "$PWD/target/text-proof.XXXXXX")
xcrun --sdk macosx swiftc -target arm64-apple-macos26.0 \
  "$F/text-effects/truncation.swift" -o "$O/layers"
"$O/layers" target/appkit-values-truncation
export DUI_FLUTTER="$FLUTTER"
export DUI_FLUTTER_OUT="$PWD/target/flutter-text-mask"
export DUI_FLUTTER_FONTS="$(dirname "$FLUTTER")/cache/artifacts/material_fonts"
export DUI_FLUTTER_VERSION=$("$FLUTTER" --version | head -1)
cp -R "$F/flutter-host" "$O/flutter"
cp "$F/text-effects/mask_test.dart" "$O/flutter/test/"
(cd "$O/flutter" && "$FLUTTER" pub get --offline && "$FLUTTER" test --no-pub test/mask_test.dart)
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path "$P/tools/draw-models/Cargo.toml" --target-dir "$P/target"
export CARGO_TARGET_DIR="$O/wasm" DUI_DRAW_BOXES=1
npm run build:native-map
for h in appkit-values-truncation flutter-text-mask; do
  ln -s "$PWD/target/$h" "$O/$h"
  for scale in 1 2; do
    node "$P/scripts/compare-platform-pictures.mjs" --host "$h" --scale "$scale" \
      --out "$O/$h-${scale}x" --json "$O/$h-$scale.json" --proofs "$O/$h.json"
  done
  cargo run --locked -q -p dui-check --example gpui-pictures -- text "$O" "$h" --draw-omissions > "$O/$h.tsv" || {
    rc=$?
    test "$h" = appkit-values-truncation && test "$rc" = 2 || exit "$rc"
  }
done
```

The checker returns 2 after recording any unequal comparisons. Diagnostic
redraws for those rows are separate from the platform evidence ledger.
