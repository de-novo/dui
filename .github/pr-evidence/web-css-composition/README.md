# Overlapping CSS inputs

The [Blink property definitions](https://chromium.googlesource.com/chromium/src/+/main/third_party/blink/renderer/core/css/css_properties.json5) list two legacy setters for each pair. The [axis grammars](https://chromium.googlesource.com/chromium/src/+/main/third_party/blink/renderer/core/css/properties/longhands/longhands_custom.cc) distinguish single origin coordinates from layer lists.

- Read the [perspective origin](https://drafts.csswg.org/css-transforms-2/#perspective-origin-property) as a pair on a 200 × 100 box. The child has positive depth, so either coordinate moves the projection.
- Read [mask positions](https://drafts.fxtf.org/css-masking-1/#the-mask-position) on a nonrepeating tile. The independent Rust cases check repeated lists in painter order, cascade rank, shorthand resets and invalid cross-axis keywords.
- A [view transition name](https://drafts.csswg.org/css-view-transitions-1/#view-transition-name-prop) forms a stacking context at rest. A blending child exposes the change against the ancestor backdrop. Check the computed name in Chrome and the isolation effect in the model. Explicit `none` is the wrong-value control.

Run the matrix audit on the isolated branch with a fresh generated matrix. It checks exact changes against the frozen base and prints the remaining names. Keep any generated output in a separate commit.

```sh
dir=.github/pr-evidence/web-css-composition
tmp=$(mktemp -d)
git show 026703414:rules/support-matrix.v1.json > "$tmp/base.json"
cargo run --locked -q -p dui-check -- matrix
node "$dir/audit.mjs" "$tmp/base.json"
cargo run --locked -q -p dui-check -- matrix --check
```

On the designated capture Mac with Node 26 and `DUI_CHROME` set to Chrome for Testing, run from the repository root.

```sh
bash .github/pr-evidence/web-css-composition/verify.sh "$(mktemp -d)/proof"
```

The Rust test emits each tested stylesheet and typed winner. The replay checks absence, presence, a wrong value, removal and restoration at 390 × 844 and 1440 × 920. It records computed values, model declarations, PNGs and counts of changed RGB pixels in the 280 × 180 stage. Removal must reproduce absence and restoration must reproduce presence exactly. The comparison measures CSS effects in Chrome. It does not establish renderer parity.
