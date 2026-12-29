//! The items of a bar of tabs and the segments of a segmented control.
use super::*;

fn tabs(kind: &str, given: V, environment: V) -> V {
    let location = json!({"file":"app.dart","start":0,"end":0,"line":1,"column":1});
    let root = json!({"platform":"flutter","type":kind,"arguments":given,"environment":environment,"location":location});
    tree(root, bare())
}
fn tab_items(count: usize) -> V {
    ["One", "Two", "Three", "Four", "Five"][..count]
        .iter()
        .map(|label| widget("widgets.BottomNavigationBarItem", json!({"label":label})))
        .collect()
}
fn bar(count: usize, given: V, environment: V) -> V {
    let own = json!({"items":tab_items(count),"currentIndex":0});
    tabs(
        "material.BottomNavigationBar",
        with(own, given),
        environment,
    )
}

#[test]
fn a_bar_of_four_items_shifts_and_hides_the_other_texts_unless_the_app_says_otherwise() {
    let [three, four, fixed, labels, without] = made([
        bar(3, json!({}), undefined()),
        bar(4, json!({}), undefined()),
        bar(
            4,
            json!({"type":"BottomNavigationBarType.fixed"}),
            undefined(),
        ),
        bar(4, json!({"showUnselectedLabels":true}), undefined()),
        bar(3, json!({"showUnselectedLabels":false}), undefined()),
    ]);
    assert_eq!(at(&three, "control.numbers"), None);
    assert_eq!(
        at(&four, "control.numbers"),
        Some(&json!({"shifting":1,"without-other-labels":1}))
    );
    assert_eq!(at(&fixed, "control.numbers"), None);
    assert_eq!(at(&labels, "control.numbers"), Some(&json!({"shifting":1})));
    assert_eq!(
        at(&without, "control.numbers"),
        Some(&json!({"without-other-labels":1}))
    );
}

#[test]
fn a_layout_for_a_window_on_its_side_needs_to_know_how_the_window_lies() {
    let lying = json!({"orientation":"landscape","windowHeight":400});
    let turned = |layout: &str, environment: V| {
        let layout = format!("BottomNavigationBarLandscapeLayout.{layout}");
        bar(3, json!({"landscapeLayout":layout}), environment)
    };
    let [centered, linear, spread, portrait, open, short] = made([
        turned("centered", lying.clone()),
        turned("linear", lying.clone()),
        turned("spread", lying),
        turned("linear", json!({"orientation":"portrait"})),
        turned("linear", undefined()),
        turned("centered", json!({"orientation":"landscape"})),
    ]);
    assert_eq!(
        at(&centered, "control.numbers"),
        Some(&json!({"widest":400}))
    );
    assert_eq!(at(&linear, "control.numbers"), Some(&json!({"in-line":1})));
    assert_eq!(at(&spread, "control.numbers"), None);
    assert_eq!(at(&portrait, "control.numbers"), None);
    assert_eq!(
        reasons(&open),
        [
            "The argument landscapeLayout of material.BottomNavigationBar is not a known part of the control"
        ]
    );
    assert_eq!(reasons(&short).len(), 1);
}

#[test]
fn an_item_takes_the_look_and_the_kind_of_the_bar_it_stands_in() {
    let inside = |kind| {
        let given = json!({"items":tab_items(1),"currentIndex":0});
        tabs(kind, given, undefined())
    };
    let [cupertino, material] = made([
        inside("cupertino.CupertinoTabBar"),
        inside("material.BottomNavigationBar"),
    ]);
    for (bar, look, kind) in [
        (cupertino, "cupertino", "tab-bar-item"),
        (material, "flutter", "classic-tab-bar-item"),
    ] {
        assert_eq!(
            got(&bar, "children.0.control"),
            &json!({"look":look,"kind":kind,"state":["selected"],"slots":{"label":["root.0.0"]}})
        );
    }
}

