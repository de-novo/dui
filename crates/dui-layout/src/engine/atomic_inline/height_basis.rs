//! The height that percentages inside an atomic inline box refer to.

use crate::{
    engine::{
        container_units::sizing_proof::atomic_parent_context_unproven,
        content_box::layout_content_height,
        output::LayoutError,
        percentages::{
            bases::independent_content_height,
            length_evidence::pending_percentage_length_expression,
        },
        style_values::{keyword, length_contains_percentage, style_value_length_expression},
        tree_build::{builder::Builder, record::record_geometry_unproven},
    },
    style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, length_expression_px},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::prelude::{Display, FlexDirection, Style};

/// How the block containing block outside an atomic inline box treats a
/// percentage height on that atomic box's root. `Auto` is a proven CSS outcome,
/// not a missing proof: CSS2 §10.5 computes the percentage to `auto` when the
/// containing block's height depends on content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::engine) enum AtomicOuterHeightBasis {
    Auto,
    Definite(f64),
    Unproven,
}

/// Whether a vertical padding or border length is proven without a percentage. Percentage
/// padding resolves against the containing block's width, which the inline path does not
/// know when it builds items, so it is not a proven edge.
fn proven_vertical_edge(value: Option<&sm::StyleValue>) -> bool {
    match value {
        None => true,
        Some(sm::StyleValue::Number { value }) => *value == 0.0,
        Some(
            value @ (sm::StyleValue::Length { .. }
            | sm::StyleValue::Clamp { .. }
            | sm::StyleValue::LengthExpression { .. }),
        ) => !length_contains_percentage(value),
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => proven_vertical_edge(Some(resolved)),
        Some(_) => false,
    }
}

fn proven_vertical_edges(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    [
        sm::StyleProperty::PaddingTop,
        sm::StyleProperty::PaddingBottom,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderBottomWidth,
    ]
    .iter()
    .all(|property| proven_vertical_edge(values.get(property)))
}

/// Whether `min-height` / `max-height` leave the specified height unchanged: absent, or
/// their initial values. Other limits stay out of this proof rather than being clamped
/// against an unverified basis.
fn no_vertical_size_limit(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    let min = match values.get(&sm::StyleProperty::MinHeight) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "auto",
        Some(sm::StyleValue::Number { value }) | Some(sm::StyleValue::Length { value, .. }) => {
            *value == 0.0
        }
        Some(_) => false,
    };
    let max = match values.get(&sm::StyleProperty::MaxHeight) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "none",
        Some(_) => false,
    };
    min && max
}

/// The content-box height an atomic inline box offers its in-flow children as a percentage
/// basis. CSS2 §10.5 resolves a percentage height against the containing block's height
/// when that height does not depend on content; for an atomic inline-block or inline-flex
/// box that is its content box. The proof needs a specified, non-percentage height, no
/// min/max limit, proven non-percentage vertical padding and borders, and no unresolved
/// geometry on the box itself. For a flex container the basis is the definite cross size
/// of its items only on a horizontal main axis (CSS Flexbox 1 §9.8); in a column container
/// the item's height is its flexible main size, so that case stays unproven. A grid item
/// resolves against its grid area (CSS Grid 1 §9), which needs track sizing, so an
/// inline-grid offers no basis here.
pub(in crate::engine) fn atomic_percent_height_basis(
    style: &ComputedStyle,
    unresolved: &[String],
    border_box_height: Option<f64>,
    vertical_extras: f64,
) -> Option<f64> {
    let display = keyword(&style.values, sm::StyleProperty::Display)?;
    let horizontal_flex = display == "inline-flex"
        && keyword(&style.values, sm::StyleProperty::Direction)
            .is_none_or(|direction| matches!(direction, "row" | "row-reverse"));
    if !(display == "inline-block" || horizontal_flex)
        || !no_vertical_size_limit(&style.values)
        || !proven_vertical_edges(&style.values)
        || style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Direction)
        || unresolved.iter().any(|entry| {
            crate::unresolved_entry_property(entry).is_none_or(crate::property_affects_geometry)
        })
    {
        return None;
    }
    let basis = border_box_height? - vertical_extras;
    (basis.is_finite() && basis >= 0.0).then_some(basis)
}

/// Whether `align-items` / `align-self` places a flex item with a definite cross size at the
/// cross-start edge: `normal` and `stretch` behave as `flex-start` for such an item
/// (CSS Flexbox 1 §8.3, §9.4 step 11), as do the start keywords. `align-self: auto`
/// defers to the container.
pub(in crate::engine) fn flex_cross_start(
    style: &ComputedStyle,
    property: sm::StyleProperty,
) -> bool {
    !style.unresolved_values.contains_key(&property)
        && match style.values.get(&property) {
            None => true,
            Some(sm::StyleValue::Keyword { value }) => matches!(
                value.as_str(),
                "auto" | "normal" | "stretch" | "flex-start" | "start" | "self-start"
            ),
            Some(_) => false,
        }
}

