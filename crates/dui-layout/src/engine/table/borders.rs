//! `border-collapse: collapse` (CSS 2.2 §17.6.2): neighbours share one line, and the
//! strongest of the borders that meet there is drawn.
use super::BorderSide;

/// Where a border comes from. A later one is stronger when all else is equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    Table,
    Column,
    Group,
    Row,
    Cell,
}

/// One border as declared.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub width: f64,
    /// The place of its style in the order of CSS 2.2 §17.6.2.1. `None` is `hidden`, which
    /// takes the line away for everybody.
    pub style: Option<u8>,
    pub origin: Origin,
    /// The element and the side whose colour and style are drawn.
    pub owner: String,
    pub side: BorderSide,
}

/// Top, right, bottom, left.
pub(super) type Lines = [Option<Line>; 4];

pub(super) fn style_rank(style: &str) -> Option<Option<u8>> {
    Some(match style {
        "hidden" => None,
        "inset" => Some(0),
        "groove" => Some(1),
        "outset" => Some(2),
        "ridge" => Some(3),
        "dotted" => Some(4),
        "dashed" => Some(5),
        "solid" => Some(6),
        "double" => Some(7),
        _ => return None,
    })
}

/// The stronger of two borders. The first, which is further to the top or left, wins a tie.
fn stronger(first: Option<Line>, second: Option<&Line>) -> Option<Line> {
    let (Some(first), Some(second)) = (&first, second) else {
        return first.or_else(|| second.cloned());
    };
    let order = match (first.style, second.style) {
        (None, _) => return Some(first.clone()),
        (_, None) => return Some(second.clone()),
        (Some(a), Some(b)) => second
            .width
            .total_cmp(&first.width)
            .then(b.cmp(&a))
            .then(second.origin.cmp(&first.origin)),
    };
    Some(if order.is_gt() { second } else { first }.clone())
}

/// A box with borders in the table grid, in columns and rows from `x`, `y`.
#[derive(Clone, Debug)]
pub(super) struct Bordered {
    pub cell: bool,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub lines: Lines,
}

/// The line drawn on each part of the grid lines.
#[derive(Clone, Debug, Default)]
pub(super) struct Grid {
    /// By column line, then row.
    vertical: Vec<Vec<Option<Line>>>,
    /// By row line, then column.
    horizontal: Vec<Vec<Option<Line>>>,
}

impl Grid {
    /// `boxes` holds the cells first, then rows, row groups, columns and the table.
    pub(super) fn new(columns: usize, rows: usize, boxes: &[Bordered]) -> Self {
        let mut grid = Self {
            vertical: vec![vec![None; rows]; columns + 1],
            horizontal: vec![vec![None; columns]; rows + 1],
        };
        // The box before a line is asked before the box after it.
        for after in [false, true] {
            for item in boxes {
                let (right, bottom) = (item.x + item.width, item.y + item.height);
                let (vertical, horizontal) = if after {
                    ((item.x, 3), (item.y, 0))
                } else {
                    ((right, 1), (bottom, 2))
                };
                for part in &mut grid.vertical[vertical.0][item.y..bottom] {
                    *part = stronger(part.take(), item.lines[vertical.1].as_ref());
                }
                for part in &mut grid.horizontal[horizontal.0][item.x..right] {
                    *part = stronger(part.take(), item.lines[horizontal.1].as_ref());
                }
            }
        }
        for part in grid
            .vertical
            .iter_mut()
            .chain(&mut grid.horizontal)
            .flatten()
        {
            part.take_if(|line| line.style.is_none() || line.width <= 0.0);
        }
        // No line runs through a cell.
        for cell in boxes.iter().filter(|item| item.cell) {
            for line in &mut grid.vertical[cell.x + 1..cell.x + cell.width] {
                line[cell.y..cell.y + cell.height].fill(None);
            }
            for line in &mut grid.horizontal[cell.y + 1..cell.y + cell.height] {
                line[cell.x..cell.x + cell.width].fill(None);
            }
        }
        grid
    }

    /// Half of the widest line on each side of an area: top, right, bottom, left.
    pub(super) fn halves(&self, x: usize, y: usize, width: usize, height: usize) -> [f64; 4] {
        let widest = |parts: &[Option<Line>]| {
            parts
                .iter()
                .flatten()
                .map(|line| line.width)
                .fold(0.0, f64::max)
                / 2.0
        };
        [
            widest(&self.horizontal[y][x..x + width]),
            widest(&self.vertical[x + width][y..y + height]),
            widest(&self.horizontal[y + height][x..x + width]),
            widest(&self.vertical[x][y..y + height]),
        ]
    }

    /// The lines to draw at the given positions of the column and row lines, weakest first.
    pub(super) fn segments(&self, xs: &[f64], ys: &[f64]) -> Vec<Segment> {
        let mut out = Vec::new();
        for (index, line) in self.vertical.iter().enumerate() {
            for (from, to, part) in runs(line) {
                let end = |row: usize| self.crossing(&self.horizontal[row], index) / 2.0;
                let top = ys[from] - end(from);
                out.push(Segment::new(
                    part,
                    [
                        xs[index] - part.width / 2.0,
                        top,
                        part.width,
                        ys[to] + end(to) - top,
                    ],
                ));
            }
        }
        for (index, line) in self.horizontal.iter().enumerate() {
            for (from, to, part) in runs(line) {
                let end = |column: usize| self.crossing(&self.vertical[column], index) / 2.0;
                // Column lines run to the left in a right-to-left table.
                let (from, to) = if xs[from] <= xs[to] {
                    (from, to)
                } else {
                    (to, from)
                };
                let left = xs[from] - end(from);
                out.push(Segment::new(
                    part,
                    [
                        left,
                        ys[index] - part.width / 2.0,
                        xs[to] + end(to) - left,
                        part.width,
                    ],
                ));
            }
        }
        out.sort_by(|a, b| {
            a.line
                .width
                .total_cmp(&b.line.width)
                .then(a.line.style.cmp(&b.line.style))
                .then(a.line.origin.cmp(&b.line.origin))
        });
        out
    }

