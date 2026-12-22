//! `clip-path` and the properties decided together with it.

use super::css_wide::resolve_css_wide_keyword_before_mapping;
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, singleton};
use super::substitution::resolve_custom_properties;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// `clip-path: none` and the legacy `clip: auto` are the initial values of their
/// properties and create no clip at all, exactly like an absent declaration
/// (CSS Masking 1 §5.1, CSS 2 §11.1.2). Extraction types the keyword directly while
/// older or substituted evidence can keep it as unresolved text.
pub(super) fn initial_clip_absent_decision(decision: Decision) -> Decision {
    let Decision::Winner {
        value,
        declaration_css_property,
        ..
    } = &decision
    else {
        return decision;
    };
    let none_keyword = match declaration_css_property.as_str() {
        "clip-path" => "none",
        "clip" => "auto",
        _ => return decision,
    };
    let none = matches!(
        value,
        sm::StyleValue::Unresolved { text, .. }
            if text.trim().eq_ignore_ascii_case(none_keyword)
    ) || matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case(none_keyword)
    );
    if none { Decision::Absent } else { decision }
}

/// Cascade decision for one independent clipping CSS property evaluated on its own, so
/// the legacy clip rectangle can intersect the clip-path shape regardless of which
/// declaration the expansion happened to read for the model property.
pub(super) fn independent_clip_related_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    css_property: &str,
    model_property: sm::StyleProperty,
) -> Decision {
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    if rule_ids.is_empty() {
        return Decision::Absent;
    }
    let properties = singleton(css_property);
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    );
    let decision = resolve_custom_properties(
        decision,
        model_property,
        &properties,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        model_property,
        css_property,
        &properties,
        None,
        &rule_ids,
        None,
        Some(rule_ids.identity),
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    initial_clip_absent_decision(decision)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LegacyClipApplicability {
    Applies,
    DoesNotApply,
    Unknown,
}

/// CSS 2 §11.1.2: the legacy clip property applies only to absolutely positioned
/// elements. In CSS 2 terminology absolutely positioned covers `absolute` and `fixed`;
/// `static` (including an absent winner, the initial value), `relative` and `sticky`
/// never apply it. An unproven position winner leaves applicability unknown.
pub(super) fn legacy_clip_applicability(position: &Decision) -> LegacyClipApplicability {
    match position {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => match value.as_str() {
            "absolute" | "fixed" => LegacyClipApplicability::Applies,
            "static" | "relative" | "sticky" => LegacyClipApplicability::DoesNotApply,
            _ => LegacyClipApplicability::Unknown,
        },
        Decision::Winner {
            value: sm::StyleValue::Unresolved { .. },
            ..
        } => LegacyClipApplicability::Unknown,
        Decision::Winner { .. } => LegacyClipApplicability::Unknown,
        Decision::Absent => LegacyClipApplicability::DoesNotApply,
        Decision::Unresolved { .. } => LegacyClipApplicability::Unknown,
    }
}

/// Compose the clip-path winner with the legacy clip winner. Both properties clip the
/// same element, so the composed value is the intersection, which the model represents
/// as the concatenated clip list. The legacy rectangle contributes only when the element
/// is proven absolutely positioned; when that proof is missing the composition cannot
/// drop the rectangle silently, so the whole clip stays unresolved. An unrepresentable
/// or unresolved winner keeps the composed clip explicitly unresolved for the same
/// reason: applying only the proven part would paint content the reference engine clips.
pub(super) fn compose_clip_decisions(
    clip_path: Decision,
    legacy: Decision,
    applicability: LegacyClipApplicability,
) -> Decision {
    for decision in [&clip_path, &legacy] {
        if let Decision::Unresolved { .. } = decision {
            return (*decision).clone();
        }
    }
    for decision in [&clip_path, &legacy] {
        if let Decision::Winner {
            value: sm::StyleValue::Unresolved { .. },
            ..
        } = decision
        {
            return (*decision).clone();
        }
    }
    let legacy = match applicability {
        LegacyClipApplicability::Applies => legacy,
        LegacyClipApplicability::DoesNotApply => Decision::Absent,
        LegacyClipApplicability::Unknown => {
            if let Decision::Winner {
                value: sm::StyleValue::ClipShape { .. },
                from,
                ..
            } = &legacy
            {
                let reason = "legacy clip applies only to absolutely positioned elements and the element's position winner is unproven".to_owned();
                return Decision::Unresolved {
                    reason: reason.clone(),
                    reasons: vec![reason],
                    winner_from: Some(from.clone()),
                };
            }
            legacy
        }
    };
    let mut clips = Vec::new();
    let mut provenance = None;
    for decision in [&clip_path, &legacy] {
        let Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } = decision
        else {
            continue;
        };
        let sm::StyleValue::ClipShape {
            clips: winner_clips,
        } = value
        else {
            let reason = format!(
                "CSS {declaration_css_property} winner cannot be represented in clip shape composition"
            );
            return Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: Some(from.clone()),
            };
        };
        if provenance.is_none() {
            provenance = Some((
                from.clone(),
                rule_id.clone(),
                declaration_css_property.clone(),
            ));
        }
        clips.extend(winner_clips.iter().cloned());
    }
    if clips.is_empty() {
        return Decision::Absent;
    }
    match provenance {
        Some((from, rule_id, declaration_css_property)) => Decision::Winner {
            value: sm::StyleValue::ClipShape { clips },
            from,
            rule_id,
            declaration_css_property,
        },
        None => Decision::Absent,
    }
}
