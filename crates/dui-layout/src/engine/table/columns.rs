//! Column widths of a table (CSS 2.2 §17.5.2, CSS Tables 3 §width-distribution).

/// What the cells and column boxes of one column ask for. Widths are outer widths.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::engine) struct Column {
    pub min: f64,
    pub max: f64,
    /// Share of the width that columns can use, in percent.
    pub percent: Option<f64>,
    /// A cell or column box gives the column a length.
    pub fixed: bool,
    /// The part of the width left over that the column takes in a table whose columns grow.
    pub grow: f64,
}

/// A width given to a cell or a column box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::engine) enum Extent {
    Px(f64),
    Percent(f64),
}

/// What one cell asks of the columns it covers.
#[derive(Clone, Copy, Debug)]
pub(in crate::engine) struct Request {
    pub column: usize,
    pub span: usize,
    pub min: f64,
    pub max: f64,
    pub width: Option<Extent>,
    pub grow: f64,
}

/// Combines what column boxes and cells ask for. `gap` is the space between two columns.
pub(super) fn measure(
    count: usize,
    boxes: &[Option<Extent>],
    cells: &[Request],
    gap: f64,
) -> Vec<Column> {
    let mut columns = vec![Column::default(); count];
    for (column, width) in columns.iter_mut().zip(boxes) {
        ask(column, 0.0, 0.0, *width);
    }
    for cell in cells.iter().filter(|cell| cell.span == 1) {
        ask(&mut columns[cell.column], cell.min, cell.max, cell.width);
        columns[cell.column].grow = columns[cell.column].grow.max(cell.grow);
    }
    let mut left = 100.0;
    let cap = |columns: &mut [Column], left: &mut f64| {
        *left = 100.0;
        for percent in columns
            .iter_mut()
            .filter_map(|column| column.percent.as_mut())
        {
            *percent = percent.min(*left);
            *left -= *percent;
        }
    };
    cap(&mut columns, &mut left);
    let mut spanning: Vec<_> = cells.iter().filter(|cell| cell.span > 1).collect();
    spanning.sort_by_key(|cell| (cell.span, cell.column));
    for cell in spanning {
        let covered = &mut columns[cell.column..cell.column + cell.span];
        let gaps = gap * (cell.span - 1) as f64;
        if let Some(Extent::Percent(percent)) = cell.width {
            let given: f64 = covered.iter().filter_map(|column| column.percent).sum();
            let rest = percent - given;
            let open: Vec<usize> = (0..covered.len())
                .filter(|index| covered[*index].percent.is_none())
                .collect();
            let total: f64 = open.iter().map(|index| covered[*index].max).sum();
            for &index in open.iter().filter(|_| rest > 0.0) {
                covered[index].percent = Some(if total > 0.0 {
                    rest * covered[index].max / total
                } else {
                    rest / open.len() as f64
                });
            }
        }
        let min = cell.min - gaps;
        if min > covered.iter().map(|column| column.min).sum() {
            for (index, width) in widths(covered, min).into_iter().enumerate() {
                covered[index].min = covered[index].min.max(width);
                covered[index].max = covered[index].max.max(width);
            }
        }
        let max = cell.max.max(match cell.width {
            Some(Extent::Px(width)) => width,
            Some(Extent::Percent(_)) | None => 0.0,
        }) - gaps;
        if max > covered.iter().map(|column| column.max).sum() {
            for (index, width) in widths(covered, max).into_iter().enumerate() {
                covered[index].max = covered[index].max.max(width);
            }
        }
        cap(&mut columns, &mut left);
    }
    columns
}

fn ask(column: &mut Column, min: f64, max: f64, width: Option<Extent>) {
    column.min = column.min.max(min);
    column.max = column.max.max(min);
    if !matches!(width, Some(Extent::Px(_))) {
        // A cell with a width asks for that width, not for its text on one line.
        column.max = column.max.max(max);
    }
    match width {
        Some(Extent::Px(width)) => {
            column.max = column.max.max(width);
            column.fixed = true;
        }
        Some(Extent::Percent(percent)) => {
            column.percent = Some(column.percent.unwrap_or(0.0).max(percent));
        }
        None => {}
    }
}

