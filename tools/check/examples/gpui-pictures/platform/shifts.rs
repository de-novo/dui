//! Whether the texts of a control stand where the host draws them. The pixels of a text do not
//! count in a comparison, because the two sides rasterize glyphs differently, so a text a few
//! pixels off its place would go unseen.
//!
//! Each picture of a text is read as ink: 0 where it has the ground's color and 1 where it has
//! the text's. So neither the color nor the weight of the glyphs matters much. The shift of a
//! text is the move that lays our ink on the host's best.
use super::pixels::{Color, Frame, Rect, dot, minus, spread};
use crate::image::Image;
use std::collections::HashMap;

/// How far a text is looked for, in points.
const REACH: (i32, i32) = (6, 8);
/// The pixels of ground around a frame that holds little but ink.
const AROUND: f64 = 3.0;
/// The least contrast of a text whose place can be told.
const FAINTEST: i32 = 40;
/// A text fits its place when at most this part of the host's ink is unlike ours. Glyphs of two
/// rasterizers on the same place differ in less, a stem moved by a pixel in more.
const FITS: f64 = 0.5;
/// A move counts when the text fits after it, and when it leaves at most this part of the
/// misfit. Texts that differ otherwise, such as in their width, fit nowhere.
const HEALS: f64 = 0.6;
/// A text is not near its place when at least this part of the host's ink is unlike ours after
/// every move within reach. Texts of other glyphs, or of a slightly other width, are at most 0.74.
const LOST: f64 = 0.75;
/// Where both sides draw the same faces, at most half of the host's ink is unlike ours for a
/// right word on its place, or on one of the next pixels, and about all of it for another word.
const SAME_WORD: f64 = 0.6;
/// The same where dui writes the text that the app gave for this place: only shapes that are
/// clearly others speak against it, since a short word in a small size has few pixels to compare.
const GIVEN_WORD: f64 = 0.7;
const NEXT: i32 = 2;

type Move = (i32, i32);

/// How long a move is, summed as the recorded runs summed it: the last digit decides which of
/// two moves of the same length is tried first.
fn length((dx, dy): Move) -> f64 {
    let sides = [dx, dy].map(|side| f64::from(side.abs()));
    let longest = sides[0].max(sides[1]);
    let (mut sum, mut lost) = (0.0, 0.0);
    for side in sides {
        let part = side / longest;
        let next = part * part - lost;
        let total: f64 = sum + next;
        lost = (total - sum) - next;
        sum = total;
    }
    sum.sqrt() * longest
}

/// Every move within reach, the shortest first, so that of two equal ones the shorter wins.
fn moves(wide: i32, high: i32) -> Vec<Move> {
    let rows = -high..=high;
    let mut all: Vec<Move> = rows
        .flat_map(|dy| (-wide..=wide).map(move |dx| (dx, dy)))
        .filter(|one| *one != (0, 0))
        .collect();
    all.sort_by(|a, b| length(*a).total_cmp(&length(*b)));
    all
}

fn moves_of(scale: usize) -> Vec<Move> {
    let scale = scale as i32;
    moves(REACH.0 * scale, REACH.1 * scale)
}

/// The most common color of a rect, and the one furthest from it.
fn ground_and_ink(picture: &Image, rect: Rect) -> (Color, Color) {
    let mut counts: HashMap<Color, u32> = HashMap::new();
    let mut met = Vec::new();
    let (mut ground, mut most) = ([0; 3], 0);
    for y in rect.top..rect.top + rect.height {
        for x in rect.left..rect.left + rect.width {
            let color = super::pixels::color_at(picture, x, y);
            let count = counts.entry(color).or_insert(0);
            if *count == 0 {
                met.push(color);
            }
            *count += 1;
            if *count > most {
                (ground, most) = (color, *count);
            }
        }
    }
    (ground, super::pixels::furthest(&met, ground))
}

