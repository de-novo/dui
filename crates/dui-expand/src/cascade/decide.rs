//! Decides one model property on one element.

use super::alignment::derive_alignment_normal_decision;
use super::animation_override::ANIMATION_UNCERTAINTY;
use super::animation_override::{
    animation_uncertainty_decision, css_animation_may_override,
    css_animation_overrides_without_axis_mapping,
};
use super::cache::{DECISION_CACHE, uniform_shorthand_parts};
use super::candidates::Candidates;
use super::clip::{
    compose_clip_decisions, independent_clip_related_decision, initial_clip_absent_decision,
    legacy_clip_applicability,
};
use super::current_color::{resolve_current_color, resolve_outline_color_auto};
use super::declaration_projection::{base_candidate_rule_ids, project_shared_css_declaration};
use super::element_context::element_context_id;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::unproven;
use super::evidence::{CandidateRuleIds, Decision, Tri, WritingProof, unresolved_decision};
use super::fill::{compose_fill_geometry_decision, derive_fill_scalar_decision};
use super::font_weight::resolve_font_weight_keywords;
use super::grid_placement::derive_grid_span_decision;
use super::inline::Sheets;
use super::line_widths::{border_width_keyword_value, outline_width_keyword_value};
use super::logical_competition::{
    corner_logical_competition_may_apply, physical_size_property,
    size_logical_competition_may_apply,
};
use super::logical_competitors::{
    logical_competitors, logical_competitors_in, writing_independent_competitors,
};
use super::longhand::Longhand;
use super::property_names::BORDER_IMAGE_PARTS;
use super::property_names::cascade_css_property_id;
use super::rule_lookup::{exact_rule_ids, rule_index_by_id, singleton_cached};
use super::rule_state::rule_state;
use super::shadow::derive_shadow_scalar_decision;
use super::system_color::resolve_system_color;
use super::text_decoration::resolve_text_decoration_inherit;
use super::transform::{
    compose_transform_decisions, identity_transform_value, independent_transform_property_decision,
    initial_grid_template_none_decision, initial_transform_none_decision, motion_path_present,
    resolve_transform_inherit, svg_child_with_transform_attribute,
};
use super::value_text::style_value_css_text;
use super::writing_proof::writing_proof;
use crate::cascade::{border_image, mask, settled_animation};
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::BTreeSet;
use std::rc::Rc;

