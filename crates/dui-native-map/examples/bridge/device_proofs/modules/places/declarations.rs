//! Sibling rules and the assigned ratio down to the written declarations.
use super::*;

fn from() -> V {
    json!({"syntax":"inline","text":"placement",
        "location":{"file":"card","line":3,"column":2,"start":5,"end":14}})
}
fn margins() -> V {
    json!({"top":2,"bottom":7,"left":11,"right":13,"start":5,"end":9})
}
fn sibling(rule: &str, id: &str, direction: &str) -> V {
    json!({"platform":"Android","path":format!("R.attr.layout_{rule}"),
        "value":{"id":id,"margins":margins()},"from":from(),"direction":direction})
}
fn convert(fact: V) -> V {
    call("offline-styles.convertElement", json!([[fact]]))
}

#[test]
fn every_sibling_rule_writes_its_own_edge_orientation_and_margin() {
    let expected = [
        ("above", "bottom = #heading.top - 2, left = parent.left"),
        ("below", "top = #heading.bottom + 7, left = parent.left"),
        (
            "alignBaseline",
            "left = parent.left, baseline = #heading.baseline",
        ),
        ("alignTop", "top = #heading.top, left = parent.left"),
        (
            "alignBottom",
            "bottom = #heading.bottom, left = parent.left",
        ),
        ("alignLeft", "left = #heading.left, top = parent.top"),
        ("alignRight", "right = #heading.right, top = parent.top"),
        ("alignStart", "left = #heading.left, top = parent.top"),
        ("alignEnd", "right = #heading.right, top = parent.top"),
        ("toLeftOf", "right = #heading.left - 11, top = parent.top"),
        ("toRightOf", "left = #heading.right + 13, top = parent.top"),
        ("toStartOf", "right = #heading.left - 5, top = parent.top"),
        ("toEndOf", "left = #heading.right + 9, top = parent.top"),
    ];
    let mut steps = vec![];
    let mut lines = vec![];
    for (name, line) in expected {
        for id in ["heading", "subtitle"] {
            let rules = json!([{"name":format!("layout_{name}"),"id":id,"margins":margins()}]);
            steps.extend([
                convert(sibling(name, id, "ltr")),
                call(
                    "geometry.siblingConstraint",
                    json!([rules, returns("read", undefined()), "ltr"]),
                ),
                call(
                    "observations.place",
                    json!(["siblingEdges",{"direction":"ltr","rules":rules,"facts":{}}]),
                ),
            ]);
            lines.push(line.replacen("heading", id, 1));
        }
    }
    let rows = run(steps);
    let (cases, rest) = rows.as_chunks::<3>();
    assert_eq!((cases.len(), rest.len()), (26, 0));
    for ([output, line, placed], text) in cases.iter().zip(&lines) {
        let output = value(output);
        let quoted = json!({"kind":"keyword","value":json!(text).to_string()});
        assert_eq!(output["unresolvedStyle"], json!([]));
        assert_eq!(
            output["style"],
            json!([{"property":"edgeConstraint","value":quoted,"from":from()}])
        );
        assert_eq!(value(line), text);
        assert_eq!(
            value(placed),
            &json!([{"property":"edgeConstraint","value":quoted}])
        );
    }
}

#[test]
fn a_missing_sibling_stays_unresolved_and_relative_sides_follow_direction() {
    let mut bad = sibling("alignLeft", "missing", "ltr");
    bad["value"]
        .as_object_mut()
        .expect("value")
        .remove("margins")
        .expect("margins");
    let rows = run(vec![
        convert(bad),
        convert(sibling("toEndOf", "label", "rtl")),
    ]);
    let result = value(&rows[0]);
    assert_eq!(result["style"], json!([]));
    let reason = result["unresolvedStyle"][0]["reason"]
        .as_str()
        .expect("reason");
    assert!(reason.contains("other child"), "{reason}");
    assert_eq!(
        value(&rows[1])["style"][0]["value"]["value"],
        "\"right = #label.left - 9, top = parent.top\""
    );
}

#[test]
fn an_aspect_frame_consumes_the_assigned_ratio_before_reading_an_overriding_child() {
    let ratio = |own: V, obey: bool, size: V, log: &str| {
        call(
            "gtk-context.gtkSizeRules.childRatio",
            json!([{
                "rule":{"child":"measure"},"near":returns("own",own),
                "take":returns(log,undefined()),"given":returns("obey",json!(obey)),
                "around":returns(log,size),"like":like()
            }]),
        )
    };
    let place = |input: V| call("observations.place", json!([{"gtk":"childRatio"}, input]));
    let size = json!({"width":7,"height":3});
    let rows = run(vec![
        ratio(undefined(), false, undefined(), "calls"),
        ratio(json!(1.2345678), false, size.clone(), "calls"),
        place(json!({"own":1.2345678})),
        ratio(json!(1.2345678), true, size.clone(), "calls"),
        place(size),
        calls("calls"),
        ratio(json!(2), true, json!({"width":3}), "other"),
        ratio(json!(2), true, json!({"width":3,"height":0}), "other"),
        ratio(json!(2), true, json!({"width":0,"height":0}), "other"),
    ]);
    assert_eq!(value(&rows[0]), &json!({}));
    for (at, expected) in [(1, 1.234568), (3, 2.333333)] {
        let gives = &value(&rows[at])["gives"];
        assert_eq!(value(&rows[at + 1]), &gives[0]["model"]);
        assert_eq!(
            gives,
            &json!([{"path":"model","value":undefined(),"on":"child",
                "model":{"property":"aspectRatio","value":{"kind":"number","value":expected}}}])
        );
    }
    assert_eq!(keys(&rows[5]), ["ratio", "ratio", "measure"]);
    assert!(message(&rows[6]).contains("height is not one number"));
    let shown = |row: &V| value(row)["gives"][0]["model"]["value"]["value"].clone();
    assert_eq!(shown(&rows[7]), infinity());
    assert_eq!(shown(&rows[8]), nan());
}
