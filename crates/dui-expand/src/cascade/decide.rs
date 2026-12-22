//! Decides one model property on one element.

use super::alignment::derive_alignment_normal_decision;
use super::animation_override::{
    animation_uncertainty_decision, css_animation_may_override,
    css_animation_overrides_without_axis_mapping,
};
use super::cache::{DECISION_CACHE, uniform_shorthand_parts};
use super::clip::{
    compose_clip_decisions, independent_clip_related_decision, initial_clip_absent_decision,
    legacy_clip_applicability,
};
use super::css_wide::resolve_css_wide_keyword_before_mapping;
use super::current_color::{resolve_current_color, resolve_outline_color_auto};
use super::decide_simple::decide_simple;
use super::declaration_projection::{base_candidate_rule_ids, project_shared_css_declaration};
use super::element_context::element_context_id;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{CandidateRuleIds, Decision, Tri, WritingProof, unresolved_decision};
use super::fill::{compose_fill_geometry_decision, derive_fill_scalar_decision};
use super::font_weight::resolve_font_weight_keywords;
use super::grid_placement::derive_grid_span_decision;
use super::line_widths::{border_width_keyword_value, outline_width_keyword_value};
use super::logical_competition::{
    corner_logical_competition_may_apply, physical_size_property,
    size_logical_competition_may_apply,
};
use super::logical_competitors::{
    logical_competitors, logical_competitors_in, writing_independent_competitors,
};
use super::property_names::cascade_css_property_id;
use super::rule_lookup::{exact_rule_ids, rule_index_by_id, singleton_cached};
use super::rule_state::rule_state;
use super::shadow::derive_shadow_scalar_decision;
use super::substitution::resolve_custom_properties;
use super::system_color::resolve_system_color;
use super::text_decoration::resolve_text_decoration_inherit;
use super::transform::{
    compose_transform_decisions, identity_transform_value, independent_transform_property_decision,
    independent_translate_decision, initial_grid_template_none_decision,
    initial_transform_none_decision, motion_path_present, svg_child_with_transform_attribute,
};
use super::value_text::style_value_css_text;
use super::writing_proof::writing_proof;
use crate::cascade::{border_image, mask, settled_animation};
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::BTreeSet;
use std::rc::Rc;

pub(super) fn decide_declaration(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    property: sm::StyleProperty,
    reference: &sm::BuiltCssCascadeReference,
    inferred_rule_ids: Option<Rc<CandidateRuleIds>>,
    settled_execution: bool,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let candidate_key = inferred_rule_ids
        .as_ref()
        .map(|rule_ids| rule_ids.identity)
        .unwrap_or(0);
    if inferred_rule_ids.is_none() {
        return decide_declaration_uncached(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            direction_rule_ids,
            writing_mode_rule_ids,
            property,
            reference,
            inferred_rule_ids,
            settled_execution,
        );
    }
    let context = element_context_id(table, tree, element, viewport, color_scheme);
    let key = (
        tree.table_identity,
        context,
        property,
        cascade_css_property_id(&reference.css_property),
        candidate_key,
        inferred_rule_ids.is_some(),
        settled_execution,
    );
    if let Some(cached) = DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let decision = decide_declaration_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        direction_rule_ids,
        writing_mode_rule_ids,
        property,
        reference,
        inferred_rule_ids,
        settled_execution,
    );
    DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

/// CSS Overflow 3 §3.1. Physical axes need no mapping unless a logical
/// declaration could compete. Either logical axis may map to either physical
/// axis, so checking only the horizontal-tb candidate set would be unsound.
fn physical_overflow_independent(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
) -> bool {
    let record = tree.element(element);
    if record.attrs_open || record.inline_style_possible || !table.unknown_sheets.is_empty() {
        return false;
    }
    for property in ["overflow-inline", "overflow-block", "all"] {
        if css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            property,
        ) {
            return false;
        }
        for id in exact_rule_ids(table, tree.table_identity, property).iter() {
            let Some(index) = rule_index_by_id(table, tree.table_identity, id) else {
                return false;
            };
            if rule_state(
                &table.rules[index],
                index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            )
            .0 != Tri::No
            {
                return false;
            }
        }
    }
    true
}

fn model_property_name(property: sm::StyleProperty) -> String {
    serde_json::to_value(property)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{property:?}"))
}

