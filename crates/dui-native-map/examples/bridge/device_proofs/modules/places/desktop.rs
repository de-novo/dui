//! Desktop placement through the real interchange: GTK and Qt.
use super::*;

pub(super) fn convert(platform: &str, facts: V, around: V) -> V {
    call(
        "context-proof.convertCase",
        json!([{"platform":platform,"facts":facts,"around":around}]),
    )
}
/// The last value of a property on the element, or on one of its parts.
pub(super) fn styled<'a>(reply: &'a V, property: &str, on: Option<&str>) -> &'a V {
    let target = list(value(reply))
        .iter()
        .find(|row| row.get("on").and_then(V::as_str) == on)
        .unwrap_or_else(|| panic!("{property} in {reply}"));
    assert!(absent(target, "open"), "{target}");
    list(&target["style"])
        .iter()
        .rfind(|pair| pair[0] == property)
        .map(|pair| &pair[1])
        .unwrap_or_else(|| panic!("{property} in {target}"))
}
pub(super) fn gap(reply: &V) {
    let open = |row: &V| row["open"].as_array().is_some_and(|open| !open.is_empty());
    assert!(list(value(reply)).iter().any(open), "{reply}");
}
pub(super) fn length(value: impl Into<V>) -> V {
    json!({"kind":"length","value":value.into(),"unit":"dp"})
}
fn gtk(facts: V, around: V) -> V {
    convert("GTK", facts, around)
}

/// Node reads the inputs itself, because the order of selectors matters.
fn fixtures_retain_their_exact_placements(name: &str, recorded: &str) {
    let data: V = serde_json::from_str(recorded).expect("fixture");
    let cases = list(&data["cases"]);
    assert!(!cases.is_empty());
    let mut steps = vec![call_as(
        "data",
        "context-proof.readSurroundings",
        json!([format!("{name}.json")]),
    )];
    for index in 0..cases.len() {
        let member = |key: &str| reference(&format!("data.cases.{index}.{key}"));
        steps.push(call(
            "context-proof.convertCase",
            json!([{"platform":reference("data.platform"),
                "facts":member("facts"),"around":member("around")}]),
        ));
    }
    let rows = run(steps);
    assert_eq!(value(&rows[0]), &data);
    for (row, case) in rows[1..].iter().zip(cases) {
        assert_eq!(value(row), &case["gives"], "{}", case["facts"][0][0]);
    }
}
#[test]
fn gtk_surrounding_fixtures_retain_their_exact_placements() {
    fixtures_retain_their_exact_placements(
        "gtk",
        include_str!("../../../../../../../fixtures/native-surroundings/gtk.json"),
    );
}
#[test]
fn qt_surrounding_fixtures_retain_their_exact_placements() {
    fixtures_retain_their_exact_placements(
        "qt",
        include_str!("../../../../../../../fixtures/native-surroundings/qt.json"),
    );
}

#[test]
fn gtk_font_limits_and_desktop_resolution_respect_resets_and_missing_measurements() {
    let metrics = |width: V| json!([["Pango.FontMetrics.approximate-char-width", width]]);
    let known = metrics(json!(7.5));
    let chars = |count: i32, around: V| gtk(json!([["Label.width-chars", count]]), around);
    let points = json!(["TextTag.size-points", 12]);
    let font = |dpi: i32| gtk(json!([["Settings.gtk-xft-dpi", dpi], points]), json!([]));
    let indent = |on: bool| gtk(json!([["TreeExpander.indent-for-depth", on]]), json!([]));
    let rows = run(vec![
        chars(4, known.clone()),
        chars(0, known.clone()),
        chars(-1, known.clone()),
        gtk(json!([]), known),
        chars(4, json!([])),
        chars(4, metrics(json!("7.5"))),
        font(192 * 1024),
        font(-1),
        gtk(json!([points]), json!([])),
        indent(false),
        indent(true),
    ]);
    assert_eq!(styled(&rows[0], "minWidth", None), &length(30));
    assert_eq!(styled(&rows[1], "minWidth", None), &length(0));
    assert_eq!(value(&rows[2]), &json!([]));
    assert_eq!(value(&rows[3]), &json!([]));
    gap(&rows[4]);
    gap(&rows[5]);
    assert_eq!(
        styled(&rows[6], "fontSize", None),
        &json!({"kind":"length","value":32,"unit":"px"})
    );
    assert_eq!(
        styled(&rows[7], "fontSize", None),
        styled(&rows[8], "fontSize", None)
    );
    assert_eq!(
        value(&rows[9])[0]["style"],
        json!([["paddingStart", length(0)]])
    );
    gap(&rows[10]);
}

