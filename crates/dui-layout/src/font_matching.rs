//! Which faces of a family a piece of text uses (CSS Fonts 4 §5.2, step 4): the faces are
//! narrowed by width, then by slope, then by weight. A descriptor range that holds the wanted
//! value matches it exactly; otherwise its nearest end is compared in the order the
//! specification gives. The faces left over form one segmented face: each character takes the
//! last of them whose `unicode-range` holds it.
//!
//! The viewer and the expansion both choose with it, so both measure a text in the same font.

mod descriptors;
mod web;
pub use web::{WEB_FALLBACK, WEB_MONO, WEB_MONO_FILE, WebFamily, packaged_family, web_families};

pub use descriptors::{FaceRanges, FaceStyle, stretch_value};

use crate::TextFont;
use dui_core::source_model::FontVariationAxisOrigin;

/// What the text asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted {
    pub weight: f64,
    pub stretch: f64,
    pub italic: bool,
}

impl Wanted {
    /// What a text in `font` asks for.
    pub fn of(font: &TextFont) -> Self {
        let stretch = font
            .variation_axes
            .iter()
            .find(|axis| axis.origin == FontVariationAxisOrigin::FontMatching && axis.tag == "wdth")
            .map_or(100.0, |axis| axis.value);
        Self {
            weight: font.weight,
            stretch,
            italic: font.italic,
        }
    }
}

/// The faces of `faces` the wanted style matches, in definition order.
pub fn matched(faces: &[&FaceRanges], wanted: Wanted) -> Vec<usize> {
    let mut left: Vec<usize> = (0..faces.len()).collect();
    left = best(&left, |at| stretch_rank(faces[at].stretch, wanted.stretch));
    left = best(&left, |at| style_rank(faces[at].style, wanted.italic));
    best(&left, |at| weight_rank(faces[at].weight, wanted.weight))
}

/// Match one family of static faces of normal stretch. The caller supplies the
/// weights and slopes from the files. Equal distances alone do not implement
/// the CSS weight search (e.g. 600 between 500 and 700 takes 700).
pub fn static_face(faces: &[(u16, bool)], weight: f64, italic: bool) -> Option<usize> {
    faces
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let rank = |&(w, i): &(u16, bool)| {
                let w = f64::from(w);
                (i != italic, weight_rank((w, w), weight))
            };
            rank(a)
                .partial_cmp(&rank(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _)| index)
}

/// The value a range offers for `wanted`: `wanted` itself when the range holds it, or else the
/// range's nearest end.
fn nearest((low, high): (f64, f64), wanted: f64) -> f64 {
    wanted.clamp(low, high)
}

/// The faces with the best rank. Ranks compare as (group, distance) pairs.
fn best(faces: &[usize], rank: impl Fn(usize) -> (u8, f64)) -> Vec<usize> {
    let ranks: Vec<_> = faces.iter().map(|at| (*at, rank(*at))).collect();
    let Some(top) = ranks
        .iter()
        .map(|(_, rank)| *rank)
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
    else {
        return Vec::new();
    };
    ranks
        .into_iter()
        .filter(|(_, rank)| *rank == top)
        .map(|(at, _)| at)
        .collect()
}

/// `font-stretch`: at or below 100% narrower widths come first, nearest first, then wider
/// ones; above 100% the other way round.
fn stretch_rank(range: (f64, f64), wanted: f64) -> (u8, f64) {
    let value = nearest(range, wanted);
    let narrower = value < wanted;
    match (value == wanted, wanted <= 100.0, narrower) {
        (true, _, _) => (0, 0.0),
        (false, true, true) | (false, false, false) => (1, (value - wanted).abs()),
        (false, true, false) | (false, false, true) => (2, (value - wanted).abs()),
    }
}

/// `font-style`: italic wants italic faces, then oblique faces, then normal ones; normal wants
/// normal faces, then oblique ones, then italic ones. An oblique range that holds 0deg is
/// upright enough for normal text.
fn style_rank(style: FaceStyle, italic: bool) -> (u8, f64) {
    match (style, italic) {
        (FaceStyle::Italic, true) | (FaceStyle::Normal, false) => (0, 0.0),
        (FaceStyle::Oblique(low, high), false) if low <= 0.0 && 0.0 <= high => (0, 0.0),
        (FaceStyle::Oblique(low, high), _) => (1, nearest((low, high), 14.0).abs()),
        (FaceStyle::Normal, true) | (FaceStyle::Italic, false) => (2, 0.0),
    }
}

/// `font-weight`: between 400 and 500, heavier weights up to 500 come first, then lighter
/// ones, then weights above 500; below 400 lighter weights come first; above 500 heavier ones.
fn weight_rank(range: (f64, f64), wanted: f64) -> (u8, f64) {
    let value = nearest(range, wanted);
    let distance = (value - wanted).abs();
    if value == wanted {
        return (0, 0.0);
    }
    let heavier = value > wanted;
    let group = if (400.0..=500.0).contains(&wanted) {
        match (heavier, value <= 500.0) {
            (true, true) => 1,
            (false, _) => 2,
            (true, false) => 3,
        }
    } else if wanted < 400.0 {
        if heavier { 2 } else { 1 }
    } else if heavier {
        1
    } else {
        2
    };
    (group, distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(weight: (f64, f64), style: FaceStyle) -> FaceRanges {
        FaceRanges {
            weight,
            stretch: (100.0, 100.0),
            style,
            unicode: vec![(0, 0x10_FFFF)],
        }
    }

    fn pick(faces: &[FaceRanges], weight: f64, italic: bool) -> Vec<usize> {
        let faces: Vec<_> = faces.iter().collect();
        matched(
            &faces,
            Wanted {
                weight,
                stretch: 100.0,
                italic,
            },
        )
    }

    #[test]
    fn weights_follow_the_search_order() {
        let faces = [
            face((300.0, 300.0), FaceStyle::Normal),
            face((450.0, 450.0), FaceStyle::Normal),
            face((600.0, 600.0), FaceStyle::Normal),
        ];
        assert_eq!(pick(&faces, 400.0, false), [1]);
        assert_eq!(pick(&faces, 500.0, false), [1]);
        assert_eq!(pick(&faces, 200.0, false), [0]);
        assert_eq!(pick(&faces, 550.0, false), [2]);
        assert_eq!(pick(&faces, 900.0, false), [2]);
        let light_and_heavy = [
            face((300.0, 300.0), FaceStyle::Normal),
            face((600.0, 600.0), FaceStyle::Normal),
        ];
        // 400 wants weights up to 500 first, then lighter ones before heavier ones.
        assert_eq!(pick(&light_and_heavy, 400.0, false), [0]);
    }

    #[test]
    fn a_range_holds_every_weight_inside_it() {
        let faces = [
            face((100.0, 900.0), FaceStyle::Normal),
            face((700.0, 700.0), FaceStyle::Normal),
        ];
        assert_eq!(pick(&faces, 700.0, false), [0, 1]);
        assert_eq!(pick(&faces, 350.0, false), [0]);
    }

    #[test]
    fn slope_is_narrowed_before_weight() {
        let faces = [
            face((400.0, 400.0), FaceStyle::Normal),
            face((700.0, 700.0), FaceStyle::Italic),
        ];
        assert_eq!(pick(&faces, 400.0, true), [1]);
        assert_eq!(pick(&faces, 700.0, false), [0]);
        let oblique = [
            face((400.0, 400.0), FaceStyle::Normal),
            face((400.0, 400.0), FaceStyle::Oblique(10.0, 10.0)),
        ];
        assert_eq!(pick(&oblique, 400.0, true), [1]);
    }
}
