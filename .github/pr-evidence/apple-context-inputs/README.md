# Apple graphics context inputs

[sdk.tsv](sdk.tsv) lists the identities from the retained 26.5 SDK inventories
whose classification changes from `cdfb798a3`. The Swift symbol graph and the
AppKit header both identify the two AppKit properties, so the 56 records cover
54 distinct names. Four names supply style declarations. The other 50 supply
values to those declarations.

- SwiftUI's `GraphicsContext.addFilter(_:options:)` owns the filter on the
  drawing element. Nine iOS constructor names and eight flattened macOS names
  resolve through the same recipes. Fifteen of these were explicit context
  gaps. The two alpha threshold entries were previously unchecked.
- AppKit's `NSGraphicsContext.compositingOperation` consumes the 28 named
  compositing operations. `imageInterpolation` consumes the five interpolation
  choices. An explicit default selects automatic sampling. Omitting the
  property writes nothing.

The [drawing measurements](../../../docs/en/source-model.md#drawings) explain
the filter semantics. The SDK declares inversion's default amount as 1 and
alpha threshold's default upper bound and color as 1 and black. A shadow needs
resolved ink and normal compositing. Nonempty options and repeated filter calls
stay unresolved. The macOS inventory spells the shadow with different argument
labels, so that row stays open. Recorded drawing commands have their own layer
and ordering semantics and are unchanged.

## Verification on the build host

Run from the repository root. The first two tests exercise the Rust declaration
reader, including owner removal, bad values and model deserialization. The Node
tests exercise named SDK calls through the Wasm bridge and check call-site
provenance. Regenerate the samples and matrix centrally before checking
reachability against the updated links.

```sh
cargo test --locked -p dui-native-map --test apple_context --test inputs
cargo clippy --locked -p dui-native-map --all-targets -- -D warnings
npm run build:native-map
node --test scripts/platforms/convert-apple*.test.mjs scripts/platforms/convert-open-apple.test.mjs
node scripts/platforms/native-samples.mjs --write
npm run support:matrix
npm run support:matrix -- --check
node --test scripts/platforms/convert.test.mjs
```

The inventory comparison checks names and identities only. It establishes
neither execution of these tests nor renderer or device equivalence.
