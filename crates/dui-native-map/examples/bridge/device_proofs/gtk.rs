//! Exercise live GTK and Qt constraints, measurements, CSS and omission paths.
use super::*;
fn request(platform: &str, facts: V, around: V) -> V {
    json!(["convertCase",[{"platform":platform,"facts":facts,"around":around}]])
}
fn gtk(facts: V, around: V) -> V {
    request("GTK", facts, around)
}
fn property<'a>(result: &'a V, on: &str, key: &str) -> Option<&'a V> {
    let part = result
        .as_array()
        .expect("parts")
        .iter()
        .find(|r| r["on"].as_str().unwrap_or_default() == on)?;
    part["style"]
        .as_array()
        .expect("style")
        .iter()
        .rfind(|r| r[0] == key)
        .map(|r| &r[1])
}
fn value<'a>(result: &'a V, on: &str, key: &str) -> &'a V {
    &property(result, on, key).expect("property")["value"]
}
fn reason(row: &V) -> &str {
    row.as_array()
        .expect("parts")
        .iter()
        .find_map(|r| r["open"][0].as_str())
        .expect("missing reason")
}
#[test]
fn repeated_invalid_values_leave_the_same_wasm_instance_usable() {
    // A host throw across the Wasm stack used to exhaust it after a few thousand calls.
    let mut batch = vec![gtk(json!([["Button.has-frame", 3]]), json!([])); 8192];
    batch.push(gtk(
        json!([["Label.width-chars", 10]]),
        json!([["Pango.FontMetrics.approximate-char-width", 7.5]]),
    ));
    let rows = run(batch);
    for row in &rows[..8192] {
        assert_eq!(reason(row), "3 is no value of has-frame")
    }
    assert_eq!(value(&rows[8192], "", "minWidth"), 75);
}
#[test]
fn constraint_targets_strengths_and_anchor_margins() {
    let constraints = |data: V| {
        let mut facts = vec![];
        for (i, row) in data.as_array().expect("constraints").iter().enumerate() {
            for (k, v) in row.as_object().expect("fields") {
                facts.push(json!([format!("Constraint.{k}"),v,{"on":format!("c-{}",i+1)}]))
            }
        }
        gtk(json!(facts), json!([]))
    };
    let qt = |facts| request("Qt", facts, json!([]));
    let rows = run(vec![
        constraints(
            json!([{"target":"name","target-attribute":"GTK_CONSTRAINT_ATTRIBUTE_LEFT","source":"super","source-attribute":"left","constant":12},{"target":"name","target-attribute":"width","relation":"le","source-attribute":"none","constant":200,"strength":1000},{"target":"note","target-attribute":"height","source":"note","source-attribute":"width","multiplier":0.5,"constant":-4}]),
        ),
        constraints(json!([{"target":"name","constant":2}])),
        constraints(json!([{"target":"name","target-attribute":"left","strength":77}])),
        constraints(json!([{"target-attribute":"left"}])),
        qt(json!([
            ["Item.anchors.right", "parent.right"],
            ["Item.anchors.rightMargin", 8]
        ])),
        qt(json!([
            ["Item.anchors.left", "icon.right"],
            ["Item.anchors.top", "parent.top"],
            ["Item.anchors.margins", 4],
            ["Item.anchors.topMargin", 10]
        ])),
        qt(json!([
            ["Item.anchors.centerIn", "parent"],
            ["Item.anchors.margins", 4]
        ])),
        qt(json!([["Item.anchors.left", "right"]])),
    ]);
    for (i, on, expected) in [
        (0, "name", "left = parent.left + 12, width <= 200 @500"),
        (0, "note", "height = self.width * 0.5 - 4"),
        (4, "", "right = parent.right - 8"),
        (5, "", "left = #icon.right + 4, top = parent.top + 10"),
        (
            6,
            "",
            "center-x = parent.center-x, center-y = parent.center-y",
        ),
    ] {
        assert_eq!(
            value(&rows[i], on, "edgeConstraint"),
            &format!("{expected:?}")
        )
    }
    for (i, why) in [
        (1, "the edge that it sets"),
        (2, "no place among the named strengths"),
        (3, "the widget that it places"),
        (7, "does not name a line"),
    ] {
        assert!(reason(&rows[i]).contains(why))
    }
}
#[test]
fn labels_content_and_limits() {
    let character = json!(["Pango.FontMetrics.approximate-char-width", 7.5]);
    let label = |path: &str, count| gtk(json!([[path, count]]), json!([character]));
    let height = |facts| {
        gtk(
            facts,
            json!([["ScrolledWindow.child-natural-size",{"width":500,"height":40}]]),
        )
    };
    let prop = "ScrolledWindow.propagate-natural-height";
    let rows = run(vec![
        label("Label.width-chars", 10),
        label("CellRendererText.width-chars", 1),
        label("Label.width-chars", -1),
        label("Label.max-width-chars", 10),
        gtk(
            json!([["Label.max-width-chars", 10], ["Label.ellipsize", "end"]]),
            json!([character, ["Pango.Layout.unwrapped-width", 40]]),
        ),
        height(json!([[prop, true]])),
        height(json!([[prop,true],["ScrolledWindow.min-content-height",90,{"unit":"dp"}]])),
        height(json!([
            [prop, true],
            ["ScrolledWindow.max-content-height", 25]
        ])),
        height(json!([
            [prop, false],
            ["ScrolledWindow.max-content-height", 25]
        ])),
    ]);
    assert_eq!(value(&rows[0], "", "minWidth"), 75);
    assert_eq!(value(&rows[1], "", "minWidth"), 22.5);
    assert_eq!(rows[2], json!([]));
    assert!(reason(&rows[3]).contains("the width that the parent gives"));
    assert_eq!(value(&rows[4], "", "minWidth"), 40);
    for (row, expected) in rows[5..].iter().zip([40, 90, 25]) {
        assert_eq!(value(row, "", "height"), expected)
    }
    assert!(property(&rows[8], "", "height").is_none());
}
#[test]
fn center_box_and_fitting_columns() {
    let center = |last: bool, room: i32, end: i32| {
        gtk(
            json!([["CenterBox.shrink-center-last", last]]),
            json!([["CenterBox.children-widths",{"start":{"least":40,"natural":120},"center":{"least":50,"natural":140},"end":{"least":end,"natural":60}}],["Widget.width",room]]),
        )
    };
    let columns = |facts, widths: V| {
        gtk(
            facts,
            json!([
                ["Widget.width", 300],
                ["FlowBox.children-natural-width", widths],
                ["GridView.items-natural-width", widths]
            ]),
        )
    };
    let rows = run(vec![
        center(true, 280, 60),
        center(true, 220, 60),
        center(false, 280, 60),
        center(false, 220, 60),
        center(true, 400, 60),
        center(true, 280, 20),
        columns(json!([["FlowBox.homogeneous", true]]), json!([60, 90])),
        columns(
            json!([["FlowBox.homogeneous",true],["FlowBox.column-spacing",30,{"unit":"dp"}]]),
            json!([60, 90]),
        ),
        columns(
            json!([["GridView.min-columns", 4], ["GridView.max-columns", 2]]),
            json!([100]),
        ),
        columns(json!([["GridView.max-columns", 9]]), json!([20])),
        columns(
            json!([["FlowBox.max-children-per-line", 3]]),
            json!([60, 90]),
        ),
    ]);
    for (row, expected) in
        rows.iter()
            .zip([[80, 140, 60], [40, 120, 60], [120, 100, 60], [110, 50, 60]])
    {
        for (on, v) in ["start", "center", "end"].into_iter().zip(expected) {
            assert_eq!(value(row, on, "width"), v)
        }
    }
    assert_eq!(rows[4], json!([]));
    assert!(reason(&rows[5]).contains("how the start and the end share"));
    for (row, n) in rows[6..].iter().zip([3, 2, 4, 9]) {
        assert_eq!(
            property(row, "", "gridTemplateColumns").expect("grid")["tracks"]
                .as_array()
                .expect("tracks")
                .len(),
            n
        )
    }
    assert!(reason(&rows[10]).contains("different widths"))
}
#[test]
fn css_provider_and_symbolic_icons() {
    let sheet = json!(["CssProvider.rules",{".card":[["color",[1,2,3,255]]],".wide":[["min-width",200,{"unit":"px"}]]}]);
    let icon = |facts| {
        gtk(
            facts,
            json!([["IconTheme.files",{"mail":"mail.svg","mail-symbolic":"mail-symbolic.svg"}]]),
        )
    };
    let rows = run(vec![
        gtk(
            json!([["Widget.css-classes", ["card", "wide", "unknown"]]]),
            json!([sheet]),
        ),
        gtk(json!([["Widget.css-classes", ["card"]]]), json!([])),
        gtk(
            json!([[
                "CssProvider.prefers-contrast",
                "GTK_INTERFACE_CONTRAST_NO_PREFERENCE"
            ]]),
            json!([sheet]),
        ),
        gtk(
            json!([["Settings.gtk-theme-name", "Cold"]]),
            json!([["CssProvider.themes", {}]]),
        ),
        icon(json!([
            ["Gtk.-gtk-icon-style", "symbolic"],
            ["Image.icon-name", "mail"]
        ])),
        icon(json!([
            ["Gtk.-gtk-icon-style", "regular"],
            ["Image.icon-name", "mail-symbolic"]
        ])),
        icon(json!([["Gtk.-gtk-icon-source",{"icon":"flag"}]])),
    ]);
    assert_eq!(value(&rows[0], "", "color"), "#010203ff");
    assert_eq!(value(&rows[0], "", "minWidth"), 200);
    assert!(reason(&rows[1]).contains("CssProvider.rules"));
    assert_eq!(rows[2], json!([]));
    assert!(reason(&rows[3]).contains("no declarations for Cold"));
    assert_eq!(value(&rows[4], "icon", "background"), "currentcolor");
    assert_eq!(
        property(&rows[5], "icon", "fillLayers").expect("image")["layers"][0]["paint"]["reference"]
            ["path"],
        "mail.svg"
    );
    assert!(reason(&rows[6]).contains("no file for flag"));
}
