//! The gaps of grid containers, for gap decorations (CSS Gaps 1 §3.1).
//!
//! A column gap lies between two adjacent column tracks and runs from the start of the first
//! row track to the end of the last; a row gap lies between two adjacent row tracks and runs
//! across all column tracks. Each gap is exported whole, as the area a decoration with
//! `rule-break: none` is centred in. Collapsed `auto-fit` tracks are skipped, so the
//! gutters around them count as one gap (§2). Each grid gap also lists its cells
//! ([`crate::gap_cells`]), the facts a decoration needs to break at spanning items and to
//! hide beside empty areas.

use crate::gap_cells::{self, Area, GapCell};
use serde::{Deserialize, Serialize};
use taffy::{DetailedGridInfo, DetailedGridTracksInfo, DetailedLayoutInfo};

/// Which tracks a gap separates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GapAxis {
    /// Between two columns: a vertical gap in horizontal writing.
    Column,
    /// Between two rows.
    Row,
}

/// One gap of a grid container, in absolute coordinates like its box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GapSegment {
    pub axis: GapAxis,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The crossing tracks along a grid gap, in order; empty where the gap has none, as
    /// between the columns of a multi-column container.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<GapCell>,
}

/// A track that is not collapsed: its index in the solver's logical order, and its start
/// and end relative to the border box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Track {
    pub index: usize,
    pub start: f64,
    pub end: f64,
}

/// The gaps of a laid-out grid container whose border box starts at `origin`.
pub(crate) fn grid_gaps(info: &DetailedLayoutInfo, origin: (f64, f64)) -> Vec<GapSegment> {
    match info {
        DetailedLayoutInfo::Grid(grid) => gaps_of(grid, origin),
        DetailedLayoutInfo::None => Vec::new(),
    }
}

fn gaps_of(grid: &DetailedGridInfo, origin: (f64, f64)) -> Vec<GapSegment> {
    let items: Vec<Area> = grid.items.iter().map(Area::of).collect();
    gaps(&tracks(&grid.columns), &tracks(&grid.rows), &items, origin)
}

/// The start and end of every track that is not collapsed, relative to the border box and in
/// ascending order. The solver lists tracks in their logical order, which goes from right to
/// left in a right-to-left grid; `collapsed_tracks` counts in that order.
pub(crate) fn tracks(info: &DetailedGridTracksInfo) -> Vec<Track> {
    let mut tracks: Vec<_> = info
        .positions
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            !info
                .collapsed_tracks
                .iter()
                .any(|range| range.contains(index))
        })
        .map(|(index, line)| Track {
            index,
            start: f64::from(line.start),
            end: f64::from(line.end),
        })
        .collect();
    tracks.sort_by(|a, b| a.start.total_cmp(&b.start));
    tracks
}

