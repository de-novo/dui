//! Compare the declared destinations with writes from the registered converters.
//! A group's inactive defaults alone cannot prove which input sets its ink.
use dui_core::source_model::accepts_style_value;
use dui_native_map::{
    FactValue,
    drawing::layers,
    inputs::{ElementInputs, INPUTS, groups},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

type Writes = BTreeMap<String, Value>;
static TABLE: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../rules/input/native.v1.json")).expect("registry")
});

#[test]
fn constants_on_named_calls_have_a_trigger() {
    // Only a whole-value rule has an implicit argument. A named call must
    // bind each constant to an argument or explicitly allow a bare call.
    let bound = |write: &Value| {
        write["field"].as_str().is_some_and(|s| !s.is_empty())
            || write["fields"].as_object().is_some_and(|m| !m.is_empty())
    };
    for entry in TABLE["entries"].as_array().expect("entries") {
        let Some(writes) = entry["writes"].as_array() else {
            continue;
        };
        if !writes.iter().any(bound) && entry["required"].is_null() && entry["accepts"].is_null() {
            continue;
        }
        for write in writes.iter().filter(|w| w["kind"] == "constant") {
            assert!(
                bound(write) || write["always"] == true,
                "{}: {} needs field, fields or always",
                entry["input"],
                write["property"]
            );
        }
    }
}

fn rule(input: &str) -> &'static Value {
    let name = INPUTS.as_ref().expect("inputs").lookup(input).2;
    TABLE["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|row| row["input"] == name)
        .expect("defining input")
}

fn routes(input: &str) -> BTreeSet<&'static str> {
    let row = rule(input);
    std::iter::once(&row["property"])
        .chain(row["also"].as_array().into_iter().flatten())
        .map(|v| v.as_str().expect("property"))
        .collect()
}

fn fact(input: &str, value: Value) -> Value {
    json!({"rule":rule(input), "fact":{"value":value}})
}

fn convert(entries: &[Value], context: &ElementInputs) -> Option<Writes> {
    let Some(first) = entries.first() else {
        return Some(Writes::new());
    };
    let kind = first["rule"]["kind"].as_str().expect("group kind");
    let facts: Vec<FactValue> = serde_json::from_value(json!(entries)).expect("group facts");
    let mut result = Writes::new();
    for write in groups::combine(kind, &facts, context)? {
        let name = write["property"].as_str().expect("write");
        let value = write["value"].clone();
        assert!(
            accepts_style_value(
                serde_json::from_value(json!(name)).expect("model property"),
                &serde_json::from_value(value.clone()).expect("typed value")
            ),
            "{write}"
        );
        assert!(result.insert(name.to_owned(), value).is_none());
    }
    Some(result)
}

fn writes(entries: &[Value]) -> Writes {
    convert(entries, &ElementInputs::default()).expect("valid group")
}

// Compare with the same element minus its final assignment, retaining the other facts.
fn changed(entries: &[Value]) -> Writes {
    let before = writes(&entries[..entries.len() - 1]);
    let mut after = writes(entries);
    after.retain(|key, value| before.get(key) != Some(value));
    after
}

#[test]
fn direct_routes_belong_to_the_input_that_supplies_the_effect() {
    // The clip list sets the color box even without images. Adding images
    // merely changes which list entry is last (CSS Backgrounds 3 §3.1).
    let clip = "GTK/Gtk.background-clip";
    let boxes = fact(clip, json!(["padding-box", "content-box"]));
    let color_box = changed(&[boxes]);
    assert_eq!(color_box["backgroundClip"]["value"], "padding-box");

    // Compare the same layer before and after lowering its opacity. Both
    // effects are produced by the single graphicsLayer call.
    let layer = "Compose/androidx.compose.ui.graphics.GraphicsLayerModifierKt.graphicsLayer";
    let additions = |alpha: f64| {
        let item = |property: &str, value: Value| json!({"input":layer, "index":0, "style":{"property":property,"value":value}});
        let items = [
            item("opacity", json!({"kind":"number","value":alpha})),
            item("elevation", length(6)),
            item("borderTopLeftRadius", length(4)),
        ];
        json!(layers::additions(&items, layers::Pass::Both))
    };
    assert_eq!(additions(1.), json!([]));
    let faded = additions(0.5);
    for name in ["elevationUnderBox", "overflowClipRadius"] {
        assert!(
            faded
                .as_array()
                .expect("additions")
                .iter()
                .any(|w| w["property"] == name)
        );
    }

    // Group origins, the depth of a sibling shadow, and the display mode
    // of a complete grid are not controlled by the individual value.
    for (id, property, direct) in [
        (clip, "backgroundClip", true),
        ("GTK/Gtk.background-image", "backgroundClip", false),
        (layer, "elevationUnderBox", true),
        (layer, "overflowClipRadius", true),
        ("Android/R.attr.columnWidth", "display", false),
        ("WinUI/UIElement.Translation", "elevation", false),
        ("WinUI/UIElement.Translation", "transformOriginX", false),
        ("WinUI/UIElement.Translation", "transformOriginY", false),
        ("WinUI/UIElement.TransformMatrix", "transformOriginX", false),
        ("WinUI/UIElement.TransformMatrix", "transformOriginY", false),
    ] {
        let declared = rule(id)["directAlso"]
            .as_array()
            .is_some_and(|names| names.iter().any(|n| n == property));
        assert_eq!(declared, direct, "{id}: {property}");
    }
}