/// The ink of a picture, by the colors in and around a rect of whole pixels.
struct Ink<'a> {
    picture: &'a Image,
    ground: Color,
    ink: Color,
    way: Color,
    length: f64,
    turned: bool,
}

impl<'a> Ink<'a> {
    fn of(picture: &'a Image, rect: Rect) -> Option<Self> {
        let (ground, ink) = ground_and_ink(picture, rect);
        if spread(ink, ground) < FAINTEST {
            return None;
        }
        let way = minus(ink, ground);
        Some(Ink {
            picture,
            ground,
            ink,
            way,
            length: f64::from(dot(way, way)),
            turned: false,
        })
    }

    fn at(&self, x: i32, y: i32) -> f64 {
        let ink = match (usize::try_from(x), usize::try_from(y)) {
            (Ok(x), Ok(y)) if x < self.picture.width && y < self.picture.height => {
                let color = super::pixels::color_at(self.picture, x, y);
                let along = f64::from(dot(minus(color, self.ground), self.way));
                (along / self.length).clamp(0.0, 1.0)
            }
            _ => 0.0,
        };
        if self.turned { 1.0 - ink } else { ink }
    }
}

/// The host's ink in a rect, to be laid over ours.
struct Misfits<'a> {
    own: &'a Ink<'a>,
    rect: Rect,
    inks: Vec<f64>,
    total: f64,
}

impl<'a> Misfits<'a> {
    fn of(own: &'a Ink<'a>, host: &Ink<'_>, rect: Rect) -> Self {
        let (left, top) = (rect.left as i32, rect.top as i32);
        let inks: Vec<f64> = (0..rect.height as i32)
            .flat_map(|y| (0..rect.width as i32).map(move |x| (x, y)))
            .map(|(x, y)| host.at(left + x, top + y))
            .collect();
        let total = inks.iter().fold(0.0, |sum, ink| sum + ink);
        Misfits {
            own,
            rect,
            inks,
            total,
        }
    }

    /// How much of the host's ink is unlike ours after a move. The count stops at `most`.
    fn after(&self, (dx, dy): Move, most: f64) -> f64 {
        let (left, top) = (self.rect.left as i32 + dx, self.rect.top as i32 + dy);
        let mut sum = 0.0;
        for (y, row) in self.inks.chunks(self.rect.width.max(1)).enumerate() {
            if sum >= most {
                break;
            }
            for (x, ink) in row.iter().enumerate() {
                sum += (ink - self.own.at(left + x as i32, top + y as i32)).abs();
            }
        }
        sum
    }
}

/// The whole pixels of a frame that both pictures show. A frame that is tight around its ink
/// may hold more ink than ground, so it gets some ground around it.
fn shown(frame: &Frame, a: &Image, b: &Image) -> Rect {
    let more = if frame.tight { AROUND } else { 0.0 };
    frame.shown(more, a.width.min(b.width), a.height.min(b.height))
}

/// How far our picture draws the text of a frame from where the host does, in pixels to the
/// right and down, or nothing when it stands there or cannot be told.
pub fn shift_of(ours: &Image, theirs: &Image, frame: &Frame, scale: usize) -> Option<Move> {
    let rect = shown(frame, ours, theirs);
    let host = Ink::of(theirs, rect)?;
    let own = Ink::of(ours, rect)?;
    let laid = Misfits::of(&own, &host, rect);
    let here = laid.after((0, 0), f64::INFINITY);
    if here <= laid.total * FITS {
        return None;
    }
    let mut least = (here * HEALS).min(laid.total * FITS);
    let mut best: Option<Move> = None;
    let mut attempt = |one: Move| {
        let found = laid.after(one, least);
        if found < least {
            (least, best) = (found, Some(one));
        }
        best
    };
    let steps = moves(1, 1);
    // A text that fits on a next pixel is followed from there; any other is looked for.
    let mut at = steps.iter().fold(None, |_, one| attempt(*one));
    if at.is_none() {
        at = moves_of(scale)
            .into_iter()
            .fold(None, |_, one| attempt(one));
    }
    let mut from = None;
    while at != from {
        from = at;
        if let Some((x, y)) = from {
            at = steps
                .iter()
                .fold(at, |_, (dx, dy)| attempt((x + dx, y + dy)));
        }
    }
    at
}