/// The least and the preferred width of all columns together.
pub(super) fn bounds(columns: &[Column]) -> (f64, f64) {
    /// Percentages that leave no room for the other columns ask for as much as there is.
    const WIDE: f64 = 100_000.0;
    let min = columns.iter().map(|column| column.min).sum();
    let mut max: f64 = columns.iter().map(|column| column.max).sum();
    let mut left = 100.0;
    let mut open = 0.0;
    for column in columns {
        match column.percent {
            Some(percent) => {
                left -= percent;
                if percent > 0.0 {
                    max = max.max(column.max * 100.0 / percent);
                }
            }
            None => open += column.max,
        }
    }
    if open > 0.0 && left < 100.0 {
        max = max.max(if left > 0.0 {
            open * 100.0 / left
        } else {
            WIDE
        });
    }
    (min, f64::max(min, max.min(WIDE)))
}

/// Shares `available` among the columns, never below their least widths.
pub(super) fn widths(columns: &[Column], available: f64) -> Vec<f64> {
    let percent = |column: &Column| {
        column
            .percent
            .map(|percent| (available * percent / 100.0).max(column.min))
    };
    let guesses: [Vec<f64>; 4] = [
        columns.iter().map(|column| column.min).collect(),
        columns
            .iter()
            .map(|column| percent(column).unwrap_or(column.min))
            .collect(),
        columns
            .iter()
            .map(|column| {
                percent(column).unwrap_or(if column.fixed { column.max } else { column.min })
            })
            .collect(),
        columns
            .iter()
            .map(|column| percent(column).unwrap_or(column.max))
            .collect(),
    ];
    let sum = |guess: &[f64]| guess.iter().sum::<f64>();
    if available <= sum(&guesses[0]) {
        return guesses[0].clone();
    }
    for pair in guesses.windows(2) {
        let (low, high) = (sum(&pair[0]), sum(&pair[1]));
        if available < high {
            let part = (available - low) / (high - low);
            return pair[0]
                .iter()
                .zip(&pair[1])
                .map(|(low, high)| low + (high - low) * part)
                .collect();
        }
    }
    spread(columns, &guesses[3], available)
}

/// The noise of sums that a whole share may be short of.
const WHOLE: f64 = 1e-6;

/// The columns of `tableLayout: grow`: each as wide as its content asks for, and what is left
/// of the width shared by the `grow` of the columns. Columns that do not grow leave it empty.
/// With `whole` the shares are whole points, and the points over go one each to the first columns
/// that grow: `GtkColumnView` shares 133 points between two columns as 67 and 66.
pub(super) fn growing(columns: &[Column], available: f64, whole: bool) -> Vec<f64> {
    let wanted = columns.iter().map(|column| column.max).sum::<f64>();
    let shares = columns.iter().map(|column| column.grow).sum::<f64>();
    if available <= wanted || shares <= 0.0 {
        return widths(columns, available.min(wanted));
    }
    let left = available - wanted;
    let share = |column: &Column| {
        let share = left / shares * column.grow;
        if whole {
            (share + WHOLE).floor()
        } else {
            share
        }
    };
    let mut over = (left - columns.iter().map(share).sum::<f64>()).max(0.0);
    columns
        .iter()
        .map(|column| {
            let extra = if column.grow > 0.0 {
                over.min(1.0)
            } else {
                0.0
            };
            over -= extra;
            column.max + share(column) + extra
        })
        .collect()
}

/// Adds the width that is left to the columns that can take it.
fn spread(columns: &[Column], used: &[f64], available: f64) -> Vec<f64> {
    let excess = available - used.iter().sum::<f64>();
    let share = |weight: &dyn Fn(&Column) -> f64| -> Option<Vec<f64>> {
        let total: f64 = columns.iter().map(weight).sum();
        (total > 0.0).then(|| {
            columns
                .iter()
                .zip(used)
                .map(|(column, used)| used + excess * weight(column) / total)
                .collect()
        })
    };
    let open = |column: &Column| column.percent.is_none() && !column.fixed;
    share(&|column| if open(column) { column.max } else { 0.0 })
        .or_else(|| share(&|column| f64::from(u8::from(open(column)))))
        .or_else(|| {
            share(&|column| {
                if column.percent.is_none() {
                    column.max
                } else {
                    0.0
                }
            })
        })
        .or_else(|| share(&|column| column.percent.unwrap_or(0.0)))
        .or_else(|| share(&|_| 1.0))
        .unwrap_or_default()
}