#[test]
fn a_tag_color_needs_its_line_and_does_not_turn_it_on() {
    let strike = fact("GTK/CellRendererText.strikethrough", json!(true));
    let underline = fact("GTK/CellRendererText.underline", json!("single"));
    assert_eq!(
        rule("GTK/CellRendererText.underline"),
        rule("GTK/TextTag.underline")
    );
    for (part, line) in [
        ("underline", underline.clone()),
        ("overline", fact("GTK/TextTag.overline", json!("single"))),
        ("strikethrough", strike.clone()),
    ] {
        let id = format!("GTK/TextTag.{part}-rgba");
        let color = fact(&id, json!([15, 90, 200, 255]));
        let ink = json!({"kind":"color","value":"#0f5ac8ff"});
        assert_eq!(
            routes(&id),
            BTreeSet::from(["textDecorationColor", "lineThroughColor"])
        );
        assert_eq!(
            writes(std::slice::from_ref(&color)),
            writes(&[fact("GTK/TextTag.underline", json!("none"))])
        );
        assert_eq!(
            changed(&[line.clone(), color.clone()]),
            Writes::from([("textDecorationColor".into(), ink.clone())])
        );
        let mut both = vec![line];
        if part == "strikethrough" {
            both.push(underline.clone());
            both.push(color);
            assert_eq!(
                changed(&both),
                Writes::from([("lineThroughColor".into(), ink)])
            );
        } else {
            both.push(strike.clone());
            both.push(color);
            // A separate strike without its own color must not inherit the new ink.
            assert_eq!(
                changed(&both),
                Writes::from([
                    ("textDecorationColor".into(), ink),
                    (
                        "lineThroughColor".into(),
                        json!({"kind":"keyword","value":"currentcolor"})
                    )
                ])
            );
        }
    }
}

const HORIZONTAL: &str = "iOS/UIKit.UIScrollView.horizontalScrollIndicatorInsets";
const VERTICAL: &str = "iOS/UIKit.UIScrollView.verticalScrollIndicatorInsets";
fn dp(n: i32) -> Value {
    json!({"value":n,"unit":"dp"})
}
fn length(n: i32) -> Value {
    json!({"kind":"length","value":f64::from(n),"unit":"dp"})
}
fn bar(input: &str, direction: &str) -> Value {
    let mut entry = fact(
        input,
        json!({"top":dp(1),"left":dp(5),"bottom":dp(3),"right":dp(7)}),
    );
    entry["fact"]["direction"] = json!(direction);
    entry
}

#[test]
fn scroll_indicator_routes_follow_the_used_physical_edges() {
    let mut observed = BTreeSet::new();
    for (direction, start, end, right) in [
        ("ltr", 5, 7, "scrollbarInsetEnd"),
        ("rtl", 7, 5, "scrollbarInsetStart"),
    ] {
        let h = bar(HORIZONTAL, direction);
        let v = bar(VERTICAL, direction);
        let horizontal = changed(std::slice::from_ref(&h));
        let vertical = changed(std::slice::from_ref(&v));
        assert_eq!(
            horizontal,
            Writes::from([
                ("scrollbarInsetStart".into(), length(start)),
                ("scrollbarInsetEnd".into(), length(end)),
                ("scrollbarInsetBottom".into(), length(3))
            ])
        );
        assert_eq!(
            vertical,
            Writes::from([
                ("scrollbarInsetTop".into(), length(1)),
                ("scrollbarInsetBottom".into(), length(3)),
                (right.into(), length(7))
            ])
        );
        assert_eq!(
            horizontal
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            routes(HORIZONTAL)
        );
        observed.extend(vertical.into_keys());
        assert_eq!(
            changed(&[h.clone(), v.clone()]),
            Writes::from([("scrollbarInsetTop".into(), length(1))])
        );
        assert_eq!(
            changed(&[v.clone(), h.clone()]),
            Writes::from([(
                if direction == "ltr" {
                    "scrollbarInsetStart"
                } else {
                    "scrollbarInsetEnd"
                }
                .into(),
                length(5)
            )])
        );
        for side in ["bottom", "right"] {
            let mut conflict = h.clone();
            conflict["fact"]["value"][side] = dp(9);
            assert!(convert(&[v.clone(), conflict], &ElementInputs::default()).is_none());
        }
    }
    assert_eq!(
        observed.iter().map(String::as_str).collect::<BTreeSet<_>>(),
        routes(VERTICAL)
    );
    let mut h = bar(HORIZONTAL, "ltr");
    h["fact"].as_object_mut().expect("fact").remove("direction");
    assert!(convert(std::slice::from_ref(&h), &ElementInputs::default()).is_none());
    h["fact"]["value"]["left"] = dp(7);
    assert_eq!(writes(&[h])["scrollbarInsetStart"], length(7));
}

