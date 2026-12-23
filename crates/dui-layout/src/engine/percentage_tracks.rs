//! Grid tracks that add a percentage and a length, such as `calc(50% - 10px)`.
//!
//! The solver holds one unit per track. CSS Grid 1 §7.2.1: a percentage is of the content box
//! of the grid, and `auto` while the size of that box depends on the tracks; the box then
//! keeps the size it got that way. So a grid is laid out with `auto` in the place of such a
//! track first, and then with the pixels its size gives.
use super::{
    container_units::length_evidence::container_property_name,
    content_box::{layout_content_height, layout_content_width},
    grid_tracks::grid_tracks,
    leaf_context::LeafContext,
    output::LayoutError,
    tree_build::{builder::Builder, record::record_layout_env},
};
use crate::style::LayoutEnvironment;
use dui_core::source_model as sm;
use sm::StyleProperty as P;
use taffy::{
    AvailableSpace, NodeId, TaffyTree,
    prelude::{BoxSizing, Dimension, Size, TrackSizingFunction},
};

#[derive(Clone, Copy)]
enum List {
    Columns,
    Rows,
    AutoColumns,
    AutoRows,
}

impl List {
    const ALL: [Self; 4] = [Self::Columns, Self::Rows, Self::AutoColumns, Self::AutoRows];

    fn property(self) -> P {
        match self {
            Self::Columns => P::GridTemplateColumns,
            Self::Rows => P::GridTemplateRows,
            Self::AutoColumns => P::GridAutoColumns,
            Self::AutoRows => P::GridAutoRows,
        }
    }

    fn is_rows(self) -> bool {
        matches!(self, Self::Rows | Self::AutoRows)
    }

    fn content_size(self, layout: &taffy::Layout) -> f64 {
        if self.is_rows() {
            layout_content_height(layout)
        } else {
            layout_content_width(layout)
        }
    }
}

/// One track list of a grid, with the lengths of its box to read it by.
struct TrackList {
    grid: NodeId,
    list: List,
    tracks: Vec<sm::GridTrack>,
    env: LayoutEnvironment,
    font_size: f64,
}

impl TrackList {
    fn all_of(builder: &Builder<'_>) -> Vec<Self> {
        let mut lists = Vec::new();
        for record in &builder.records {
            for list in List::ALL {
                let value = record.unresolved_values.get(&list.property());
                if let Some(sm::StyleValue::Tracks { tracks }) = value {
                    lists.push(Self {
                        grid: record.taffy,
                        list,
                        tracks: tracks.clone(),
                        env: record_layout_env(builder.env, record),
                        font_size: record.font_size,
                    });
                }
            }
        }
        lists
    }

    /// The tracks with every sum of a percentage as `replace` gives it. `None` when a length
    /// has a unit without a known size.
    fn replaced(&self, replace: &dyn Fn(&sm::LengthSum) -> Option<sm::GridTrack>) -> Option<Self> {
        let tracks = self.tracks.iter().map(|track| in_track(track, replace));
        Some(Self {
            tracks: tracks.collect::<Option<_>>()?,
            ..*self
        })
    }

    /// The tracks before the size of the grid is known.
    fn automatic(&self) -> Option<Self> {
        self.replaced(&|length| {
            crate::length_sum::px(length, self.env, self.font_size, 0.0)
                .map(|_| sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto))
        })
    }

    /// The tracks in a grid whose content box measures `size`.
    fn sized(&self, size: f64) -> Option<Self> {
        self.replaced(&|length| {
            let px = crate::length_sum::px(length, self.env, self.font_size, size)?;
            // The solver applies the zoom that `px` already holds.
            Some(sm::GridTrack::Length(sm::LengthSum::px(px / self.env.zoom)))
        })
    }

    fn for_solver<T: From<TrackSizingFunction>>(&self) -> Option<Vec<T>> {
        let tracks = sm::StyleValue::Tracks {
            tracks: self.tracks.clone(),
        };
        grid_tracks(Some(&tracks), self.env, self.font_size)
    }

    /// Gives the tracks to the solver. Says whether it can hold them.
    fn set(&self, tree: &mut TaffyTree<LeafContext>) -> Result<bool, LayoutError> {
        let mut style = tree.style(self.grid)?.clone();
        let set = match self.list {
            List::Columns => self.for_solver().map(|t| style.grid_template_columns = t),
            List::Rows => self.for_solver().map(|t| style.grid_template_rows = t),
            List::AutoColumns => self.for_solver().map(|t| style.grid_auto_columns = t),
            List::AutoRows => self.for_solver().map(|t| style.grid_auto_rows = t),
        };
        if set.is_some() {
            tree.set_style(self.grid, style)?;
        }
        Ok(set.is_some())
    }
}