/// The columns of `table-layout: fixed`: column boxes first, then the cells of the first
/// row. A column without a width shares what is left with the others like it.
pub(super) fn fixed(
    count: usize,
    boxes: &[Option<Extent>],
    first_row: &[Request],
    available: f64,
    gap: f64,
) -> Vec<f64> {
    let mut given: Vec<Option<Extent>> = (0..count)
        .map(|index| boxes.get(index).copied().flatten())
        .collect();
    for cell in first_row {
        let share = cell.span as f64;
        let width = match cell.width {
            Some(Extent::Px(width)) => Extent::Px(((width - gap * (share - 1.0)) / share).max(0.0)),
            Some(Extent::Percent(percent)) => Extent::Percent(percent / share),
            None => continue,
        };
        for column in &mut given[cell.column..cell.column + cell.span] {
            column.get_or_insert(width);
        }
    }
    let used: Vec<Option<f64>> = given
        .iter()
        .map(|width| {
            width.map(|width| match width {
                Extent::Px(width) => width,
                Extent::Percent(percent) => available * percent / 100.0,
            })
        })
        .collect();
    let left = (available - used.iter().flatten().sum::<f64>()).max(0.0);
    let open = used.iter().filter(|width| width.is_none()).count();
    if open > 0 {
        return used
            .iter()
            .map(|width| width.unwrap_or(left / open as f64))
            .collect();
    }
    let used: Vec<f64> = used.into_iter().flatten().collect();
    if left == 0.0 {
        return used;
    }
    let columns: Vec<Column> = given
        .iter()
        .zip(&used)
        .map(|(given, used)| Column {
            min: *used,
            max: *used,
            percent: match given {
                Some(Extent::Percent(percent)) => Some(*percent),
                Some(Extent::Px(_)) | None => None,
            },
            fixed: true,
            grow: 0.0,
        })
        .collect();
    spread(&columns, &used, available)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(column: usize, span: usize, min: f64, max: f64) -> Request {
        Request {
            column,
            span,
            min,
            max,
            width: None,
            grow: 0.0,
        }
    }

    fn wide(column: usize, min: f64, width: Extent) -> Request {
        Request {
            width: Some(width),
            ..cell(column, 1, min, min)
        }
    }

    fn rounded(widths: Vec<f64>) -> Vec<f64> {
        widths
            .into_iter()
            .map(|width| (width * 100.0).round() / 100.0)
            .collect()
    }

    // The expected widths in these tests are the ones Chrome gives the same table.

    #[test]
    fn what_is_left_goes_to_the_columns_without_a_width() {
        let cells = [
            wide(0, 50.0, Extent::Px(100.0)),
            cell(1, 1, 30.0, 30.0),
            cell(2, 1, 90.0, 90.0),
        ];
        let columns = measure(3, &[], &cells, 0.0);
        assert_eq!(widths(&columns, 400.0), [100.0, 75.0, 225.0]);
        let columns = measure(
            2,
            &[],
            &[
                wide(0, 50.0, Extent::Px(100.0)),
                wide(1, 30.0, Extent::Px(60.0)),
            ],
            0.0,
        );
        assert_eq!(widths(&columns, 400.0), [250.0, 150.0]);
    }

    #[test]
    fn percentages_take_their_share_first() {
        let cells = [
            wide(0, 50.0, Extent::Percent(25.0)),
            cell(1, 1, 30.0, 30.0),
            cell(2, 1, 90.0, 90.0),
        ];
        let columns = measure(3, &[], &cells, 0.0);
        assert_eq!(widths(&columns, 400.0), [100.0, 75.0, 225.0]);
        assert_eq!(bounds(&columns[..2]), (80.0, 200.0));
        let columns = measure(
            2,
            &[],
            &[
                wide(0, 5.0, Extent::Percent(20.0)),
                wide(1, 5.0, Extent::Percent(30.0)),
            ],
            0.0,
        );
        assert_eq!(widths(&columns, 200.0), [80.0, 120.0]);
    }

    #[test]
    fn percentages_over_one_hundred_are_cut_in_column_order() {
        let columns = measure(
            3,
            &[],
            &[
                wide(0, 5.0, Extent::Percent(80.0)),
                wide(1, 5.0, Extent::Percent(60.0)),
                cell(2, 1, 5.0, 5.0),
            ],
            0.0,
        );
        assert_eq!(rounded(widths(&columns, 200.0)), [155.92, 39.08, 5.0]);
    }

    #[test]
    fn a_spanning_cell_widens_its_columns_in_proportion() {
        let cells = [
            cell(0, 2, 200.0, 200.0),
            cell(2, 1, 30.0, 30.0),
            cell(0, 1, 20.0, 20.0),
            cell(1, 1, 60.0, 60.0),
        ];
        let columns = measure(3, &[], &cells, 4.0);
        assert_eq!(widths(&columns, 226.0), [49.0, 147.0, 30.0]);
        let columns = measure(
            2,
            &[],
            &[
                Request {
                    width: Some(Extent::Px(150.0)),
                    ..cell(0, 2, 5.0, 5.0)
                },
                wide(0, 5.0, Extent::Px(20.0)),
                cell(1, 1, 15.0, 15.0),
            ],
            0.0,
        );
        assert_eq!(widths(&columns, 150.0), [20.0, 130.0]);
    }

    #[test]
    fn growing_columns_share_what_their_contents_leave() {
        let grown = |shares: [f64; 3], available| {
            let mut cells = [
                cell(0, 1, 20.0, 47.0),
                cell(1, 1, 20.0, 60.0),
                cell(2, 1, 20.0, 93.0),
            ];
            for (cell, grow) in cells.iter_mut().zip(shares) {
                cell.grow = grow;
            }
            rounded(growing(&measure(3, &[], &cells, 0.0), available, true))
        };
        assert_eq!(grown([1.0; 3], 260.0), [67.0, 80.0, 113.0]);
        assert_eq!(grown([1.0; 3], 262.0), [68.0, 81.0, 113.0]);
        assert_eq!(grown([0.0, 1.0, 1.0], 261.0), [47.0, 91.0, 123.0]);
        assert_eq!(grown([0.0, 1.0, 1.0], 260.0), [47.0, 90.0, 123.0]);
        assert_eq!(grown([0.0; 3], 260.0), [47.0, 60.0, 93.0]);
        assert_eq!(grown([1.0; 3], 60.0), [20.0; 3]);
    }

    #[test]
    fn too_little_room_is_shared_between_least_and_preferred_widths() {
        let columns = [
            Column {
                min: 50.0,
                max: 100.0,
                ..Column::default()
            },
            Column {
                min: 100.0,
                max: 300.0,
                ..Column::default()
            },
        ];
        assert_eq!(widths(&columns, 250.0), [70.0, 180.0]);
        assert_eq!(widths(&columns, 10.0), [50.0, 100.0]);
    }

    #[test]
    fn empty_columns_share_only_when_there_is_nothing_else() {
        let empty = Column::default();
        assert_eq!(widths(&[empty, empty], 100.0), [50.0, 50.0]);
        let filled = Column {
            min: 20.0,
            max: 20.0,
            ..empty
        };
        assert_eq!(widths(&[empty, filled], 100.0), [0.0, 100.0]);
    }

    #[test]
    fn fixed_columns_follow_column_boxes_and_the_first_row() {
        let px = |column, width| wide(column, 0.0, Extent::Px(width));
        let percent = |column, width| wide(column, 0.0, Extent::Percent(width));
        let row = |cells: &[Request]| fixed(2, &[], cells, 300.0, 0.0);
        assert_eq!(row(&[px(0, 50.0), px(1, 100.0)]), [100.0, 200.0]);
        assert_eq!(row(&[percent(0, 20.0), px(1, 100.0)]), [60.0, 240.0]);
        assert_eq!(row(&[percent(0, 20.0), percent(1, 40.0)]), [100.0, 200.0]);
        assert_eq!(row(&[px(0, 200.0), px(1, 200.0)]), [200.0, 200.0]);
        let spanning = Request {
            width: Some(Extent::Px(120.0)),
            ..cell(0, 2, 0.0, 0.0)
        };
        assert_eq!(fixed(3, &[], &[spanning], 284.0, 4.0), [58.0, 58.0, 168.0]);
        let boxes = [Some(Extent::Px(40.0)), None, Some(Extent::Percent(20.0))];
        assert_eq!(
            rounded(fixed(3, &boxes, &[px(0, 90.0)], 284.0, 4.0)),
            [40.0, 187.2, 56.8]
        );
    }
}
