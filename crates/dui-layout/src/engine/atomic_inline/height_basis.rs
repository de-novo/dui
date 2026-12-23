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
        tree_build::{
            builder::Builder,
            record::{Record, record_geometry_unproven},
        },
    },
    style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, length_expression_px},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Display, FlexDirection, Style},
    style::ExpandedDimension,
};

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

/// The box whose used height is a basis, and what the proof reads.
struct HeightProof<'a, 'b> {
    builder: &'a Builder<'b>,
    indices: &'a BTreeMap<u64, usize>,
    depth: usize,
    record: &'a Record,
    style: &'a Style,
    /// The used height of the content box.
    used: f64,
}

impl HeightProof<'_, '_> {
    fn out_of_flow(&self) -> bool {
        matches!(self.record.position.as_deref(), Some("absolute" | "fixed"))
    }

    /// The basis that a box gives its own contents.
    fn basis_of(&self, node: NodeId) -> Result<Option<AtomicOuterHeightBasis>, LayoutError> {
        let Some(&index) = self.indices.get(&u64::from(node)) else {
            return Ok(None);
        };
        atomic_containing_block_height_basis(self.builder, self.indices, index, self.depth + 1)
            .map(Some)
    }

    /// Whether the flex or grid container around the box gives it a definite height. `None`
    /// when what is known about the container does not prove either.
    fn definite_in_container(&self) -> Result<Option<bool>, LayoutError> {
        let Some(parent) = self.record.parent.filter(|_| !self.out_of_flow()) else {
            return Ok(Some(false));
        };
        let parent_style = self
            .builder
            .tree
            .style(parent)
            .map_err(|error| LayoutError(error.to_string()))?;
        if !matches!(parent_style.display, Display::Flex | Display::Grid) {
            return Ok(Some(false));
        }
        let context_proven = self
            .indices
            .get(&u64::from(parent))
            .is_some_and(|&index| !atomic_parent_context_unproven(&self.builder.records[index]));
        if !context_proven {
            return Ok(None);
        }
        // CSS Grid 1 §11: after track sizing the grid area is definite for laying out
        // the item, and a stretched item's resulting size is therefore definite for its
        // contents. Flexbox §9.4 step 11 / §9.8: after the line cross size is
        // determined, a stretched item's cross size is definite for
        // relayout of its contents, including in an auto-sized container.
        let column = matches!(
            parent_style.flex_direction,
            FlexDirection::Column | FlexDirection::ColumnReverse
        );
        if parent_style.display == Display::Flex && column {
            return self.definite_main_size(parent).map(Some);
        }
        Ok(Some(atomic_item_stretches_in_block_axis(
            self.style,
            parent_style,
        )))
    }

    /// With `flex-basis: auto`, the main size property supplies the
    /// flex base size (Flexbox §7.1.1). Flexbox §9.8 then makes the
    /// post-flexing main size definite either because that basis is
    /// definite or because the container's main size is definite.
    fn definite_main_size(&self, parent: NodeId) -> Result<bool, LayoutError> {
        let container_definite = matches!(
            self.basis_of(parent)?,
            Some(AtomicOuterHeightBasis::Definite(_))
        );
        let basis = match self.style.flex_basis.expand() {
            ExpandedDimension::Auto => self.style.size.height.expand(),
            basis => basis,
        };
        Ok(container_definite || matches!(basis, ExpandedDimension::Length(_)))
    }

    fn length_basis(&self) -> AtomicOuterHeightBasis {
        independent_content_height(self.record, self.style)
            .filter(|input| (self.used - input).abs() <= 0.01)
            .map_or(
                AtomicOuterHeightBasis::Unproven,
                AtomicOuterHeightBasis::Definite,
            )
    }

    /// Grid item percentages use the grid area rather than simply the grid
    /// container's content box, and flex items have main/cross-axis special
    /// rules. Keep those recursive cases outside this proof. For an ordinary
    /// in-flow block, a definite containing-block height makes the final
    /// percentage-used height definite; an indefinite one proves `auto`.
    fn percentage_basis(&self) -> Result<AtomicOuterHeightBasis, LayoutError> {
        let Some(parent) = self.record.parent else {
            return Ok(AtomicOuterHeightBasis::Unproven);
        };
        let parent_style = self
            .builder
            .tree
            .style(parent)
            .map_err(|error| LayoutError(error.to_string()))?;
        if matches!(parent_style.display, Display::Flex | Display::Grid) {
            return Ok(AtomicOuterHeightBasis::Unproven);
        }
        Ok(match self.basis_of(parent)? {
            Some(AtomicOuterHeightBasis::Definite(_)) => {
                AtomicOuterHeightBasis::Definite(self.used)
            }
            Some(AtomicOuterHeightBasis::Auto) => AtomicOuterHeightBasis::Auto,
            Some(AtomicOuterHeightBasis::Unproven) | None => AtomicOuterHeightBasis::Unproven,
        })
    }

    /// An automatic height is content-dependent only when no other definite
    /// sizing rule can supply it. Aspect-ratio transfer, opposed absolute
    /// insets, size containment and table row sizing can make the used height
    /// definite; those proofs are separate and must not be laundered into the
    /// `auto` outcome.
    fn auto_basis(&self) -> AtomicOuterHeightBasis {
        if self.style.aspect_ratio.is_some()
            || self.out_of_flow()
            || self.record.container_type.as_deref() == Some("size")
            || matches!(
                self.record.display.as_deref(),
                Some("table-cell" | "table-caption")
            )
        {
            AtomicOuterHeightBasis::Unproven
        } else {
            AtomicOuterHeightBasis::Auto
        }
    }
}

/// The height basis an in-flow atomic inline root sees in the block container
/// whose inline formatting context contains it. This follows the relayout part
/// of the flex/grid algorithms: once a stretched cross size, flexed main size
/// or grid area has been established, contents are laid out again with that
/// size treated as definite. The used size is read only after that proof; a
/// content-dependent box instead proves the CSS2 `auto` outcome.
pub(in crate::engine) fn atomic_containing_block_height_basis(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    record_index: usize,
    depth: usize,
) -> Result<AtomicOuterHeightBasis, LayoutError> {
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
    let proof = HeightProof {
        builder,
        indices,
        depth,
        record,
        style,
        used,
    };
    match proof.definite_in_container()? {
        Some(true) => return Ok(AtomicOuterHeightBasis::Definite(used)),
        Some(false) => {}
        None => return Ok(AtomicOuterHeightBasis::Unproven),
    }
    match style.size.height.expand() {
        ExpandedDimension::Length(_) => Ok(proof.length_basis()),
        ExpandedDimension::Percent(_) => proof.percentage_basis(),
        ExpandedDimension::Auto => Ok(proof.auto_basis()),
        // Intrinsic sizing keywords are not plain `auto`; whether their used size
        // is definite depends on the sizing keyword and layout context. Until that
        // proof is implemented they must not be laundered into the `auto` outcome.
        _ => Ok(AtomicOuterHeightBasis::Unproven),
    }
}
