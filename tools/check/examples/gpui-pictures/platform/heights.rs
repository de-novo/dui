//! Whether a text has as many lines as the host's. The ink of a text that breaks into another
//! number of lines ends lower or higher by about a line, while its color and its first words are
//! right.
//!
//! The render report has a box for every line that dui paints. The ink of both pictures is looked
//! for in the place that the host names and in those lines, so that a line which only one of the
//! two draws is seen as well.
use super::{
    pixels::{Color, Frame, colors_in, furthest, inked, least, most, most_common, rows_of, spread},
    texts::Place,
    words::Line,
};
use crate::image::Image;

/// A text whose ink is higher or lower than the host's by a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Height {
    pub place: Place,
    pub ours: usize,
    pub host: usize,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heights {
    pub other: Vec<Height>,
    pub unchecked: Vec<Place>,
}

/// The part of a line from which on the ink of one picture is higher than that of the other: a
/// text with one more line has a whole line more.
const PART: f64 = 0.5;
/// The smallest difference from the ground that counts as ink.
const FAINTEST: i32 = 12;
/// How far from the ground to the host's ink a pixel is that counts at least, and one that counts
/// in any case. A line or an edge that is about half as strong as the text lies between them.
const LOOSE: f64 = 1.0 / 3.0;
const STRICT: f64 = 2.0 / 3.0;

/// Where the ink of a text is looked for: as high as the host's place and the lines together, and
/// as wide as both have in common. The place may be the whole field with the border at its sides,
/// and a line that should have been broken runs out of its box over another ground.
fn around(frame: &Frame, lines: &[&Line]) -> Frame {
    let boxes = || std::iter::once(frame).chain(lines.iter().map(|line| &line.frame));
    let own = || lines.iter().map(|line| &line.frame);
    let y = least(boxes().map(|one| one.y));
    let x = most([frame.x, least(own().map(|one| one.x))]);
    let right = least([
        frame.x + frame.width,
        most(own().map(|one| one.x + one.width)),
    ]);
    Frame {
        x,
        y,
        width: right - x,
        height: most(boxes().map(|one| one.y + one.height)) - y,
        ..Frame::default()
    }
}

/// How many rows lie between the first and the last one with this ink.
fn ink_height(rows: &[Vec<Color>], ground: Color, ink: Color, part: f64) -> usize {
    let is_shown = |row: &Vec<Color>| inked(row, ground, ink, part) > 0;
    match (
        rows.iter().position(is_shown),
        rows.iter().rposition(is_shown),
    ) {
        (Some(first), Some(last)) => last - first + 1,
        (_, _) => 0,
    }
}

/// The most and the fewest rows that the ink of a text takes in our picture and in the host's, or
/// nothing where one of them shows none.
fn heights_in(ours: &Image, theirs: &Image, frame: &Frame) -> Option<[(usize, usize); 2]> {
    let ground = most_common(&colors_in(ours, frame))?;
    let host = colors_in(theirs, frame);
    let host_ground = most_common(&host)?;
    let ink = furthest(&host, host_ground);
    if spread(ink, ground) <= FAINTEST || spread(ink, host_ground) <= FAINTEST {
        return None;
    }
    let sides = [(ours, ground), (theirs, host_ground)].map(|(picture, ground)| {
        let rows = rows_of(picture, frame);
        let height = |part| ink_height(&rows, ground, ink, part);
        (height(LOOSE), height(STRICT))
    });
    sides.iter().all(|(_, fewest)| *fewest > 0).then_some(sides)
}

/// The texts of `places` that are higher or lower than the host's by a line, and those whose
/// height cannot be told, because dui paints no line there or a picture shows no ink. `painted`
/// are the lines of the render report in pixels.
pub fn compare_heights(
    places: &[Place],
    painted: &[Line],
    ours: &Image,
    theirs: &Image,
) -> Heights {
    let mut found = Heights::default();
    for place in places {
        let is_inside = |line: &&Line| line.is_in(&place.frame);
        let nodes: Vec<&str> = painted.iter().filter(is_inside).map(Line::node).collect();
        let lines: Vec<&Line> = painted
            .iter()
            .filter(|line| nodes.contains(&line.node()))
            .collect();
        let heights = if lines.is_empty() {
            None
        } else {
            heights_in(ours, theirs, &around(&place.frame, &lines))
        };
        let Some([(own_most, own), (host_most, host)]) = heights else {
            found.unchecked.push(place.clone());
            continue;
        };
        // Whatever counts as ink, the one is higher than the other.
        let apart = (own as f64 - host_most as f64).max(host as f64 - own_most as f64);
        if apart >= PART * least(lines.iter().map(|line| line.frame.height)) {
            found.other.push(Height {
                place: place.clone(),
                ours: own,
                host,
            });
        }
    }
    found
}
