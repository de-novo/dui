# Overlapping CSS inputs

The [Blink property definitions](https://chromium.googlesource.com/chromium/src/+/main/third_party/blink/renderer/core/css/css_properties.json5) list two legacy setters for each pair. The [axis grammars](https://chromium.googlesource.com/chromium/src/+/main/third_party/blink/renderer/core/css/properties/longhands/longhands_custom.cc) distinguish single origin coordinates from layer lists.

- Read the [perspective origin](https://drafts.csswg.org/css-transforms-2/#perspective-origin-property) as a pair on a 200 × 100 box. The child has positive depth, so either coordinate moves the projection.
- Read [mask positions](https://drafts.fxtf.org/css-masking-1/#the-mask-position) on a nonrepeating tile. The independent Rust cases check repeated lists in painter order, cascade rank, shorthand resets and invalid cross-axis keywords.
- A [view transition name](https://drafts.csswg.org/css-view-transitions-1/#view-transition-name-prop) forms a stacking context at rest. A blending child exposes the change against the ancestor backdrop. Check the computed name in Chrome and the isolation effect in the model. Explicit `none` is the wrong-value control.

## Replay

On the designated capture Mac, use Node 26, Chrome for Testing in `DUI_CHROME`, ffmpeg with libx264, the Web adapter dependencies and a `draw-models` binary built from this checkout. Run from the repository root with a fresh destination. The picture comparator builds the Web adapter.

```sh
out="$(mktemp -d)/proof"
bash .github/pr-evidence/web-css-composition/verify.sh "$out" \
  adapters/render-gpui/target/debug/draw-models
```

The runner records the revision, browser version, focused Cargo logs and individual step logs. It exits unsuccessfully on any failure and still attempts the independent comparisons, overviews and clips. Keep the whole directory, including failed captures.

### Drawing checks

The `axis_inputs::` tests emit 25 expanded models from compiled CSS. Each has a fixed 280 × 180 stage without media queries. The same model is drawn at 390 × 844 and 1440 × 920. Only the source replay sets the authored CSS in Chrome. The Web reference renderer and GPUI both receive the model through the standard picture comparator. The source text, SHA-256, declarations, spans and open issues are in `scan.log`. The comparison inputs are in `models/`, and the comparator's prepared copies and raw reports are under `gpui-390/` and `gpui-1440/`.

- `results.json` checks computed source values and the stage pixels across absence, presence, a wrong value, removal and restoration. A transition name tests static isolation only. No transition runs.
- `gpui.tsv` and `comparison.json` record all 50 Web/GPUI pairs. Each needs a clean report, zero ordinary differences and zero full-frame RGB differences. RGB counts each pixel with any changed RGB channel once, ignoring alpha. The extra `gt2` column counts pixels with any channel differing by more than two. Source-to-model stage differences are separate diagnostics.
- `effects.tsv` checks 150 comparisons across source, Web and GPUI. Presence must change stage pixels against absence, removal and the wrong value. Removal must reproduce absence and restoration must reproduce presence across the entire frame. Missing pictures and renderer diagnostics remain failures.
- Each `WIDTH-PHASE.png` places the corresponding source, Web and GPUI stage crops side by side. `390.mp4` and `1440.mp4` step through these five states. Counts come from the original images before scaling or encoding. The overviews are evidence of the attempts. Check the reports before claiming parity.

### Timeline conversion and sampling

`named_timelines::` tests a parent scroll source, a child view subject and a parent target with a descendant view subject exposed by `timeline-scope`. The Rust test checks the exact expanded node IDs, Y axis, range and sampled opacity. The source replay measures scroll positions 0, 50, 100, 150 and 200 px in a 100 px scrollport with 300 px of content. The corresponding progress inputs to Rust are offset / 200 for scroll and (offset + 100) / 400 for view. A missing progress input must leave an open note.

`timeline.json` preserves 15 CSS cases, their typed animations or open reasons, and Chrome observations at both widths. Each family compares a 25%–75% range, wrong 0%–50% longhands and an omitted range. Omitting the definition or scope, changing name case or naming a different scope must leave the model open without a clock animation. For the unsupported 10 px view inset, Chrome's visibility interval spans 80 px. Check (offset + 90) / 380 against Chrome while requiring the converter to keep the geometry gap open.

A [name with no matching timeline](https://drafts.csswg.org/css-animations-2/#animation-timeline) can still have a CSS animation. Check the null timeline, current timeline time, axis, source and subject at every offset. The animation itself [starts with a hold time](https://drafts.csswg.org/web-animations-1/#playing-an-animation) of zero. For the original zero-delay fade, compare its opacity with the first typed keyframe. The underlying opacity of 0.2 alone cannot tell whether the animation exists.

The separate `pairs` and `controlObservations` arrays retain seven controls per family at both widths. Each appends one rule to that family's omitted case.

- Removing the animation name exposes 0.2 and leaves no animation object. Reversing the animation starts on the last keyframe.
- With a positive delay, [backwards and both fill](https://drafts.csswg.org/css-animations-1/#animation-fill-mode) show the first keyframe. No fill exposes the underlying opacity during the delay.
- A later shorthand resets the timeline to the document clock. Pause at zero with either zero delay or a negative half-second delay to check the first frame and midpoint against Rust at 0 and 1500 ms.

These checks establish conversion and supplied-progress sampling only. A Rust open note has no playback sample. The Chrome observations do not establish live GPUI scrolling or painting.

## Isolated mapping audit

The five-link audit compares the original generated matrix with its frozen base. The combined branch has independent mappings, so use the two historical inputs for this audit. Run the normal matrix check on the combined head after regeneration.

```sh
dir=.github/pr-evidence/web-css-composition
tmp=$(mktemp -d)
git show 026703414:rules/support-matrix.v1.json > "$tmp/base.json"
git show 88b898375:rules/support-matrix.v1.json > "$tmp/composed.json"
node "$dir/audit.mjs" "$tmp/base.json" "$tmp/composed.json"
cargo run --locked -q -p dui-check -- matrix --check
```