#[test]
fn gtk_layout_arguments_stay_on_their_receiver_and_icon_selection_follows_the_selected_dictionary()
{
    let boxed = |owner: &str, api: &str| {
        gtk(
            json!([["Widget.layout-manager",
                {"api":api,"args":{"spacing":9,"orientation":1}},{"owner":owner}]]),
            json!([]),
        )
    };
    let icon = |theme: &str| {
        gtk(
            json!([
                ["Settings.gtk-icon-theme-name", theme],
                ["Gtk.-gtk-icon-style", "symbolic"],
                ["Image.icon-name", "mail"]
            ]),
            json!([["IconTheme.files",
                {"A":{"mail":"a.svg"},"B":{"mail-symbolic":"b-symbolic.svg"}}]]),
        )
    };
    let source = |value: &str| gtk(json!([["Gtk.-gtk-icon-source", value]]), json!([]));
    let rows = run(vec![
        boxed("Gtk.Box", "Gtk.BoxLayout"),
        boxed("Other.Box", "Gtk.BoxLayout"),
        boxed("Gtk.Box", "Other.BoxLayout"),
        boxed("Gtk.Box", "Gtk.CellAreaBox"),
        icon("A"),
        icon("B"),
        icon("C"),
        source("builtin"),
        source("none"),
    ]);
    assert_eq!(styled(&rows[0], "gap", None), &length(9));
    for row in &rows[1..4] {
        gap(row);
    }
    assert_eq!(
        styled(&rows[4], "fillLayers", Some("icon"))["kind"],
        "fillLayers"
    );
    assert_eq!(
        styled(&rows[5], "background", Some("icon"))["value"],
        "currentcolor"
    );
    gap(&rows[6]);
    assert_eq!(value(&rows[7]), &json!([]));
    assert_eq!(styled(&rows[8], "display", Some("icon"))["value"], "none");
}

#[test]
fn qt_layer_coordinates_use_the_measured_size_and_preserve_input_placement() {
    let qt = |facts: V, around: V| convert("Qt", facts, around);
    let size = json!([["Item.size",{"width":90,"height":50}]]);
    let rect = json!({"x":-3,"y":7,"width":30,"height":20});
    let source = |width: i32, owner: &str| {
        qt(
            json!([["Item.layer.sourceRect",with(&rect,json!({"width":width})),
                {"owner":owner,"on":"surface"}]]),
            size.clone(),
        )
    };
    let transform = |x: i32| {
        json!({"kind":"transforms","operations":[
            {"translate":{"x":dp(3),"y":dp(-7)}},
            {"scale":{"x":x,"y":2.5}}
        ]})
    };
    let rows = run(vec![
        source(30, "QtQuick.Item"),
        source(45, "QtQuick.Item"),
        source(30, "Other.Item"),
        source(0, "QtQuick.Item"),
        qt(json!([["Item.layer.sourceRect", rect]]), json!([])),
        qt(json!([]), size.clone()),
        qt(
            json!([
                ["Item.anchors",{"right":"parent.right","top":"icon.bottom","topMargin":0}],
                ["Item.anchors.margins", 6]
            ]),
            json!([]),
        ),
        qt(
            json!([["Item.anchors.left","parent.left",{"owner":"Other.Item"}]]),
            json!([]),
        ),
    ]);
    assert_eq!(
        styled(&rows[0], "transform", Some("surface")),
        &transform(3)
    );
    assert_eq!(
        styled(&rows[1], "transform", Some("surface")),
        &transform(2)
    );
    for row in &rows[2..5] {
        gap(row);
    }
    assert_eq!(value(&rows[5]), &json!([]));
    assert_eq!(
        styled(&rows[6], "edgeConstraint", None)["value"],
        "\"right = parent.right - 6, top = #icon.bottom\""
    );
    gap(&rows[7]);
}
