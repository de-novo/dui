//! Automatic hyphenation (CSS Text 4 §6.1 `hyphens: auto`): the places inside a word where a
//! line may end with a hyphen. The text system of the platform tells them when it can, as in
//! Chrome; otherwise the patterns in `rules/text/hyphenation` do, by Liang's method (F. M.
//! Liang, "Word Hy-phen-a-tion by Com-put-er", 1983): every pattern that matches the word
//! gives numbers between its letters, the largest number at each place counts, and an odd one
//! is a break.

use super::{inline::items::InlineToken, style_values::keyword, text_rules};
use crate::{measure::TextMeasurer, style::ComputedStyle};
use dui_core::source_model as sm;
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

/// Why words of some languages are not hyphenated.
pub(super) const NO_PATTERNS: &str = "hyphenation: words of this language are hyphenated with patterns, and there are none for it under a permissive license";

struct Patterns {
    language: &'static str,
    source: &'static str,
    parsed: OnceLock<Parsed>,
}

#[derive(Default)]
struct Parsed {
    /// The fewest letters before and after a hyphen.
    least: (usize, usize),
    /// The letters of each pattern and the numbers before, between and after them.
    patterns: BTreeMap<Box<str>, Box<[u8]>>,
    longest: usize,
    /// Words with a fixed hyphenation, and its places.
    words: BTreeMap<String, Vec<usize>>,
}

macro_rules! patterns {
    ($($language:literal),*) => {
        [$(Patterns {
            language: $language,
            source: include_str!(concat!("../../../../rules/text/hyphenation/", $language, ".txt")),
            parsed: OnceLock::new(),
        }),*]
    };
}

static PATTERNS: [Patterns; 40] = patterns![
    "af", "as", "be", "bg", "bn", "cy", "da", "de", "el", "en-gb", "es", "et", "fr", "fur", "ga",
    "gu", "hi", "it", "ka", "kn", "la", "lt", "ml", "mn", "mr", "nl", "oc", "or", "pa", "pl",
    "pms", "pt", "rm", "sk", "sl", "sq", "ta", "te", "tk", "uk"
];

fn parse(source: &str) -> Parsed {
    let mut lines = source.lines();
    let mut least = lines.next().unwrap_or_default().split(' ');
    let mut number = || {
        least
            .next()
            .and_then(|part| part.parse().ok())
            .unwrap_or(2usize)
    };
    let mut parsed = Parsed {
        least: (number(), number()),
        ..Parsed::default()
    };
    for pattern in lines.next().unwrap_or_default().split(' ') {
        let mut letters = String::new();
        let mut numbers = vec![0u8];
        for ch in pattern.chars() {
            match ch.to_digit(10) {
                Some(digit) => {
                    if let Some(last) = numbers.last_mut() {
                        *last = digit as u8;
                    }
                }
                None => {
                    letters.push(ch);
                    numbers.push(0);
                }
            }
        }
        parsed.longest = parsed.longest.max(numbers.len() - 1);
        parsed
            .patterns
            .insert(letters.into(), numbers.into_boxed_slice());
    }
    for word in lines.next().unwrap_or_default().split_whitespace() {
        let mut places = Vec::new();
        let mut letters = String::new();
        for (index, part) in word.split('-').enumerate() {
            if index > 0 {
                places.push(letters.chars().count());
            }
            letters.push_str(part);
        }
        parsed.words.insert(letters, places);
    }
    parsed
}

/// The language subtag and the patterns' name for a language tag.
fn patterns_for(language: &str) -> Option<&'static Patterns> {
    let tag = language.to_ascii_lowercase().replace('_', "-");
    let primary = tag.split('-').next().unwrap_or_default();
    let name = match primary {
        // Only the British patterns have a permissive license.
        "en" => {
            let british = ["gb", "au", "ie", "in", "nz", "za"];
            tag.split('-')
                .skip(1)
                .any(|part| british.contains(&part))
                .then_some("en-gb")?
        }
        other => other,
    };
    PATTERNS.iter().find(|part| part.language == name)
}

