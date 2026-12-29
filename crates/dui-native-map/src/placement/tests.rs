use super::*;
use serde_json::{Value, json};
fn fact(v: Value) -> F {
    serde_json::from_value(v).expect("valid fact")
}
#[test]
fn logical_rules_replace_physical_edges_and_baselines_win() {
    let v = fact(
        json!({"direction":"rtl","facts":{"marginStart":{"value":3}},"rules":[
 {"name":"layout_toRightOf","id":"ignored","margins":{}},
 {"name":"layout_toEndOf","id":"a","margins":{"end":4}},
 {"name":"layout_alignTop","id":"a"},{"name":"layout_alignBaseline","id":"b"}]}),
    );
    assert_eq!(
        Action::Relative.read(&v),
        text("right = #a.left - 7, baseline = #b.baseline")
    );
}
#[test]
fn an_unknown_margin_cannot_default_to_zero() {
    let v = fact(
        json!({"facts":{"marginLeft":{"value":0,"unit":"px"}},"rules":[{"name":"layout_alignLeft","id":"a"}]}),
    );
    assert_eq!(Action::Relative.read(&v), F::Null);
}
#[test]
fn horizontal_bias_requires_direction_but_an_explicit_offset_does_not() {
    let mut v = fact(
        json!({"path":"a.Horizontal.align","input":{"bias":0.5},"width":{"room":100,"own":20}}),
    );
    let align = || Action::Compose(compose::Kind::Align);
    assert!(align().read(&v).has("error"));
    v.put("direction", text("rtl"));
    assert_eq!(align().read(&v), point(20., 0.));
    v.assign("direction", None);
    v.put("input", obj([("result", n(-4.))]));
    assert_eq!(align().read(&v), point(-4., 0.));
}
#[test]
fn first_outside_strip_takes_precedence() {
    let v = fact(json!({"width":80,"height":22,"rulers":{"left":10,"top":8}}));
    let x = Action::Compose(compose::Kind::Outside).read(&v);
    assert_eq!(x.at("right"), &dp(70.));
    assert_eq!(x.at("bottom"), &dp(0.));
}
#[test]
fn shrinking_the_center_first_can_avoid_an_ambiguous_split() {
    let mut v = fact(
        json!({"room":55,"parts":[{"least":10,"natural":20},{"least":10,"natural":20},{"least":10,"natural":20}]}),
    );
    let center = || Action::Gtk(gtk::Kind::Center);
    assert!(center().read(&v).has("error"));
    v.put("centerFirst", F::Bool(true));
    assert_eq!(center().read(&v), F::List(vec![n(20.), n(15.), n(20.)]));
}
#[test]
fn constraints_move_to_both_named_children_in_order() {
    let v = fact(
        json!({"ids":["a","b"],"facts":[{"part":"list","value":[["#b","#a"],["self","#b"],["own"]]}]}),
    );
    let output = Action::Constraints.read(&v);
    let plan = &output.items()[0];
    assert_eq!(plan.at("kept").at("value"), &fact(json!([["own"]])));
    let second = &plan.at("handed").items()[1];
    assert_eq!(
        second.at("edit").at("value"),
        &fact(json!([["self", "#a"], ["superview", "self"]]))
    );
}
#[test]
fn empty_and_unsupported_groups_have_distinct_causes() {
    let blank = fact(json!({"counts":[1],"layout":{}}));
    assert_eq!(
        Action::Frames.read(&blank).string("error"),
        Some("The layout names no section")
    );
    let estimated = fact(
        json!({"counts":[1],"layout":{"arguments":{"section":{"arguments":{"group":{"arguments":{"layoutSize":{"arguments":{"widthDimension":{"type":"estimated","arguments":{"_":8}}}}}}}}}}}),
    );
    assert!(
        Action::Frames
            .read(&estimated)
            .string("error")
            .is_some_and(|e| e.contains("asks each view"))
    );
}

#[test]
fn every_width_contributes_to_the_maximum() {
    let column = |row| Action::Gtk(gtk::Kind::Column).read(&fact(row));
    assert_eq!(column(json!([4.5, "NaN", 12])), text("NaN"));
    assert_eq!(column(json!([4.5, null])), text("NaN"));
    assert_eq!(column(json!([1, "Infinity"])), text("Infinity"));
    assert_eq!(column(json!(["-Infinity", 3])), n(3.));
    assert_eq!(column(json!(["-0", "-0"])), text("-0"));
    assert_eq!(column(json!([0, "-0"])), n(0.));
}