/// `inferred_rule_ids` replaces the candidate set the reference names.
pub(super) fn decide_declaration(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    reference: &sm::BuiltCssCascadeReference,
    inferred_rule_ids: Option<Rc<CandidateRuleIds>>,
    settled_execution: bool,
) -> Decision {
    let css_property = reference.css_property.as_str();
    let Some(rule_ids) = inferred_rule_ids else {
        let set_id = &reference.candidate_set_id;
        return match base_candidate_rule_ids(ctx.table, ctx.tree.table_identity, set_id) {
            Some(rule_ids) => {
                decide_uncached(ctx, property, css_property, &rule_ids, settled_execution)
            }
            None => unproven("candidate set is missing from the built-CSS cascade table"),
        };
    };
    let key = (
        ctx.tree.table_identity,
        element_context_id(ctx),
        property,
        cascade_css_property_id(css_property),
        rule_ids.identity,
        settled_execution,
    );
    if let Some(cached) = DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let decision = decide_uncached(ctx, property, css_property, &rule_ids, settled_execution);
    DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

const UNPROVEN_AXIS: &str = "document writing mode or direction is unproven";

/// CSS Overflow 3 §3.1. Physical axes need no mapping unless a logical
/// declaration could compete. Either logical axis may map to either physical
/// axis, so checking only the horizontal-tb candidate set would be unsound.
fn physical_overflow_independent(ctx: ElementCascadeCtx<'_>, settled_execution: bool) -> bool {
    let record = ctx.tree.element(ctx.element);
    if record.attrs_open || record.inline_possible.style || !ctx.table.unknown_sheets.is_empty() {
        return false;
    }
    for property in ["overflow-inline", "overflow-block", "all"] {
        if css_animation_may_override(ctx, settled_execution, property) {
            return false;
        }
        for id in exact_rule_ids(ctx.table, ctx.tree.table_identity, property).iter() {
            let Some(index) = rule_index_by_id(ctx.table, ctx.tree.table_identity, id) else {
                return false;
            };
            if rule_state(&ctx.table.rules[index], index, ctx).0 != Tri::No {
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

fn decide_uncached(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    rule_ids: &CandidateRuleIds,
    settled_execution: bool,
) -> Decision {
    let cascaded = cascaded_value(ctx, property, css_property, rule_ids, settled_execution);
    let decision = match cascaded {
        Ok(decision) => decision,
        Err(reason) => return unproven(reason),
    };
    let sheets = Sheets {
        ctx,
        settled_execution,
    };
    let decision = if property == sm::StyleProperty::Transform {
        resolve_transform_inherit(sheets, "transform", decision)
    } else {
        decision
    };
    let explicit_identity = explicit_svg_identity(ctx, property, &decision);
    let decision = model_value(ctx, property, decision);
    let decision = if property == sm::StyleProperty::Transform {
        compose_transform(sheets, decision, explicit_identity)
    } else if property == sm::StyleProperty::ClipShape {
        compose_clip(ctx, decision, settled_execution)
    } else {
        compose_layers(ctx, property, decision, settled_execution)
    };
    let decision = settle(ctx, property, css_property, decision, settled_execution);
    representable(
        property,
        css_property,
        standard_match_parent(property, decision),
    )
}

/// The properties whose declarations compete for `css_property` on this element, or the
/// reason it is undecided when that depends on an unproven writing mode.
fn competing_properties(
    ctx: ElementCascadeCtx<'_>,
    css_property: &str,
    settled_execution: bool,
) -> Result<Rc<BTreeSet<String>>, &'static str> {
    if let Some(competitors) = writing_independent_competitors(css_property) {
        return Ok(competitors);
    }
    let Some(competitors) = logical_competitors(css_property) else {
        return Ok(singleton_cached(css_property));
    };
    let corner = || {
        dui_css::simple::LOGICAL_CORNER_SHAPES
            .iter()
            .any(|(_, physical)| *physical == css_property)
    };
    let no_logical_rival = physical_size_property(css_property)
        && !size_logical_competition_may_apply(ctx, settled_execution)
        || corner() && !corner_logical_competition_may_apply(ctx, settled_execution);
    match writing_proof(ctx, false) {
        WritingProof::Proven(mode) => Ok(logical_competitors_in(
            &mode.model_side_reference(css_property),
            mode,
        )
        .unwrap_or_else(|| singleton_cached(css_property))),
        WritingProof::Unknown
            if no_logical_rival
                || matches!(css_property, "overflow-x" | "overflow-y")
                    && physical_overflow_independent(ctx, settled_execution) =>
        {
            Ok(competitors)
        }
        WritingProof::Unknown
            if css_animation_overrides_without_axis_mapping(
                ctx,
                settled_execution,
                css_property,
            ) =>
        {
            Err(ANIMATION_UNCERTAINTY)
        }
        WritingProof::Unknown => Err(UNPROVEN_AXIS),
    }
}

/// The winning declaration with its custom properties and css-wide keyword resolved.
fn cascaded_value(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    rule_ids: &CandidateRuleIds,
    settled_execution: bool,
) -> Result<Decision, &'static str> {
    let properties = competing_properties(ctx, css_property, settled_execution)?;
    let candidates = Candidates::interned(rule_ids, &properties);
    let decision = match uniform_shorthand_parts(css_property) {
        Some(parts) => uniform_shorthand_value(ctx, property, css_property, rule_ids, &parts)?,
        None => ctx.decide_simple(candidates),
    };
    Ok(Longhand {
        ctx,
        candidates,
        property,
        css_property,
    }
    .resolve(decision))
}

/// A property the model keeps as one value has one only when all its longhands agree.
fn uniform_shorthand_value(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    rule_ids: &CandidateRuleIds,
    parts: &[String],
) -> Result<Decision, &'static str> {
    let mut winners = Vec::new();
    let mut absent = 0usize;
    let mut unresolved = Vec::new();
    for part in parts {
        let part_properties = match logical_competitors(part) {
            Some(competitors) => match writing_proof(ctx, false) {
                WritingProof::Proven(mode) => {
                    logical_competitors_in(&mode.model_side_reference(part), mode)
                        .unwrap_or(competitors)
                }
                WritingProof::Unknown => return Err(UNPROVEN_AXIS),
            },
            None => singleton_cached(part),
        };
        let outcome = Longhand {
            ctx,
            candidates: Candidates::interned(rule_ids, &part_properties)
                .also_written_as(css_property),
            property,
            css_property: part,
        }
        .decide();
        match outcome {
            Decision::Winner { .. } => winners.push(outcome),
            Decision::Absent => absent += 1,
            Decision::Unresolved { reasons, .. } => unresolved.extend(reasons),
        }
    }
    if !unresolved.is_empty() {
        unresolved.sort();
        unresolved.dedup();
        return Ok(unresolved_decision(unresolved[0].clone(), unresolved));
    }
    if absent > 0 && !winners.is_empty() {
        return Ok(unproven(
            "constituent longhands do not all have proven cascade values",
        ));
    }
    let agree = winners
        .windows(2)
        .all(|pair| pair[0].value() == pair[1].value());
    if !agree {
        return Ok(unproven(
            "constituent longhands resolve to different values",
        ));
    }
    Ok(winners.into_iter().next().unwrap_or(Decision::Absent))
}

/// The cascaded value in the form the model property takes: a shared declaration gives its
/// own part, and color and relative keywords give the value they stand for.
fn model_value(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    decision: Decision,
) -> Decision {
    let resolve_colors = |decision| {
        let decision = resolve_system_color(decision, property, ctx);
        resolve_current_color(decision, property, ctx)
    };
    let decision = initial_transform_none_decision(decision);
    let decision = initial_grid_template_none_decision(decision, property);
    let decision = project_shared_css_declaration(decision, property, ctx.lengths(property));
    let decision = derive_grid_span_decision(decision, property);
    let decision = resolve_colors(decision);
    let decision = if property == sm::StyleProperty::TextDecorationLine {
        resolve_text_decoration_inherit(decision, ctx)
    } else if property == sm::StyleProperty::FontWeight {
        resolve_font_weight_keywords(decision, ctx)
    } else {
        decision
    };
    let decision = derive_fill_scalar_decision(decision, property);
    let decision = derive_shadow_scalar_decision(decision, property);
    let decision = derive_alignment_normal_decision(decision, property);
    // Scalar colors derived out of composite winners (shadow layers) surface only
    // after the derive steps, so the color-keyword resolutions run once more for
    // them. Both passes are idempotent: resolved colors no longer match the keywords.
    let decision = resolve_colors(decision);
    if property == sm::StyleProperty::OutlineColor {
        resolve_outline_color_auto(decision, ctx)
    } else {
        decision
    }
}

/// A `none` winner over the transform attribute of an element inside a drawing must
/// still replace that attribute, so it stays an explicit identity.
fn explicit_svg_identity(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    decision: &Decision,
) -> Option<Decision> {
    let Decision::Winner {
        from,
        rule_id,
        declaration_css_property,
        ..
    } = decision
    else {
        return None;
    };
    (property == sm::StyleProperty::Transform
        && matches!(
            initial_transform_none_decision(decision.clone()),
            Decision::Absent
        )
        && svg_child_with_transform_attribute(ctx.tree, ctx.element))
    .then(|| Decision::Winner {
        value: identity_transform_value(),
        from: from.clone(),
        rule_id: rule_id.clone(),
        declaration_css_property: declaration_css_property.clone(),
    })
}

fn compose_transform(
    sheets: Sheets<'_>,
    transform: Decision,
    explicit_identity: Option<Decision>,
) -> Decision {
    let ctx = sheets.ctx;
    let [scale, translate, rotate] = ["scale", "translate", "rotate"].map(|name| {
        let decision = independent_transform_property_decision(ctx, name);
        initial_transform_none_decision(resolve_transform_inherit(sheets, name, decision))
    });
    let motion = independent_transform_property_decision(ctx, "offset-path");
    let motion = motion_path_present(&motion);
    match compose_transform_decisions(transform, scale, translate, rotate, motion) {
        Decision::Absent => explicit_identity.unwrap_or(Decision::Absent),
        composed => composed,
    }
}

fn compose_clip(
    ctx: ElementCascadeCtx<'_>,
    clip_path: Decision,
    settled_execution: bool,
) -> Decision {
    let clip_path = initial_clip_absent_decision(clip_path);
    let legacy = independent_clip_related_decision(ctx, "clip", sm::StyleProperty::ClipShape);
    let position = independent_clip_related_decision(ctx, "position", sm::StyleProperty::Position);
    // Keyframe effects are outside the cascade proof for every input of this
    // composition: an animated clip-path invalidates the composed value through the
    // reference property, but the legacy rectangle and the position proof it
    // gates on need the same guard here.
    if css_animation_may_override(ctx, settled_execution, "clip")
        || css_animation_may_override(ctx, settled_execution, "position")
    {
        animation_uncertainty_decision()
    } else {
        compose_clip_decisions(clip_path, legacy, legacy_clip_applicability(&position))
    }
}

/// Fill, mask and nine-slice values take their other longhands into the composed value, so
/// an animated part leaves the whole undecided.
fn compose_layers(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    decision: Decision,
    settled_execution: bool,
) -> Decision {
    let animated = |part: &str| css_animation_may_override(ctx, settled_execution, part);
    if property == sm::StyleProperty::FillLayers {
        return compose_fill_geometry_decision(decision, ctx);
    }
    if property == sm::StyleProperty::MaskLayers {
        return mask::compose_decision(decision, ctx);
    }
    if property == sm::StyleProperty::BorderImage {
        let decision = border_image::compose(decision, ctx);
        // An inherited image has its parts from the parent, but a keyframe replaces only one.
        if border_image::reads_parts(&decision)
            && BORDER_IMAGE_PARTS.iter().any(|part| animated(part))
        {
            return animation_uncertainty_decision();
        }
        return decision;
    }
    if property == sm::StyleProperty::MaskBorder {
        let decision = border_image::compose_mask_border(decision, ctx);
        if matches!(decision.value(), Some(sm::StyleValue::NineSlice { .. }))
            && dui_css::mask_border::LONGHANDS
                .iter()
                .any(|(part, _)| animated(part))
        {
            return animation_uncertainty_decision();
        }
        return decision;
    }
    decision
}

/// The declaration that alone gives the winning transform, as written. A composed value, a
/// substituted one and an inherited one have no such declaration.
fn whole_declaration(ctx: ElementCascadeCtx<'_>, decision: &Decision) -> Option<sm::StyleSource> {
    let Decision::Winner {
        value,
        from,
        rule_id,
        ..
    } = decision
    else {
        return None;
    };
    let index = rule_index_by_id(ctx.table, ctx.tree.table_identity, rule_id)?;
    (ctx.table.rules[index].declarations.iter())
        .filter(|d| d.css_property == "transform" && d.from == *from)
        .any(|d| matches!(d.longhands.as_slice(), [only] if only.value == *value))
        .then(|| from.clone())
}

/// The value after the element's animations settled, or undecided when a keyframe effect
/// may replace it.
fn settle(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    decision: Decision,
    settled_execution: bool,
) -> Decision {
    let may_override =
        |css_property: &str| css_animation_may_override(ctx, settled_execution, css_property);
    // In a settled capture an absent base is animated too when a keyframes rule may set
    // the property: the filled value then replaces the initial one. An absent transform
    // keeps the layout reads' own keyframe proof (the retained translation).
    let has_base = matches!(decision, Decision::Winner { .. })
        || settled_execution
            && matches!(decision, Decision::Absent)
            && property != sm::StyleProperty::Transform
            && settled_animation::keyframes_may_set(
                ctx.table,
                ctx.tree.table_identity,
                css_property,
            );
    // Every mask longhand shapes the composed mask layers, not only `mask-image`.
    let animated = has_base
        && (may_override(css_property)
            || property == sm::StyleProperty::MaskLayers
                && dui_css::mask::LONGHANDS
                    .iter()
                    .chain(&["mask"])
                    .any(|css_property| may_override(css_property)));
    let source = (animated && css_property == "transform")
        .then(|| whole_declaration(ctx, &decision))
        .flatten();
    let uncertain = || animation_uncertainty_decision().with_source(source);
    settled_animation::settle_decision(ctx, property, css_property, decision, animated, uncertain)
}

/// `-webkit-match-parent` is the prefixed spelling of `match-parent`; Chromium computes
/// both the same way (CSS Text 3 §7.1 match-parent).
fn standard_match_parent(property: sm::StyleProperty, mut decision: Decision) -> Decision {
    if property == sm::StyleProperty::TextAlign
        && let Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } = &mut decision
        && value.eq_ignore_ascii_case("-webkit-match-parent")
    {
        *value = "match-parent".into();
    }
    decision
}

/// Whether the model holds the value, as written or as a line width keyword that a later
/// pass computes.
pub(super) fn fits_model(property: sm::StyleProperty, value: &sm::StyleValue) -> bool {
    accepts_style_value(property, value)
        || border_width_keyword_value(property, value)
        || outline_width_keyword_value(property, value)
}

/// A winner outside the model vocabulary is unresolved, with the reason.
fn representable(property: sm::StyleProperty, css_property: &str, decision: Decision) -> Decision {
    let Decision::Winner { value, from, .. } = &decision else {
        return decision;
    };
    let resolved_later = matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("inherit")
                || property == sm::StyleProperty::TextAlign
                    && value.eq_ignore_ascii_case("match-parent")
    );
    if resolved_later || fits_model(property, value) {
        return decision;
    }
    let reason = union_model_rejection_reason(property, css_property, value);
    Decision::Unresolved {
        reason: reason.clone(),
        reasons: vec![reason],
        winner_from: Some(from.clone()),
    }
}
