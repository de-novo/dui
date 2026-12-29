//! Number the words of an opacity effect. The host has converted the values
//! of the page before they enter, and keeps the finished track.
use super::{FRAME, HEADER, opacity, utf16};

/// The number that a track has for each word is its position. The host
/// resolves an automatic fill before.
const DIRECTIONS: &[&str] = &["normal", "reverse", "alternate", "alternateReverse"];
const FILLS: &[&str] = &["none", "backwards", "forwards", "both"];
const COMPOSITES: &[&str] = &["replace", "auto", "add", "accumulate"];
const EASINGS: &[&str] = &["linear"];

/// A frame without this property.
const ABSENT: f64 = -2.;

/// Takes the next word. A negative length is a value that is no text.
fn word<'a>(rest: &mut &'a [u16], length: f64) -> Option<&'a [u16]> {
    if length < 0. {
        return None;
    }
    let (word, after) = rest.split_at_checked(length as usize)?;
    *rest = after;
    Some(word)
}

fn number(word: Option<&[u16]>, names: &[&str]) -> f64 {
    word.and_then(|word| {
        names
            .iter()
            .position(|name| name.encode_utf16().eq(word.iter().copied()))
    })
    .map_or(-1., |position| position as f64)
}

/// Replaces the lengths in a track by what the words mean, in this order: the
/// direction, fill, easing and composition of the effect, and the opacity,
/// easing and composition of each frame.
pub fn fill(track: &mut [f64], mut words: &[u16]) -> bool {
    let Some((header, frames)) = track.split_at_mut_checked(HEADER) else {
        return false;
    };
    for (at, names) in [(3, DIRECTIONS), (4, FILLS), (7, EASINGS), (8, COMPOSITES)] {
        header[at] = number(word(&mut words, header[at]), names);
    }
    let (frames, extra) = frames.as_chunks_mut::<FRAME>();
    for [_, value, easing, composite] in frames {
        *value = if *value == ABSENT {
            f64::NEG_INFINITY
        } else {
            word(&mut words, *value)
                .and_then(|text| String::from_utf16(text).ok())
                .and_then(|text| opacity::parse(&text))
                .unwrap_or(f64::NAN)
        };
        *easing = number(word(&mut words, *easing), EASINGS);
        *composite = number(word(&mut words, *composite), COMPOSITES);
    }
    extra.is_empty()
}

/// How many more rules may be read to find an important declaration, or -1
/// when its absence can't be shown. Conditions and imports are not evaluated.
#[unsafe(no_mangle)]
pub extern "C" fn dui_priority_left(left: i32, conditional: bool) -> i32 {
    if conditional || left <= 0 {
        -1
    } else {
        left - 1
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_effect_track(length: usize) -> bool {
    super::VALUES.with_borrow_mut(|values| {
        values
            .get_mut(..length)
            .is_some_and(|track| utf16::read(|words| fill(track, words)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(track: &mut [f64], words: &str) -> bool {
        fill(track, &words.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn a_track_numbers_every_word_of_an_effect() {
        let mut track = [
            100., 0., 1., 16., 4., 0., 0., 6., 7., 0., 3., 6., 4., 0.5, -2., 4., 3., 1., -1., -1.,
            0.,
        ];
        assert!(filled(
            &mut track,
            "alternateReversebothlinearreplace50%linearautoeaseadd"
        ));
        assert_eq!(track[..9], [100., 0., 1., 3., 3., 0., 0., 0., 0.]);
        assert_eq!(
            track[9..17],
            [0., 0.5, 0., 1., 0.5, f64::NEG_INFINITY, -1., 2.]
        );
        assert!(track[18].is_nan());
        assert_eq!(track[19..], [-1., -1.]);
        assert!(!filled(&mut [0.; HEADER - 1], ""));
        assert!(!filled(&mut [0.; HEADER + 1], ""));
    }

    #[test]
    fn the_words_are_those_of_the_animation_interface() {
        use super::super::effects;
        assert_eq!(DIRECTIONS, effects::MODEL_DIRECTIONS);
        for (names, known) in [
            (FILLS, &effects::FILLS[1..]),
            (COMPOSITES, effects::COMPOSITES),
        ] {
            assert_eq!(names.len(), known.len());
            assert!(names.iter().all(|name| known.contains(name)));
        }
    }

    #[test]
    fn reading_rules_ends_at_the_budget_or_a_condition() {
        assert_eq!(dui_priority_left(2, false), 1);
        assert_eq!(dui_priority_left(1, false), 0);
        assert_eq!(dui_priority_left(0, false), -1);
        assert_eq!(dui_priority_left(9, true), -1);
    }
}
