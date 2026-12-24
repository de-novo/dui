//! Rows that are as wide as their content while their items take shares of the width
//! (`flex: 1`). The width of such a row is its fit-content size (CSS Sizing 3 §5.1), for which
//! an item counts with its content (CSS Flexbox 1 §9.9), whatever length its share starts from.

use super::{output::LayoutError, tree_build::builder::Builder};
use taffy::{
    NodeId,
    prelude::{Dimension, Display, FlexDirection, FlexWrap, Position, Style},
};

/// The rows whose width has to be measured, inner ones first.
pub(super) fn of(builder: &Builder<'_>) -> Result<Vec<NodeId>, LayoutError> {
    let mut rows = Vec::new();
    for record in &builder.records {
        let style = builder.tree.style(record.taffy)?;
        if !is_row(style) || !is_fitted(style, record.parent, builder)? {
            continue;
        }
        for child in builder.tree.children(record.taffy)? {
            if takes_share(builder.tree.style(child)?) {
                rows.push(record.taffy);
                break;
            }
        }
    }
    Ok(rows)
}

fn is_row(style: &Style) -> bool {
    style.display == Display::Flex
        && matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
        && style.flex_wrap == FlexWrap::NoWrap
}

/// Whether the content gives a box its width: it says so, or a column does not stretch it.
fn is_fitted(
    style: &Style,
    parent: Option<NodeId>,
    builder: &Builder<'_>,
) -> Result<bool, LayoutError> {
    let in_flow = !matches!(style.position, Position::Absolute | Position::Fixed);
    if !in_flow || !style.flex_basis.is_auto() {
        return Ok(false);
    }
    if style.size.width == Dimension::fit_content() {
        return Ok(true);
    }
    let Some(parent) = parent.filter(|_| style.size.width.is_auto()) else {
        return Ok(false);
    };
    let around = builder.tree.style(parent)?;
    let column = around.display == Display::Flex
        && matches!(
            around.flex_direction,
            FlexDirection::Column | FlexDirection::ColumnReverse
        );
    let stretched = style
        .align_self
        .unwrap_or(around.align_items)
        .is_stretch_or_normal();
    Ok(column && !stretched)
}

/// Whether an item grows from a length that is not its content.
fn takes_share(style: &Style) -> bool {
    style.flex_grow > 0.0
        && style.flex_basis.into_option().is_some()
        && !matches!(style.position, Position::Absolute | Position::Fixed)
}
