//! Margins, sibling and parent constraints, and the frames of a collection.
use super::*;

#[test]
fn a_relative_margin_with_no_direction_leaves_the_physical_edge_open() {
    let read = || looks_up("read", json!({"layout_marginStart":dp(7)}));
    let rules = json!([{"name":"layout_alignLeft","id":"a","margins":{}}]);
    let rows = run(vec![
        call("@geometry.marginsOf", json!([read()])),
        call("@geometry.marginsOf", json!([read(), "rtl"])),
        call("@geometry.siblingConstraint", json!([rules, read()])),
        call("@geometry.siblingConstraint", json!([rules, read(), "rtl"])),
    ]);
    assert!(absent(value(&rows[0]), "left"));
    assert_eq!(value(&rows[1])["right"], 7);
    assert_eq!(value(&rows[2]), &undefined());
    assert_eq!(value(&rows[3]), "left = #a.left, top = parent.top");
}

#[test]
fn an_alignment_inset_keeps_the_dimension_constraint_with_its_source() {
    let rows = run(vec![
        hold("from", json!({"file":"ui.swift"})),
        hold(
            "inset",
            json!({"platform":"iOS","path":"UIKit.UIView.alignmentRectInsets"}),
        ),
        call_as(
            "pair",
            "@geometry.alignmentDimensions",
            json!([[
                {"platform":"iOS","path":"UIKit.NSLayoutDimension.constraint(equalToConstant:)",
                 "value":{"self":{"item":"self","attribute":"height"}},"from":reference("from")},
                reference("inset")
            ]]),
        ),
        same(reference("pair.0.from"), reference("from")),
        same(reference("pair.1"), reference("inset")),
    ]);
    assert_eq!(value(&rows[2])[0]["path"], "UIKit.UIView.constraints");
    assert_eq!(rows[3..], [json!(true), json!(true)]);
}

#[test]
fn a_parent_constraint_follows_its_child_into_a_slot_keeping_its_source() {
    let rows = run(vec![
        hold("from", json!({"line":4})),
        call_as(
            "root",
            "@geometry.withOwnConstraints",
            json!([{
                "facts":[{"platform":"macOS","path":"AppKit.NSView.constraints",
                    "value":[{"args":{"item":"#b","other":"self"}}],"from":reference("from")}],
                "slots":{"body":[{"id":"b"}]}
            }]),
        ),
        same(
            reference("root.slots.body.0.facts.0.from"),
            reference("from"),
        ),
    ]);
    let root = value(&rows[1]);
    assert_eq!(rows[2], true);
    assert_eq!(
        root["slots"]["body"][0]["facts"][0]["value"],
        json!([{"args":{"item":"self","other":"superview"}}])
    );
    assert_eq!(root["facts"], json!([]));
}

#[test]
fn a_custom_collection_group_requires_its_applications_frames() {
    let frames = || {
        call(
            "actions.collections.frames",
            json!([reference("layout"), [1], {"width":72,"height":72}]),
        )
    };
    let rows = run(vec![
        hold("dimension", json!({"type":"absolute","arguments":{"_":18}})),
        hold(
            "group",
            json!({"type":"custom","arguments":{"layoutSize":{"arguments":{
                "widthDimension":reference("dimension"),"heightDimension":reference("dimension")
            }}}}),
        ),
        hold(
            "layout",
            json!({"arguments":{"section":{"arguments":{"group":reference("group")}}}}),
        ),
        frames(),
        set(
            reference("group.arguments"),
            "itemProvider",
            json!([{"frame":[1.25,-1.25,8.5,12],"zIndex":5}]),
        ),
        frames(),
    ]);
    assert!(message(&rows[3]).contains("application's own code"));
    let item = &value(&rows[5])["sections"][0]["items"][0];
    assert_eq!(
        item["frame"],
        json!({"x":1.5,"y":-1,"width":8.5,"height":12})
    );
    assert_eq!(item["z"], 5);
}

