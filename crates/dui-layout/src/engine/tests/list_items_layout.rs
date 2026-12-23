//! The markers of a text system's lists. TextKit 2 on macOS 26 starts the marker of level n
//! at 11 + 36(n - 1) and its text at 36n, or at the next multiple of 28 when the marker
//! does not fit.

use super::*;
use sm::StyleProperty as P;

const DECIMAL: &str = "\"{decimal}.\"";
const LETTERS: &str = "\"{enclosing}{lower-alpha})\"";

fn item(id: &str, format: &str, content: &str) -> sm::Node {
    block(
        id,
        vec![declaration(P::ListMarkerFormat, keyword(format))],
        vec![text(&format!("{id}/text"), content)],
    )
}

fn list(width: f64, items: Vec<sm::Node>) -> BoxTree {
    let mut root = element("root", "div", items);
    root.style.push(declaration(P::Width, px(width)));
    root.style.push(declaration(P::FontSize, px(10.0)));
    layout_test_tree(root)
}

/// The start and text of every run of a box that shows something.
fn runs(tree: &BoxTree, id: &str) -> Vec<(f64, String)> {
    let node = box_by_id(tree, id);
    node.text_lines
        .iter()
        .filter(|line| !line.text.trim().is_empty())
        .map(|line| (node.x + line.x, line.text.trim().to_owned()))
        .collect()
}

fn assert_runs(tree: &BoxTree, id: &str, expected: &[(f64, &str)]) {
    let found = runs(tree, id);
    let same = found.len() == expected.len()
        && found
            .iter()
            .zip(expected)
            .all(|(found, expected)| (found.0 - expected.0).abs() < 0.01 && found.1 == expected.1);
    assert!(same, "{id}: {found:?}");
}

#[test]
fn an_item_has_its_number_before_a_hanging_paragraph() {
    let tree = list(
        80.0,
        vec![
            item("one", DECIMAL, "aaaa bbbb"),
            item("two", DECIMAL, "cc"),
        ],
    );
    assert_runs(
        &tree,
        "one",
        &[(11.0, "1."), (36.0, "aaaa"), (36.0, "bbbb")],
    );
    assert_runs(&tree, "two", &[(11.0, "2."), (36.0, "cc")]);
}

#[test]
fn an_inner_list_moves_in_and_the_outer_one_goes_on() {
    let tree = list(
        300.0,
        vec![
            item("one", DECIMAL, "a"),
            item("inner", LETTERS, "b"),
            item("two", DECIMAL, "c"),
        ],
    );
    assert_runs(&tree, "inner", &[(47.0, "1.a)"), (72.0, "b")]);
    assert_runs(&tree, "two", &[(11.0, "2."), (36.0, "c")]);
}

#[test]
fn text_after_a_wide_marker_starts_at_the_next_stop() {
    let tree = list(300.0, vec![item("one", "\"Chapter {decimal}\"", "a")]);
    // The marker ends past 36 and before 56.
    assert_runs(&tree, "one", &[(11.0, "Chapter 1"), (56.0, "a")]);
}

#[test]
fn each_line_of_kept_text_is_an_item() {
    let mut root = element("list", "div", vec![text("list/text", "a\nb\n")]);
    for (property, value) in [
        (P::ListMarkerFormat, keyword(DECIMAL)),
        (P::WhiteSpace, keyword("pre-wrap")),
        (P::FontSize, px(10.0)),
    ] {
        root.style.push(declaration(property, value));
    }
    let tree = layout_test_tree(root);
    assert_runs(&tree, "list::paragraph-0", &[(11.0, "1."), (36.0, "a")]);
    assert_runs(&tree, "list::paragraph-1", &[(11.0, "2."), (36.0, "b")]);
}
