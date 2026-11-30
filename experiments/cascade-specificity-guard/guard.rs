fn simple_selector_weight(sel: &str) -> Option<u32> {
    let mut accepted = false;
    for token in simplecss::SelectorTokenizer::from(sel) {
        match token.ok()? {
            simplecss::SelectorToken::UniversalSelector
            | simplecss::SelectorToken::TypeSelector(_)
            | simplecss::SelectorToken::ClassSelector(_)
            | simplecss::SelectorToken::DescendantCombinator
            | simplecss::SelectorToken::ChildCombinator => accepted = true,
            _ => return None,
        }
    }
    if !accepted {
        return None;
    }
    let [a, b, c] = simplecss::Selector::parse(sel)?.specificity();
    Some(u32::from(a) << 20 | u32::from(b) << 10 | u32::from(c))
}
