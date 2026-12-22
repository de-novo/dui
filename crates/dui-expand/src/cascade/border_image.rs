//! Border images (CSS Backgrounds 3 §6).
//!
//! `border-image` is a shorthand of five longhands. The model keeps one nine-slice value
//! under `borderImage`, decided by `border-image-source`. The other four longhands are
//! independent cascade properties, so each one is decided on its own and then written
//! into the source winner. An absent longhand keeps its initial value. A longhand whose
//! decision cannot be proven leaves the whole value unresolved with that reason.

use super::{
    Decision, ElementCascadeCtx, ElementTree, FILL_LONGHAND_DECISION_CACHE, Viewport,
    cascade_css_property_id, decide_simple, element_context_id, inferred_candidate_rule_ids,
    resolve_css_wide_keyword_before_mapping, resolve_custom_properties, singleton, sm,
    style_value_css_text,
};

/// An inherited border image keeps font-relative widths and outsets unresolved: their
/// computed value is absolute (CSS Backgrounds 3 §6.4, §6.5), measured at the parent.
pub(super) const INHERITED_FONT_RELATIVE: &str =
    "an inherited border image needs its font-relative widths and outsets made absolute";

/// Whether a nine-slice width or outset uses a unit that `compounds` accepts.
pub(super) fn font_relative(
    value: &sm::StyleValue,
    compounds: impl Fn(sm::LengthUnit) -> bool,
) -> bool {
    let sm::StyleValue::NineSlice { width, outset, .. } = value else {
        return false;
    };
    width
        .iter()
        .chain(outset.iter())
        .any(|amount| match amount {
            sm::NineSliceAmount::Length(length) => {
                length.terms().iter().any(|term| compounds(term.unit))
            }
            sm::NineSliceAmount::Number(_) | sm::NineSliceAmount::Keyword(_) => false,
        })
}

/// Whether a reflection's offset or its nine-slice mask uses a unit that `compounds`
/// accepts.
pub(super) fn reflection_font_relative(
    value: &sm::StyleValue,
    compounds: impl Fn(sm::LengthUnit) -> bool,
) -> bool {
    let sm::StyleValue::Reflection { offset, mask, .. } = value else {
        return false;
    };
    compounds(offset.unit)
        || mask
            .as_deref()
            .is_some_and(|mask| font_relative(mask, &compounds))
}

/// Why an inherited source with the element's own parts is not composed.
pub(super) const INHERITED_SOURCE_ONLY: &str =
    "border-image-source: inherit needs the parent's source without its other parts";

/// The longhand that decides whether there is a border image.
pub(super) const SOURCE: &str = "border-image-source";

/// The longhands written into the source winner, in shorthand order.
pub(super) const PARTS: [&str; 4] = [
    "border-image-slice",
    "border-image-width",
    "border-image-outset",
    "border-image-repeat",
];

/// Whether a longhand is one of the parts written into the source winner.
pub(super) fn is_part(css_property: &str) -> bool {
    PARTS.contains(&css_property)
}

fn family_part_decision(
    property: sm::StyleProperty,
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
    if rule_ids.is_empty() {
        return Decision::Absent;
    }
    let context = element_context_id(table, tree, element, viewport, color_scheme);
    let key = (
        tree.table_identity,
        context,
        cascade_css_property_id(css_property),
    );
    if let Some(cached) =
        FILL_LONGHAND_DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    let ctx = || ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    };
    let properties = singleton(css_property);
    let cache_key = Some(rule_ids.identity);
    let decision = decide_simple(ctx(), &rule_ids, &properties, None, None, cache_key);
    let decision = resolve_custom_properties(decision, property, &properties, ctx());
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        property,
        css_property,
        &properties,
        None,
        &rule_ids,
        None,
        cache_key,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    FILL_LONGHAND_DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

/// The decision of one border-image longhand on its own.
pub(super) fn part_decision(
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    family_part_decision(
        sm::StyleProperty::BorderImage,
        css_property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    )
}

/// The decision of one `-webkit-mask-box-image` longhand on its own.
pub(super) fn mask_part_decision(
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    family_part_decision(
        sm::StyleProperty::MaskBorder,
        css_property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    )
}

/// The text a longhand winner contributes, or `None` when it is not plain CSS text.
fn part_text(
    css_property: &str,
    value: &sm::StyleValue,
    initial: fn(&str) -> Option<&'static str>,
) -> Option<String> {
    let text = match value {
        sm::StyleValue::Unresolved { text, .. } => text.clone(),
        sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Length { .. } => style_value_css_text(value)?,
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Token { .. } => return None,
    };
    let lower = text.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return initial(css_property).map(str::to_owned);
    }
    Some(lower)
}

