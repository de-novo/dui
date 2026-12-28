//! Font matching shared by the bounded worker and text layout.
//! CSS Fonts 4 §5.2 narrows each family by width, slope, then weight.
//! Preserve every face covering the selected value, in input order.

#[path = "font_matching/descriptors.rs"]
mod descriptors;
#[path = "font_unicode.rs"]
pub mod unicode;
pub use descriptors::{FaceRanges, FaceStyle, stretch_value, style_value, weight_value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RequestedStyle {
    Normal,
    Italic,
    Right,
    Oblique(f64),
}

/// The style in a shorthand has one angle. Only a face descriptor can
/// provide an interval of available angles.
pub fn requested_style(text: &str) -> Option<RequestedStyle> {
    match style_value(text).ok()? {
        FaceStyle::Normal => Some(RequestedStyle::Normal),
        FaceStyle::Italic => Some(RequestedStyle::Italic),
        FaceStyle::Right => Some(RequestedStyle::Right),
        FaceStyle::Oblique(low, high) if low == high => Some(RequestedStyle::Oblique(low)),
        FaceStyle::Oblique(_, _) => None,
    }
}

/// Matching a FontFaceSet resolves relative weights against the initial 400.
pub fn requested_weight(text: &str) -> Option<f64> {
    match text.to_ascii_lowercase().as_str() {
        "lighter" => Some(100.),
        "bolder" => Some(700.),
        _ => weight_value(text),
    }
}

pub fn matched(
    faces: &[&FaceRanges],
    stretch: f64,
    style: RequestedStyle,
    weight: f64,
) -> Vec<usize> {
    let indices: Vec<usize> = (0..faces.len()).collect();
    let widths = best(&indices, |i| stretch_rank(faces[i].stretch, stretch));
    let slopes = best(&widths, |i| style_rank(faces[i].style, style));
    best(&slopes, |i| weight_rank(faces[i].weight, weight))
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

// CSS Fonts 4 §5.2. Search one side of the requested angle first,
// then the other, then italic, upright and opposite slopes.
fn style_rank(face: FaceStyle, request: RequestedStyle) -> (u8, f64) {
    const THRESHOLD: f64 = 11.;
    // Mirror directional requests so the same ordering covers both slopes.
    let mirror = matches!(request, RequestedStyle::Right)
        || matches!(request,RequestedStyle::Oblique(angle) if angle<0.);
    let face = if mirror {
        match face {
            FaceStyle::Italic => FaceStyle::Right,
            FaceStyle::Right => FaceStyle::Italic,
            FaceStyle::Oblique(lo, hi) => FaceStyle::Oblique(-hi, -lo),
            FaceStyle::Normal => FaceStyle::Normal,
        }
    } else {
        face
    };
    match request {
        RequestedStyle::Normal => match face {
            FaceStyle::Normal => (0, 0.),
            FaceStyle::Oblique(lo, hi) if hi >= 0. => (0, lo.max(0.)),
            FaceStyle::Italic => (1, 0.),
            FaceStyle::Oblique(_, hi) => (2, -hi),
            FaceStyle::Right => (3, 0.),
        },
        RequestedStyle::Italic | RequestedStyle::Right => match face {
            FaceStyle::Italic => (0, 0.),
            FaceStyle::Oblique(lo, hi) if hi >= THRESHOLD => (1, (lo - THRESHOLD).max(0.)),
            FaceStyle::Oblique(_, hi) if hi > 0. => (2, THRESHOLD - hi),
            FaceStyle::Right => (3, 0.),
            FaceStyle::Normal => (4, 0.),
            FaceStyle::Oblique(_, hi) => (4, -hi),
        },
        RequestedStyle::Oblique(angle) => {
            let (low, high) = match face {
                FaceStyle::Italic => return (3, 0.),
                FaceStyle::Right => return (5, 0.),
                FaceStyle::Normal => (0., 0.),
                FaceStyle::Oblique(lo, hi) => (lo, hi),
            };
            let wanted = angle.abs();
            if (low..=high).contains(&wanted) {
                return (0, 0.);
            }
            if high <= 0. {
                return (4, -high);
            }
            let offered = nearest((low, high), wanted);
            let preferred = (offered > wanted) == (wanted >= THRESHOLD);
            (if preferred { 1 } else { 2 }, (offered - wanted).abs())
        }
    }
}

/// `font-weight`: between 400 and 500, heavier weights up to 500 come first, then lighter
/// ones, then weights above 500; below 400 lighter weights come first; above 500 heavier ones.
pub fn weight_rank(range: (f64, f64), wanted: f64) -> (u8, f64) {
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

    #[test]
    fn rank_preserves_all_ranges_containing_the_chosen_value() {
        let faces = [
            FaceRanges::parse(Some("300 600"), None, None, Some("U+41")).expect("range"),
            FaceRanges::parse(None, None, Some("oblique 0deg"), Some("U+42")).expect("zero"),
            FaceRanges::parse(Some("700"), None, None, None).expect("bold"),
        ];
        let refs = faces.iter().collect::<Vec<_>>();
        assert_eq!(matched(&refs, 100., RequestedStyle::Normal, 400.), [0, 1]);
        assert_eq!(matched(&refs, 100., RequestedStyle::Italic, 500.), [0]);
        assert_eq!(matched(&refs, 100., RequestedStyle::Normal, 700.), [2]);
    }

    #[test]
    fn oblique_uses_the_request_and_checks_the_specified_direction_first() {
        use FaceStyle::{Italic, Normal, Oblique};
        let rank = |n, face| style_rank(face, RequestedStyle::Oblique(n));
        assert_eq!(
            requested_style("oblique"),
            Some(RequestedStyle::Oblique(14.))
        );
        assert_eq!(
            requested_style("oblique .05turn"),
            Some(RequestedStyle::Oblique(18.))
        );
        assert_eq!(
            requested_style("oblique 10grad"),
            Some(RequestedStyle::Oblique(9.))
        );
        assert_eq!(requested_style("oblique 10deg 20deg"), None);
        assert!(rank(7., Oblique(4., 4.)) < rank(7., Oblique(9., 9.)));
        assert!(rank(11., Oblique(30., 30.)) < rank(11., Oblique(10., 10.)));
        assert!(rank(-14., Oblique(-18., -17.)) < rank(-14., Oblique(-8., -7.)));
        assert!(rank(14., Italic) < rank(14., Normal));
        assert!(rank(14., Normal) < rank(14., Oblique(-6., -4.)));
        assert!(
            style_rank(Oblique(10., 10.), RequestedStyle::Italic)
                < style_rank(Oblique(3., 4.), RequestedStyle::Italic)
        );
        assert_eq!(requested_style("left"), Some(RequestedStyle::Italic));
        assert_eq!(requested_style("right"), Some(RequestedStyle::Right));
        assert_eq!(
            requested_style("oblique 1e-2turn"),
            Some(RequestedStyle::Oblique(3.6))
        );
        assert!(
            style_rank(Oblique(-14., -14.), RequestedStyle::Right)
                < style_rank(Oblique(14., 14.), RequestedStyle::Right)
        );
        assert!(rank(-14., FaceStyle::Right) < rank(-14., Normal));
        assert_eq!(requested_weight("bolder"), Some(700.));
        assert_eq!(requested_weight("lighter"), Some(100.));
    }

    #[test]
    fn directional_width_and_weight_are_not_absolute_distance() {
        for (desired, first, second) in [
            (399., 200., 400.),
            (400., 500., 399.),
            (450., 499., 449.),
            (500., 300., 501.),
            (501., 900., 500.),
        ] {
            assert!(weight_rank((first, first), desired) < weight_rank((second, second), desired));
        }
        assert!(stretch_rank((75., 75.), 100.) < stretch_rank((101., 101.), 100.));
        assert!(stretch_rank((140., 140.), 110.) < stretch_rank((109., 109.), 110.));
    }
}
