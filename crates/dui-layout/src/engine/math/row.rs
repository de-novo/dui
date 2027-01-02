//! Parts in a row on one baseline (MathML Core §3.3.1).

use super::metrics::{Arrangement, Metrics, Place};

/// A part of a row, with the spaces around it when it is an operator.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Item {
    pub(super) metrics: Metrics,
    pub(super) spaces: Option<(f64, f64)>,
}

/// `spaced` is false in a row that is an operator itself; the row around it has the spaces.
pub(super) fn arrange(items: &[Item], spaced: bool) -> Arrangement {
    let mut x = 0.0;
    let mut placed = Vec::with_capacity(items.len());
    for item in items {
        let (before, after) = item.spaces.filter(|_| spaced).unwrap_or_default();
        x += before;
        placed.push((item.metrics, Place { x, down: 0.0 }));
        x += item.metrics.width + after;
    }
    Arrangement {
        size: Metrics::around(x, &placed),
        places: placed.into_iter().map(|(_, place)| place).collect(),
        ..Arrangement::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(width: f64, spaces: Option<(f64, f64)>) -> Item {
        let metrics = Metrics {
            width,
            ascent: width,
            descent: 1.0,
        };
        Item { metrics, spaces }
    }

    #[test]
    fn parts_follow_each_other_with_the_spaces_of_operators() {
        let items = [
            item(10.0, None),
            item(5.0, Some((1.0, 4.0))),
            item(7.0, None),
        ];
        let row = arrange(&items, true);
        let starts: Vec<f64> = row.places.iter().map(|place| place.x).collect();
        assert_eq!(starts, [0.0, 11.0, 20.0]);
        assert_eq!(row.size.width, 27.0);
        assert_eq!((row.size.ascent, row.size.descent), (10.0, 1.0));
    }

    #[test]
    fn an_operator_of_several_parts_has_no_spaces_inside() {
        let items = [item(5.0, Some((1.0, 4.0))), item(3.0, None)];
        assert_eq!(arrange(&items, false).size.width, 8.0);
        assert_eq!(arrange(&items, true).size.width, 13.0);
    }
}