/// A nine-slice property composed from a source winner and four part longhands.
struct Family {
    property: sm::StyleProperty,
    parts: [&'static str; 4],
    set_part: fn(&mut sm::StyleValue, &str, &str) -> Option<()>,
    initial: fn(&str) -> Option<&'static str>,
    label: &'static str,
}

const BORDER_IMAGE: Family = Family {
    property: sm::StyleProperty::BorderImage,
    parts: PARTS,
    set_part: dui_css::border_image::set_part,
    initial: dui_css::border_image::initial,
    label: "border-image",
};

/// The longhand that decides whether there is a mask border.
pub(super) const MASK_SOURCE: &str = "-webkit-mask-box-image-source";

/// The mask border longhands written into the source winner, in shorthand order.
pub(super) const MASK_PARTS: [&str; 4] = [
    "-webkit-mask-box-image-slice",
    "-webkit-mask-box-image-width",
    "-webkit-mask-box-image-outset",
    "-webkit-mask-box-image-repeat",
];

/// Mask borders, read from the `-webkit-mask-box-image` longhands (CSS Masking 1 §6).
const MASK_BORDER: Family = Family {
    property: sm::StyleProperty::MaskBorder,
    parts: MASK_PARTS,
    set_part: dui_css::mask_border::set_part,
    initial: dui_css::mask_border::initial,
    label: "mask-box-image",
};

/// Whether the parts change the composed value: there is an image, or the whole value comes
/// from the parent.
pub(super) fn reads_parts(decision: &Decision) -> bool {
    match decision {
        Decision::Winner { value, .. } => {
            matches!(value, sm::StyleValue::NineSlice { .. })
                || matches!(value, sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inherit"))
        }
        Decision::Absent | Decision::Unresolved { .. } => false,
    }
}

pub(super) fn compose(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    compose_family(
        &BORDER_IMAGE,
        decision,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    )
}

pub(super) fn compose_mask_border(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    compose_family(
        &MASK_BORDER,
        decision,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    )
}

fn compose_family(
    family: &Family,
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    compose_family_parts(family, decision, &|css_property| {
        family_part_decision(
            family.property,
            css_property,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        )
    })
}

/// Writes the winners of the other four border-image longhands into the winner of the
/// source.
pub(super) fn compose_parts(decision: Decision, part: &dyn Fn(&str) -> Decision) -> Decision {
    compose_family_parts(&BORDER_IMAGE, decision, part)
}

/// Writes the winners of the other four `-webkit-mask-box-image` longhands into the
/// winner of its source.
pub(super) fn compose_mask_parts(decision: Decision, part: &dyn Fn(&str) -> Decision) -> Decision {
    compose_family_parts(&MASK_BORDER, decision, part)
}

/// Writes the winners of a family's other four longhands into the winner of its source.
fn compose_family_parts(
    family: &Family,
    decision: Decision,
    part: &dyn Fn(&str) -> Decision,
) -> Decision {
    let Decision::Winner {
        mut value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    // Only the source is inherited: the child's own parts still apply (§6). The model has
    // no value for a parent's source without its parts, so a mixed case stays unresolved.
    if matches!(&value, sm::StyleValue::Keyword { value: keyword } if keyword.eq_ignore_ascii_case("inherit"))
    {
        let whole = family.parts.iter().all(|css_property| {
            matches!(
                part(css_property),
                Decision::Winner { value: sm::StyleValue::Keyword { value: keyword }, .. }
                    if keyword.eq_ignore_ascii_case("inherit")
            )
        });
        if !whole {
            let reason = INHERITED_SOURCE_ONLY.to_owned();
            value = sm::StyleValue::Unresolved {
                text: format!("{}-source: inherit ({reason})", family.label),
                reason,
                refinement: None,
            };
        }
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    if !matches!(value, sm::StyleValue::NineSlice { .. }) {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let mut failure = None;
    for css_property in family.parts {
        match part(css_property) {
            Decision::Absent => {}
            Decision::Unresolved { reason, .. } => {
                failure = Some((format!("{css_property}: {reason}"), reason));
                break;
            }
            Decision::Winner { value: winner, .. } => {
                let applied = part_text(css_property, &winner, family.initial)
                    .and_then(|text| (family.set_part)(&mut value, css_property, &text));
                if applied.is_none() {
                    let reason =
                        format!("{css_property} winner is not a valid {} part", family.label);
                    failure = Some((format!("{css_property}: {reason}"), reason));
                    break;
                }
            }
        }
    }
    let value = match failure {
        Some((text, reason)) => sm::StyleValue::Unresolved {
            text,
            reason,
            refinement: None,
        },
        None => value,
    };
    Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    }
}