fn in_track(
    track: &sm::GridTrack,
    replace: &dyn Fn(&sm::LengthSum) -> Option<sm::GridTrack>,
) -> Option<sm::GridTrack> {
    match track {
        sm::GridTrack::Length(length) if crate::length_sum::adds_percentage(length) => {
            replace(length)
        }
        sm::GridTrack::MinMax(track) => Some(sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(in_track(&track.min, replace)?),
            max: Box::new(in_track(&track.max, replace)?),
        })),
        sm::GridTrack::Length(_) | sm::GridTrack::Fraction(_) | sm::GridTrack::Keyword(_) => {
            Some(track.clone())
        }
    }
}

/// Sizes the tracks that add a percentage and a length, outer grids first. The columns come
/// before the rows, whose content is as high as its width makes it.
pub(super) fn resolve(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut lists = Vec::new();
    for list in TrackList::all_of(builder) {
        if let Some(automatic) = list.automatic()
            && automatic.set(&mut builder.tree)?
        {
            lists.push(list);
        }
    }
    if lists.is_empty() {
        return Ok(());
    }
    lists.sort_by_key(|list| (list.list.is_rows(), depth(&builder.tree, list.grid)));
    builder.compute_layout(root, available)?;
    for list in lists {
        let grid = *builder.tree.layout(list.grid)?;
        let size = list.list.content_size(&grid);
        let sized = list.sized(size);
        if !sized.map_or(Ok(false), |sized| sized.set(&mut builder.tree))? {
            continue;
        }
        builder.compute_layout(root, available)?;
        if (list.list.content_size(builder.tree.layout(list.grid)?) - size).abs() > 0.001 {
            keep_size(&mut builder.tree, &list, &grid)?;
            builder.compute_layout(root, available)?;
        }
        proven(builder, &list);
    }
    Ok(())
}

fn depth(tree: &TaffyTree<LeafContext>, node: NodeId) -> usize {
    std::iter::successors(tree.parent(node), |parent| tree.parent(*parent)).count()
}

/// The size of the grid in the axis of the list stays what `grid` says.
fn keep_size(
    tree: &mut TaffyTree<LeafContext>,
    list: &TrackList,
    grid: &taffy::Layout,
) -> Result<(), LayoutError> {
    let mut style = tree.style(list.grid)?.clone();
    let content = style.box_sizing == BoxSizing::ContentBox;
    let length = |border_box: f32| {
        Dimension::length(if content {
            list.list.content_size(grid) as f32
        } else {
            border_box
        })
    };
    if list.list.is_rows() {
        style.size.height = length(grid.size.height);
    } else {
        style.size.width = length(grid.size.width);
    }
    tree.set_style(list.grid, style)?;
    Ok(())
}

/// Takes back the note that the tracks have no size.
fn proven(builder: &mut Builder<'_>, list: &TrackList) {
    let property = list.list.property();
    let prefix = format!("{}:", container_property_name(property));
    for record in &mut builder.records {
        if record.taffy == list.grid {
            record.unresolved_values.remove(&property);
            record
                .unresolved
                .retain(|entry| !entry.starts_with(&prefix));
        }
    }
}
