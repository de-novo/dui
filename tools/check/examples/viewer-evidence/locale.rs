//! Language tags: the Unicode BCP 47 grammar and the language they name.
use crate::Result;

/// Superseded codes and their replacements, from the CLDR 48 language aliases. Some codes
/// name another language only with a region (`sgn-us`) or a variant (`zh-hakka`).
const ALIASES: &str = include_str!("languages.txt");

fn alpha(part: &str, sizes: &[usize]) -> bool {
    sizes.contains(&part.len()) && part.bytes().all(|c| c.is_ascii_alphabetic())
}

fn alnum(part: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&part.len()) && part.bytes().all(|c| c.is_ascii_alphanumeric())
}

fn variant(part: &str) -> bool {
    alnum(part, 5, 8) || (alnum(part, 4, 4) && part.as_bytes()[0].is_ascii_digit())
}

fn is_language(part: &str) -> bool {
    alpha(part, &[2, 3, 5, 6, 7, 8])
}

/// The optional script, region and variants after a language. Returns what follows them.
fn identifier<'a, 'b>(mut rest: &'b [&'a str]) -> Option<&'b [&'a str]> {
    if rest.first().is_some_and(|part| alpha(part, &[4])) {
        rest = &rest[1..];
    }
    if rest.first().is_some_and(|part| {
        alpha(part, &[2]) || (part.len() == 3 && part.bytes().all(|c| c.is_ascii_digit()))
    }) {
        rest = &rest[1..];
    }
    let mut seen: Vec<&str> = Vec::new();
    while let Some(part) = rest.first().filter(|part| variant(part)) {
        if seen.contains(part) {
            return None;
        }
        seen.push(part);
        rest = &rest[1..];
    }
    Some(rest)
}

fn is_key(part: &str) -> bool {
    let bytes = part.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_digit()
}

fn transformed<'a, 'b>(mut rest: &'b [&'a str]) -> Option<&'b [&'a str]> {
    let start = rest.len();
    if rest.first().is_some_and(|part| is_language(part)) {
        rest = identifier(&rest[1..])?;
    }
    while rest.first().is_some_and(|part| is_key(part)) {
        let values = rest[1..].iter().take_while(|part| alnum(part, 3, 8));
        let count = values.count();
        if count == 0 {
            return None;
        }
        rest = &rest[1 + count..];
    }
    (rest.len() < start).then_some(rest)
}

/// The canonical language of a well-formed tag, `None` for a malformed one.
pub fn language(tag: &str) -> Option<String> {
    let tag = tag.to_ascii_lowercase();
    let parts: Vec<_> = tag.split('-').collect();
    if !is_language(parts[0]) {
        return None;
    }
    let mut rest = identifier(&parts[1..])?;
    let subtags = &parts[1..parts.len() - rest.len()];
    let mut singletons = Vec::new();
    while let Some(singleton) = rest.first() {
        if !alnum(singleton, 1, 1) || singletons.contains(singleton) {
            return None;
        }
        singletons.push(*singleton);
        rest = &rest[1..];
        let start = rest.len();
        rest = match *singleton {
            "x" => {
                let all = !rest.is_empty() && rest.iter().all(|part| alnum(part, 1, 8));
                return all.then(|| canonical(parts[0], subtags));
            }
            "t" => transformed(rest)?,
            "u" => {
                let count = rest.iter().take_while(|part| {
                    alnum(part, 3, 8)
                        || (alnum(part, 2, 2) && part.as_bytes()[1].is_ascii_alphabetic())
                });
                &rest[count.count()..]
            }
            _ => &rest[rest.iter().take_while(|part| alnum(part, 2, 8)).count()..],
        };
        if rest.len() == start {
            return None;
        }
    }
    Some(canonical(parts[0], subtags))
}

fn alias(code: &str) -> Option<&'static str> {
    ALIASES
        .split_whitespace()
        .filter_map(|pair| pair.split_once(':'))
        .find_map(|(old, new)| (old == code).then_some(new))
}

fn canonical(language: &str, subtags: &[&str]) -> String {
    let language = alias(language).unwrap_or(language);
    subtags
        .iter()
        .find_map(|part| alias(&format!("{language}-{part}")))
        .unwrap_or(language)
        .into()
}

pub fn required(tag: &str) -> Result<String> {
    language(tag).ok_or_else(|| "Incorrect locale information provided".into())
}
