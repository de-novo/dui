//! Malformed content is reported at its source and changes nothing around it.
use super::*;

fn location() -> V {
    json!({"file":"Screen.swift","line":1,"column":1,"start":0,"end":1})
}
fn at_row() -> V {
    json!({"file":"Screen.swift","line":9,"column":1,"start":90,"end":99})
}
fn screen(view: V) -> V {
    let mut root = json!({"platform":"ios","location":location()});
    for (key, value) in view.as_object().expect("a view") {
        root[key] = value.clone();
    }
    call("controls.controlScreen", json!([root, convert()]))
}
fn list_of(content: V) -> V {
    screen(json!({"type":"SwiftUI.List","arguments":{"content":content}}))
}
fn text_view(value: &str) -> V {
    json!({"type":"SwiftUICore.Text","arguments":{"_":value}})
}
fn node(reply: &V) -> &V {
    &value(reply)["node"]
}
/// Where each open style of the node is reported.
fn places(node: &V) -> V {
    each(&node["unresolvedStyle"], "location")
}

#[test]
fn a_malformed_child_does_not_take_a_row_or_an_id_from_its_neighbours() {
    let mut steps = vec![list_of(json!([text_view("A"), text_view("B")]))];
    let bad = [
        json!(false),
        json!([]),
        json!({}),
        json!({"type":23}),
        json!({"type":["Widget"]}),
    ];
    for bad in &bad {
        steps.push(list_of(json!([text_view("A"), bad, text_view("B")])));
    }
    let rows = run(steps);
    let good = &node(&rows[0])["children"];
    assert_eq!(list(&good[0]["children"]).len(), 2);
    for (bad, row) in bad.iter().zip(&rows[1..]) {
        assert_eq!(&node(row)["children"], good, "{bad}");
        assert_eq!(places(node(row)), json!([location()]), "{bad}");
    }
}

#[test]
fn a_malformed_disclosure_label_reports_its_source_without_inventing_a_row() {
    let rows = run(vec![list_of(json!([{
        "type":"SwiftUI.DisclosureGroup",
        "arguments":{"label":{"type":{},"location":at_row()}}
    }]))]);
    let result = node(&rows[0]);
    assert_eq!(member(result, "children"), undefined());
    assert_eq!(places(result), json!([at_row()]));
}

#[test]
fn invalid_slot_content_is_diagnosed_without_dangling_ids_or_lost_text() {
    let view = |title: V| {
        screen(
            json!({"control":{"kind":"list-row"},"slots":{"title":title},
            "unread":["previous"]}),
        )
    };
    let rows = run(vec![
        view(json!(["A", {"location":at_row()}, "B"])),
        view(json!(["A", "B"])),
    ]);
    let (item, good) = (node(&rows[0]), node(&rows[1]));
    assert_eq!(member(item, "children"), member(good, "children"));
    assert_eq!(
        member(&item["control"], "slots"),
        member(&good["control"], "slots")
    );
    assert_eq!(places(item), json!([at_row(), location()]));
    assert_eq!(
        list(&item["unresolvedStyle"])[1..],
        list(&good["unresolvedStyle"])[..]
    );
}

#[test]
fn an_untyped_form_title_leaves_the_source_field_without_a_fabricated_title() {
    let field = json!({"type":"SwiftUI.TextField","arguments":{"_":{},"text":"Ada"},
        "location":at_row()});
    let rows = run(vec![screen(
        json!({"platform":"macos","type":"SwiftUI.Form",
        "arguments":{"formStyle":"columns","content":[field]}}),
    )]);
    let children = &node(&rows[0])["children"];
    assert_eq!(each(children, "tag"), json!(["SwiftUI.TextField"]));
    assert_eq!(places(&children[0]), json!([at_row()]));
}
