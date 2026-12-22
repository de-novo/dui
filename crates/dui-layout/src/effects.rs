//! Paint effects that still change which box contains positioned descendants.

use dui_core::source_model as sm;

/// Whether a filter or backdrop filter other than `none` applies. Such a box contains
/// absolutely and fixed positioned descendants (Filter Effects 1 §5 and Filter Effects 2
/// §backdrop-filter), as a transformed box does. The caller exempts the document root.
/// A declared value dui could not read, such as a `url()` reference or a filter function
/// it does not model, is still not `none`, so it holds them too. A value that still
/// depends on `var()` is no proof either way and is tracked as an unresolved value.
///
/// `values` are the computed values of the box, `unresolved` its winning declarations that
/// layout could not resolve.
pub(crate) fn filtered(values: &Values, unresolved: &Values) -> bool {
    [sm::StyleProperty::Filter, sm::StyleProperty::BackdropBlur]
        .into_iter()
        .any(|property| {
            values
                .get(&property)
                .or_else(|| unresolved.get(&property))
                .is_some_and(not_none)
        })
}

type Values = std::collections::BTreeMap<sm::StyleProperty, sm::StyleValue>;

fn not_none(value: &sm::StyleValue) -> bool {
    if let sm::StyleValue::Filters { operations } = value {
        return !operations.is_empty();
    }
    if let sm::StyleValue::Keyword { value } = value {
        return !value.eq_ignore_ascii_case("none");
    }
    if let sm::StyleValue::Unresolved { text, .. } = value {
        let text = text.trim();
        return !text.is_empty() && !text.eq_ignore_ascii_case("none") && !text.contains("var(");
    }
    // `backdrop-filter: blur(<length>)` is kept as its radius.
    matches!(value, sm::StyleValue::Length { .. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ComputedStyle;

    fn holds(style: &ComputedStyle) -> bool {
        filtered(&style.values, &style.unresolved_values)
    }
    use std::collections::BTreeMap;

    fn style(property: sm::StyleProperty, value: sm::StyleValue) -> ComputedStyle {
        ComputedStyle {
            values: BTreeMap::from([(property, value)]),
            ..ComputedStyle::default()
        }
    }

    fn unresolved(property: sm::StyleProperty, text: &str) -> ComputedStyle {
        ComputedStyle {
            unresolved_values: BTreeMap::from([(
                property,
                sm::StyleValue::Unresolved {
                    text: text.to_owned(),
                    reason: "not modeled".to_owned(),
                    refinement: None,
                },
            )]),
            ..ComputedStyle::default()
        }
    }

    #[test]
    fn only_a_listed_filter_contains_positioned_boxes() {
        let with = |operations| {
            style(
                sm::StyleProperty::Filter,
                sm::StyleValue::Filters { operations },
            )
        };
        assert!(!holds(&ComputedStyle::default()));
        assert!(!holds(&with(vec![])));
        assert!(holds(&with(vec![sm::FilterOperation::Grayscale {
            amount: 1.0
        }])));
    }

    #[test]
    fn backdrop_filters_and_unread_filters_contain_positioned_boxes() {
        let blur = sm::StyleValue::Length {
            value: 1.0,
            unit: sm::LengthUnit::Px,
        };
        assert!(holds(&style(sm::StyleProperty::BackdropBlur, blur)));
        let none = sm::StyleValue::Keyword {
            value: "none".to_owned(),
        };
        assert!(!holds(&style(sm::StyleProperty::BackdropBlur, none)));
        assert!(holds(&unresolved(sm::StyleProperty::Filter, "url(#x)")));
        assert!(holds(&unresolved(
            sm::StyleProperty::BackdropBlur,
            "grayscale(1)"
        )));
        assert!(!holds(&unresolved(sm::StyleProperty::Filter, "var(--f)")));
        assert!(!holds(&unresolved(sm::StyleProperty::Filter, "none")));
    }
}
