//! The offset path of an element inside a drawing: its user space moves along the path before
//! its own transform applies (CSS Transforms 2 §6, CSS Motion Path 1), as an `<animateMotion>`
//! moves it. The transform goes in front of the element's `transform` attribute.

use super::{SvgElement, SvgWalk, last, typed};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The offset properties by the names of their declarations.
const PROPERTIES: [(&str, sm::StyleProperty); 6] = [
    ("offsetPath", sm::StyleProperty::OffsetPath),
    ("offsetDistance", sm::StyleProperty::OffsetDistance),
    ("offsetRotateMode", sm::StyleProperty::OffsetRotateMode),
    ("offsetRotateAngle", sm::StyleProperty::OffsetRotateAngle),
    ("offsetAnchorX", sm::StyleProperty::OffsetAnchorX),
    ("offsetAnchorY", sm::StyleProperty::OffsetAnchorY),
];

/// Whether the transform origin is that of SVG, `0 0`, around which the offset is drawn here.
fn origin_is_zero(element: &SvgElement<'_>) -> bool {
    ["transformOriginX", "transformOriginY"].iter().all(|name| {
        match last(element.declarations, name).and_then(typed) {
            None => true,
            Some(sm::StyleValue::Length { value, .. }) => value == 0.0,
            Some(_) => false,
        }
    })
}

/// Puts the offset transform of the element in front of its transform attribute.
pub(crate) fn apply(
    element: SvgElement<'_>,
    walk: &mut SvgWalk,
    attrs: &mut BTreeMap<String, String>,
) {
    if element.depth == 0 || matches!(element.tag, "linearGradient" | "radialGradient" | "pattern")
    {
        return;
    }
    let values: BTreeMap<sm::StyleProperty, sm::StyleValue> = (PROPERTIES.iter())
        .filter_map(|(name, property)| Some((*property, typed(last(element.declarations, name)?)?)))
        .collect();
    if !values.contains_key(&sm::StyleProperty::OffsetPath) {
        return;
    }
    if !origin_is_zero(&element) {
        walk.issues.push((
            "offsetPath".into(),
            "an offset around a transform origin of its own is not drawn".into(),
        ));
        return;
    }
    let env = element.env;
    let lengths = |value: &sm::StyleValue, basis: f64| match value {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Percent,
        } => Some(value / 100.0 * basis),
        sm::StyleValue::Length { value, unit } => dui_layout::paint_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            dui_layout::Size2 {
                width: env.width.into(),
                height: env.height.into(),
            },
            env.root_font_size.into(),
            env.font_scale.into(),
            Some(element.font_size),
        ),
        _ => None,
    };
    match dui_layout::svg_offset_transform(&values, &lengths) {
        Ok(None) => {}
        Ok(Some([a, b, c, d, e, f])) => {
            let offset = format!("matrix({a} {b} {c} {d} {e} {f})");
            let transform = match attrs.remove("transform") {
                Some(own) => format!("{offset} {own}"),
                None => offset,
            };
            attrs.insert("transform".into(), transform);
        }
        Err(reason) => walk.issues.push(("offsetPath".into(), reason)),
    }
}
