//! The cells along a grid gap, for gap decorations that break at spanning items or hide
//! beside empty areas (CSS Gaps 1 §2).
//!
//! A gap crosses one track of the other axis per cell. A cell records whether a grid item
//! occupies the track on either side of the gap, and whether one item spans the gap there.
//! Which cells a decoration is drawn over is a painting choice made from these facts.

use crate::GapAxis;
use crate::gaps::Track;
use serde::{Deserialize, Serialize};
use std::ops::Range;
use taffy::DetailedGridItemsInfo;

/// One crossing track along a gap, measured along the gap from the gap's own start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GapCell {
    pub start: f64,
    pub end: f64,
    /// An item occupies the track before the gap (to its left or above it) here.
    pub before: bool,
    /// An item occupies the track after the gap here.
    pub after: bool,
    /// One item covers the tracks on both sides, so the gap runs through it.
    pub spanned: bool,
}

/// The grid area of an item, as 0-based track indices in the solver's logical order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Area {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
}

impl Area {
    /// The solver reports 1-based grid lines over every track, implicit ones included.
    pub(crate) fn of(item: &DetailedGridItemsInfo) -> Self {
        let tracks = |start: u16, end: u16| {
            usize::from(start.saturating_sub(1))..usize::from(end.saturating_sub(1))
        };
        Self {
            rows: tracks(item.row_start, item.row_end),
            columns: tracks(item.column_start, item.column_end),
        }
    }
}

/// The cells of the `axis` gap between the tracks with logical indices `sides`, over the
/// `crossing` tracks of the other axis; `from` is where the gap starts along its length.
pub(crate) fn cells(
    axis: GapAxis,
    sides: (usize, usize),
    crossing: &[Track],
    items: &[Area],
    from: f64,
) -> Vec<GapCell> {
    crossing
        .iter()
        .map(|track| {
            let here: Vec<&Range<usize>> = items
                .iter()
                .filter_map(|area| {
                    let (along, across) = match axis {
                        GapAxis::Column => (&area.rows, &area.columns),
                        GapAxis::Row => (&area.columns, &area.rows),
                    };
                    along.contains(&track.index).then_some(across)
                })
                .collect();
            let occupied = |side: usize| here.iter().any(|across| across.contains(&side));
            GapCell {
                start: track.start - from,
                end: track.end - from,
                before: occupied(sides.0),
                after: occupied(sides.1),
                spanned: here
                    .iter()
                    .any(|across| across.contains(&sides.0) && across.contains(&sides.1)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(index: usize, start: f64, end: f64) -> Track {
        Track { index, start, end }
    }

    #[test]
    fn a_cell_records_the_items_beside_and_across_the_gap() {
        // Three columns and four rows: A | B B, C | D | E, F F | -, and an empty last row.
        let area = |rows: Range<usize>, columns: Range<usize>| Area { rows, columns };
        let items = [
            area(0..1, 0..1),
            area(0..1, 1..3),
            area(1..2, 0..1),
            area(1..2, 1..2),
            area(1..2, 2..3),
            area(2..3, 0..2),
        ];
        let rows = [
            track(0, 0.0, 26.0),
            track(1, 36.0, 62.0),
            track(2, 72.0, 98.0),
            track(3, 108.0, 134.0),
        ];
        let flags = |cells: Vec<GapCell>| -> Vec<(bool, bool, bool)> {
            cells
                .iter()
                .map(|cell| (cell.before, cell.after, cell.spanned))
                .collect()
        };
        let second = cells(GapAxis::Column, (1, 2), &rows, &items, 0.0);
        assert_eq!((second[1].start, second[1].end), (36.0, 62.0));
        assert_eq!(
            flags(second),
            [
                (true, true, true),
                (true, true, false),
                (true, false, false),
                (false, false, false)
            ]
        );
        let columns = [
            track(0, 0.0, 60.0),
            track(1, 76.0, 136.0),
            track(2, 152.0, 212.0),
        ];
        let last = cells(GapAxis::Row, (2, 3), &columns, &items, 10.0);
        assert_eq!((last[0].start, last[2].end), (-10.0, 202.0));
        assert_eq!(
            flags(last),
            [
                (true, false, false),
                (true, false, false),
                (false, false, false)
            ]
        );
    }

    #[test]
    fn grid_lines_become_track_indices() {
        let item = DetailedGridItemsInfo {
            row_start: 2,
            row_end: 3,
            column_start: 1,
            column_end: 3,
        };
        assert_eq!(
            Area::of(&item),
            Area {
                rows: 1..2,
                columns: 0..2
            }
        );
    }
}
