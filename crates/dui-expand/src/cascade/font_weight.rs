//! Font weight keywords, `bolder` and `lighter` included.

use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, singleton};
use crate::options::Viewport;
use dui_core::source_model as sm;

fn relative_font_weight(inherited: f64, bolder: bool) -> f64 {
    if bolder {
        match inherited {
            w if w < 100.0 => 400.0,
            w if w < 350.0 => 400.0,
            w if w < 550.0 => 700.0,
            w if w < 750.0 => 900.0,
            w if w < 900.0 => 900.0,
            w => w,
        }
    } else {
        match inherited {
            w if w < 100.0 => w,
            w if w < 350.0 => 100.0,
            w if w < 550.0 => 100.0,
            w if w < 750.0 => 400.0,
            w if w < 900.0 => 700.0,
            _ => 700.0,
        }
    }
}

fn inherited_font_weight(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    depth: usize,
) -> Option<f64> {
    if depth > 32 {
        return None;
    }
    let parent = tree.element(element).parent;
    let fallback = move |depth: usize| {
        parent.map_or(Some(400.0), |parent| {
            inherited_font_weight(table, tree, parent, viewport, color_scheme, depth + 1)
        })
    };
    let rule_ids = exact_rule_ids(table, tree.table_identity, "font-weight");
    let set = sm::BuiltCssCandidateSet {
        id: "inherited-font-weight".into(),
        rule_ids: rule_ids.iter().cloned().collect(),
    };
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &set.rule_ids,
        &singleton("font-weight"),
        None,
        None,
        None,
    );
    let Decision::Winner { value, .. } = decision else {
        return fallback(depth);
    };
    match value {
        sm::StyleValue::Number { value } => Some(value),
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("normal") => {
            Some(400.0)
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("bold") => Some(700.0),
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("bolder") => {
            fallback(depth).map(|inherited| relative_font_weight(inherited, true))
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("lighter") => {
            fallback(depth).map(|inherited| relative_font_weight(inherited, false))
        }
        sm::StyleValue::Keyword { ref value }
            if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") =>
        {
            fallback(depth)
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("initial") => {
            Some(400.0)
        }
        _ => fallback(depth),
    }
}

pub(super) fn absolute_font_weight_number(keyword: &str) -> Option<f64> {
    if keyword.eq_ignore_ascii_case("normal") {
        Some(400.0)
    } else if keyword.eq_ignore_ascii_case("bold") {
        Some(700.0)
    } else {
        None
    }
}

pub(super) fn resolve_font_weight_keywords(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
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
    let sm::StyleValue::Keyword { value: keyword } = &value else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    let resolved = if let Some(value) = absolute_font_weight_number(keyword) {
        Some(value)
    } else if keyword.eq_ignore_ascii_case("bolder") || keyword.eq_ignore_ascii_case("lighter") {
        tree.element(element)
            .parent
            .and_then(|parent| {
                inherited_font_weight(table, tree, parent, viewport, color_scheme, 0)
            })
            .map(|inherited| {
                relative_font_weight(inherited, keyword.eq_ignore_ascii_case("bolder"))
            })
    } else {
        None
    };
    if let Some(value) = resolved {
        Decision::Winner {
            value: sm::StyleValue::Number { value },
            from,
            rule_id,
            declaration_css_property,
        }
    } else {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        }
    }
}
