//! Forms a browser may accept although no standard grammar lists them.

use super::matcher::strict_grammar_matches;
use super::tokens::Cv;

/// Forms a browser may accept even though the machine-readable standard grammar does
/// not require them. These alternatives only weaken Invalid to Unknown.
pub(super) fn unproven_alternative_matches(css_property: &str, tokens: &[Cv]) -> bool {
    // CSS Masking 1 Appendix A requires comma-separated legacy rect() arguments but
    // says user agents may also support separation without commas (not a mixture).
    // Since that support is optional, a space-separated match is not standard-valid,
    // but the declaration cannot be proven to drop.
    if css_property == "clip" && strict_grammar_matches("rect( [ <length> | auto ]{4} )", tokens) {
        return true;
    }
    // SVG 2 geometry properties are defined as <length-percentage>, while Blink and
    // WebKit also accept unitless numbers for this property class (w3c/csswg-drafts
    // issue 3057, public-svg-issues 2018-08-27). The extension is not standardized,
    // so it cannot be Valid; because those engines do not drop it, it is not a
    // browser-independent proof of Invalid either.
    if matches!(css_property, "cx" | "cy" | "r" | "rx" | "ry" | "x" | "y")
        && matches!(tokens, [Cv::Number { .. }])
    {
        return true;
    }
    // The SVG 2 draft gives `d` as `none | <string>`; engines take the path in the
    // `path()` function of CSS Shapes instead.
    // <https://w3c.github.io/svgwg/svg2-draft/paths.html#DProperty>
    if css_property == "d" && strict_grammar_matches("path( <string> )", tokens) {
        return true;
    }
    // CSS Anchor Positioning 1 §6.4: "User agents may recognize anchors-valid
    // and anchors-visible as legacy value aliases of anchor-valid and
    // anchor-visible (but are not required to)." The plural spellings parse in
    // engines but are not part of the standard grammar, so a match is unproven.
    // <https://drafts.csswg.org/css-anchor-position-1/#position-visibility>
    if css_property == "position-visibility"
        && strict_grammar_matches(
            "always | [ [anchor-valid | anchors-valid] || [anchor-visible | anchors-visible] || no-overflow ]",
            tokens,
        )
    {
        return true;
    }
    // Keywords engines keep accepting for legacy content although no standard
    // grammar lists them for the property:
    // - zoom: normal is the IE-era alias of 1 every shipping engine still
    //   parses, and the CSS Working Group resolved on 2026-06-17 to add it to
    //   CSS Viewport computing to 1 (w3c/csswg-drafts#10270); the published
    //   draft grammars only the numeric forms. The reset keyword is not here:
    //   Blink removed it in 2017, WebKit in 2024 (WebKit PR 34402) and no
    //   current engine parses it, so it stays invalid.
    //   <https://drafts.csswg.org/css-viewport/#zoom-property>
    // - baseline-shift: SVG 1.1 §10.9.2 defined a baseline keyword for this
    //   property; CSS Inline 3 replaced it with the initial value 0, while SVG
    //   content in engines still parses it.
    // - dominant-baseline/alignment-baseline: CSS Inline 3 §4.2.2.1 documents
    //   text-before-edge/text-after-edge as legacy SVG aliases of text-top and
    //   text-bottom that implementations may support, and SVG 1.1 §10.9.1
    //   defined both keywords for dominant-baseline itself.
    //   <https://drafts.csswg.org/css-inline-3/#legacy-values-for-svg>
    let engine_legacy_keywords: &[&str] = match css_property {
        "zoom" => &["normal"],
        "baseline-shift" => &["baseline"],
        "dominant-baseline" | "alignment-baseline" => &["text-before-edge", "text-after-edge"],
        _ => &[],
    };
    matches!(tokens, [Cv::Ident(keyword)]
        if engine_legacy_keywords
            .iter()
            .any(|legacy| keyword.eq_ignore_ascii_case(legacy)))
}
