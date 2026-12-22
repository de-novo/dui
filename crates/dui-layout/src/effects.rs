//! Paint effects that still change which box contains positioned descendants.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// Whether a filter other than `none` applies. Such a box contains absolutely and fixed
/// positioned descendants (Filter Effects 1 §5), as a transformed box does. An unresolved
/// filter is not a proof either way and is tracked as an unresolved value.
pub(crate) fn filtered(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    matches!(
        values.get(&sm::StyleProperty::Filter),
        Some(sm::StyleValue::Filters { operations }) if !operations.is_empty()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_listed_filter_contains_positioned_boxes() {
        let with = |operations| {
            BTreeMap::from([(
                sm::StyleProperty::Filter,
                sm::StyleValue::Filters { operations },
            )])
        };
        assert!(!filtered(&BTreeMap::new()));
        assert!(!filtered(&with(vec![])));
        assert!(filtered(&with(vec![sm::FilterOperation::Grayscale {
            amount: 1.0
        }])));
    }
}