fn union_model_keyword_class(css_property: &str, keyword: &str) -> String {
    let lower = keyword.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "canvas"
            | "canvastext"
            | "linktext"
            | "visitedtext"
            | "activetext"
            | "buttonface"
            | "buttontext"
            | "buttonborder"
            | "field"
            | "fieldtext"
            | "highlight"
            | "highlighttext"
            | "selecteditem"
            | "selecteditemtext"
            | "mark"
            | "marktext"
            | "graytext"
            | "accentcolor"
            | "accentcolortext"
    ) {
        return "system color keyword".into();
    }
    if matches!(
        lower.as_str(),
        "min-content" | "max-content" | "fit-content" | "stretch" | "-webkit-fill-available"
    ) {
        return "intrinsic sizing keyword".into();
    }
    if css_property == "display" {
        return "display layout keyword".into();
    }
    if matches!(
        css_property,
        "grid-column-start" | "grid-column-end" | "grid-row-start" | "grid-row-end"
    ) {
        return "grid placement keyword".into();
    }
    format!("{css_property} keyword")
}

/// Explain the value class the union model cannot encode. This deliberately names the
/// rejected representation instead of using one generic reason: keyword vocabulary gaps
/// are model-union gaps (#1491), while typed composite/scalar mismatches usually mean a
/// projection or substitution proof is missing.
pub(super) fn union_model_rejection_reason(
    property: sm::StyleProperty,
    css_property: &str,
    value: &sm::StyleValue,
) -> String {
    let model_property = model_property_name(property);
    match value {
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("subgrid")
                && matches!(
                    css_property,
                    "grid-template-columns" | "grid-template-rows" | "grid-template" | "grid"
                ) =>
        {
            // CSS Grid 2 §subgrid: a subgridded axis takes its track list and
            // line names from the parent grid's span rather than declaring its
            // own. The union model track list is self-contained per element, so
            // there is no representation for parent-derived tracks; name that
            // missing concept instead of a generic keyword gap.
            format!(
                "the winning built-CSS `{value}` for `{css_property}` derives the track list from the parent grid span (CSS Grid 2 §subgrid); the union model has no parent-derived track list for `{model_property}`"
            )
        }
        sm::StyleValue::Keyword { value } => {
            let class = union_model_keyword_class(css_property, value);
            format!(
                "the winning built-CSS {class} `{value}` for `{css_property}` is outside the union model vocabulary of `{model_property}`"
            )
        }
        sm::StyleValue::Token { .. } => format!(
            "an unresolved custom-property substitution token for `{css_property}` reached model mapping for `{model_property}`"
        ),
        value => {
            let class = match value {
                sm::StyleValue::Length { .. } => "length value",
                sm::StyleValue::Clamp { .. } | sm::StyleValue::LengthExpression { .. } => {
                    "length calculation"
                }
                sm::StyleValue::Number { .. } => "numeric value",
                sm::StyleValue::Color { .. } => "color value",
                sm::StyleValue::Tracks { .. } => "grid track list",
                sm::StyleValue::GridAreas { .. } => "grid template areas",
                sm::StyleValue::GridLine { .. } => "named grid line",
                sm::StyleValue::Transforms { .. } => "transform list",
                sm::StyleValue::FillLayers { .. } => "fill layer list",
                sm::StyleValue::Filters { .. } => "filter list",
                sm::StyleValue::DashPattern { .. } => "dash pattern list",
                sm::StyleValue::NineSlice { .. } => "nine-slice value",
                sm::StyleValue::ImageSlice { .. } => "image slice value",
                sm::StyleValue::Reflection { .. } => "reflection value",
                sm::StyleValue::Image { .. } => "image value",
                sm::StyleValue::ClipShape { .. } => "clip shape list",
                sm::StyleValue::ScrollbarColor { .. } => "scrollbar color pair",
                sm::StyleValue::FontFeatures { .. } => "font feature map",
                sm::StyleValue::FontVariationAxes { .. } => "font variation axis map",
                sm::StyleValue::TextShadows { .. } => "text shadow list",
                sm::StyleValue::BorderSpacing { .. } => "border spacing pair",
                sm::StyleValue::Position { .. } => "position value",
                sm::StyleValue::Unresolved { .. } => "unresolved value",
                sm::StyleValue::Keyword { .. } | sm::StyleValue::Token { .. } => {
                    unreachable!("keyword and token rejection are classified above")
                }
            };
            let text = style_value_css_text(value)
                .map(|text| format!(" `{text}`"))
                .unwrap_or_default();
            format!(
                "the winning built-CSS {class}{text} for `{css_property}` does not fit the union model type of `{model_property}`"
            )
        }
    }
}