/// Whether our picture has the text of a frame nowhere near the place where the host draws it.
/// The strongest ink of a frame can be something else than the text, such as the window around
/// a badge: where it is another color in ours, nothing is told.
pub fn is_lost(ours: &Image, theirs: &Image, frame: &Frame, scale: usize) -> bool {
    let rect = shown(frame, ours, theirs);
    let (Some(host), Some(own)) = (Ink::of(theirs, rect), Ink::of(ours, rect)) else {
        return false;
    };
    if spread(own.ink, host.ink) >= spread(own.ink, host.ground) {
        return false;
    }
    let laid = Misfits::of(&own, &host, rect);
    let most = laid.total * LOST;
    let mut all = std::iter::once((0, 0)).chain(moves_of(scale));
    all.all(|one| laid.after(one, most) >= most)
}

/// Whether our picture shows another word in a frame than the host's, by the shapes of the
/// glyphs. One letter in a long text changes too little of it: the words of the render report
/// tell that. `is_given`: our picture has the text there that the app gave.
pub fn is_another_text(
    ours: &Image,
    theirs: &Image,
    frame: &Frame,
    scale: usize,
    is_given: bool,
) -> bool {
    let part = if is_given { GIVEN_WORD } else { SAME_WORD };
    let rect = shown(frame, ours, theirs);
    let (Some(host), Some(own)) = (Ink::of(theirs, rect), Ink::of(ours, rect)) else {
        return false;
    };
    let near = NEXT * scale as i32;
    let is_near = |(dx, dy): &Move| dx.abs().max(dy.abs()) <= near;
    let moves: Vec<Move> = std::iter::once((0, 0))
        .chain(moves_of(scale).into_iter().filter(is_near))
        .collect();
    // Of a mark that fills half of its place either color can be the most common one.
    let turned = Ink {
        turned: true,
        ..own
    };
    [&own, &turned].into_iter().all(|ink| {
        let laid = Misfits::of(ink, &host, rect);
        let most = laid.total * part;
        moves.iter().all(|one| laid.after(*one, most) >= most)
    })
}

/// A text that stands elsewhere than in the host's picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    pub text: String,
    pub dx: i32,
    pub dy: i32,
}

/// What the comparison of a host says about its moved texts: a line for each text and shift
/// with the pictures it is in, and the two numbers. A row has an id, a scene and its moved texts.
pub fn report_moved(rows: &[(&str, &str, &[Moved])], host: &str) -> Vec<String> {
    let mut lines: Vec<(String, Vec<&str>)> = Vec::new();
    let (mut far, mut near) = (0, 0);
    for (id, scene, moved) in rows {
        for Moved { text, dx, dy } in *moved {
            // The comparison of the pixels allows the next pixel too.
            if dx.abs().max(dy.abs()) <= 1 {
                near += 1;
                continue;
            }
            far += 1;
            let line = format!("{host} {id} \"{text}\": {},{} px", signed(*dx), signed(*dy));
            match lines.iter_mut().find(|(known, _)| *known == line) {
                Some((_, scenes)) => scenes.push(scene),
                None => lines.push((line, vec![scene])),
            }
        }
    }
    let named = lines.into_iter();
    named
        .map(|(line, scenes)| format!("{line} ({})", scenes.join(", ")))
        .chain([format!("{far} texts moved, {near} more by one pixel")])
        .collect()
}

pub fn signed(value: i32) -> String {
    let sign = if value > 0 { "+" } else { "" };
    format!("{sign}{value}")
}