#[test]
fn scrollbar_margins_use_three_of_four_routes_at_a_time() {
    for input in [
        "Flutter/material.ScrollbarThemeData.crossAxisMargin",
        "Flutter/widgets.ScrollbarPainter.mainAxisMargin",
        "Flutter/widgets.RawScrollbar.padding",
    ] {
        let mut entry = fact(input, json!(4));
        if input.ends_with("padding") {
            entry["fact"]["value"] = json!({"left":dp(1),"right":dp(2),"top":dp(3),"bottom":dp(4)});
        } else {
            entry["fact"]["unit"] = json!("dp");
        }
        let mut observed = BTreeSet::new();
        for edge in ["top", "bottom", "left", "right"] {
            let mut context = ElementInputs::default();
            context
                .siblings
                .insert("orientation".into(), json!({"value":edge}));
            for dir in ["ltr", "rtl"] {
                context.direction = Some(dir.into());
                let found = convert(std::slice::from_ref(&entry), &context).expect("oriented bar");
                assert_eq!(found.len(), 3);
                observed.extend(found.into_keys());
            }
        }
        assert_eq!(
            observed.iter().map(String::as_str).collect::<BTreeSet<_>>(),
            routes(input)
        );
    }
}

#[test]
fn menu_aliases_pick_one_leading_edge_and_keep_the_fallback() {
    let alias = "Flutter/material.DropdownMenu.alignmentOffset";
    let offset = fact(alias, json!({"dx":5,"dy":2}));
    assert!(convert(std::slice::from_ref(&offset), &ElementInputs::default()).is_none());
    let mut observed = BTreeSet::new();
    for (dir, side, other) in [("ltr", "left", "right"), ("rtl", "right", "left")] {
        let mut moved = offset.clone();
        moved["fact"]["direction"] = json!(dir);
        let actual = writes(&[moved]);
        assert_eq!(actual[side]["kind"], "lengthExpression");
        assert!(!actual.contains_key(other));
        assert_eq!(actual["top"]["kind"], "lengthExpression");
        assert_eq!(actual["placementFallbacks"]["value"], "flip-block");
        observed.extend(actual.into_keys());
    }
    assert_eq!(
        observed.iter().map(String::as_str).collect::<BTreeSet<_>>(),
        routes(alias)
    );
}

#[test]
fn moving_a_follower_and_hiding_it_change_different_parts_of_the_default_placement() {
    let anchor = "Flutter/widgets.CompositedTransformFollower.followerAnchor";
    let target = "Flutter/widgets.CompositedTransformFollower.targetAnchor";
    let visible = "Flutter/widgets.CompositedTransformFollower.showWhenUnlinked";
    let center = json!({"x":0,"y":0});
    let base = fact(target, center.clone());
    let placed = writes(std::slice::from_ref(&base));
    assert_eq!(placed["position"]["value"], "absolute");
    assert_eq!(placed["placementVisibility"]["value"], "always");
    assert!(!placed.contains_key("transform"));
    let moved = changed(&[base.clone(), fact(anchor, center)]);
    assert_eq!(moved.len(), 1);
    assert_eq!(moved["transform"]["kind"], "transforms");
    assert!(routes(anchor).contains("transform"));
    for id in [target, visible] {
        assert!(!routes(id).contains("transform"));
        assert_eq!(
            placed.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            routes(id)
        );
    }
    let hidden = changed(&[base, fact(visible, json!(false))]);
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden["placementVisibility"]["value"], "anchor-valid");
}
