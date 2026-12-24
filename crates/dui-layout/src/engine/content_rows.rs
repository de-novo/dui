//! Automatic rows of a grid whose height follows its contents.
//!
//! CSS Grid 1 §12.6: the rows of such a grid grow to their contents without a limit, for the
//! space is not known yet. In a flex row the solver counts the height of the row as that space.
//! Items that clip their overflow have no automatic minimum, so their rows would share that
//! height and cut the text.
use super::{output::LayoutError, tree_build::builder::Builder};
use taffy::prelude::{
    AlignItems, Display, FlexDirection, MaxTrackSizingFunction, MinTrackSizingFunction, Position,
    minmax,
};

/// Starts the automatic rows of such grids at the height of their contents.
pub(super) fn apply(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    let mut grids = Vec::new();
    for record in &builder.records {
        let Some(parent) = record.parent else {
            continue;
        };
        let grid = builder.tree.style(record.taffy)?;
        let row = builder.tree.style(parent)?;
        if grid.display == Display::Grid
            && grid.size.height.is_auto()
            && grid.max_size.height.is_auto()
            && grid.aspect_ratio.is_none()
            && grid.grid_template_rows.is_empty()
            && grid.grid_auto_rows.is_empty()
            && !matches!(grid.position, Position::Absolute | Position::Fixed)
            && row.display == Display::Flex
            && matches!(
                row.flex_direction,
                FlexDirection::Row | FlexDirection::RowReverse
            )
            && matches!(
                grid.align_self.unwrap_or(row.align_items),
                AlignItems::CENTER
                    | AlignItems::START
                    | AlignItems::END
                    | AlignItems::FLEX_START
                    | AlignItems::FLEX_END
                    | AlignItems::BASELINE
            )
        {
            grids.push(record.taffy);
        }
    }
    for grid in grids {
        let mut style = builder.tree.style(grid)?.clone();
        style.grid_auto_rows = vec![minmax(
            MinTrackSizingFunction::max_content(),
            MaxTrackSizingFunction::auto(),
        )];
        builder.tree.set_style(grid, style)?;
    }
    Ok(())
}
