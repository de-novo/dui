//! Strokes on one side of their outline (`strokeAlignment` `-1` and `1`; Flutter
//! `BorderSide.strokeAlign`, SwiftUI `strokeBorder`). A stroke twice as wide, centered
//! on the outline, has the stroke inside as its part inside the fill area and the stroke
//! outside as the rest. The sibling draws that wide stroke, clipped to the outline for the
//! inside and masked by it for the outside.

use std::collections::BTreeMap;

use super::SvgWalk;
use super::stroke_apart;

/// How far a mask for the outside reaches, in user units on either side.
const REACH: f64 = 100_000.0;

/// Takes a stroke drawn on one side off the element and returns the sibling that draws it.
pub(super) fn split(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    dom_id: Option<&str>,
    walk: &mut SvgWalk,
) -> Option<String> {
    let side = attrs.remove("stroke-alignment")?;
    if !stroke_apart::stroked(attrs) {
        return None;
    }
    let issue = |walk: &mut SvgWalk, reason: String| {
        walk.issues.push(("strokeAlignment".into(), reason));
        None
    };
    if let Some(reason) = stroke_apart::refusal(tag, attrs) {
        return issue(walk, format!("a stroke on one side {reason}"));
    }
    let Some(id) = dom_id else {
        return issue(
            walk,
            "the element with a stroke on one side has no id".into(),
        );
    };
    let own = stroke_apart::own_transform(attrs);
    let geometry = stroke_apart::geometry(attrs);
    let rule = attrs
        .get("fill-rule")
        .map(|rule| format!(" clip-rule=\"{}\"", crate::xml_escape(rule)))
        .unwrap_or_default();
    let stroke = stroke_apart::take_stroke(attrs, 2.0);
    let shape = format!("<{tag}{geometry}");
    Some(match side.as_str() {
        "inner" => format!(
            "<g{own}><clipPath id=\"{id}--inside\">{shape}{rule}/></clipPath>\
             {shape} fill=\"none\"{stroke} clip-path=\"url(#{id}--inside)\"/></g>"
        ),
        _ => format!(
            "<g{own}><mask id=\"{id}--outside\" maskUnits=\"userSpaceOnUse\" x=\"-{REACH}\" \
             y=\"-{REACH}\" width=\"{}\" height=\"{}\"><rect x=\"-{REACH}\" y=\"-{REACH}\" \
             width=\"{}\" height=\"{}\" fill=\"white\"/>{shape} fill=\"black\"{}/></mask>\
             {shape} fill=\"none\"{stroke} mask=\"url(#{id}--outside)\"/></g>",
            2.0 * REACH,
            2.0 * REACH,
            2.0 * REACH,
            2.0 * REACH,
            rule.replace("clip-rule", "fill-rule"),
        ),
    })
}
