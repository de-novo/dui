# Android clip, dash and marker controls

These are paired reference programs. [ShapeCases](../../../scripts/platforms/android-host/src/dui/host/ShapeCases.java) draws the Android side with layoutlib 17.1.1. The [model builder](../../../tools/check/examples/android-controls/shapes/model.rs) independently expresses the source arguments as versioned styles. No platform screenshot or measured box enters the model. These fixtures test the renderer. They supply no XML bindings or central coverage changes.

## Measured outcome

The [local host table](host.tsv) contains 56 forms across three properties. It records the successful controls only. A match on the corner probes establishes which content the clip includes. It does not imply identical edge smoothing on a filled region.

| Property | Eligible forms | Evidence |
| --- | ---: | --- |
| `overflowClipRadius` | 36 | 264 exact length and clamp trials and 24 exact reset, inheritance and token trials. The smallest change from a wrong or omitted radius was 36 pixels. |
| `borderDashGap` | 10 | 80 exact trials for the five local and five root font units. |
| `borderDashLength` | 10 | 80 exact trials for the same units, varying only dash length. |

The filled area differed in all eight nonzero-radius windows. The 16 dp marker at 1× occupied the same 16×16 bounds and differed in 56 pixels. A 12 dp gap at 1× gave the same 8×8 bounds but differed in 24 pixels. The explicit 32 dp line blocked 160 metric rewrites across the two marker controls. Those records retain the reason `line differs from the natural line`.

## Controls

