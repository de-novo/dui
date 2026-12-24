//! Variation axes composed from weight, width, style and `font-variation-settings`.

use super::composition::Composition;
use super::features::{FontScalar, FontScalarInheritance};
use super::states::FontInputState;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

type Axes = Composition<(f64, sm::FontVariationAxisOrigin)>;

/// An unresolved font-weight, font-style or font-size scalar already degrades measurement
/// through its own declaration. The axis is only its projection, so it stays absent instead
/// of double-poisoning the element and every descendant inheriting the scalar.
pub(super) fn compose_font_variation_axes(
    element: &sm::Element,
    states: &[BTreeMap<&'static str, FontInputState>],
    element_index: usize,
    scalars: &FontScalarInheritance,
) -> Option<(sm::StyleValue, sm::StyleSource)> {
    use sm::FontVariationAxisOrigin::FontMatching;
    let state = states.get(element_index)?;
    let mut axes = Axes::new("font variation axes");
    if let FontScalar::Value(weight, from) = &scalars.weight {
        axes.insert([("wght".to_owned(), (*weight, FontMatching))], from);
    }
    if let Some(input) = state.get("font-width") {
        add_axis_input(&mut axes, "font-width", input, scalars);
    }
    if let FontScalar::Value(true, from) = &scalars.italic {
        axes.insert([("ital".to_owned(), (1.0, FontMatching))], from);
    }
    for css_property in ["font-optical-sizing", "font-variation-settings"] {
        if let Some(input) = state.get(css_property) {
            add_axis_input(&mut axes, css_property, input, scalars);
        }
    }
    axes.finish(element, |entries| sm::StyleValue::FontVariationAxes {
        axes: entries
            .into_iter()
            .map(|(tag, (value, origin))| sm::FontVariationAxis { tag, value, origin })
            .collect(),
    })
}

fn add_axis_input(
    axes: &mut Axes,
    css_property: &str,
    input: &FontInputState,
    scalars: &FontScalarInheritance,
) {
    let (value, from) = match input {
        FontInputState::Value { value, from } => (value, from),
        FontInputState::Unresolved { reason, from } => {
            axes.unresolved(reason.clone(), from.clone());
            return;
        }
    };
    let keyword = if let sm::StyleValue::Keyword { value } = value {
        Some(value.as_str())
    } else {
        None
    };
    match (css_property, keyword) {
        ("font-optical-sizing", Some("none")) | ("font-variation-settings", Some("normal")) => {}
        ("font-optical-sizing", Some("auto")) => {
            if let FontScalar::Value(size, _) = &scalars.font_size_px {
                let optical = (*size, sm::FontVariationAxisOrigin::OpticalSizing);
                axes.insert([("opsz".to_owned(), optical)], from);
            }
        }
        ("font-optical-sizing", _) => axes.reject(
            css_property,
            "the input value is not `auto` or `none`",
            from,
        ),
        _ => {
            if let sm::StyleValue::FontVariationAxes { axes: given } = value {
                let given = given
                    .iter()
                    .map(|axis| (axis.tag.clone(), (axis.value, axis.origin)));
                axes.insert(given, from);
            } else if css_property == "font-width" {
                axes.reject(
                    css_property,
                    "the input value is not a resolved width axis",
                    from,
                );
            } else {
                axes.reject(
                    css_property,
                    "the input value is not a resolved axis map or `normal`",
                    from,
                );
            }
        }
    }
}