/// The places in `word`, in characters, where these patterns allow a hyphen.
fn places(parsed: &Parsed, word: &str) -> Vec<usize> {
    let lower: Vec<char> = word
        .chars()
        .map(|ch| {
            let mut lower = ch.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(only), None) => only,
                _ => ch,
            }
        })
        .collect();
    let key: String = lower.iter().collect();
    let found = if let Some(places) = parsed.words.get(&key) {
        places.clone()
    } else {
        let mut dotted = vec!['.'];
        dotted.extend(&lower);
        dotted.push('.');
        let mut numbers = vec![0u8; dotted.len() + 1];
        for start in 0..dotted.len() {
            let mut letters = String::new();
            for ch in dotted.iter().skip(start).take(parsed.longest) {
                letters.push(*ch);
                let Some(values) = parsed.patterns.get(letters.as_str()) else {
                    continue;
                };
                for (slot, value) in numbers[start..].iter_mut().zip(values.iter()) {
                    *slot = (*slot).max(*value);
                }
            }
        }
        // The first number is before the dot, so the one of a place is one further.
        (1..lower.len())
            .filter(|place| numbers[place + 1] % 2 == 1)
            .collect()
    };
    let (before, after) = parsed.least;
    found
        .into_iter()
        .filter(|place| *place >= before && place + after <= lower.len())
        .collect()
}

/// CSS Text 4 §6.3.1 `hyphenate-limit-chars`: the fewest letters of a word, and of its parts
/// before and after a hyphen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limits {
    word: usize,
    before: usize,
    after: usize,
}

impl Limits {
    /// Chrome takes 5, 2 and 2 for `auto`. One part limit is for both parts, also when the
    /// last one is `auto`.
    fn of(style: &ComputedStyle) -> Self {
        let value = keyword(&style.values, sm::StyleProperty::HyphenationLimits);
        Self::parse(value.unwrap_or("auto"))
    }

    fn parse(value: &str) -> Self {
        let mut parts = value.split(' ').map(|part| part.parse::<usize>().ok());
        let word = parts.next().flatten().unwrap_or(5);
        let before = parts.next().flatten();
        let after = parts.next().flatten().or(before);
        Self {
            word,
            before: before.unwrap_or(2),
            after: after.unwrap_or(2),
        }
    }
}

/// What automatic hyphenation gives for the text of one node.
#[derive(Default)]
pub(super) struct Hyphenation {
    /// The byte offsets a hyphen may be put at, in order.
    pub places: Vec<usize>,
    /// A word that may be hyphenated is in a language without patterns.
    pub no_patterns: bool,
}

/// Find the places for a hyphen in `text`. A line may already end at a space, after a hyphen
/// and at a soft hyphen, so each part between those is a word of its own.
pub(super) fn places_in(
    text: &str,
    style: &ComputedStyle,
    measurer: &mut dyn TextMeasurer,
) -> Hyphenation {
    let mut out = Hyphenation::default();
    if keyword(&style.values, sm::StyleProperty::Hyphenation) != Some("auto") {
        return out;
    }
    // Without a language nothing tells the rules.
    let Some(language) = keyword(&style.values, sm::StyleProperty::ContentLanguage)
        .and_then(|tag| tag.strip_prefix('"')?.strip_suffix('"'))
        .filter(|tag| !tag.is_empty())
    else {
        return out;
    };
    let limits = Limits::of(style);
    let english = language
        .get(..2)
        .is_some_and(|tag| tag.eq_ignore_ascii_case("en"));
    let separates = |ch: char| {
        ch.is_whitespace() || matches!(ch, '-' | '\u{2010}' | text_rules::SOFT_HYPHEN | '\u{200b}')
    };
    let mut start = 0;
    let mut known: BTreeMap<&str, Arc<[usize]>> = BTreeMap::new();
    for part in text.split_inclusive(separates) {
        let from = start;
        start += part.len();
        let letters = part.trim_start_matches(|ch: char| !ch.is_alphabetic());
        let from = from + part.len() - letters.len();
        let word = letters.trim_end_matches(|ch: char| !ch.is_alphabetic());
        let count = word.chars().count();
        if count < limits.word.max(limits.before + limits.after) {
            continue;
        }
        // Chrome takes a capitalized English word for a name.
        if english && word.starts_with(char::is_uppercase) {
            continue;
        }
        let places = match known.get(word) {
            Some(places) => places.clone(),
            None => {
                let found = measurer.hyphenation(word, language).or_else(|| {
                    let patterns = patterns_for(language)?;
                    let parsed = patterns.parsed.get_or_init(|| parse(patterns.source));
                    Some(places(parsed, word))
                });
                out.no_patterns |= found.is_none();
                let found: Arc<[usize]> = found.unwrap_or_default().into();
                known.insert(word, found.clone());
                found
            }
        };
        let offsets: Vec<usize> = word.char_indices().map(|(offset, _)| offset).collect();
        out.places.extend(
            places
                .iter()
                .filter(|place| **place >= limits.before && **place + limits.after <= count)
                .filter_map(|place| offsets.get(*place))
                .map(|offset| from + offset),
        );
    }
    out
}

