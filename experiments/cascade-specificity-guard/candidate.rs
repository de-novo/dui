fn simple_selector_weight(sel: &str) -> Option<u32> {
    let [a, b, c] = simplecss::Selector::parse(sel)?.specificity();
    Some(u32::from(a) << 20 | u32::from(b) << 10 | u32::from(c))
}