/// CSS Values 4 §10.9 resolves a `<length-percentage>` calc against the same basis as a
/// bare percentage. Only a pending calc with a percentage term resolves here. The item's
/// own font metrics are not known in this path, so `ch`, `ex`, `lh` and similar units
/// leave the value unresolved.
pub(in crate::engine) fn atomic_percentage_calc_height(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    basis: f64,
) -> Option<f64> {
    let expression =
        style_value_length_expression(style.unresolved_values.get(&sm::StyleProperty::Height)?)?;
    if !expression.contains_percentage()
        || !no_vertical_size_limit(&style.values)
        || !proven_vertical_edges(&style.values)
        || style
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("position:") || entry.starts_with("display:"))
    {
        return None;
    }
    let mut env = env;
    env.font = FontUnitMetrics::default();
    let height = length_expression_px(expression, env, font_size, Some(basis), None)?.max(0.0);
    height.is_finite().then_some(height)
}

pub(super) fn atomic_root_has_percentage_height_input(style: &ComputedStyle) -> bool {
    [
        sm::StyleProperty::Height,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
    ]
    .iter()
    .any(|property| {
        style
            .values
            .get(property)
            .is_some_and(length_contains_percentage)
            || pending_percentage_length_expression(style, *property).is_some()
    })
}

/// Whether a flex or grid item's automatic block size is stretched to its line
/// or grid area. Flex `normal` always behaves as stretch. Grid `normal` is
/// stretch-like here only for a non-replaced box with no preferred aspect ratio;
/// the atomic containing blocks using this proof are ordinary non-replaced flow
/// boxes.
fn atomic_item_stretches_in_block_axis(item_style: &Style, parent_style: &Style) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedDimension, ExpandedLengthPercentageAuto};
    let alignment = item_style
        .align_self
        .unwrap_or(parent_style.align_items)
        .keyword();
    let normal_ratio_exception = parent_style.display == Display::Grid
        && alignment == AlignItemsKeyword::Normal
        && item_style.aspect_ratio.is_some();
    if !matches!(
        alignment,
        AlignItemsKeyword::Normal | AlignItemsKeyword::Stretch
    ) || normal_ratio_exception
        || !matches!(item_style.size.height.expand(), ExpandedDimension::Auto)
    {
        return false;
    }
    !matches!(
        item_style.margin.top.expand(),
        ExpandedLengthPercentageAuto::Auto
    ) && !matches!(
        item_style.margin.bottom.expand(),
        ExpandedLengthPercentageAuto::Auto
    )
}

