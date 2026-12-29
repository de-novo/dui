//! Children of a container that scrolls keep their size along its direction.
use super::*;

fn word(property: &str, value: &str) -> V {
    json!({"property":property,"value":{"kind":"keyword","value":value}})
}
fn from() -> V {
    json!({"text":"ScrollView"})
}
fn without_limit(children: V, style: V) -> V {
    call("actions.tree.scroll", json!([children, style, from()]))
}
/// The shrink values that each child has after the call.
fn check(cases: Vec<(V, V, V)>) {
    let mut steps = Vec::new();
    for (style, children, _) in &cases {
        steps.push(hold("children", children.clone()));
        steps.push(without_limit(reference("children"), style.clone()));
        steps.push(show(reference("children")));
    }
    let rows = run(steps);
    for ((style, _, expected), replies) in cases.iter().zip(rows.chunks(3)) {
        value(&replies[1]);
        let shrinks: V = list(&replies[2])
            .iter()
            .map(|child| {
                list(&optional(child, "style"))
                    .iter()
                    .filter(|one| one["property"] == "shrink")
                    .map(|one| member(&one["value"], "value"))
                    .collect::<V>()
            })
            .collect();
        assert_eq!(&shrinks, expected, "{style}");
    }
}

#[test]
fn nothing_gives_way_in_a_container_that_scrolls_along_its_direction() {
    check(vec![
        (
            json!([word("direction", "column"), word("overflowY", "scroll")]),
            json!([{"kind":"element"},{"kind":"text"}]),
            json!([[0], []]),
        ),
        (
            json!([word("direction", "row-reverse"), word("overflowX", "auto")]),
            json!([{"kind":"element","style":[]}]),
            json!([[0]]),
        ),
    ]);
}

#[test]
fn a_container_that_scrolls_across_clips_or_has_no_direction_keeps_its_children_as_they_are() {
    check(vec![
        (
            json!([
                word("direction", "column"),
                word("overflowX", "scroll"),
                word("overflowY", "hidden")
            ]),
            json!([{"kind":"element"}]),
            json!([[]]),
        ),
        (
            json!([word("overflowY", "scroll")]),
            json!([{"kind":"element"}]),
            json!([[]]),
        ),
    ]);
}

#[test]
fn a_child_with_a_share_of_its_own_keeps_it() {
    let own = json!({"property":"shrink","value":{"kind":"number","value":1}});
    check(vec![(
        json!([word("direction", "column"), word("overflowY", "auto")]),
        json!([{"kind":"element","style":[own]}]),
        json!([[1]]),
    )]);
}

#[test]
fn an_implicit_shrink_keeps_its_source_and_leaves_a_siblings_shared_style_untouched() {
    let flex = word("display", "flex");
    let rows = run(vec![
        hold("style", json!([flex])),
        hold(
            "first",
            json!({"kind":"element","style":reference("style")}),
        ),
        hold(
            "other",
            json!({"kind":"element","style":reference("style")}),
        ),
        same(reference("first.style"), reference("other.style")),
        without_limit(
            json!([reference("first")]),
            json!([word("direction", "row"), word("overflowX", "scroll")]),
        ),
        show(reference("first.style")),
        show(reference("other.style")),
    ]);
    assert_eq!(rows[3], true);
    value(&rows[4]);
    let shrink = json!({"property":"shrink","value":{"kind":"number","value":0},"from":from()});
    assert_eq!(rows[5], json!([flex, shrink]));
    assert_eq!(rows[6], json!([flex]));
}
