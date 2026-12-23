//! The colours of a mesh and how they run inside its patches.

use super::{
    super::{Channels, Space, cones_from_linear, decode, encode, linear_from_cones},
    grid::Point,
};
use crate::parse_fill_color;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
enum Curve {
    Linear,
    Smooth,
    SmoothLevel,
}

impl Curve {
    fn read(paint: &Value) -> Option<Self> {
        match paint.get("curve").and_then(Value::as_str) {
            None | Some("linear") => Some(Self::Linear),
            Some("smooth") => Some(Self::Smooth),
            Some("smoothLevel") => Some(Self::SmoothLevel),
            Some(_) => None,
        }
    }

    /// The slope between a point's neighbours. One at an end lacks a neighbour.
    fn slope(self, before: Option<f32>, at: f32, after: Option<f32>) -> f32 {
        match (self, before, after) {
            (Self::Linear, ..) => 0.0,
            (Self::Smooth, ..) => (after.unwrap_or(at) - before.unwrap_or(at)) / 2.0,
            (Self::SmoothLevel, Some(before), Some(after))
                if (at - before) * (after - at) > 0.0 =>
            {
                // SwiftUI holds a slope to three times the smaller of the two steps, so a
                // curve never runs past its points.
                let most = 3.0 * (at - before).abs().min((after - at).abs());
                ((after - before) / 2.0).clamp(-most, most)
            }
            (Self::SmoothLevel, ..) => 0.0,
        }
    }

    /// The value at `t` between two points, from those and the ones beside them.
    fn run(self, [before, from, to, after]: [Option<f32>; 4], t: f32) -> f32 {
        let (Some(from), Some(to)) = (from, to) else {
            return 0.0;
        };
        if self == Self::Linear {
            return from + (to - from) * t;
        }
        let start = self.slope(before, from, Some(to));
        let end = self.slope(Some(from), to, after);
        let s = 1.0 - t;
        from + t * t * (3.0 - 2.0 * t) * (to - from) + t * s * s * start - t * t * s * end
    }
}

/// The components that a mesh mixes.
#[derive(Clone, Copy)]
enum Mixed {
    Of(Space),
    /// Those from which Oklab makes its axes. Runs that turn, turn in them.
    Cones,
}

impl Mixed {
    fn encode(self, color: [f32; 3]) -> [f32; 3] {
        match self {
            Self::Of(space) => space.encode(color),
            Self::Cones => cones_from_linear(color.map(decode)),
        }
    }

    fn decode(self, parts: [f32; 3]) -> [f32; 3] {
        match self {
            Self::Of(space) => space.decode(parts),
            Self::Cones => linear_from_cones(parts).map(encode),
        }
    }
}

pub(super) struct Colors {
    columns: usize,
    rows: usize,
    /// Of the points row by row, premultiplied when the patches mix their sides.
    points: Vec<Channels>,
    curve: Curve,
    space: Mixed,
    sides: bool,
}

impl Colors {
    pub(super) fn read(
        paint: &Value,
        list: &[Value],
        (columns, rows): (usize, usize),
        sides: bool,
    ) -> Option<Self> {
        let curve = Curve::read(paint)?;
        let space = match Space::read(paint)?.0 {
            space if space.hue_channel().is_some() => return None,
            Space::Oklab if curve == Curve::SmoothLevel => Mixed::Cones,
            space => Mixed::Of(space),
        };
        let color = |point: &Value| {
            let (red, green, blue, alpha) = parse_fill_color(point.get("color")?.as_str()?)?;
            let [red, green, blue, alpha] =
                [red, green, blue, alpha].map(|channel| f32::from(channel) / 255.0);
            let share = if sides { alpha } else { 1.0 };
            let [first, second, third] = space.encode([red, green, blue]).map(|part| part * share);
            Some([first, second, third, alpha])
        };
        Some(Self {
            columns,
            rows,
            points: list.iter().map(color).collect::<Option<Vec<_>>>()?,
            curve,
            space,
            sides,
        })
    }

    /// The straight-alpha colour at a place in a patch. Alpha runs like the other channels.
    pub(super) fn at(&self, (column, row): (usize, usize), place: Point) -> Channels {
        let near = |at: usize, last: usize| -> [Option<usize>; 4] {
            let after = at + 2;
            [
                at.checked_sub(1),
                Some(at),
                Some(at + 1),
                (after <= last).then_some(after),
            ]
        };
        let (columns, rows) = (near(column, self.columns), near(row, self.rows));
        let [first, second, third, alpha] = std::array::from_fn(|channel| {
            let value = |row: Option<usize>, column: Option<usize>| {
                let index = row? * (self.columns + 1) + column?;
                Some(self.points.get(index)?[channel])
            };
            let values = rows.map(|row| columns.map(|column| value(row, column)));
            if self.sides {
                self.between_sides(values, place)
            } else {
                self.along_rows(values, place)
            }
        });
        let share = if self.sides && alpha > 0.0 {
            1.0 / alpha
        } else {
            1.0
        };
        let [red, green, blue] = self
            .space
            .decode([first, second, third].map(|part| part * share));
        [red, green, blue, alpha]
    }

    /// Along each of the four rows around the place, then across them.
    fn along_rows(&self, values: [[Option<f32>; 4]; 4], [u, v]: Point) -> f32 {
        let line = values.map(|row| row[1].and(Some(self.curve.run(row, u))));
        self.curve.run(line, v)
    }

    /// What the two pairs of sides give, less what the four corners give.
    fn between_sides(&self, values: [[Option<f32>; 4]; 4], [u, v]: Point) -> f32 {
        let mix = |from: f32, to: f32, share: f32| from + (to - from) * share;
        let across = |row: usize| self.curve.run(values[row], u);
        let down = |column: usize| self.curve.run(values.map(|row| row[column]), v);
        let corners = |row: usize| {
            let [_, from, to, _] = values[row];
            mix(from.unwrap_or(0.0), to.unwrap_or(0.0), u)
        };
        mix(across(1), across(2), v) + mix(down(1), down(2), u) - mix(corners(1), corners(2), v)
    }
}