/// Chrome does not divide the last word of a block to fill the line before it, only when the
/// word is too long for a line of its own. It does divide one that is alone in its inline box.
pub(super) fn keep_last_word(tokens: &mut [InlineToken]) {
    let Some(last) = tokens
        .iter()
        .rposition(|token| !token.stays() && !token.collapsible_space() && !token.pre_wrap_space())
    else {
        return;
    };
    let mut first = last;
    let mut rest = 0.0;
    while let Some(before) = first.checked_sub(1).filter(|before| {
        let mut parts = tokens[*before].segments.iter().rev();
        parts
            .find(|part| !part.text.is_empty())
            .is_some_and(|part| part.glyph.divided)
    }) {
        rest += tokens[first].width;
        first = before;
    }
    let source = |token: &InlineToken| {
        let mut parts = token.segments.iter().rev();
        parts.find_map(|part| part.node_id.clone())
    };
    let own = source(&tokens[last]);
    let shares = tokens[..first]
        .iter()
        .any(|token| token.space && source(token) == own);
    if shares {
        tokens[first].keeps = rest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of "incomprehensible representation" in Chrome 161: `auto 6 auto` leaves
    /// "represen-" as `auto 6` does, and `auto 6 2` "representa-".
    #[test]
    fn a_missing_last_limit_is_the_one_before_it() {
        let limits = |value| {
            let limits = Limits::parse(value);
            (limits.word, limits.before, limits.after)
        };
        assert_eq!(limits("auto"), (5, 2, 2));
        assert_eq!(limits("auto 6"), (5, 6, 6));
        assert_eq!(limits("auto 6 auto"), (5, 6, 6));
        assert_eq!(limits("auto 6 2"), (5, 6, 2));
        assert_eq!(limits("auto auto 6"), (5, 2, 6));
    }

    fn hyphenated(language: &str, word: &str) -> String {
        let patterns = patterns_for(language).unwrap();
        let parsed = patterns.parsed.get_or_init(|| parse(patterns.source));
        let places = places(parsed, word);
        word.chars()
            .enumerate()
            .flat_map(|(index, ch)| {
                let hyphen = places.contains(&index).then_some('-');
                hyphen.into_iter().chain([ch])
            })
            .collect()
    }

    #[test]
    fn words_are_divided_as_their_dictionaries_divide_them() {
        // Duden, the Oxford dictionary and the Real Academia Española.
        assert_eq!(hyphenated("de", "Kindergarten"), "Kin-der-gar-ten");
        assert_eq!(
            hyphenated("de-AT", "Donaudampfschiff"),
            "Do-nau-dampf-schiff"
        );
        assert_eq!(hyphenated("en-GB", "hyphenation"), "hy-phen-a-tion");
        assert_eq!(hyphenated("es", "constitución"), "cons-ti-tu-ción");
        // One of the exceptions of the British patterns.
        assert_eq!(hyphenated("en-GB", "uniform"), "uni-form");
    }

    #[test]
    fn languages_without_permitted_patterns_have_none() {
        assert!(patterns_for("en").is_none() && patterns_for("en-US").is_none());
        assert!(patterns_for("sv").is_none() && patterns_for("tr").is_none());
        assert!(patterns_for("pt_BR").is_some());
    }

    #[test]
    fn every_pattern_file_is_read() {
        for patterns in &PATTERNS {
            let parsed = parse(patterns.source);
            assert!(!parsed.patterns.is_empty(), "{}", patterns.language);
            assert!(
                (1..=3).contains(&parsed.least.0) && (1..=3).contains(&parsed.least.1),
                "{} {:?}",
                patterns.language,
                parsed.least
            );
        }
    }
}
