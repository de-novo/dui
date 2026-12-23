//! The parts of `flex`.

use super::expansion::Expansion;
use crate::css_text::css_words;

fn flex_basis_word(word: &str) -> bool {
    let css_dimension = word
        .strip_suffix('%')
        .unwrap_or(word)
        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
        .parse::<f64>()
        .is_ok();
    matches!(
        word.to_ascii_lowercase().as_str(),
        "auto" | "content" | "min-content" | "max-content" | "fit-content"
    ) || crate::value::length(word).is_some()
        || css_dimension
        || word.starts_with("calc(")
        || word.starts_with("clamp(")
        || word.starts_with("min(")
        || word.starts_with("max(")
}

pub(super) fn parse_flex(raw: &str) -> Option<[&str; 3]> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(["0", "0", "auto"]);
    }
    let words = css_words(trimmed);
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    let mut grow = None;
    let mut shrink = None;
    let mut basis = None;
    for word in words {
        if word.parse::<f64>().is_ok() {
            // CSS Flexbox 1 §7.1.1: a unitless zero is a flex factor unless two flex
            // factors already precede it; only then can it be the zero length basis.
            let zero_basis = word.parse::<f64>().ok() == Some(0.0)
                && grow.is_some()
                && shrink.is_some()
                && basis.is_none();
            if zero_basis {
                basis = Some(word);
            } else if grow.is_none() {
                grow = Some(word);
            } else if shrink.is_none() {
                shrink = Some(word);
            } else {
                return None;
            }
        } else if flex_basis_word(word) && basis.is_none() {
            basis = Some(word);
        } else {
            return None;
        }
    }
    if grow.is_none() && basis.is_none() {
        return None;
    }
    Some([
        grow.unwrap_or("1"),
        shrink.unwrap_or("1"),
        basis.unwrap_or("0%"),
    ])
}

pub(super) fn expand_flex(name: &str, expansion: &mut Expansion<'_>) {
    let Some([grow, shrink, basis]) = parse_flex(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    expansion.set("flex-grow", grow);
    expansion.set("flex-shrink", shrink);
    expansion.set("flex-basis", basis);
}

pub(super) fn expand_flex_flow(name: &str, expansion: &mut Expansion<'_>) {
    let Some((direction, wrap)) = crate::value::flex_flow(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    expansion.set_or_reset("flex-direction", direction, "row");
    expansion.set_or_reset("flex-wrap", wrap, "nowrap");
}

/// `place-items`, `place-self` and `place-content`.
pub(super) fn expand_place(name: &str, [align, justify]: [&str; 2], expansion: &mut Expansion<'_>) {
    let (first, second) = match css_words(expansion.value).as_slice() {
        [both] => (*both, *both),
        [first, second] => (*first, *second),
        _ => return expansion.fail_shorthand(name),
    };
    if crate::value::alignment_keyword(align, first).is_none()
        || crate::value::alignment_keyword(justify, second).is_none()
    {
        return expansion.fail_shorthand(name);
    }
    expansion.set(align, first);
    expansion.set(justify, second);
}
