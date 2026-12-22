//! Flexible grid rows that together take less than one share of the grid.
//!
//! CSS Grid 1 §12.1: a grid without a height gets it from its rows, and rows that depend on
//! that height are sized again within it. `0.5fr` is first half of its content and then half
//! of that height, which every step of an opening `0fr` to `1fr` row shows.
use super::{output::LayoutError, tree_build::builder::Builder};
use taffy::{
    AvailableSpace, GridTemplateComponent, NodeId, TrackSizingFunction,
    prelude::{BoxSizing, Dimension, Display, LengthPercentageAuto, Size},
};

/// Lays out such grids once more with the height they came to, outer grids first.
pub(super) fn settle(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut grids = Vec::new();
    for record in &builder.records {
        let style = builder.tree.style(record.taffy)?;
        if style.display == Display::Grid
            && style.size.height.is_auto()
            && takes_part_of_a_share(&style.grid_template_rows)
        {
            grids.push(record.taffy);
        }
    }
    for grid in grids {
        let mut style = builder.tree.style(grid)?.clone();
        // A maximum limits the grid, not the first size of its rows.
        if !style.max_size.height.is_auto() {
            let mut free = style.clone();
            free.max_size.height = LengthPercentageAuto::auto();
            builder.tree.set_style(grid, free)?;
            builder.compute_layout(root, available)?;
        }
        let layout = builder.tree.layout(grid)?;
        let edges = [layout.padding, layout.border].map(|edge| edge.top + edge.bottom);
        style.size.height = Dimension::length(match style.box_sizing {
            BoxSizing::BorderBox => layout.size.height,
            BoxSizing::ContentBox => layout.size.height - edges.iter().sum::<f32>(),
        });
        builder.tree.set_style(grid, style)?;
        builder.compute_layout(root, available)?;
    }
    Ok(())
}

/// Shares that fill the grid come out the same the second time.
fn takes_part_of_a_share(rows: &[GridTemplateComponent<String>]) -> bool {
    let share = |track: &TrackSizingFunction| {
        let size = track.max_sizing_function();
        size.is_fr().then(|| size.into_raw().value())
    };
    let tracks = rows.iter().flat_map(|row| match row {
        GridTemplateComponent::Single(track) => std::slice::from_ref(track),
        GridTemplateComponent::Repeat(repeated) => repeated.tracks.as_slice(),
    });
    let sum: f32 = tracks.filter_map(share).sum();
    sum > 0.0 && sum < 1.0
}
