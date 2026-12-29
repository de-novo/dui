//! The order in which a table lists its tokens.
use super::*;

/// The tokens by name as a dictionary lists them: a small letter comes before the same capital, and
/// only where nothing else tells two names apart.
pub(crate) fn sorted(colors: F) -> F {
    let mut entries = colors.pairs().to_vec();
    entries.sort_by_cached_key(|(name, _)| {
        let capitals: Vec<_> = name.bytes().map(|b| b.is_ascii_uppercase()).collect();
        (name.to_ascii_lowercase(), capitals)
    });
    F::Record(entries)
}

#[test]
fn tokens_are_sorted_as_a_dictionary_lists_them() {
    let names = sorted(obj! { tabB: 0, tabItem: 0, Tab: 0, tab: 0, tabb: 0, tab2: 0 });
    let names: Vec<_> = names
        .pairs()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["tab", "Tab", "tab2", "tabb", "tabB", "tabItem"]);
}
