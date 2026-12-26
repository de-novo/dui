//! White-space combinations that have a single model keyword.

/// The two longhands of a `white-space` keyword: what happens to white space, and whether
/// lines wrap (CSS Text 4 §3).
const WHITE_SPACE_PARTS: [(&str, &str, &str); 6] = [
    ("normal", "collapse", "wrap"),
    ("nowrap", "collapse", "nowrap"),
    ("pre", "preserve", "nowrap"),
    ("pre-wrap", "preserve", "wrap"),
    ("pre-line", "preserve-breaks", "wrap"),
    ("break-spaces", "break-spaces", "wrap"),
];

/// Split a model keyword for the cascade of its two longhands.
pub fn parts(keyword: &str) -> Option<[&'static str; 2]> {
    WHITE_SPACE_PARTS
        .into_iter()
        .find(|(name, _, _)| *name == keyword)
        .map(|(_, collapse, mode)| [collapse, mode])
}

/// Represent a resolved pair when the model has a keyword for it.
pub fn keyword_of([collapse, mode]: [&str; 2]) -> Option<&'static str> {
    WHITE_SPACE_PARTS
        .into_iter()
        .find(|part| part.1 == collapse && part.2 == mode)
        .map(|(keyword, _, _)| keyword)
}

/// CSS Text 4 §3. A shorthand resets omitted components to their initial
/// values, unlike a single longhand that leaves its companion in force.
pub(crate) fn parse(raw: &str) -> Option<&'static str> {
    let lower = raw.to_ascii_lowercase();
    if let Some(pair) = parts(&lower) {
        return keyword_of(pair);
    }
    let mut collapse = None;
    let mut mode = None;
    for word in lower.split_ascii_whitespace() {
        let slot = match word {
            "collapse" | "preserve" | "preserve-breaks" | "break-spaces" => &mut collapse,
            "wrap" | "nowrap" => &mut mode,
            _ => return None,
        };
        if slot.replace(word).is_some() {
            return None;
        }
    }
    if collapse.is_none() && mode.is_none() {
        return None;
    }
    keyword_of([collapse.unwrap_or("collapse"), mode.unwrap_or("wrap")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_representable_pair_round_trips_in_both_orders() {
        for (keyword, collapse, mode) in WHITE_SPACE_PARTS {
            assert_eq!(parse(keyword), Some(keyword));
            assert_eq!(parse(&format!("{collapse} {mode}")), Some(keyword));
            assert_eq!(parse(&format!("{mode} {collapse}")), Some(keyword));
        }
        assert_eq!(parse("PRESERVE"), Some("pre-wrap"));
        assert_eq!(parse("wrap"), Some("normal"));
        assert_eq!(parse("preserve-breaks"), Some("pre-line"));
    }

    #[test]
    fn invalid_and_unrepresentable_pairs_do_not_invent_a_keyword() {
        for input in [
            "",
            "pre wrap",
            "normal nowrap",
            "wrap nowrap",
            "preserve collapse",
            "wrap wrap",
            "preserve-breaks nowrap",
            "nowrap break-spaces",
            "discard",
            "preserve-spaces",
        ] {
            assert_eq!(parse(input), None, "{input}");
        }
    }
}