    /// The width of the widest line that crosses at `index` of a crossing grid line.
    fn crossing(&self, line: &[Option<Line>], index: usize) -> f64 {
        let part = |index: Option<usize>| {
            index
                .and_then(|index| line.get(index))
                .and_then(Option::as_ref)
                .map_or(0.0, |line| line.width)
        };
        part(index.checked_sub(1)).max(part(Some(index)))
    }
}

/// A line to draw.
#[derive(Clone, Debug)]
pub(super) struct Segment {
    pub line: Line,
    /// x, y, width, height.
    pub area: [f64; 4],
}

impl Segment {
    fn new(line: &Line, area: [f64; 4]) -> Self {
        Self {
            line: line.clone(),
            area,
        }
    }
}

/// Neighbouring parts with the same border, as start, end and border.
fn runs(line: &[Option<Line>]) -> Vec<(usize, usize, &Line)> {
    let mut out: Vec<(usize, usize, &Line)> = Vec::new();
    for (index, part) in line.iter().enumerate() {
        let Some(part) = part else { continue };
        if let Some((_, end, last)) = out.last_mut()
            && *end == index
            && last.width == part.width
            && last.side == part.side
            && last.owner == part.owner
        {
            *end = index + 1;
            continue;
        }
        out.push((index, index + 1, part));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(owner: &str, width: f64, style: &str, origin: Origin) -> Lines {
        [
            BorderSide::Top,
            BorderSide::Right,
            BorderSide::Bottom,
            BorderSide::Left,
        ]
        .map(|side| {
            Some(Line {
                width,
                style: style_rank(style).expect("style"),
                origin,
                owner: owner.to_owned(),
                side,
            })
        })
    }

    fn cell(x: usize, lines: &Lines) -> Bordered {
        Bordered {
            cell: true,
            x,
            y: 0,
            width: 1,
            height: 1,
            lines: lines.clone(),
        }
    }

    fn between(left: &Lines, right: &Lines) -> Option<String> {
        let grid = Grid::new(2, 1, &[cell(0, left), cell(1, right)]);
        grid.vertical[1][0].as_ref().map(|line| line.owner.clone())
    }

    #[test]
    fn the_stronger_border_wins() {
        let thin = lines("thin", 1.0, "double", Origin::Cell);
        let thick = lines("thick", 3.0, "dotted", Origin::Cell);
        let solid = lines("solid", 3.0, "solid", Origin::Cell);
        let hidden = lines("hidden", 1.0, "hidden", Origin::Cell);
        assert_eq!(between(&thin, &thick).as_deref(), Some("thick"));
        assert_eq!(between(&thick, &solid).as_deref(), Some("solid"));
        assert_eq!(between(&hidden, &solid), None);
        let twin = lines("twin", 3.0, "solid", Origin::Cell);
        assert_eq!(between(&twin, &solid).as_deref(), Some("twin"));
    }

    #[test]
    fn a_cell_wins_over_its_row_and_table() {
        let row = lines("row", 2.0, "solid", Origin::Row);
        let table = lines("table", 2.0, "solid", Origin::Table);
        let own = lines("cell", 2.0, "solid", Origin::Cell);
        let none: Lines = [None, None, None, None];
        let area = |cell, width, lines: &Lines| Bordered {
            cell,
            x: 0,
            y: 0,
            width,
            height: 1,
            lines: lines.clone(),
        };
        let boxes = [
            cell(0, &own),
            cell(1, &none),
            area(false, 2, &row),
            area(false, 2, &table),
        ];
        let grid = Grid::new(2, 1, &boxes);
        let owner = |column: usize| {
            grid.horizontal[0][column]
                .as_ref()
                .map(|line| line.owner.as_str())
        };
        assert_eq!((owner(0), owner(1)), (Some("cell"), Some("row")));
        assert_eq!(grid.halves(0, 0, 2, 1), [1.0; 4]);
    }

    #[test]
    fn a_line_stops_at_a_spanning_cell_and_reaches_over_corners() {
        let own = lines("own", 4.0, "solid", Origin::Cell);
        let table = lines("table", 2.0, "solid", Origin::Table);
        let wide = Bordered {
            width: 2,
            ..cell(0, &own)
        };
        let outer = Bordered {
            cell: false,
            lines: table,
            ..wide.clone()
        };
        let grid = Grid::new(2, 1, &[wide, outer]);
        assert!(grid.vertical[1][0].is_none());
        let segments = grid.segments(&[0.0, 10.0, 20.0], &[0.0, 30.0]);
        assert_eq!(segments.len(), 4);
        assert!(
            segments
                .iter()
                .any(|part| part.area == [-2.0, -2.0, 24.0, 4.0])
        );
        assert!(
            segments
                .iter()
                .any(|part| part.area == [-2.0, -2.0, 4.0, 34.0])
        );
    }
}