#[test]
fn clamp_columns_only_after_all_measurements() {
    let columns = |v: &F| Action::Gtk(gtk::Kind::Columns).read(v);
    let mut input = fact(json!({"least":2,"most":8,"room":90,"gap":1,"widths":[1,28]}));
    assert_eq!(columns(&input), n(3.));
    input.put("widths", fact(json!([1, "NaN"])));
    assert_eq!(columns(&input), text("NaN"));
    input.put("widths", fact(json!([1, "Infinity"])));
    assert_eq!(columns(&input), n(2.));
    input.put("gap", text("NaN"));
    assert_eq!(columns(&input), text("NaN"));
    input.put("most", n(2.));
    assert_eq!(columns(&input), n(2.));
}

#[test]
fn a_missing_row_is_not_an_empty_cell() {
    let cells =
        |rows| Action::Gtk(gtk::Kind::Cells).read(&fact(json!({"name":"cells","views":rows})));
    assert_eq!(
        cells(json!([[12], null])).string("error"),
        Some("cells is not a list of rows of widths")
    );
    let result = cells(json!([[12, null, "bad"], [5, 8]]));
    assert_eq!(&result.items()[..2], &[n(12.), n(8.)]);
    assert_eq!(
        result.items()[2].string("error"),
        Some("cells is not one number")
    );
}

#[test]
fn invalid_divider_arithmetic_cannot_invent_a_position() {
    let pane = |v| Action::Gtk(gtk::Kind::Pane).read(&fact(v));
    assert_eq!(pane(json!({"now":12,"before":3,"sum":"NaN"})), text("NaN"));
    assert_eq!(
        pane(json!({"now":12,"before":3,"sum":2.512})),
        n(2.512 - 3.)
    );
    assert!(pane(json!({"now":12,"before":3,"same":true})).has("error"));
}

#[test]
fn setters_collapse_locally_then_compare_each_member_between_views() {
    let setter = |i, member: &str, argument: Value| {
        json!({"target": "0", "path": format!("UIKit.NSLayoutConstraint.{member}"),
            "source": i, "argument": argument})
    };
    let settings = fact(json!([
        [
            setter(0, "constant", json!({"value": 3})),
            setter(1, "constant", json!({"value": 9})),
            setter(2, "isActive", json!({"value": false}))
        ],
        [
            setter(3, "constant", json!({"value": 9})),
            setter(4, "priority", json!({"value": 820, "unit": "raw"})),
            setter(5, "unrelated", json!(5))
        ]
    ]));
    let plan = Action::ConstraintSettings.read(&settings);
    assert_eq!(plan.at("accepted"), &fact(json!([0, 1, 2, 3, 4])));
    let row = plan.at("targets").at("0");
    assert_eq!(row.at("c").at("source"), &n(3.));
    assert!(yes(row.at("c"), "inheritUnit"));
    assert_eq!(row.at("isActive").at("source"), &n(2.));
    assert!(!yes(row.at("priority"), "inheritUnit"));
    assert!(!row.has("problem"));
}

#[test]
fn a_later_view_cannot_clear_an_ambiguous_assignment() {
    let v = fact(json!([
        [{"target":"0","path":"AppKit.NSLayoutConstraint.constant","source":0,"argument":{"value":6,"unit":"dp"}}],
        [{"target":"0","path":"AppKit.NSLayoutConstraint.constant","source":1,"argument":{"value":6,"unit":"px"}}],
        [{"target":"0","path":"AppKit.NSLayoutConstraint.constant","source":2,"argument":{"value":6,"unit":"dp"}},
         {"target":"0","path":"AppKit.NSLayoutConstraint.priority","source":3,"argument":{"value":700}},
         {"target":"1","path":"AppKit.NSLayoutConstraint.constant","source":4,"argument":{"value":9}},
         {"target":"1","path":"Other.NSLayoutConstraint.constant","source":5,"argument":{"value":1}}]
    ]));
    let plan = Action::ConstraintSettings.read(&v);
    assert_eq!(plan.at("accepted"), &fact(json!([0, 1, 2, 3, 4])));
    let target = plan.at("targets").at("0");
    assert!(target.has("problem"));
    assert!(!target.has("c"));
    assert!(target.has("priority"));
    let sibling = plan.at("targets").at("1");
    assert_eq!(sibling.at("c").at("source"), &n(4.));
    assert!(!sibling.has("problem"));
}

#[test]
fn sibling_names_resolve_once_or_leave_the_whole_rule_open() {
    let v = fact(json!({
        "ids":[["name","page.1"],["page","page.7"],["표","page.2"]],
        "rules":["#name.top = #표.bottom, (#name), #name\u{feff}#", "#absent + #표.top = #missing.left (#absent)", "self = #.)"]
    }));
    let result = Action::ConstraintNames.read(&v);
    let rows = result.items();
    assert_eq!(
        rows[0],
        text("#page.1.top = #page.2.bottom, (#page.1), #page.1\u{feff}#")
    );
    assert_eq!(
        rows[1].string("reason"),
        Some("A constraint names absent and missing and absent, which is no view beside this one")
    );
    assert_eq!(rows[2], text("self = #.)"));
}
