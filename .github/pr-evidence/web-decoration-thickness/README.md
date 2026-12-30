# Decoration thickness in built CSS

The [source pages](../../../adapters/render-gpui/fixtures/decoration-thickness/pages.tsv) change one rule on the same five lines of text. Chrome for Testing 161.0.8219.4 reads those pages directly. The [opt-in comparison](../../../tools/check/examples/compare-html-defaults/main.rs) also maps the built HTML and its stylesheet, expands the cascade at each viewport, and sends the resulting v1 model to the ordinary GPUI 0.3.0 drawing tool on macOS. Chrome never receives a screenshot or a model from dui as the reference for this test.

The [Rust check](../../../adapters/render-gpui/examples/decoration-thickness.rs) reads the expanded declarations, GPUI reports and both sets of PNGs. It checks five box rectangles across the cases, requires the same red decoration pixels in both pictures and measures each contiguous band of red rows. A pixel counts as red when its red channel exceeds green by more than 100. The glyphs are black on white. The separate RGB and alpha columns in the measurements count all exact differences across the page, including glyph antialiasing, without a tolerance. The normal comparison scores use the repository's neighborhood test.

## Scope of the result

The capture run used `8e2bf02b8b46fa99b7d9b3d85599fe566e3c7d63`. The verifier in `752417c30984682a72a077cae119e246f82fd58c` checked the same files. All 24 pairs had identical decoration masks and zero pixels outside the repository's comparison tolerance. Across complete pages, 2,007 to 2,052 pixels differed in RGB at each size. The maximum channel difference was 11 and there were no alpha differences. The captures are opaque.

The [directory reader](../../../crates/dui-lang-html/src/extraction.rs) has no single entry document. The [paint report](390/dui/from-font.png.json) retains the unproven directory-wide `rootFontSize`. The test checks that this is the only diagnostic and separately checks each page's explicit 16px root and each decorating element's computed font size in pixels. No tested width depends on a root-relative unit.

## Measurements

| Line in page order | Automatic width | Width from font |
| --- | ---: | ---: |
| Arial 48px | 4 | 3 |
| Arial 20px | 2 | 1 |
| Arial 64px | 6 | 4 |
| Times New Roman 48px | 4 | 2 |
| Unavailable family followed by Arial 48px | 4 | 3 |

Widths are device pixels at 1×. The two captures of each source case use 390 × 844 and 1440 × 920. The same measurements held at both sizes. Every page kept five 96px-tall boxes at y = 8, 104, 200, 296 and 392. They were 374px wide on mobile and 1,424px on desktop.

| Viewport | Chrome | GPUI | Measurements | Comparison |
| --- | --- | --- | --- | --- |
| 390 × 844 | [auto](390/chrome/auto.png) · [from-font](390/chrome/from-font.png) | [auto](390/dui/auto.png) · [from-font](390/dui/from-font.png) | [Rows and differences](390/measurements.csv) | [Pages](390/scores.json) · [Cells](390/cells.json) |
| 1440 × 920 | [auto](1440/chrome/auto.png) · [from-font](1440/chrome/from-font.png) | [auto](1440/dui/auto.png) · [from-font](1440/dui/from-font.png) | [Rows and differences](1440/measurements.csv) | [Pages](1440/scores.json) · [Cells](1440/cells.json) |

## Controls

- Removing `from-font` leaves [automatic sizing](390/chrome/absent.png). The change from `from-font` to automatic sizing affected 1,640 RGB pixels in Chrome and 1,639 in GPUI at each viewport. Removing `auto` alone should look identical to absence, so the [explicit auto](390/chrome/auto-overrides.png) test removes it over a [9px declaration](390/chrome/previous.png). Both renderers changed 3,979 pixels.
- A shorthand that omits thickness [resets it](390/chrome/reset.png). The longhand and shorthand can each win in source order. An important longhand survives a later ordinary shorthand. A missing variable takes its declared fallback. An invalid later value leaves the earlier valid declaration in effect.
- [Removing the line](390/chrome/no-line.png) leaves the text without red pixels. A thickness alone cannot create an underline.
- The generated [auto](../../../adapters/render-web/fixtures/specs/style.textDecorationThickness--auto.json) and [from-font](../../../adapters/render-web/fixtures/specs/style.textDecorationThickness--from-font.json) cells each require a visible difference from the opposite keyword. Their supplementary Chrome captures use the web renderer's model path. Only the built pages above serve as independent source references.
- Unavailable metric access and a measured font with no preferred width are distinguished by [unit tests](../../../adapters/render-gpui/src/decoration.rs). They exercise reporting and fallback logic. No missing-metrics screenshot is claimed. The images verify static horizontal underlines with the listed system fonts. They do not test a transparent window, other backends or every decoration pattern.

## Repeat on macOS

Run from the repository root with its dependencies installed, the system fonts above and `DUI_CHROME` pointing to the [recorded headless Chrome](browser.txt).

```sh
set -e
cargo build --locked -p dui
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models
npm --prefix adapters/render-web ci --ignore-scripts
npm --prefix adapters/render-web run generate
node adapters/render-web/dist/check.js --match '^(style.textDecorationThickness=|input.text-decoration=)'
export DUI_DRAW_BOXES=1
out=target/thickness
for w in 390 1440; do
  h=844
  if [ "$w" = 1440 ]; then h=920; fi
  cargo run --locked -p dui-check --example compare-html-defaults -- \
    --pages adapters/render-gpui/fixtures/decoration-thickness/pages.tsv \
    --width "$w" --height "$h" --out "$out/$w" --json "$out/$w/scores.json"
  cargo run --locked -q -p dui-check --example gpui-pictures -- \
    --filter style.textDecorationThickness--auto,style.textDecorationThickness--from-font,input.text-decoration-- \
    --width "$w" --height "$h" --out "$out/cell-$w" --json "$out/cell-$w/scores.json"
done
cargo run --locked --manifest-path adapters/render-gpui/Cargo.toml \
  --example decoration-thickness -- "$out"
```

The captured files are listed in the [SHA-256 manifest](sha256.txt).
