// Reconstructed. No saved first-party patch was in this repo, its branches,
// or the prior session artifacts. The body replaces only simple_selector_weight
// in crates/dui-lang-typescript/src/style/built.rs at
// 0276127126ded559680f2caae34fea582deddc8e.
// The crate Cargo.toml gains one direct dependency: simplecss = "=0.2.2".
// Shifts match the id/class/tag scale already used in this file (1<<20, 1<<10, 1).
fn simple_selector_weight(sel: &str) -> Option<u32> {
    let [a, b, c] = simplecss::Selector::parse(sel)?.specificity();
    Some(u32::from(a) << 20 | u32::from(b) << 10 | u32::from(c))
}
