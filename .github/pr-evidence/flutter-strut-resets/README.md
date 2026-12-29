# Flutter paragraph and strut resets

The [Flutter test](../../../scripts/platforms/flutter-host/test/strut_resets_test.dart) builds the same three lines at 390 × 844 and 1440 × 920. Each boundary is captured at 1× and 2×. The reference uses Flutter 3.50.4, framework `fd84ba6db8`, engine `9cd60c2018`, Dart 3.14.4. [Results](results.json) record the full windows, line measurements and comparison counts.

## What changes

| File prefix | Model property | Before | Given |
| --- | --- | --- | --- |
| paragraph | leadingDistribution | 0.5 | proportional |
| distribution | lineStrutLeadingDistribution | 0.5 | proportional |
| leading | lineStrutLeading | 0.3 | font |
| height | lineStrutLineHeight | 1.5 | normal |
| normal | lineStrutFontStyle | italic | normal |
| italic | lineStrutFontStyle | normal | italic |
| weight | lineStrutFontWeight | 400 | 700 |

The SDK receives `even` for 0.5. The `font` and `normal` resets for leading and height come from replacing the strut with one that omits the corresponding field. The slant tests use a regular visible face throughout. For the normal reset a regular span sits inside an italic paragraph. This lets deletion expose the inherited italic strut without changing the glyphs.

The [model builder](../../../tools/check/examples/flutter-replay/struts/mod.rs) converts each complete set of Flutter arguments. It reads no line, ink or rectangle measurements. The [tests](../../../tools/check/examples/flutter-replay/struts/tests.rs) check precedence in both assignment orders. Evidence for each prefix includes five SDK states and five GPUI draws.

* Flutter draws `before`, `given` and `restored` on the same paragraph. Separate test processes draw `cold` with the given inputs first and `absent` without the SDK field. Both missing distribution arguments with explicit height remain unresolved by the converter. The other missing fields have registered defaults.
* GPUI draws `before` and `given` directly. `omitted` deletes only the target cell from `given`. The `ordered` layout control retains the old declaration and appends the independently converted winner. `removed` deletes the target from that ordered control. Both numeric weights share one cell, so deleting it exposes the regular weight of the text.
* The [comparison](../../../tools/check/examples/flutter-replay/struts/measure.rs) checks all three fragments, counts exact changed pixels and pixels above two RGB steps at the original coordinates (GT2), and records the existing neighborhood count at 24 for visible changes. The previous strut comparison uses an absolute error below 0.001 logical pixels for baseline and rectangle matches. The glyph origin and metric baseline are recorded separately.

The visible characters use the repository's Dui Test Sans geometric test face. The empty strut uses the [three existing faces](../flutter-strut/faces.py) with different ascents and descents. The [initial run](pilot.tsv) at `11cdcc89c` is excluded from proof. Core Text raised a missing PostScript name error, first-line widths came out at 200 instead of 176, and document defaults were unresolved. The [font preparation](faces.py) fills the missing names for both engines and verifies every other font table apart from the required checksum. Flutter also exports the actual root size and brightness.

## Results and limits

GPUI rendered commit `28c7a2338fffba3e640200c262dff8ae29fca7f4` with the [recorded fonts and tools](digests.txt). All 140 Flutter PNGs were byte-identical to the earlier SDK run. All 140 GPUI reports have empty open, unresolved and unrenderable lists. There are 28 comparisons for each condition, covering seven probes at two sizes and two scales.

| Compared with the directly converted state | Paragraph rectangles | Line widths | Baseline advances | Baselines | Matching LineMetrics.height and fragment height |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before | 28/28 | 84/84 | 56/56 | 72/84 | 36/84 |
| Given after update | 28/28 | 84/84 | 56/56 | 72/84 | 24/84 |
| Given first in a fresh process | 28/28 | 84/84 | 56/56 | 84/84 | 24/84 |

* The same proportional paragraph inputs have a first Flutter baseline of 105.000305 after an in-place change and 120.000458 in a fresh process. GPUI gives 120.000458. The in-place SDK picture stays unchanged. All six other updates visibly change ink at both scales.
* With strut leading 0.3 at 100 points the Flutter line metric reports 112.299927 for the first baseline. GPUI reports 97.299927. Both advance by 133. The `font` reset gives 82.299927 and 82.299866 respectively. Deleting `font` alone also uses the font gap, so only the ordered control reveals the displaced 0.3 value.
* Flutter reports a text line height of 150 even where the forced strut advances by 103, 125 or 133. GPUI's fragment height follows the advance. The table keeps both measurements.
* In all 28 ordered cases, GPUI's winner reproduces the direct picture and geometry. Removing it reproduces the earlier picture and geometry. All 28 ordered deletions and 24 direct deletions visibly change ink. A direct model deletion is distinct from omitting an SDK field, which can supply an explicit default.

No cell is promoted. Each fresh picture has 999 GT2 pixels at 1× and 1,980 at 2× despite zero neighborhood differences at 24. The four web assertion failures and the earlier selection findings remain unchanged. The face results are partial, including the raw text-height differences above.

| Examples | Flutter | GPUI | GPUI without the ordered winner |
| --- | --- | --- | --- |
| 390 × 844, proportional strut | [1×](390x844/native/distribution-given-1.png) · [2×](390x844/native/distribution-given-2.png) | [1×](390x844/dui/distribution-given-1.png) · [2×](390x844/dui/distribution-given-2.png) | [1×](390x844/dui/distribution-removed-1.png) · [2×](390x844/dui/distribution-removed-2.png) |
| 1440 × 920, regular face reset | [1×](1440x920/native/normal-given-1.png) · [2×](1440x920/native/normal-given-2.png) | [1×](1440x920/dui/normal-given-1.png) · [2×](1440x920/dui/normal-given-2.png) | [1×](1440x920/dui/normal-removed-1.png) · [2×](1440x920/dui/normal-removed-2.png) |

## Replay

From the repository root, install the locked Node dependencies and build the native converter with `npm run build:native-map`. Check the archived reports and images with `cargo run --locked -p dui-check --example flutter-replay -- strut-verify`. The two commands below require a render Mac with the Rust WebAssembly target, Node 26 and Python with fontTools. The second also requires Flutter 3.50.4.

```sh
bash .github/pr-evidence/flutter-strut-resets/replay.sh
MEASURE=1 bash .github/pr-evidence/flutter-strut-resets/replay.sh
```

Each replay prints its scratch directory. The checker compares all measurements and hashes to the archive and never writes to the support ledger.
