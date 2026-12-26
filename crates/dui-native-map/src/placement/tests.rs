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