/// The height basis an in-flow atomic inline root sees in the block container
/// whose inline formatting context contains it. This follows the relayout part
/// of the flex/grid algorithms: once a stretched cross size, flexed main size
/// or grid area has been established, contents are laid out again with that
/// size treated as definite. The used size is read only after that proof; a
/// content-dependent box instead proves the CSS2 `auto` outcome.
pub(super) fn atomic_containing_block_height_basis(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    record_index: usize,
    depth: usize,
) -> Result<AtomicOuterHeightBasis, LayoutError> {
    use taffy::style::ExpandedDimension;
    if depth > 24 {
        return Ok(AtomicOuterHeightBasis::Unproven);
    }
    let Some(record) = builder.records.get(record_index) else {
        return Ok(AtomicOuterHeightBasis::Unproven);
    };
    if !matches!(
        record.display.as_deref(),
        Some(
            "block"
                | "flow-root"
                | "inline-block"
                | "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "list-item"
                | "table-cell"
                | "table-caption"
        )
    ) || record_geometry_unproven(record)
    {
        return Ok(AtomicOuterHeightBasis::Unproven);
    }
    let style = builder
        .tree
        .style(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let layout = builder
        .tree
        .layout(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let used = layout_content_height(layout);
    if !used.is_finite() {
        return Ok(AtomicOuterHeightBasis::Unproven);
    }
    let height_input = style.size.height.expand();

    if !matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        && let Some(parent) = record.parent
    {
        let parent_style = builder
            .tree
            .style(parent)
            .map_err(|error| LayoutError(error.to_string()))?;
        let parent_context_proven = !matches!(parent_style.display, Display::Flex | Display::Grid)
            || indices
                .get(&u64::from(parent))
                .is_some_and(|&parent_index| {
                    !atomic_parent_context_unproven(&builder.records[parent_index])
                });
        if !parent_context_proven {
            return Ok(AtomicOuterHeightBasis::Unproven);
        }
        match parent_style.display {
            Display::Flex
                if matches!(
                    parent_style.flex_direction,
                    FlexDirection::Row | FlexDirection::RowReverse
                ) =>
            {
                // Flexbox §9.4 step 11 / §9.8: after the line cross size is
                // determined, a stretched item's cross size is definite for
                // relayout of its contents, including in an auto-sized container.
                if atomic_item_stretches_in_block_axis(style, parent_style) {
                    return Ok(AtomicOuterHeightBasis::Definite(used));
                }
            }
            Display::Flex
                if matches!(
                    parent_style.flex_direction,
                    FlexDirection::Column | FlexDirection::ColumnReverse
                ) =>
            {
                let mut container_definite = false;
                if let Some(&parent_index) = indices.get(&u64::from(parent)) {
                    container_definite = matches!(
                        atomic_containing_block_height_basis(
                            builder,
                            indices,
                            parent_index,
                            depth + 1,
                        )?,
                        AtomicOuterHeightBasis::Definite(_)
                    );
                }
                let basis = style.flex_basis.expand();
                // With `flex-basis: auto`, the main size property supplies the
                // flex base size (Flexbox §7.1.1). Flexbox §9.8 then makes the
                // post-flexing main size definite either because that basis is
                // definite or because the container's main size is definite.
                let definite_basis = match basis {
                    ExpandedDimension::Length(_) => true,
                    ExpandedDimension::Percent(_) => container_definite,
                    ExpandedDimension::Auto => match height_input {
                        ExpandedDimension::Length(_) => true,
                        ExpandedDimension::Percent(_) => container_definite,
                        _ => false,
                    },
                    _ => false,
                };
                if definite_basis || container_definite {
                    return Ok(AtomicOuterHeightBasis::Definite(used));
                }
            }
            // CSS Grid 1 §11: after track sizing the grid area is definite for laying out
            // the item, and a stretched item's resulting size is therefore definite for its
            // contents.
            Display::Grid if atomic_item_stretches_in_block_axis(style, parent_style) => {
                return Ok(AtomicOuterHeightBasis::Definite(used));
            }
            _ => {}
        }
    }

    match height_input {
        ExpandedDimension::Length(_) => {
            let Some(input) = independent_content_height(record, style) else {
                return Ok(AtomicOuterHeightBasis::Unproven);
            };
            if (used - input).abs() <= 0.01 {
                Ok(AtomicOuterHeightBasis::Definite(input))
            } else {
                Ok(AtomicOuterHeightBasis::Unproven)
            }
        }
        ExpandedDimension::Percent(_) => {
            // Grid item percentages use the grid area rather than simply the grid
            // container's content box, and flex items have main/cross-axis special
            // rules. Keep those recursive cases outside this proof. For an ordinary
            // in-flow block, a definite containing-block height makes the final
            // percentage-used height definite; an indefinite one proves `auto`.
            let Some(parent) = record.parent else {
                return Ok(AtomicOuterHeightBasis::Unproven);
            };
            let parent_style = builder
                .tree
                .style(parent)
                .map_err(|error| LayoutError(error.to_string()))?;
            if matches!(parent_style.display, Display::Flex | Display::Grid) {
                return Ok(AtomicOuterHeightBasis::Unproven);
            }
            let Some(&parent_index) = indices.get(&u64::from(parent)) else {
                return Ok(AtomicOuterHeightBasis::Unproven);
            };
            match atomic_containing_block_height_basis(builder, indices, parent_index, depth + 1)? {
                AtomicOuterHeightBasis::Definite(_) => Ok(AtomicOuterHeightBasis::Definite(used)),
                AtomicOuterHeightBasis::Auto => Ok(AtomicOuterHeightBasis::Auto),
                AtomicOuterHeightBasis::Unproven => Ok(AtomicOuterHeightBasis::Unproven),
            }
        }
        ExpandedDimension::Auto => {
            // An automatic height is content-dependent only when no other definite
            // sizing rule can supply it. Aspect-ratio transfer, opposed absolute
            // insets, size containment and table row sizing can make the used height
            // definite; those proofs are separate and must not be laundered into the
            // `auto` outcome.
            if style.aspect_ratio.is_some()
                || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
                || record.container_type.as_deref() == Some("size")
                || matches!(
                    record.display.as_deref(),
                    Some("table-cell" | "table-caption")
                )
            {
                Ok(AtomicOuterHeightBasis::Unproven)
            } else {
                Ok(AtomicOuterHeightBasis::Auto)
            }
        }
        // Intrinsic sizing keywords are not plain `auto`; whether their used size
        // is definite depends on the sizing keyword and layout context. Until that
        // proof is implemented they must not be laundered into the `auto` outcome.
        _ => Ok(AtomicOuterHeightBasis::Unproven),
    }
}