/// The gaps between adjacent `columns` and adjacent `rows`, with their cells beside `items`.
fn gaps(columns: &[Track], rows: &[Track], items: &[Area], (x, y): (f64, f64)) -> Vec<GapSegment> {
    let extent = |tracks: &[Track]| Some((tracks.first()?.start, tracks.last()?.end));
    let (Some((top, bottom)), Some((left, right))) = (extent(rows), extent(columns)) else {
        return Vec::new();
    };
    let column_gaps = columns.windows(2).map(|pair| GapSegment {
        axis: GapAxis::Column,
        x: x + pair[0].end,
        y: y + top,
        width: (pair[1].start - pair[0].end).max(0.0),
        height: bottom - top,
        cells: gap_cells::cells(
            GapAxis::Column,
            (pair[0].index, pair[1].index),
            rows,
            items,
            top,
        ),
    });
    let row_gaps = rows.windows(2).map(|pair| GapSegment {
        axis: GapAxis::Row,
        x: x + left,
        y: y + pair[0].end,
        width: right - left,
        height: (pair[1].start - pair[0].end).max(0.0),
        cells: gap_cells::cells(
            GapAxis::Row,
            (pair[0].index, pair[1].index),
            columns,
            items,
            left,
        ),
    });
    column_gaps.chain(row_gaps).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(spans: &[(f64, f64)]) -> Vec<Track> {
        spans
            .iter()
            .enumerate()
            .map(|(index, &(start, end))| Track { index, start, end })
            .collect()
    }

    fn rects(gaps: &[GapSegment]) -> Vec<(GapAxis, f64, f64, f64, f64)> {
        gaps.iter()
            .map(|gap| (gap.axis, gap.x, gap.y, gap.width, gap.height))
            .collect()
    }

    #[test]
    fn each_gap_runs_across_every_crossing_track() {
        // Three 40px columns with 10px gaps and two 20px rows with a 4px gap, at 100,200.
        let columns = at(&[(0.0, 40.0), (50.0, 90.0), (100.0, 140.0)]);
        let rows = at(&[(5.0, 25.0), (29.0, 49.0)]);
        let gaps = gaps(&columns, &rows, &[], (100.0, 200.0));
        assert_eq!(
            rects(&gaps),
            [
                (GapAxis::Column, 140.0, 205.0, 10.0, 44.0),
                (GapAxis::Column, 190.0, 205.0, 10.0, 44.0),
                (GapAxis::Row, 100.0, 225.0, 140.0, 4.0),
            ]
        );
        // Cells count from the start of their gap.
        let along: Vec<_> = gaps[0].cells.iter().map(|c| (c.start, c.end)).collect();
        assert_eq!(along, [(0.0, 20.0), (24.0, 44.0)]);
        let across: Vec<_> = gaps[2].cells.iter().map(|c| (c.start, c.end)).collect();
        assert_eq!(across, [(0.0, 40.0), (50.0, 90.0), (100.0, 140.0)]);
    }

    #[test]
    fn right_to_left_tracks_are_put_in_ascending_order_without_the_collapsed_ones() {
        // 40px, two empty auto-fit tracks and 40px in a 200px box, in logical order. Chrome 151
        // draws one rule, in the middle of the gap from 150 to 160.
        let line = |start, end| taffy::Line { start, end };
        let info = DetailedGridTracksInfo {
            negative_implicit_tracks: 0,
            explicit_tracks: 4,
            positive_implicit_tracks: 0,
            positions: vec![
                line(160.0, 200.0),
                line(150.0, 150.0),
                line(150.0, 150.0),
                line(110.0, 150.0),
            ],
            collapsed_tracks: std::iter::once(1..3).collect(),
            empty_axis_line: None,
            line_names: Default::default(),
        };
        let columns = tracks(&info);
        let spans: Vec<_> = columns.iter().map(|t| (t.index, t.start, t.end)).collect();
        assert_eq!(spans, [(3, 110.0, 150.0), (0, 160.0, 200.0)]);
        // An item in the first logical column sits after the gap, on the right.
        let item = [Area {
            rows: 0..1,
            columns: 0..1,
        }];
        let gaps = gaps(&columns, &at(&[(0.0, 20.0)]), &item, (0.0, 0.0));
        assert_eq!((gaps.len(), gaps[0].x, gaps[0].width), (1, 150.0, 10.0));
        assert!(!gaps[0].cells[0].before && gaps[0].cells[0].after);
    }

    #[test]
    fn a_single_track_has_no_gap_and_a_zero_gap_stays_a_line() {
        assert!(gaps(&at(&[(0.0, 10.0)]), &at(&[(0.0, 10.0)]), &[], (0.0, 0.0)).is_empty());
        let touching = gaps(
            &at(&[(0.0, 10.0), (10.0, 20.0)]),
            &at(&[(0.0, 5.0)]),
            &[],
            (0.0, 0.0),
        );
        assert_eq!(touching.len(), 1);
        assert_eq!(touching[0].width, 0.0);
        assert!(gaps(&[], &at(&[(0.0, 5.0)]), &[], (0.0, 0.0)).is_empty());
    }
}
