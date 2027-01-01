//! Bounded CSS cascade-environment and value evaluation primitives.

mod calc;
mod font;
mod list;
mod media;
mod shadow;
mod vars;

pub use calc::{
    CalcParser, CalcToken, CalcValue, calc_add, calc_length, calc_multiply_or_divide, calc_tokens,
    calc_value, convert_length_unit, length_operand, numeric_calc,
};
pub use font::{
    FontShorthand, font_family_value, font_size_token, font_weight_token, parse_font_shorthand,
    valid_font_family, valid_font_family_list,
};
pub use list::split_top_level;
pub use media::{
    color_scheme_condition, media_length_px, media_limit_matches, merge_width_condition,
    width_condition, width_query,
};
pub use shadow::{
    canonical_length, parse_box_shadow, resolve_shadow_vars, shadow_color, shadow_length,
    text_shadow,
};
pub use vars::{
    EmbeddedVarResolution, find_var_call, push_css_piece, resolve_embedded_var_parts,
    resolve_embedded_vars, resolved_value_text, resolved_var, split_var_argument, split_var_inner,
    var_arguments,
};

use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

pub fn model_length<'a>(
    property: P,
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<V> {
    let raw = resolved_value_text(raw.trim(), vars);
    if property == P::WordSpacing {
        return crate::value::word_spacing(raw);
    }
    if raw.starts_with("calc(") || raw.starts_with("min(") || raw.starts_with("max(") {
        if property == P::LineHeight
            && let Some(value) = numeric_calc(raw).filter(|v| *v >= 0.)
        {
            return Some(V::Number { value });
        }
        let length = calc_length(raw, vars)?;
        return Some(V::Length {
            value: length.value,
            unit: length.unit,
        });
    }
    if property == P::LineHeight
        && let Ok(value) = raw.parse::<f64>()
        && value.is_finite()
        && value >= 0.
    {
        return Some(V::Number { value });
    }
    crate::value::length(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model as m;

    #[test]
    fn resolved_word_spacing_keeps_percentages() {
        let vars = BTreeMap::from([("--gap", Some("25%"))]);
        assert_eq!(
            model_length(P::WordSpacing, "var(--gap)", &vars),
            Some(V::Length {
                value: 25.0,
                unit: m::LengthUnit::Percent
            })
        );
        assert!(model_length(P::WordSpacing, "calc(25% + 1px)", &vars).is_some());
        assert!(model_length(P::WordSpacing, "calc(2px + 1px)", &vars).is_some());
    }

    fn length_unit(raw: &str) -> Option<(f64, m::LengthUnit)> {
        match calc_value(raw, &BTreeMap::new())? {
            CalcValue::Length(length) => Some((length.value, length.unit)),
            CalcValue::Number(_) => None,
        }
    }

    #[test]
    fn calc_parses_font_relative_units() {
        assert_eq!(
            length_unit("calc(2ch + 3ch)"),
            Some((5.0, m::LengthUnit::Ch))
        );
        assert_eq!(length_unit("calc(2ex * 3)"), Some((6.0, m::LengthUnit::Ex)));
        assert_eq!(
            length_unit("min(4cap, 2cap)"),
            Some((2.0, m::LengthUnit::Cap))
        );
        assert_eq!(length_unit("max(4ic, 2ic)"), Some((4.0, m::LengthUnit::Ic)));
        assert_eq!(
            length_unit("clamp(1lh, 2lh, 3lh)"),
            Some((2.0, m::LengthUnit::Lh))
        );
        assert_eq!(
            length_unit("calc(1rlh + 1rlh)"),
            Some((2.0, m::LengthUnit::Rlh))
        );
        // The root units are not mistaken for their element-relative suffixes.
        for (text, unit) in [
            ("calc(1rex + 1rex)", m::LengthUnit::Rex),
            ("calc(1rch + 1rch)", m::LengthUnit::Rch),
            ("calc(1rcap + 1rcap)", m::LengthUnit::Rcap),
            ("calc(1ric + 1ric)", m::LengthUnit::Ric),
        ] {
            assert_eq!(length_unit(text), Some((2.0, unit)), "{text}");
        }
    }

    #[test]
    fn mixed_root_and_absolute_units_wait_for_the_document() {
        for text in ["calc(1rem + 2px)", "calc(2px + 1rem)", "max(1rem, 2px)"] {
            assert!(calc_value(text, &BTreeMap::new()).is_none(), "{text}");
            assert!(
                matches!(
                    crate::value::length(text),
                    Some(m::StyleValue::LengthExpression { .. })
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn calc_keeps_incommensurate_font_units_unresolved() {
        assert!(calc_value("calc(1ch + 1ex)", &BTreeMap::new()).is_none());
        assert!(calc_value("min(1ch, 1px)", &BTreeMap::new()).is_none());
    }

    #[test]
    fn calc_simplifies_nested_percentage_products_and_division() {
        assert_eq!(
            length_unit("calc(calc(1 / 2 * 100%) * -1)"),
            Some((-50.0, m::LengthUnit::Percent))
        );
        assert_eq!(
            length_unit("calc(100% / 2)"),
            Some((50.0, m::LengthUnit::Percent))
        );
        assert_eq!(
            length_unit("calc(.25rem * -52)"),
            Some((-13.0, m::LengthUnit::Rem))
        );
        assert_eq!(
            length_unit("calc(.25rem / .5)"),
            Some((0.5, m::LengthUnit::Rem))
        );
    }

    #[test]
    fn calc_keeps_unknown_percentage_bases_symbolic() {
        assert_eq!(
            length_unit("calc(25% + 25%)"),
            Some((50.0, m::LengthUnit::Percent))
        );
        assert!(calc_value("calc(-50% - 2px)", &BTreeMap::new()).is_none());
    }
}
