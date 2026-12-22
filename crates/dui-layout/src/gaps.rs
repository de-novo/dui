//! The gaps of grid containers, for gap decorations (CSS Gaps 1 §3.1).
//!
//! A column gap lies between two adjacent column tracks and runs from the start of the first
//! row track to the end of the last; a row gap lies between two adjacent row tracks and runs
//! across all column tracks. Each gap is exported whole, as the area a decoration with
//! `rule-break: none` is centred in. Collapsed `auto-fit` tracks are skipped, so the
//! gutters around them count as one gap (§2). Breaking gaps at their crossings and hiding
//! segments beside empty areas depend on rules the drafts still change, so the layout
//! exports no such parts.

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
}

/// The gaps of a laid-out grid container whose border box starts at `origin`.
pub(crate) fn grid_gaps(info: &DetailedLayoutInfo, origin: (f64, f64)) -> Vec<GapSegment> {
    match info {
        DetailedLayoutInfo::Grid(grid) => gaps_of(grid, origin),
        DetailedLayoutInfo::None => Vec::new(),
    }
}

fn gaps_of(grid: &DetailedGridInfo, origin: (f64, f64)) -> Vec<GapSegment> {
    gaps(&tracks(&grid.columns), &tracks(&grid.rows), origin)
}

/// The start and end of every track that is not collapsed, relative to the border box and in
/// ascending order. The solver lists tracks in their logical order, which goes from right to
/// left in a right-to-left grid; `collapsed_tracks` counts in that order.
fn tracks(info: &DetailedGridTracksInfo) -> Vec<(f64, f64)> {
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
        .map(|(_, line)| (f64::from(line.start), f64::from(line.end)))
        .collect();
    tracks.sort_by(|a, b| a.0.total_cmp(&b.0));
    tracks
}

/// The gaps between adjacent `columns` and adjacent `rows`.
fn gaps(columns: &[(f64, f64)], rows: &[(f64, f64)], (x, y): (f64, f64)) -> Vec<GapSegment> {
    let extent = |tracks: &[(f64, f64)]| Some((tracks.first()?.0, tracks.last()?.1));
    let (Some((top, bottom)), Some((left, right))) = (extent(rows), extent(columns)) else {
        return Vec::new();
    };
    let between = |tracks: &[(f64, f64)]| -> Vec<(f64, f64)> {
        tracks
            .windows(2)
            .map(|pair| (pair[0].1, (pair[1].0 - pair[0].1).max(0.0)))
            .collect()
    };
    let column_gaps = between(columns)
        .into_iter()
        .map(|(start, size)| GapSegment {
            axis: GapAxis::Column,
            x: x + start,
            y: y + top,
            width: size,
            height: bottom - top,
        });
    let row_gaps = between(rows).into_iter().map(|(start, size)| GapSegment {
        axis: GapAxis::Row,
        x: x + left,
        y: y + start,
        width: right - left,
        height: size,
    });
    column_gaps.chain(row_gaps).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_gap_runs_across_every_crossing_track() {
        // Three 40px columns with 10px gaps and two 20px rows with a 4px gap, at 100,200.
        let columns = [(0.0, 40.0), (50.0, 90.0), (100.0, 140.0)];
        let rows = [(5.0, 25.0), (29.0, 49.0)];
        let gaps = gaps(&columns, &rows, (100.0, 200.0));
        assert_eq!(
            gaps,
            vec![
                GapSegment {
                    axis: GapAxis::Column,
                    x: 140.0,
                    y: 205.0,
                    width: 10.0,
                    height: 44.0
                },
                GapSegment {
                    axis: GapAxis::Column,
                    x: 190.0,
                    y: 205.0,
                    width: 10.0,
                    height: 44.0
                },
                GapSegment {
                    axis: GapAxis::Row,
                    x: 100.0,
                    y: 225.0,
                    width: 140.0,
                    height: 4.0
                },
            ]
        );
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
        assert_eq!(columns, [(110.0, 150.0), (160.0, 200.0)]);
        let gaps = gaps(&columns, &[(0.0, 20.0)], (0.0, 0.0));
        assert_eq!((gaps.len(), gaps[0].x, gaps[0].width), (1, 150.0, 10.0));
    }

    #[test]
    fn a_single_track_has_no_gap_and_a_zero_gap_stays_a_line() {
        assert!(gaps(&[(0.0, 10.0)], &[(0.0, 10.0)], (0.0, 0.0)).is_empty());
        let touching = gaps(&[(0.0, 10.0), (10.0, 20.0)], &[(0.0, 5.0)], (0.0, 0.0));
        assert_eq!(touching.len(), 1);
        assert_eq!(touching[0].width, 0.0);
        assert!(gaps(&[], &[(0.0, 5.0)], (0.0, 0.0)).is_empty());
    }
}
