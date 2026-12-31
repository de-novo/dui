use super::*;
use dui_layout::{DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::{Value, json};

fn location() -> Value {
    json!({"file":"src/Test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn styled(id: &str, tag: &str, style: &[(&str, Value)], props: Value, children: Value) -> Value {
    let style = style.iter().map(|(property, value)| {
        json!({"property": property, "value": value,
            "from": {"text": property, "syntax": "inline", "location": location()}})
    });
    json!({"kind":"element","id":id,"tag":tag,"location":location(),"props":props,
        "style": style.collect::<Vec<_>>(), "children": children})
}

fn px(value: f64) -> Value {
    json!({"kind":"length","value":value,"unit":"px"})
}

/// A box of 120 by 80 that hides its overflow, with a place of 60 and 100 in ranges of 200 and 160.
fn scroll_box(id: &str, changes: &[(&str, &str)], children: Value) -> Value {
    let mut props = BTreeMap::from([
        ("data-dui-layout-read", "unknown"),
        ("data-dui-scroll-left", "60"),
        ("data-dui-scroll-top", "100"),
        ("data-dui-scroll-max-left", "200"),
        ("data-dui-scroll-max-top", "160"),
    ]);
    props.extend(changes.iter().copied());
    props.retain(|_, value| !value.is_empty());
    let props: BTreeMap<_, _> = props
        .into_iter()
        .map(|(name, value)| (name, json!({"kind":"literal","value":value})))
        .collect();
    let hidden = json!({"kind":"keyword","value":"hidden"});
    let style = [
        ("width", px(120.0)),
        ("height", px(80.0)),
        ("overflowX", hidden.clone()),
        ("overflowY", hidden),
    ];
    styled(id, "div", &style, json!(props), children)
}

fn content(width: f64) -> Value {
    let style = [("width", px(width)), ("height", px(240.0))];
    json!([styled("content", "div", &style, json!({}), json!([]))])
}

fn model(child: Value) -> sm::SourceModel {
    let root = styled("root", "div", &[], json!({}), json!([child]));
    serde_json::from_value(json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"}, "files":[],
        "components":[{"id":"root","name":"root","location":location(),"root":root}]
    }))
    .expect("model")
}

fn laid_out(model: &sm::SourceModel) -> BoxTree {
    let input = LayoutInput {
        component: "root".to_owned(),
        width: 390.0,
        height: 844.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model(model, &input, &mut DeterministicTextMeasurer::default()).expect("layout")
}

/// Where dui draws the box after its recorded place was taken over, and what it says is unresolved.
fn drawn(child: Value) -> ((f64, f64), Vec<String>) {
    let mut model = model(child);
    let before = laid_out(&model);
    place_scrolled_elements(&mut model, Some(&before));
    let after = laid_out(&model);
    let node = &after.root.children[0];
    let offset = node.scroll_offset.unwrap_or_default();
    let sm::Node::Element(root) = &model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(element) = &root.children[0] else {
        panic!("box")
    };
    let reasons = element.style.iter().filter_map(|style| match &style.value {
        sm::StyleValue::Unresolved { reason, .. } => Some(reason.clone()),
        _ => None,
    });
    let reasons: Vec<_> = reasons.collect();
    // What is unresolved in the model is reported with the box too.
    assert_eq!(reasons.is_empty(), node.unresolved.is_empty(), "{node:?}");
    ((offset.x, offset.y), reasons)
}

#[test]
fn a_recorded_place_is_drawn_where_the_ranges_agree() {
    let place = drawn(scroll_box("matched", &[], content(320.0)));
    assert_eq!(place, ((60.0, 100.0), vec![]));
}

#[test]
fn a_recorded_place_counts_the_size_that_a_picture_brings() {
    let props = json!({
        "width":{"kind":"literal","value":"320"}, "height":{"kind":"literal","value":"240"}
    });
    let block = [("display", json!({"kind":"keyword","value":"block"}))];
    let picture = json!([styled("picture", "img", &block, props, json!([]))]);
    let place = drawn(scroll_box("intrinsic", &[], picture));
    assert_eq!(place, ((60.0, 100.0), vec![]));
}

#[test]
fn a_range_that_differs_leaves_both_axes_unresolved() {
    let change = [("data-dui-scroll-max-left", "201")];
    let (place, reasons) = drawn(scroll_box("mismatch", &change, content(320.0)));
    assert_eq!(place, (0.0, 0.0));
    let reason = "the page could scroll by 201px across and 160px down, \
        dui's layout by 200px and 160px";
    assert_eq!(reasons, [reason, reason]);
}

#[test]
fn a_range_may_differ_by_the_rounding_of_its_sizes() {
    let place = drawn(scroll_box("rounded", &[], content(320.4)));
    assert_eq!(place, ((60.0, 100.0), vec![]));
}

#[test]
fn a_place_that_nothing_marks_as_measured_is_left_alone() {
    let change = [("data-dui-layout-read", "known")];
    let place = drawn(scroll_box("unmarked", &change, content(320.0)));
    assert_eq!(place, ((0.0, 0.0), vec![]));
}

#[test]
fn a_place_between_two_pixels_leaves_both_axes_unresolved() {
    let change = [("data-dui-scroll-left", "60.25")];
    let (place, reasons) = drawn(scroll_box("fractional", &change, content(320.0)));
    assert_eq!(place, (0.0, 0.0));
    let reason = "a browser can round a scroll place between two pixels";
    assert_eq!(reasons, [reason, reason]);
}

#[test]
fn a_place_without_its_ranges_or_without_a_layout_is_not_drawn() {
    let change = [("data-dui-scroll-max-top", "")];
    let place = drawn(scroll_box("no-range", &change, content(320.0)));
    assert_eq!(place, ((0.0, 0.0), vec![]));

    let mut model = model(scroll_box("no-layout", &[], content(320.0)));
    place_scrolled_elements(&mut model, None);
    let tree = laid_out(&model);
    assert!(tree.root.children[0].scroll_offset.is_none());
    assert!(!tree.root.children[0].unresolved.is_empty());
}

#[test]
fn a_negative_place_leaves_both_axes_unresolved() {
    let change = [("data-dui-scroll-left", "-60")];
    let (place, reasons) = drawn(scroll_box("negative", &change, content(320.0)));
    assert_eq!(place, (0.0, 0.0));
    let reason = "a scroll place before the start of the content is not supported";
    assert_eq!(reasons, [reason, reason]);
}

#[test]
fn a_box_from_right_to_left_is_not_scrolled_from_its_left_end() {
    let mut list = scroll_box("rtl", &[], content(320.0));
    let direction = json!({"property":"writingDirection","value":{"kind":"keyword","value":"rtl"},
        "from":{"text":"direction: rtl","syntax":"inline","location":location()}});
    list["style"].as_array_mut().expect("style").push(direction);
    let (place, reasons) = drawn(list);
    assert_eq!(place, (0.0, 0.0));
    let reason = "the page could scroll by 200px across and 160px down, \
        dui's layout by 0px and 160px";
    assert_eq!(reasons, [reason, reason]);
}