- [Canvas.clipPath](https://developer.android.com/reference/android/graphics/Canvas#clipPath(android.graphics.Path)) uses a rounded rectangular path. Twelve 3 dp squares test all four corners at three insets. A second fixture fills the entire clipped area to expose edge rasterization. A third starts with a 16 dp radius and compares square corners and a 32 dp override. Every comparison includes the whole window.
- [GradientDrawable.setStroke](https://developer.android.com/reference/android/graphics/drawable/GradientDrawable#setStroke(int,int,float,float)) first sets a 2 dp stroke. The initial gap or length is zero, with the other parameter held at 7 or 3 dp. A second call changes only the selected argument. Omitting this call retains the first stroke. The model keeps that declaration under the override. Removing the px cell also removes a px default, so the audit rejects that collision.
- [BulletSpan](https://developer.android.com/reference/android/text/style/BulletSpan) draws only the leading marker of a line with one space. A fixed 32 dp text start minus the SDK leading margin determines its origin. The model uses an outside disc. SDK getters measured a 4 device-pixel default radius and a 2 device-pixel gap at both scales. The 8 dp diameter repeats the default at 1×. The 12 and 16 dp diameters and 6 and 12 dp gaps provide the two independent values. Zero-size and zero-gap controls remain in the results.

## Which defaults the source model specifies

The [source model, line 1254](../../../docs/en/source-model.md#L1254) says “`auto` follows the corners of the box”. For this check the SDK reads the radius of the background shape from [GradientDrawable.getOutline](https://developer.android.com/reference/android/graphics/drawable/GradientDrawable#getOutline(android.graphics.Outline)). An explicit auto declaration in the model must restore that 16 dp corner over either a 0 dp or a 32 dp clip. Removing auto must expose the earlier clip again. A token resolves to a declared radius. The inheritance trial uses a parent with clipping disabled, so only its child can cut the squares. The original, wrong and omitted SDK arms all have to be visibly different.

The [dash entries, lines 1514–1515](../../../docs/en/source-model.md#L1514-L1515) permit `auto` and specify the path of dashes with a custom parameter. They give no automatic ratio. The [GPUI guide, line 336](../../../docs/en/render-gpui.md#L336) describes fitted lines. The [implementation](../../../adapters/render-gpui/src/shared/line_pattern.rs#L53-L59) chooses nominal lengths by physical width. The additional SDK programs give explicit lengths for comparison with a reset in the model. A 2 dp stroke tests a 6 dp dash or 4 dp gap at 1× and 4 dp or 2 dp at 2×. A 4 dp stroke tests 8 dp or 4 dp. A 10 dp stroke tests 20 dp or 10 dp. The other parameter remains fixed. **No dash auto case is eligible for registration.** Android XML omission can yield a solid stroke. An explicitly selected pattern cannot establish the missing attribute's behavior.

### Conditional dash comparisons

Each fraction below counts exact cases out of eight. “All arms” requires the original, alternate, omission, reset and deletion to agree with their respective references, with a visible effect. All 48 explicit patterns differ from the omission reference. None earns a dash auto row.

| Stroke | Gap reset alone | Gap, all arms | Length reset alone | Length, all arms |
| --- | ---: | ---: | ---: | ---: |
| 2 dp | 4/8 | 4/8 | 8/8 | 8/8 |
| 4 dp | 8/8 | 0/8 | 8/8 | 0/8 |
| 10 dp | 0/8 | 0/8 | 0/8 | 0/8 |

## Reading the evidence

- [Source windows](results.json) retain zero, negative-control, omitted and alternate inputs, absolute pixel differences, whole-window ink bounds, diagnostics and the auto cases with no prior value. Coordinates are physical pixels with exclusive right and bottom edges.
- [Rewrites](variants.json) use two source values at each of four screen and density pairs. Ordinary units use the declared viewport, 16 px local size and 18 px root size. Metric units require the named face, local and root glyph measurements and a positive measured basis. Unavailable measurements stay open. Every form is independently removed. Identical deletion models share a draw only after an equality check of the entire document.
- [Candidates](candidates.tsv) include both eligible and rejected trials. [Reset controls](reset-controls.tsv) and their [measurements](resets.json) separately cover explicit resets over existing values, tokens and inheritance. [Findings](findings.json) are the local proposed rows for the `android-shapes` host. They include only the targeted cells that passed every required comparison. The fixture and the independent controls determine eligibility. The broader solid fill and bullet failures are retained.

## Check the saved tables

The [registration table](host.tsv) lists the property, value and light reference by host. Each row requires both original values at 390×844 and 1440×920, each at 1× and 2×. The alternate and the deletion each have to change more than eight pixels. The model must reproduce the SDK effect counts and every pixel of each accepted window. Each metric basis must be positive and identical across both arms of a pair. The Rust audit reads the saved observations without launching layoutlib or GPUI.

```sh
archive=.github/pr-evidence/android-shapes
out=$(mktemp -d)
cp "$archive/results.json" "$archive/variants.json" "$archive/resets.json" "$out/"
cargo run --locked -q -p dui-check --example android-controls -- shapes-findings "$out"
for f in findings.json host.tsv candidates.tsv reset-controls.tsv
do
  cmp "$out/$f" "$archive/$f"
done
```

## Reproduce the pictures

Use the repository Node version, JDK 21 and the configured Android layoutlib host on a GPUI Mac. Set DUI_DRAW_FONTS to the host font directory with the renderer fonts available. Build the expand_controls example of dui-core and the draw-models tool in its adapter target. Start with an empty directory.

```sh
out=$(mktemp -d)
export DUI_DRAW_BOXES=1 DUI_DRAW_FONT_UNITS=1
cargo test --locked -p dui-check --example android-controls shapes::
cargo run --locked -q -p dui-check --example android-controls -- shapes-host "$out"
cargo run --locked -q -p dui-check --example android-controls -- shapes-compare "$out"
cargo run --locked -q -p dui-check --example android-controls -- shapes-replay "$out"
extra=$(mktemp -d)
cargo run --locked -q -p dui-check --example android-controls -- shapes-reset-host "$extra"
cargo run --locked -q -p dui-check --example android-controls -- shapes-reset-compare "$extra"
cp "$extra/resets.json" "$out/"
cargo run --locked -q -p dui-check --example android-controls -- shapes-findings "$out"
for f in results.json variants.json resets.json candidates.tsv reset-controls.tsv findings.json host.tsv
do
  cmp "$out/$f" ".github/pr-evidence/android-shapes/$f"
done
```

The [mobile](390x844.mp4) and [desktop](1440x920.mp4) clips show GPUI frames in fixture order, with original, alternate and omitted calls for each group. Unscaled PNGs retain examples at both screen sizes and scales. The numeric comparisons use the decoded full-resolution RGBA buffers.
