//! CSS Text 4 §3. Only these collapse and wrap pairs have a model keyword.
const PARTS: [(&str, &str, &str); 6] = [
    ("normal", "collapse", "wrap"),
    ("nowrap", "collapse", "nowrap"),
    ("pre", "preserve", "nowrap"),
    ("pre-wrap", "preserve", "wrap"),
    ("pre-line", "preserve-breaks", "wrap"),
    ("break-spaces", "break-spaces", "wrap"),
];

pub fn parts(keyword: &str) -> Option<[&'static str; 2]> {
    PARTS
        .into_iter()
        .find(|(name, _, _)| *name == keyword)
        .map(|(_, collapse, mode)| [collapse, mode])
}

pub fn keyword([collapse, mode]: [&str; 2]) -> Option<&'static str> {
    PARTS
        .into_iter()
        .find(|part| part.1 == collapse && part.2 == mode)
        .map(|(keyword, _, _)| keyword)
}

/// Either order of the two components is valid. An omitted component resets.
pub(crate) fn shorthand(raw: &str) -> Option<&'static str> {
    let lower = raw.to_ascii_lowercase();
    if let Some(pair) = parts(&lower) {
        return keyword(pair);
    }
    let mut collapse = None;
    let mut mode = None;
    for word in crate::css_text::css_words(&lower) {
        match word {
            "wrap" | "nowrap" if mode.is_none() => mode = Some(word),
            "collapse" | "preserve" | "preserve-breaks" | "break-spaces" if collapse.is_none() => {
                collapse = Some(word)
            }
            _ => return None,
        }
    }
    if collapse.is_none() && mode.is_none() {
        return None;
    }
    keyword([collapse.unwrap_or("collapse"), mode.unwrap_or("wrap")])
}
