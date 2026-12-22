//! Explicit tab stops (`tabStops`) of a paragraph, as a native text system's paragraph style
//! lists them.
use super::*;

fn stops_root(content: &str, stops: &str) -> sm::Element {
    let mut root = tab_root(content, "pre", sm::StyleValue::Number { value: 4.0 });
    root.style
        .push(declaration(sm::StyleProperty::TabStops, keyword(stops)));
    root
}

fn ends(root: sm::Element) -> Vec<f64> {
    let lines = layout_test_tree(root).root.text_lines;
    lines.iter().map(|line| line.x + line.width).collect()
}

#[test]
fn a_tab_goes_to_the_next_start_stop_then_follows_the_tab_size() {
    // A 5.2px glyph, stops at 30px and 31px: the first tab ends at 30, the second at 31,
    // and the third at the next 20.8px interval past 31.
    let runs = ends(stops_root("a\t\t\tb", "start 30px, start 31px"));
    let tabs = runs
        .iter()
        .copied()
        .filter(|end| *end > 5.3)
        .collect::<Vec<_>>();
    assert!((tabs[0] - 30.0).abs() < 0.01, "{runs:?}");
    assert!((tabs[1] - 31.0).abs() < 0.01, "{runs:?}");
    assert!((tabs[2] - 41.6).abs() < 0.01, "{runs:?}");
    let root = layout_test_tree(stops_root("a\tb", "start 30px"));
    assert!(
        root.root.unresolved.is_empty(),
        "{:?}",
        root.root.unresolved
    );
}

#[test]
fn stops_of_another_alignment_leave_the_interval() {
    // The source model reports the value as pending; the tab ends at the 20.8px interval
    // and `b` adds 5.2px.
    let end = ends(stops_root("a\tb", "end 30px"))
        .into_iter()
        .fold(0.0, f64::max);
    assert!((end - 26.0).abs() < 0.01, "{end}");
}