fn decide_declaration_uncached(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    property: sm::StyleProperty,
    reference: &sm::BuiltCssCascadeReference,
    inferred_rule_ids: Option<Rc<CandidateRuleIds>>,
    settled_execution: bool,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let base_rule_ids;
    let candidate_cache_key;
    let candidate_rule_ids: &[String] = if let Some(rule_ids) = inferred_rule_ids.as_ref() {
        candidate_cache_key = Some(rule_ids.identity);
        rule_ids.as_slice()
    } else {
        let Some(ids) =
            base_candidate_rule_ids(table, tree.table_identity, &reference.candidate_set_id)
        else {
            return unresolved_decision(
                "candidate set is missing from the built-CSS cascade table".into(),
                vec!["candidate set is missing from the built-CSS cascade table".into()],
            );
        };
        base_rule_ids = ids;
        candidate_cache_key = Some(base_rule_ids.identity);
        base_rule_ids.as_slice()
    };
    let mut properties = singleton_cached(&reference.css_property);
    let mut extra_rule_ids = None;
    if let Some(competitors) = writing_independent_competitors(&reference.css_property) {
        properties = competitors;
    } else if let Some(competitors) = logical_competitors(&reference.css_property) {
        let size_proof_unneeded = (physical_size_property(&reference.css_property)
            && !size_logical_competition_may_apply(
                table,
                tree,
                element,
                viewport,
                color_scheme,
                settled_execution,
            ))
            || (dui_css::simple::LOGICAL_CORNER_SHAPES
                .iter()
                .any(|(_, physical)| *physical == reference.css_property)
                && !corner_logical_competition_may_apply(
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                    settled_execution,
                ));
        match writing_proof(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            direction_rule_ids.clone(),
            writing_mode_rule_ids.clone(),
            false,
        ) {
            WritingProof::Proven(mode) => {
                properties = logical_competitors_in(
                    &mode.model_side_reference(&reference.css_property),
                    mode,
                )
                .unwrap_or_else(|| singleton_cached(&reference.css_property));
                extra_rule_ids = None;
            }
            WritingProof::Unknown if size_proof_unneeded => {
                properties = competitors.clone();
            }
            WritingProof::Unknown
                if matches!(reference.css_property.as_str(), "overflow-x" | "overflow-y")
                    && physical_overflow_independent(
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                        settled_execution,
                    ) =>
            {
                properties = competitors.clone();
            }
            WritingProof::Unknown => {
                if css_animation_overrides_without_axis_mapping(
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                    settled_execution,
                    &reference.css_property,
                ) {
                    return animation_uncertainty_decision();
                }
                let reason = "document writing mode or direction is unproven".to_owned();
                return unresolved_decision(reason.clone(), vec![reason]);
            }
        }
    }
    let decision = if let Some(parts) = uniform_shorthand_parts(&reference.css_property) {
        let mut outcomes = Vec::new();
        for part in parts.iter() {
            let part_properties = if let Some(competitors) = logical_competitors(part) {
                match writing_proof(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                    },
                    direction_rule_ids.clone(),
                    writing_mode_rule_ids.clone(),
                    false,
                ) {
                    WritingProof::Proven(mode) => {
                        logical_competitors_in(&mode.model_side_reference(part), mode)
                            .unwrap_or(competitors)
                    }
                    WritingProof::Unknown => {
                        let reason = "document writing mode or direction is unproven".to_owned();
                        return unresolved_decision(reason.clone(), vec![reason]);
                    }
                }
            } else {
                singleton_cached(part)
            };
            let outcome = decide_simple(
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
                candidate_rule_ids,
                part_properties.as_ref(),
                Some(&reference.css_property),
                extra_rule_ids.as_ref(),
                candidate_cache_key,
            );
            let outcome = resolve_custom_properties(
                outcome,
                property,
                part_properties.as_ref(),
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
            );
            outcomes.push(resolve_css_wide_keyword_before_mapping(
                outcome,
                property,
                part,
                part_properties.as_ref(),
                Some(&reference.css_property),
                candidate_rule_ids,
                extra_rule_ids.as_ref(),
                candidate_cache_key,
                table,
                tree,
                element,
                viewport,
                color_scheme,
                0,
            ));
        }
        let mut winners = Vec::new();
        let mut absent = 0usize;
        let mut unresolved = Vec::new();
        for outcome in outcomes {
            match outcome {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                } => winners.push((value, from, rule_id, declaration_css_property)),
                Decision::Absent => absent += 1,
                Decision::Unresolved { reasons, .. } => unresolved.extend(reasons),
            }
        }
        if !unresolved.is_empty() {
            unresolved.sort();
            unresolved.dedup();
            unresolved_decision(unresolved[0].clone(), unresolved)
        } else if absent == parts.len() {
            Decision::Absent
        } else if absent > 0 {
            let reason = "constituent longhands do not all have proven cascade values".to_owned();
            unresolved_decision(reason.clone(), vec![reason])
        } else if winners.len() == parts.len() {
            let first = winners[0].clone();
            if winners.iter().any(|(value, _, _, _)| *value != first.0) {
                let reason = "constituent longhands resolve to different values".to_owned();
                unresolved_decision(reason.clone(), vec![reason])
            } else {
                Decision::Winner {
                    value: first.0,
                    from: first.1,
                    rule_id: first.2,
                    declaration_css_property: first.3,
                }
            }
        } else {
            Decision::Absent
        }
    } else {
        decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            candidate_rule_ids,
            properties.as_ref(),
            None,
            extra_rule_ids.as_ref(),
            candidate_cache_key,
        )
    };
    let decision = resolve_custom_properties(
        decision,
        property,
        properties.as_ref(),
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
        property,
        &reference.css_property,
        properties.as_ref(),
        None,
        candidate_rule_ids,
        extra_rule_ids.as_ref(),
        candidate_cache_key,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    // A `none` winner over the transform attribute of an element inside a drawing must
    // still replace that attribute, so it stays an explicit identity.
    let svg_none_over_attribute = (property == sm::StyleProperty::Transform
        && matches!(
            initial_transform_none_decision(decision.clone()),
            Decision::Absent
        )
        && matches!(decision, Decision::Winner { .. })
        && svg_child_with_transform_attribute(tree, element))
    .then(|| decision.clone());
    let decision = initial_transform_none_decision(decision);
    let decision = initial_grid_template_none_decision(decision, property);
    let decision = project_shared_css_declaration(decision, property, viewport);
    let decision = derive_grid_span_decision(decision, property);
    let decision = resolve_system_color(
        decision,
        property,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_current_color(
        decision,
        property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    let decision = if property == sm::StyleProperty::TextDecorationLine {
        resolve_text_decoration_inherit(decision, table, tree, element, viewport, color_scheme)
    } else if property == sm::StyleProperty::FontWeight {
        resolve_font_weight_keywords(decision, table, tree, element, viewport, color_scheme)
    } else {
        decision
    };
    let decision = derive_fill_scalar_decision(decision, property);
    let decision = derive_shadow_scalar_decision(decision, property);
    let decision = derive_alignment_normal_decision(decision, property);
    // Scalar colors derived out of composite winners (shadow layers) surface only
    // after the derive steps, so the color-keyword resolutions run once more for
    // them. Both passes are idempotent: resolved colors no longer match the keywords.
    let decision = resolve_system_color(
        decision,
        property,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_current_color(
        decision,
        property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    let decision = if property == sm::StyleProperty::OutlineColor {
        resolve_outline_color_auto(decision, table, tree, element, viewport, color_scheme)
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::Transform {
        let translate =
            independent_translate_decision(table, tree, element, viewport, color_scheme);
        let scale = independent_transform_property_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "scale",
        );
        let rotate = independent_transform_property_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "rotate",
        );
        let motion = independent_transform_property_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "offset-path",
        );
        let motion = motion_path_present(&motion);
        match (
            compose_transform_decisions(decision, scale, translate, rotate, motion),
            svg_none_over_attribute,
        ) {
            (
                Decision::Absent,
                Some(Decision::Winner {
                    from,
                    rule_id,
                    declaration_css_property,
                    ..
                }),
            ) => Decision::Winner {
                value: identity_transform_value(),
                from,
                rule_id,
                declaration_css_property,
            },
            (decision, _) => decision,
        }
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::ClipShape {
        let decision = initial_clip_absent_decision(decision);
        let legacy = independent_clip_related_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "clip",
            sm::StyleProperty::ClipShape,
        );
        let position = independent_clip_related_decision(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            "position",
            sm::StyleProperty::Position,
        );
        // Keyframe effects are outside the cascade proof for every input of this
        // composition: an animated clip-path invalidates the composed value through the
        // reference property below, but the legacy rectangle and the position proof it
        // gates on need the same guard here.
        if css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            "clip",
        ) || css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            "position",
        ) {
            animation_uncertainty_decision()
        } else {
            compose_clip_decisions(decision, legacy, legacy_clip_applicability(&position))
        }
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::FillLayers {
        compose_fill_geometry_decision(decision, table, tree, element, viewport, color_scheme)
    } else {
        decision
    };
    let decision = if property == sm::StyleProperty::MaskLayers {
        mask::compose_decision(decision, table, tree, element, viewport, color_scheme)
    } else if property == sm::StyleProperty::BorderImage {
        let decision =
            border_image::compose(decision, table, tree, element, viewport, color_scheme);
        // Each part is an input of the composed value, so an animated part invalidates it.
        // An inherited image has its parts from the parent, but a keyframe replaces only one.
        if border_image::reads_parts(&decision)
            && super::property_names::PARTS.iter().any(|part| {
                css_animation_may_override(
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                    settled_execution,
                    part,
                )
            })
        {
            animation_uncertainty_decision()
        } else {
            decision
        }
    } else if property == sm::StyleProperty::MaskBorder {
        let decision = border_image::compose_mask_border(
            decision,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        );
        // Each `-webkit-mask-box-image` part is an input of the composed value too.
        if matches!(
            decision,
            Decision::Winner {
                value: sm::StyleValue::NineSlice { .. },
                ..
            }
        ) && dui_css::mask_border::LONGHANDS.iter().any(|(part, _)| {
            css_animation_may_override(
                table,
                tree,
                element,
                viewport,
                color_scheme,
                settled_execution,
                part,
            )
        }) {
            animation_uncertainty_decision()
        } else {
            decision
        }
    } else {
        decision
    };
    // Every mask longhand shapes the composed mask layers, not only `mask-image`.
    let may_override = |css_property: &str| {
        css_animation_may_override(
            table,
            tree,
            element,
            viewport,
            color_scheme,
            settled_execution,
            css_property,
        )
    };
    // In a settled capture an absent base is animated too when a keyframes rule may set
    // the property: the filled value then replaces the initial one. An absent transform
    // keeps the layout reads' own keyframe proof (the retained translation).
    let animated = (matches!(decision, Decision::Winner { .. })
        || (settled_execution
            && matches!(decision, Decision::Absent)
            && property != sm::StyleProperty::Transform
            && settled_animation::keyframes_may_set(table, &reference.css_property)))
        && (may_override(&reference.css_property)
            || (property == sm::StyleProperty::MaskLayers
                && dui_css::mask::LONGHANDS
                    .iter()
                    .chain(&["mask"])
                    .any(|css_property| may_override(css_property))));
    let decision = settled_animation::settle_decision(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        property,
        &reference.css_property,
        decision,
        animated,
        animation_uncertainty_decision,
    );
    // `-webkit-match-parent` is the prefixed spelling of `match-parent`; Chromium computes
    // both the same way (CSS Text 3 §7.1 match-parent).
    let decision = match decision {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            from,
            rule_id,
            declaration_css_property,
        } if property == sm::StyleProperty::TextAlign
            && value.eq_ignore_ascii_case("-webkit-match-parent") =>
        {
            Decision::Winner {
                value: sm::StyleValue::Keyword {
                    value: "match-parent".into(),
                },
                from,
                rule_id,
                declaration_css_property,
            }
        }
        other => other,
    };
    let intermediate_match_parent = property == sm::StyleProperty::TextAlign
        && matches!(
            &decision,
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value.eq_ignore_ascii_case("match-parent")
        );
    let pending_explicit_inherit = matches!(
        &decision,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if value.eq_ignore_ascii_case("inherit")
    );
    if let Decision::Winner { value, from, .. } = &decision
        && !accepts_style_value(property, value)
        && !border_width_keyword_value(property, value)
        && !outline_width_keyword_value(property, value)
        && !intermediate_match_parent
        && !pending_explicit_inherit
    {
        let reason = union_model_rejection_reason(property, &reference.css_property, value);
        return Decision::Unresolved {
            reason: reason.clone(),
            reasons: vec![reason],
            winner_from: Some(from.clone()),
        };
    }
    decision
}
