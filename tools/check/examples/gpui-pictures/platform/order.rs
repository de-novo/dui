//! The orders in which the reports and the tries stand: by UTF-16 code units, as a plain sort
//! gives them, and by the collation of the root locale for names.
use std::cmp::Ordering;

pub fn by_units(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The printable ASCII characters in the order of the root collation. Letters stand in pairs,
/// whose case decides only between names that are alike otherwise.
const ORDER: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789";

fn weight(c: char) -> (u32, u32) {
    let place = |text: &str| text.chars().position(|one| one == c).map(|at| at as u32);
    if let Some(at) = place(ORDER) {
        return (at, 0);
    }
    if c.is_ascii_alphabetic() {
        let letter = u32::from(c.to_ascii_lowercase());
        return (letter, u32::from(c.is_ascii_uppercase()));
    }
    // Names of cases are ASCII. Another character stands after them, by its number.
    (u32::from(c) + 128, 0)
}

pub fn by_name(a: &str, b: &str) -> Ordering {
    let part = |text: &str, tail: bool| -> Vec<u32> {
        let weights = text.chars().map(weight);
        weights
            .map(|(name, case)| if tail { case } else { name })
            .collect()
    };
    let named = part(a, false).cmp(&part(b, false));
    named.then_with(|| part(a, true).cmp(&part(b, true)))
}
