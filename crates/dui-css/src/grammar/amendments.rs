//! Property and type grammars the machine-readable extraction lacks or has in an outdated form.

use crate::property_values;

/// Productions whose machine-readable extraction is missing or superseded by a
/// later specification level. CSS Masking 1 Appendix A defines the four deprecated
/// `clip` rect sides as `<length> | auto`; the function grammar refers to `<top>`,
/// `<right>`, `<bottom>` and `<left>` without extractable productions. These names
/// are not used by any other extracted production. Entries here take precedence
/// over the extracted data because each is the production the current specification
/// text actually defines.
pub(super) fn prose_completed_type_grammar(name: &str) -> Option<&'static str> {
    match name {
        // <https://drafts.csswg.org/css-masking-1/#funcdef-clip-rect>
        "top" | "right" | "bottom" | "left" => Some("<length> | auto"),
        // CSS Images 4 §3.2.2: "This level extends the <radial-size> options to
        // include the additions from the circle() and ellipse() <basic-shape>
        // values", replacing the level-3 production the extraction carries. A
        // single <length-percentage> radius is therefore valid, and percentages
        // resolve per level 4 (circle: against the scaled diagonal) or, for
        // basic shapes, against the reference box per CSS Shapes 1 §3.
        // <https://drafts.csswg.org/css-images-4/#radial-size>
        "radial-size" => Some("<radial-extent>{1,2} | <length-percentage [0,∞]>{1,2}"),
        // CSS Shapes 1 §3.2: the basic-shape rect() is a different function from the
        // deprecated comma-separated clip rect() the extraction's one-entry-per-name
        // functions table carries, so the <rect()> reference inside <basic-shape-rect>
        // resolves to the wrong production. Inline the shapes production here: four
        // space-separated length-percentage or auto edges plus the optional round
        // clause. <https://drafts.csswg.org/css-shapes-1/#funcdef-basic-shape-rect>
        "basic-shape-rect" => Some(
            "<inset()> | rect( [ <length-percentage> | auto ]{4} [ round <'border-radius'> ]? ) | <xywh()>",
        ),
        _ => None,
    }
}

/// Function grammars a later specification level replaces. The extraction keeps one entry
/// per function name and has the level 1 text for these.
pub(super) fn superseded_function_grammar(name: &str) -> Option<&'static str> {
    match name {
        // CSS Transforms 2 §12: the scale functions also take percentages.
        // <https://drafts.csswg.org/css-transforms-2/#transform-functions>
        "scale()" => Some("scale( [ <number> | <percentage> ]#{1,2} )"),
        "scaleX()" => Some("scaleX( [ <number> | <percentage> ] )"),
        "scaleY()" => Some("scaleY( [ <number> | <percentage> ] )"),
        _ => None,
    }
}

/// Browser-valid legacy keywords the webref grammars do not merge from their extending
/// specifications. Each entry cites its spec fact; this is data, not a per-value
/// workaround. Applies wherever a property grammar is resolved, including `<'property'>`
/// references inside other grammars.
fn legacy_keyword_overlay(css_property: &str) -> Option<&'static str> {
    match css_property {
        // Compat Standard §3.4.5 keyword mappings: -webkit-box and -webkit-flex map to
        // flex, -webkit-inline-box and -webkit-inline-flex map to inline-flex.
        // <https://compat.spec.whatwg.org/#css-keyword-mappings>
        "display" => Some("-webkit-box | -webkit-flex | -webkit-inline-box | -webkit-inline-flex"),
        // CSS Overflow 3 §3 "The overflow properties": "User agents must also support
        // the overlay keyword as a legacy value alias of auto." The requirement is
        // prose-only, so the machine-readable grammar omits it.
        // <https://drafts.csswg.org/css-overflow-3/#overflow-properties>
        "overflow-x" | "overflow-y" | "overflow-inline" | "overflow-block" => Some("overlay"),
        // CSS Text 4 §7.5: "For legacy reasons, UAs must also support the alternate
        // keyword distribute which must compute to inter-character".
        // <https://drafts.csswg.org/css-text-4/#text-justify-property>
        "text-justify" => Some("distribute"),
        // CSS Writing Modes 4 §3.1.1: "UAs must support these SVG1.1 values for the
        // writing-mode property in SVG and should support them in CSS" (and Chrome does);
        // they compute to horizontal-tb or vertical-rl.
        // <https://drafts.csswg.org/css-writing-modes-4/#svg-writing-mode>
        "writing-mode" => Some("lr | lr-tb | rl | rl-tb | tb | tb-rl"),
        _ => None,
    }
}

/// The property's own grammar, with legacy additions and the explicit component
/// grammars of the overlapping position setters. Parse-time validation never follows
/// legacy aliases: engines keep accepting the legacy value spaces of prefixed forms
/// (for example `-webkit-mask-composite: source-in`, which the standardized
/// `mask-composite` grammar rejects), so an alias-derived grammar cannot prove a
/// declaration invalid.
pub(super) fn overlaid_property_grammar(
    css_property: &str,
) -> Option<std::borrow::Cow<'static, str>> {
    // Blink's overlapping origin setters each consume one component, while
    // mask axes accept a layer list just like the corresponding background axis.
    let extracted = match css_property {
        "-webkit-perspective-origin-x" => "left | center | right | <length-percentage>",
        "-webkit-perspective-origin-y" => "top | center | bottom | <length-percentage>",
        "-webkit-mask-position-x" => {
            property_values::direct_property_grammar("background-position-x")?
        }
        "-webkit-mask-position-y" => {
            property_values::direct_property_grammar("background-position-y")?
        }
        _ => property_values::direct_property_grammar(css_property)?,
    };
    // SVG 2 §13.2 defines the paint grammar used by its fill and stroke properties:
    // <https://www.w3.org/TR/SVG/latest/painting.html#SpecifyingPaint>. The extracted
    // `<paint>` type instead comes from the incomplete CSS Fill and Stroke draft
    // (`none | <image> | <svg-paint>`), whose own text says the SVG2 paint section still
    // needs to be incorporated. Composing those two different definitions would reject
    // the solid-color and paint-server forms SVG 2 assigns to these properties, so use
    // the grammar from the same specification as the property definition.
    let svg2_paint = "none | <color> | <url> [none | <color>]? | context-fill | context-stroke";
    let base = if matches!(css_property, "fill" | "stroke") && extracted == "<paint>" {
        std::borrow::Cow::Borrowed(svg2_paint)
    } else {
        std::borrow::Cow::Borrowed(extracted)
    };
    if let Some(extra) = legacy_keyword_overlay(css_property) {
        Some(std::borrow::Cow::Owned(format!("{base} | {extra}")))
    } else {
        Some(base)
    }
}
