//! The `normal` keyword of the alignment properties.

use super::evidence::Decision;
use dui_core::source_model as sm;

/// CSS Align 3: `normal` is the initial value of `align-items`, `justify-content`
/// and `align-content` (css-property-values initial data). A winning `normal`
/// therefore states exactly the initial constraint — none — so the model
/// represents it as absent rather than rejecting the keyword. The self-alignment
/// properties (initial `auto`) and `justify-items` (initial `legacy`) are
/// deliberately excluded: their `normal` is not the initial state.
pub(super) fn derive_alignment_normal_decision(
    decision: Decision,
    property: sm::StyleProperty,
) -> Decision {
    use sm::StyleProperty as P;
    if !matches!(
        property,
        P::AlignItems | P::JustifyContent | P::AlignContent
    ) {
        return decision;
    }
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if matches!(
        &value,
        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("normal")
    ) {
        return Decision::Absent;
    }
    Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    }
}
