//! Text decoration lines propagated from ancestors.

use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, singleton};
use super::substitution::resolve_custom_properties;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;

fn text_decoration_none() -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: "none".into(),
    }
}

fn computed_text_decoration_line(
    ctx: ElementCascadeCtx<'_>,
    depth: usize,
) -> Option<sm::StyleValue> {
    if depth > 32 {
        return None;
    }
    let css_property = "text-decoration-line";
    let property = sm::StyleProperty::TextDecorationLine;
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, css_property);
    let decision = if rule_ids.is_empty() {
        Decision::Absent
    } else {
        let set = sm::BuiltCssCandidateSet {
            id: "text-decoration-computed-candidates".into(),
            rule_ids: rule_ids.iter().cloned().collect(),
        };
        decide_simple(
            ctx,
            &set.rule_ids,
            &singleton(css_property),
            None,
            None,
            None,
        )
    };
    let decision = resolve_custom_properties(decision, property, &singleton(css_property), ctx);
    match decision {
        Decision::Absent => Some(text_decoration_none()),
        Decision::Unresolved { .. } => None,
        Decision::Winner { value, .. } => match value {
            sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("inherit") => {
                ctx.tree.element(ctx.element).parent.map_or_else(
                    || Some(text_decoration_none()),
                    |parent| computed_text_decoration_line(ctx.at(parent), depth + 1),
                )
            }
            sm::StyleValue::Keyword { ref value }
                if value.eq_ignore_ascii_case("initial") || value.eq_ignore_ascii_case("unset") =>
            {
                Some(text_decoration_none())
            }
            sm::StyleValue::Keyword { ref value }
                if value.eq_ignore_ascii_case("revert")
                    || value.eq_ignore_ascii_case("revert-layer") =>
            {
                None
            }
            value if accepts_style_value(property, &value) => Some(value),
            _ => None,
        },
    }
}

pub(super) fn resolve_text_decoration_inherit(
    decision: Decision,
    ctx: ElementCascadeCtx<'_>,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if !matches!(&value, sm::StyleValue::Keyword { value: keyword } if keyword.eq_ignore_ascii_case("inherit"))
    {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let inherited = ctx.tree.element(ctx.element).parent.map_or_else(
        || Some(text_decoration_none()),
        |parent| computed_text_decoration_line(ctx.at(parent), 0),
    );
    if let Some(value) = inherited {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        }
    } else {
        let reason = "text-decoration-line inherit requires the parent's computed value".to_owned();
        Decision::Unresolved {
            reason: reason.clone(),
            reasons: vec![reason],
            winner_from: None,
        }
    }
}