#[test]
fn constraint_settings_retain_the_winning_argument_provenance_and_unknown_facts() {
    let pin = |id: V| {
        json!({"platform":"iOS","path":"UIKit.NSLayoutAnchor.constraint(equalTo:constant:)",
            "id":id,"value":{"c":dp(2)},"from":reference("from")})
    };
    let setting = |of: &str, value: V| json!({"platform":"iOS","path":"UIKit.NSLayoutConstraint.constant","of":of,"value":value});
    let unmade = setting("absent", json!(4));
    let unknown = with(
        &setting("gap", json!(8)),
        json!({"path":"UIKit.NSLayoutConstraint.notASetter"}),
    );
    let missing = setting("undefined", json!(42));
    let rows = run(vec![
        hold(
            "from",
            json!({"text":"source constraint","location":{"file":"view.swift"}}),
        ),
        hold(
            "opaque",
            json!({"value":7,"unit":"pt","record":undefined()}),
        ),
        hold(
            "input",
            json!({
                "facts":[pin(json!("gap")),pin(json!("other")),pin(undefined()),
                    setting("gap",json!(5)),unmade,unknown,missing],
                "slots":{"controls":[{"facts":[setting("other",reference("opaque"))]}]}
            }),
        ),
        call_as(
            "out",
            "@geometry.withOwnConstraints",
            json!([reference("input")]),
        ),
        same(reference("out.facts.0.from"), reference("from")),
        same(reference("out.facts.1.value.c"), reference("opaque")),
        show(reference("input")),
    ]);
    let facts = list(&value(&rows[3])["facts"]);
    assert_eq!(facts[0]["value"]["c"], dp(5));
    assert_eq!(rows[4..6], [json!(true), json!(true)]);
    assert_eq!(facts[2]["value"]["c"], dp(2));
    assert_eq!(facts[3..], [unmade, unknown, missing]);
    assert_eq!(value(&rows[3])["slots"]["controls"][0]["facts"], json!([]));
    assert_eq!(rows[6]["facts"][0]["value"]["c"]["value"], 2);
    assert_eq!(list(&rows[6]["slots"]["controls"][0]["facts"]).len(), 1);
}

#[test]
fn model_names_leave_unrelated_declarations_alone_and_record_one_reason_per_incomplete_rule() {
    let from = json!({"text":"anchor","line":2});
    let rule = |value: &str, property: &str| json!({"property":property,"value":{"kind":"keyword","value":value},"from":reference("from")});
    let rows = run(vec![
        hold("from", from.clone()),
        hold("ok", rule("#title.top = #bar.bottom", "edgeConstraint")),
        hold(
            "missing",
            rule("#missing.start = #nope.end", "edgeConstraint"),
        ),
        hold("other", rule("#title", "color")),
        hold(
            "element",
            json!({"style":[reference("ok"),reference("missing"),reference("other")],
                "unresolvedStyle":[{"reason":"earlier"}]}),
        ),
        call(
            "@geometry.withModelNames",
            json!([[reference("element")],{"$map":[["title","page.0"],["bar","page.1"]]}]),
        ),
        show(reference("ok")),
        same(reference("ok.from"), reference("from")),
        show(reference("other")),
        show(reference("missing")),
        show(reference("element.unresolvedStyle")),
    ]);
    value(&rows[5]);
    assert_eq!(rows[6]["value"]["value"], "#page.0.top = #page.1.bottom");
    assert_eq!(rows[7], true);
    assert_eq!(rows[8]["value"]["value"], "#title");
    let gap = &rows[9]["value"];
    assert_eq!(gap["kind"], "unresolved");
    let reason = gap["reason"].as_str().expect("reason");
    assert!(reason.contains("missing and nope"), "{reason}");
    assert_eq!(
        rows[10],
        json!([{"reason":"earlier"}, with(&from, json!({"reason":reason}))])
    );
}