fn control(platform: &str, widget: V) -> V {
    tree(root(platform, "app", widget), quiet())
}
fn segments(node: &V) -> Vec<&V> {
    children(node)
        .iter()
        .filter(|one| is_kind(one, "segment"))
        .collect()
}
fn are_selected(node: &V) -> Vec<bool> {
    segments(node)
        .into_iter()
        .map(|one| has_state(one, "selected"))
        .collect()
}
fn picker(selection: &str) -> V {
    let tagged = |text: &str, tag: &str| {
        with(
            widget("SwiftUICore.Text", json!({"_":text})),
            json!({"modifiers":[{"name":"tag","arguments":{"_":tag}}]}),
        )
    };
    let content = [tagged("Tea", "tea"), tagged("Milk", "milk")];
    widget(
        "SwiftUI.Picker",
        json!({"selection":selection,"content":content,"pickerStyle":"segmented"}),
    )
}
fn segmented_picker(platform: &str) {
    let [milk, water] = made([
        control(platform, picker("milk")),
        control(platform, picker("water")),
    ]);
    assert_eq!(are_selected(&milk), [false, true]);
    assert_eq!(are_selected(&water), [false, false]);
}

#[test]
fn a_segmented_picker_of_ios_selects_the_segment_whose_content_has_the_tag() {
    segmented_picker("ios");
}

#[test]
fn a_segmented_picker_of_macos_selects_the_segment_whose_content_has_the_tag() {
    segmented_picker("macos");
}

#[test]
fn a_segmented_control_has_as_many_segments_as_its_count_says() {
    let segmented = |more| {
        let given = json!({"labels":["Day","Week"],"selectedSegment":1});
        control(
            "macos",
            widget("AppKit.NSSegmentedControl", with(given, more)),
        )
    };
    let [two, three, one] = made([
        segmented(json!({})),
        segmented(json!({"segmentCount":3})),
        segmented(json!({"segmentCount":1})),
    ]);
    assert_eq!(are_selected(&two), [false, true]);
    assert_eq!(are_selected(&three), [false, true, false]);
    assert_eq!(are_selected(&one), [false]);
}

/// A call on the second segment.
fn on_second(name: &str, value: V) -> V {
    json!({"name":format!("{name}(_:forSegmentAt:)"),"arguments":{"_":value,"forSegmentAt":1}})
}
fn called(given: V, calls: V) -> V {
    control(
        "ios",
        with(
            widget("UIKit.UISegmentedControl", given),
            json!({"calls":calls}),
        ),
    )
}

#[test]
fn the_title_of_a_segment_keeps_its_offset_under_a_new_title_until_the_offset_is_none() {
    let set = on_second;
    let shift = |w: i32, h: i32| set("setContentOffset", json!({"width":w,"height":h}));
    let week = |calls: V| {
        called(
            json!({"items":["Day","Week"],"selectedSegmentIndex":0}),
            calls,
        )
    };
    let made = made([
        week(json!([shift(10, 4), set("setTitle", json!("Month"))])),
        week(json!([
            set("setEnabled", json!(false)),
            shift(10, 4),
            shift(3, 0)
        ])),
        week(json!([
            shift(10, 4),
            set("setEnabled", json!(false)),
            set("setEnabled", json!(true))
        ])),
        week(json!([shift(10, 4), shift(0, 0)])),
    ]);
    let expected = [
        (Some([10, 4]), "Month", None),
        (Some([3, 0]), "Week", Some(1)),
        (Some([10, 4]), "Week", None),
        (None, "Week", None),
    ];
    for (node, (by, text, off)) in made.iter().zip(expected) {
        let segment = got(node, "children.1");
        let inner = &children(segment)[0];
        let moved = styled(inner, "transform").map(|v| got(v, "operations.0.translate"));
        let offset = moved.map(|by| [got(by, "x.value").clone(), got(by, "y.value").clone()]);
        assert_eq!(offset, by.map(|by| by.map(V::from)));
        let title = if moved.is_some() {
            &children(inner)[0]
        } else {
            inner
        };
        assert_eq!(said(title), text);
        got(segment, "control");
        assert_eq!(
            maybe(segment, "control.numbers.off").cloned(),
            off.map(V::from)
        );
    }
}

#[test]
fn a_segment_that_is_off_keeps_being_so_under_a_new_title_until_it_is_on_again() {
    let set = |on: bool| on_second("setEnabled", json!(on));
    let rename = on_second("setTitle", json!("Month"));
    let given = json!({"items":["Day","Week"]});
    let [off, on] = made([
        called(given.clone(), json!([set(false), rename])),
        called(given, json!([set(false), set(true)])),
    ]);
    let found: Vec<_> = segments(&off)
        .into_iter()
        .map(|one| (at(one, "control.numbers"), said(&children(one)[0])))
        .collect();
    assert_eq!(found, [(Some(&json!({"off":1})), "Month")]);
    // A title that says nothing more is no part of its own.
    assert_eq!(segments(&on), Vec::<&V>::new());
}
