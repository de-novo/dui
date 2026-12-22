//! `flex-flow`, `flex-wrap` and flex factors.

pub(super) const FLEX_FLOW_PROPERTY: &str = "flex-flow";

/// Read `flex-flow`: the CSS text of its direction and of its wrap mode, where given.
pub fn flex_flow(raw: &str) -> Option<(Option<&'static str>, Option<&'static str>)> {
    let mut direction = None;
    let mut wrap = Vec::new();
    let words = raw.to_ascii_lowercase();
    for word in words.split_ascii_whitespace() {
        let known = ["row", "row-reverse", "column", "column-reverse"]
            .into_iter()
            .find(|known| *known == word);
        match known {
            Some(_) if direction.is_some() => return None,
            Some(known) => direction = Some(known),
            None => wrap.push(word),
        }
    }
    let wrap = match wrap.as_slice() {
        [] => None,
        words => Some(match flex_wrap(words)? {
            "balance-reverse" => "wrap-reverse balance",
            same => same,
        }),
    };
    (direction.is_some() || wrap.is_some()).then_some((direction, wrap))
}

/// The model keyword of a CSS Flexbox 2 `flex-wrap` value:
/// `nowrap | [ wrap | wrap-reverse ] || balance`.
pub(super) fn flex_wrap(words: &[&str]) -> Option<&'static str> {
    Some(match words {
        ["nowrap"] => "nowrap",
        ["wrap"] => "wrap",
        ["wrap-reverse"] => "wrap-reverse",
        ["balance"] | ["wrap", "balance"] | ["balance", "wrap"] => "balance",
        ["wrap-reverse", "balance"] | ["balance", "wrap-reverse"] => "balance-reverse",
        _ => return None,
    })
}
