use super::*;
use serde_json::{Value, json};

fn fact(value: Value) -> F {
    serde_json::from_value(value).expect("valid fact")
}

#[test]
fn unresolved_and_no_write_are_different() {
    assert_eq!(
        view(
            View::SingleLine,
            &fact(json!({"value":false,"options":{"owner":"TextView"}}))
        ),
        Some(F::Null)
    );
    assert_eq!(
        view(
            View::SingleLine,
            &fact(json!({"value":false,"options":{"owner":"View"}}))
        ),
        None
    );
    assert_eq!(
        view(
            View::ViewGravity,
            &fact(json!({"value":"end","options":{"owner":"LinearLayout"}}))
        ),
        Some(obj([("ask", text("orientation"))]))
    );
}

#[test]
fn a_known_orientation_can_require_another_sibling() {
    let input =
        fact(json!({"value":true,"options":{"owner":"LinearLayout"},"seen":{"orientation":null}}));
    assert_eq!(
        view(View::BaselineAligned, &input),
        Some(obj([("ask", text("gravity"))]))
    );
}

#[test]
fn sparse_grid_preserves_weighted_extents() {
    let input = fact(
        json!({"children":[{"from":0,"span":1,"size":10,"weight":1},{"from":1500000,"span":1,"size":20,"weight":2}],"ordered":true,"room":90}),
    );
    let places = parents::read(parents::Kind::Grid, &input).expect("grid");
    assert_eq!(places.items()[1].at("place").number(), Some(30.));
    assert_eq!(places.items()[1].at("extent").number(), Some(60.));
}

#[test]
fn scaling_truncates_before_gravity() {
    let input = fact(
        json!({"bounds":{"width":13,"height":7},"least":{"width":2,"height":1},"level":5000,"width":1,"height":0,"gravity":"end"}),
    );
    let place = parts::read(parts::Kind::Scale, &input).expect("place");
    assert_eq!(place.at("layout_x").number(), Some(5.));
    assert_eq!(place.at("layout_width").number(), Some(8.));
}

#[test]
fn file_order_breaks_equal_slant_and_weight_costs() {
    let input = fact(
        json!({"style":"italic","files":[{"present":true,"weight":400},{"present":true,"weight":600,"italic":true}]}),
    );
    assert_eq!(parts::read(parts::Kind::Font, &input), Some(n(0.)));
}

#[test]
fn disabled_fields_ignore_focus_and_fade_alpha() {
    let input = fact(json!({"enabled":false,"invalid":true,"color":[16,0,255,255],"width":1}));
    let plan = defaults::read(defaults::Kind::Role, &input).expect("role");
    assert_eq!(plan.string("role"), Some("onSurface"));
    assert_eq!(
        defaults::read(defaults::Kind::Indicator, &input),
        Some(keyword("inset 0px -1px 0px 0px #1000ff61"))
    );
}

#[test]
fn padding_between_paints_keeps_the_wrapper_diagnostic() {
    let input = fact(
        json!([{"index":0,"outer":true,"property":"background"},{"index":1,"outer":true,"property":"paddingEnd"},{"index":2,"outer":true,"property":"opacity"}]),
    );
    let plan = compose::arrange(&input).expect("plan");
    assert_eq!(
        plan.at("changes").items()[1].string("error"),
        Some("A padding between two drawn modifiers needs a wrapper node")
    );
}
