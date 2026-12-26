use super::{
    table::{Amount, Linear, Part},
    *,
};
use crate::source_model::{
    ControlState, Element, LengthUnit, StyleDeclaration, StyleProperty as P, StyleValue as V,
    validate,
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod android_bars;
mod app_values;
mod calendar_parts;
mod compose_parts;
mod drawings;
mod edge_parts;
mod level_ticks;
mod moves;
mod parts;
mod selected_text;
mod theme_colors;
mod toolbar_insets;

const LOOKS: [&str; 13] = [
    "material3",
    "android-views",
    "android-material",
    "android-material2",
    "winui",
    "adwaita",
    "gtk",
    "cupertino",
    "qt-quick",
    "appkit",
    "uikit",
    "flutter",
    "compose",
];
const STATES: [ControlState; 11] = [
    ControlState::Disabled,
    ControlState::Checked,
    ControlState::Mixed,
    ControlState::Selected,
    ControlState::Hovered,
    ControlState::Pressed,
    ControlState::Focused,
    ControlState::Expanded,
    ControlState::Error,
    ControlState::Indeterminate,
    ControlState::Inactive,
];

fn location() -> Value {
    json!({ "file": "A.kt", "line": 1, "column": 1, "start": 0, "end": 1 })
}

/// A model with one control. Every slot gets one text, named after the slot.
fn model(control: Value, slots: &[&str], style: Value) -> SourceModel {
    let mut control = control;
    let text = |id: &str, value: &str| {
        json!({ "kind": "text", "id": id, "location": location(),
                "parts": [{ "kind": "literal", "value": value }] })
    };
    let children: Vec<Value> = slots.iter().map(|slot| text(slot, slot)).collect();
    let named: serde_json::Map<String, Value> = slots
        .iter()
        .filter(|slot| **slot != "content")
        .map(|slot| ((*slot).to_owned(), json!([slot])))
        .collect();
    if !named.is_empty() {
        control["slots"] = Value::Object(named);
    }
    let mut root = json!({ "kind": "element", "id": "root", "tag": "Control",
                           "control": control, "location": location() });
    if !children.is_empty() {
        root["children"] = json!(children);
    }
    if style.as_array().is_some_and(|style| !style.is_empty()) {
        root["style"] = style;
    }
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "A.kt", "language": "kotlin", "sha256": "0".repeat(64) }],
        "components": [{ "id": "A.kt#A", "name": "A", "location": location(), "root": root }],
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn drawn(control: Value, slots: &[&str]) -> SourceModel {
    let mut model = model(control, slots, json!([]));
    expand(&mut model, ColorScheme::Light).expect("the control is drawn");
    validate(&model).expect("the parts are a valid model");
    model
}

fn root(model: &SourceModel) -> &Element {
    match &model.components[0].root {
        Node::Element(element) => element,
        other => panic!("{other:?} is no element"),
    }
}

/// The first part with this name.
fn part<'a>(element: &'a Element, name: &str) -> &'a Element {
    fn find<'a>(node: &'a Node, name: &str) -> Option<&'a Element> {
        if let Node::Element(element) = node
            && element.id.ends_with(&format!("-{name}"))
        {
            return Some(element);
        }
        node.children()
            .into_iter()
            .find_map(|child| find(child, name))
    }
    element
        .children
        .iter()
        .find_map(|child| find(child, name))
        .unwrap_or_else(|| panic!("{} has no part {name}", element.id))
}

fn value(element: &Element, property: P) -> &V {
    let found = element.style.iter().rev().find(|d| d.property == property);
    &found
        .unwrap_or_else(|| panic!("{} has no {property:?}", element.id))
        .value
}

fn size(element: &Element) -> (f64, f64) {
    let dp = |property| match value(element, property) {
        V::Length {
            value,
            unit: LengthUnit::Dp,
        } => *value,
        other => panic!("{property:?} is {other:?}"),
    };
    (dp(P::Width), dp(P::Height))
}

fn paint(element: &Element) -> &str {
    match value(element, P::Background) {
        V::Color { value, .. } => value,
        other => panic!("the background is {other:?}"),
    }
}

fn texts(node: &Node, found: &mut Vec<String>) {
    if let Node::Text(text) = node {
        found.push(text.id.clone());
    }
    for child in node.children() {
        texts(child, found);
    }
}

/// The names after `prefix` in the conditions of a part tree, and its slots.
fn words(part: &Part, prefix: &str, found: &mut BTreeSet<String>, slots: &mut BTreeSet<String>) {
    let whens = part.when.iter().flat_map(|when| &when.conditions);
    let each = part.only.iter().chain(whens);
    for condition in each.flat_map(|one| condition::alternatives(one)) {
        if let Some(names) = condition.trim_start_matches('!').strip_prefix(prefix) {
            found.extend(names.split('|').map(str::to_owned));
        }
    }
    slots.extend(part.slot.clone().filter(|slot| slot != "item"));
    for inner in &part.parts {
        words(inner, prefix, found, slots);
    }
}

/// The numbers that `part` hands on to the controls it is made of, and the one that turns it.
fn handed_on(part: &Part, found: &mut BTreeSet<String>) {
    let amounts = part.control.iter().flat_map(|used| used.numbers.values());
    found.extend(amounts.flat_map(|amount| match amount {
        Amount::Linear(Linear {
            times: Some(factors),
            ..
        }) => factors.names().to_vec(),
        Amount::Linear(_) | Amount::Fixed(_) => Vec::new(),
    }));
    let turned = part
        .style
        .values()
        .filter_map(|value| value.pointer("/rotate/times")?.as_str());
    found.extend(turned.map(str::to_owned));
    for inner in &part.parts {
        handed_on(inner, found);
    }
}

#[test]
fn every_control_draws_in_every_state_variant_and_scheme() {
    let looks = Looks::built_in().expect("the tables are valid");
    let mut count = 0;
    // One case for each reason, so that a run names everything that is missing.
    let mut missing = BTreeMap::new();
    for look in LOOKS {
        for kind in looks.kinds(look) {
            let chain = Chain::new(looks.chain(look));
            let (_, table) = chain.control(kind).expect("a listed kind");
            let (mut variants, mut sizes) = (BTreeSet::new(), BTreeSet::new());
            let mut slots = BTreeSet::new();
            let mut conditions = BTreeSet::new();
            words(&table.root, "", &mut conditions, &mut slots);
            words(&table.root, "variant:", &mut variants, &mut slots);
            words(&table.root, "size:", &mut sizes, &mut slots);
            let mut held = BTreeSet::new();
            words(&table.root, "has:", &mut held, &mut slots);
            // Without these the control has nothing to hand on, so every case gives them.
            let mut needed = BTreeSet::new();
            handed_on(&table.root, &mut needed);
            let slots: Vec<&str> = slots.iter().map(String::as_str).collect();
            let mut cases = vec![json!({})];
            // A state that no condition names draws what the plain control draws.
            let states = STATES.iter().map(|state| json!(state));
            cases.extend(
                states
                    .filter(|state| conditions.contains(state.as_str().unwrap_or_default()))
                    .map(|state| json!({ "state": [state] })),
            );
            cases.push(json!({ "state": ["disabled", "checked", "selected"] }));
            cases.extend(variants.iter().map(|name| json!({ "variant": name })));
            cases.extend(sizes.iter().map(|name| json!({ "size": name })));
            // Every number that a part asks for, with each variant. The days of the next month
            // also need its first weekday.
            let given: Map<String, Value> = held
                .iter()
                .map(String::as_str)
                .chain(["next-firstWeekday"])
                .map(|name| (name.to_owned(), json!(1)))
                .collect();
            let named = variants.iter().map(|name| json!(name));
            cases.extend(
                std::iter::once(Value::Null)
                    .chain(named)
                    .map(|variant| json!({ "variant": variant, "numbers": given })),
            );
            for case in cases {
                for (scheme, slots) in [(ColorScheme::Light, &slots[..]), (ColorScheme::Dark, &[])]
                {
                    let mut control = case.clone();
                    control["kind"] = json!(kind);
                    control["look"] = json!(look);
                    let mut numbers =
                        json!({ "value": 1, "count": 3, "index": 1, "maximum": 2, "days": 31 });
                    for name in &needed {
                        if numbers[name].is_null() {
                            numbers[name] = json!(1);
                        }
                    }
                    for (name, value) in case["numbers"].as_object().into_iter().flatten() {
                        if numbers[name].is_null() {
                            numbers[name] = value.clone();
                        }
                    }
                    control["numbers"] = numbers;
                    let mut model = model(control, slots, json!([]));
                    expand(&mut model, scheme)
                        .unwrap_or_else(|error| panic!("{look} {kind} {case}: {error}"));
                    validate(&model)
                        .unwrap_or_else(|errors| panic!("{look} {kind} {case}: {errors:?}"));
                    let first = root(&model).children.first();
                    if let Some(Node::Placeholder(undrawn)) = first {
                        missing.insert(format!("{look} {kind}: {}", undrawn.reason), case.clone());
                    }
                    count += 1;
                }
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
    assert!(count > 1000, "{count} pictures");
}

/// A disabled slider thumb is the disabled color laid over the surface, opaque: Flutter
/// 3.50.4 draws #a8a3aa on the light surface #fef7ff (rules/controls/measured/flutter.v1.json).
#[test]
fn a_color_laid_over_another_is_opaque() {
    let slider = drawn(
        json!({ "kind": "slider", "look": "flutter", "state": ["disabled"], "numbers": { "value": 0.25 } }),
        &[],
    );
    assert_eq!(paint(part(root(&slider), "handle")), "#a8a3aa");
}

/// The numbers of the official pages the tables name.
#[test]
fn a_color_of_the_app_can_lose_its_opacity() {
    let look = json!({ "schemaVersion": 1, "look": "test", "sources": { "own": "this test" },
        "colors": { "chosen": { "light": "#000000", "dark": "#000000", "author": "accentColor", "source": "own" } },
        "controls": { "badge": { "source": "own", "root": { "style": { "background": "$chosen/opaque", "color": "$chosen/opaque/0.25" } } } } });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let half = json!([{ "property": "accentColor", "value": { "kind": "color", "value": "#ff401380" },
        "from": { "syntax": "inline", "text": "app", "location": location() } }]);
    let mut badge = model(json!({ "kind": "badge", "look": "test" }), &[], half);
    expand_with(&mut badge, &looks, ColorScheme::Light).expect("the look is read");
    assert_eq!(paint(root(&badge)), "#ff4013");
    assert_eq!(
        value(root(&badge), P::Color),
        &V::Color {
            value: "#ff401340".to_owned(),
            css: None
        }
    );
}

#[test]
fn switches_have_the_published_sizes_and_colors() {
    let switch = |look: &str, on: bool| {
        let state: &[&str] = if on { &["checked"] } else { &[] };
        drawn(
            json!({ "kind": "switch", "look": look, "state": state }),
            &[],
        )
    };
    // m3.material.io, Switch, Specs: track 52 x 32, handle 16 off and 24 on, primary #6750A4.
    let on = switch("material3", true);
    assert_eq!(size(part(root(&on), "track")), (52.0, 32.0));
    assert_eq!(size(part(root(&on), "handle")), (24.0, 24.0));
    assert_eq!(paint(part(root(&on), "track")), "#6750a4");
    assert_eq!(
        size(part(root(&switch("material3", false)), "handle")),
        (16.0, 16.0)
    );
    // WinUI theme resources: ToggleSwitch track 40 x 20, knob 12.
    let on = switch("winui", true);
    assert_eq!(size(part(root(&on), "track")), (40.0, 20.0));
    assert_eq!(size(part(root(&on), "knob")), (12.0, 12.0));
    // Flutter API docs, CupertinoSwitch: track 51 x 31; systemGreen is #34C759.
    let on = switch("cupertino", true);
    assert_eq!(size(part(root(&on), "track")), (51.0, 31.0));
    assert_eq!(size(part(root(&on), "thumb")), (28.0, 28.0));
    assert_eq!(paint(part(root(&on), "track")), "#34c759");
    // The GTK reference host, libadwaita 1.10: 46 x 26.
    assert_eq!(size(root(&switch("adwaita", true))), (46.0, 26.0));
    // AOSP switch drawables: the thumb is 20 wide on a track 14 high.
    assert_eq!(
        size(part(root(&switch("android-views", true)), "thumb")),
        (20.0, 20.0)
    );
}

#[test]
fn a_color_chooser_marks_the_color_the_app_chose() {
    let marks = |style: Value| {
        let chooser = json!({ "kind": "color-picker", "look": "adwaita" });
        let mut model = model(chooser, &[], style);
        expand(&mut model, ColorScheme::Light).expect("the chooser is drawn");
        let mut found = Vec::new();
        named(root(&model), "chosen", &mut found);
        let mut own = Vec::new();
        named(root(&model), "picked", &mut own);
        (found.len(), own.len())
    };
    let accent = |color: &str| {
        json!([{ "property": "accentColor", "value": { "kind": "color", "value": color },
                 "from": { "syntax": "inline", "text": "app", "location": location() } }])
    };
    assert_eq!(marks(json!([])), (0, 0));
    // A color of the palette is marked in its place, another one beside the palette.
    assert_eq!(marks(accent("#3584e4")), (1, 0));
    assert_eq!(marks(accent("#123456")), (1, 1));
}

#[test]
fn numbers_place_the_parts() {
    // Half of the range from 10 to 30.
    let ring = json!({ "kind": "progress-bar", "look": "winui",
                       "numbers": { "minimum": 10, "maximum": 30, "value": 20 } });
    let text = serde_json::to_string(root(&drawn(ring, &[]))).expect("json");
    assert!(
        text.contains(r#"{"kind":"length","value":50,"unit":"percent"}"#),
        "{text}"
    );
}

#[test]
fn a_part_with_a_place_stands_there_among_its_siblings() {
    let columns = |numbers: Value| {
        let picker = json!({ "kind": "date-picker", "look": "cupertino", "numbers": numbers });
        let element = drawn(picker, &["month", "day", "year"]);
        let ids = root(&element).children.iter().map(Node::id);
        ids.map(|id| id.rsplit(['-', '/']).next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    // The marks of the chosen row lie over the columns.
    let usual = columns(json!({}));
    assert_eq!(usual, ["month", "day", "year", "overlay"]);
    let year_first = json!({ "year-at": 0, "month-at": 1, "day-at": 2 });
    assert_eq!(columns(year_first), ["year", "month", "day", "overlay"]);
}

/// The ids of the parts whose own name is `name`, in the order they are drawn.
fn named<'a>(element: &'a Element, name: &str, found: &mut Vec<&'a Element>) {
    for child in &element.children {
        if let Node::Element(child) = child {
            let last = child.id.rsplit('/').next().unwrap_or_default();
            if last.split(['-', '.']).any(|part| part == name) {
                found.push(child);
            }
            named(child, name, found);
        }
    }
}

#[test]
fn a_range_of_days_is_a_bar_that_ends_in_the_middle_of_its_first_and_last_day() {
    let picker = |numbers: Value| {
        drawn(
            json!({ "kind": "date-picker", "look": "compose", "variant": "range", "numbers": numbers }),
            &["month"],
        )
    };
    // January 2025 starts on a Wednesday. The range is from the 10th to the 16th.
    let model =
        picker(json!({ "days": 31.0, "firstWeekday": 3.0, "index": 9.0, "range-end": 15.0 }));
    let mut days = Vec::new();
    named(root(&model), "bar", &mut days);
    assert_eq!(days.len(), 7);
    let half = V::Length {
        value: 50.0,
        unit: LengthUnit::Percent,
    };
    let none = V::Length {
        value: 0.0,
        unit: LengthUnit::Dp,
    };
    let sides: Vec<(&V, &V)> = days
        .iter()
        .map(|day| (value(day, P::Left), value(day, P::Right)))
        .collect();
    assert_eq!(sides[0], (&half, &none), "the first day, a Friday");
    assert_eq!(sides[3], (&none, &none), "a day inside the range");
    assert_eq!(sides[6], (&none, &half), "the last day");
    // A Saturday ends its week, so the bar goes on to the edge of the calendar.
    assert_eq!(sides[1].0, &none);
    assert!(matches!(sides[1].1, V::LengthExpression { .. }));
    assert!(matches!(sides[2].0, V::LengthExpression { .. }));

    let one = picker(json!({ "days": 31.0, "firstWeekday": 3.0, "index": 9.0 }));
    let mut bars = Vec::new();
    named(root(&one), "bar", &mut bars);
    assert!(bars.is_empty(), "one day is no range");
}

#[test]
fn a_control_that_is_one_of_several_takes_the_corners_of_its_place() {
    let corner = |index: f64| {
        let model = drawn(
            json!({ "kind": "list-row", "look": "compose", "variant": "segmented",
                    "numbers": { "index": index, "count": 3.0 } }),
            &["title"],
        );
        let row = root(&model);
        (
            value(row, P::BorderTopLeftRadius).clone(),
            value(row, P::BorderBottomLeftRadius).clone(),
        )
    };
    let (first, middle, last) = (corner(0.0), corner(1.0), corner(2.0));
    assert_eq!(first.1, middle.0);
    assert_eq!(middle.0, middle.1);
    assert_eq!(last.0, middle.0);
    assert_eq!(first.0, last.1);
    assert_ne!(first.0, middle.0);
}

#[test]
fn a_loading_indicator_is_between_its_two_shapes() {
    let shape = |number: f64| {
        let model = drawn(
            json!({ "kind": "progress-ring", "look": "compose", "variant": "morphing",
                    "numbers": { "value": number } }),
            &[],
        );
        let shape = part(root(&model), "shape");
        let Some(Node::Element(svg)) = shape.children.first() else {
            panic!("the shape has no drawing");
        };
        let Some(Node::Element(path)) = svg.children.first() else {
            panic!("the drawing has no path");
        };
        path.props["d"].clone()
    };
    assert_ne!(shape(0.0), shape(0.5));
    assert_ne!(shape(0.5), shape(1.0));
}

/// A look of its own whose control repeats a part five times and names what each one is.
fn repeated(numbers: Value) -> SourceModel {
    let mark = |name: &str| json!({ "name": name, "only": [name] });
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" }, "colors": {},
        "controls": { "page-indicator": { "source": "own", "root": {
            "name": "root",
            "style": { "width": { "percent": 100, "plus": -16 } },
            "parts": [{ "name": "part", "repeat": 5, "parts": [
                mark("current"), mark("current:depth"), mark("before:depth"), mark("after:depth"),
            ] }],
        } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let control = json!({ "kind": "page-indicator", "look": "test", "numbers": numbers });
    let mut model = model(control, &[], json!([]));
    expand_with(&mut model, &looks, ColorScheme::Light).expect("the control is drawn");
    model
}

#[test]
fn a_repeated_part_knows_where_the_numbers_of_its_control_stand() {
    let named = |numbers: Value, name: &str| -> Vec<usize> {
        let model = repeated(numbers);
        let holds = |part: &Node| {
            let Node::Element(part) = part else {
                return false;
            };
            part.children.iter().any(|child| child.id().ends_with(name))
        };
        let parts = root(&model).children.iter().enumerate();
        parts
            .filter(|(_, part)| holds(part))
            .map(|(at, _)| at)
            .collect()
    };
    let numbers = json!({ "depth": 3, "index": 1, "index-2": 4 });
    assert_eq!(named(numbers.clone(), "current"), [1, 4]);
    assert_eq!(named(numbers.clone(), "current:depth"), [3]);
    assert_eq!(named(numbers.clone(), "before:depth"), [0, 1, 2]);
    assert_eq!(named(numbers, "after:depth"), [4]);
    // Without the number no part stands anywhere to it.
    assert_eq!(named(json!({ "index": 0 }), "before:depth"), [0; 0]);
}

#[test]
fn a_length_without_a_number_is_a_share_of_the_parent() {
    let model = repeated(json!({}));
    let text = serde_json::to_string(root(&model)).expect("json");
    assert!(
        text.contains(r#""value":100,"unit":"percent""#)
            && text.contains(r#""value":-16,"unit":"dp""#),
        "{text}"
    );
}

#[test]
fn drawing_twice_changes_nothing_and_keeps_the_content() {
    let control = json!({ "kind": "button", "look": "material3", "variant": "filled" });
    let mut once = drawn(control, &["icon", "content"]);
    let mut found = Vec::new();
    texts(&once.components[0].root, &mut found);
    assert_eq!(found, ["icon", "content"]);
    let before = once.clone();
    expand(&mut once, ColorScheme::Dark).expect("nothing to draw");
    assert_eq!(once, before);
}

#[test]
fn the_own_declarations_of_the_app_win() {
    let color = |property: &str, value: &str| {
        json!({ "property": property, "value": { "kind": "color", "value": value },
                "from": { "syntax": "inline", "text": "own", "location": location() } })
    };
    let own = json!([
        color("background", "#ff0000"),
        color("accentColor", "#0000ff")
    ]);
    let mut button = model(
        json!({ "kind": "button", "look": "material3", "variant": "filled" }),
        &["content"],
        own.clone(),
    );
    expand(&mut button, ColorScheme::Light).expect("the control is drawn");
    assert_eq!(paint(root(&button)), "#ff0000");
    // An accent color replaces the token of the look inside the parts.
    let mut switch = model(
        json!({ "kind": "switch", "look": "winui", "state": ["checked"] }),
        &[],
        own,
    );
    expand(&mut switch, ColorScheme::Light).expect("the control is drawn");
    assert_eq!(paint(part(root(&switch), "track")), "#0000ff");
}

/// `UISlider.TrackConfiguration.neutralValue`: the track fills between this value and the thumb,
/// on whichever side the thumb is (rules/controls/measured/uikit.v1.json).
#[test]
fn a_slider_fills_from_its_neutral_value() {
    let fills = |value: f64| {
        let mut slider = model(
            json!({ "kind": "slider", "look": "uikit",
                    "numbers": { "minimum": 0, "maximum": 10, "neutral": 6, "value": value } }),
            &[],
            json!([]),
        );
        expand(&mut slider, ColorScheme::Light).expect("the control is drawn");
        let space = part(part(root(&slider), "rail"), "space");
        let ids: Vec<&str> = space.children.iter().map(Node::id).collect();
        ["fill", "fill-before", "fill-after"]
            .map(|name| ids.iter().any(|id| id.ends_with(&format!("-{name}"))))
    };
    assert_eq!(fills(3.0), [false, true, false]);
    assert_eq!(fills(8.0), [false, false, true]);
}

/// Compose draws `TextField(Modifier.width(160.dp))` 160 dp wide although its own minimum,
/// `TextFieldDefaults.MinWidth`, is 280 dp (rules/controls/measured/compose.v1.json): a side the
/// app fixes drops the look's minimum of it, and a size that fits the content keeps it.
#[test]
fn a_size_the_app_fixes_wins_over_the_minimum_of_the_look() {
    let width = |value: Value| {
        json!([{ "property": "width", "value": value,
                 "from": { "syntax": "inline", "text": "own", "location": location() } }])
    };
    let field = |style: Value| {
        let mut field = model(
            json!({ "kind": "text-field", "look": "material3" }),
            &["placeholder"],
            style,
        );
        expand(&mut field, ColorScheme::Light).expect("the control is drawn");
        root(&field)
            .style
            .iter()
            .any(|declaration| declaration.property == P::MinWidth)
    };
    assert!(!field(width(
        json!({ "kind": "length", "value": 160, "unit": "dp" })
    )));
    assert!(field(width(json!({ "kind": "keyword", "value": "fit" }))));
    assert!(field(json!([])));
}

#[test]
fn what_cannot_be_drawn_is_named() {
    let open = |model: &SourceModel| {
        let control = root(model).control.as_ref().expect("a control");
        control.open.clone().expect("a drawn control")
    };
    let unknown = drawn(
        json!({ "kind": "teleporter", "look": "winui" }),
        &["content"],
    );
    assert_eq!(
        open(&unknown),
        ["The look winui has no published description of a teleporter"]
    );
    assert!(matches!(
        &root(&unknown).children[..],
        [Node::Placeholder(_), Node::Text(_)]
    ));
    // A look needs a number that the app does not state.
    let month = json!({ "kind": "calendar", "look": "material3" });
    assert_eq!(
        open(&drawn(month, &["month"])),
        ["calendar has no number days"]
    );
    // A variant that the look does not tell from the others is no silent plain button.
    let button = json!({ "kind": "button", "look": "winui", "variant": "sparkling" });
    assert_eq!(
        open(&drawn(button, &["content"])),
        ["The look does not describe the variant sparkling"]
    );
    let field = json!({ "kind": "text-field", "look": "cupertino", "variant": "rounded" });
    let described = open(&drawn(field, &["text"]));
    assert!(described.iter().all(|note| !note.contains("variant")));
    // Content without a place is shown and reported.
    let divider = drawn(
        json!({ "kind": "divider", "look": "material3" }),
        &["badge"],
    );
    assert_eq!(open(&divider), ["The place of badge is not published"]);
    let mut found = Vec::new();
    texts(&divider.components[0].root, &mut found);
    assert_eq!(found, ["badge"]);
}

#[test]
fn every_declaration_names_its_look_and_source() {
    let model = drawn(
        json!({ "kind": "checkbox", "look": "material3" }),
        &["label"],
    );
    let check = |declaration: &StyleDeclaration| {
        assert!(
            declaration
                .from
                .text
                .starts_with("material3/checkbox/target: https://m3.material.io/"),
            "{:?}",
            declaration.from
        );
    };
    root(&model).style.iter().for_each(check);
}

#[test]
fn a_model_without_controls_stays_as_it_is() {
    let mut model = model(json!({ "kind": "x", "look": "x" }), &["content"], json!([]));
    if let Node::Element(element) = &mut model.components[0].root {
        element.control = None;
    }
    let before = model.clone();
    expand(&mut model, ColorScheme::Light).expect("nothing to draw");
    assert_eq!(model, before);
}

#[test]
fn a_broken_table_is_refused() {
    let table = |change: &dyn Fn(&mut Value)| {
        let mut table = json!({ "schemaVersion": 1, "look": "a", "sources": { "page": "https://a" },
            "controls": { "button": { "source": "page", "root": {} } } });
        change(&mut table);
        Looks::parse(&[&table.to_string()]).err()
    };
    assert_eq!(table(&|_| ()), None);
    assert_eq!(
        table(&|table| table["schemaVersion"] = json!(2)),
        Some("a: unknown schema version".to_owned())
    );
    assert_eq!(
        table(&|table| table["extends"] = json!("b")),
        Some("a: extends no known look b".to_owned())
    );
    assert_eq!(
        table(&|table| table["controls"]["button"]["source"] = json!("none")),
        Some("a: none names no page".to_owned())
    );
    assert!(table(&|table| table["controls"]["button"]["colour"] = json!(1)).is_some());
}

#[test]
fn a_quoted_text_holds_the_colors_of_its_tokens() {
    let glass = json!({ "kind": "button", "look": "uikit", "variant": "glass" });
    let mut model = model(glass, &["content"], json!([]));
    expand(&mut model, ColorScheme::Dark).expect("the control is drawn");
    let reflected = value(root(&model), P::SurfaceReflection);
    assert_eq!(*reflected, keyword("\"diffuse #464646\""));
}

#[test]
fn a_look_extends_one_look_and_names_what_it_takes_from_it() {
    let base = json!({ "schemaVersion": 1, "look": "base", "sources": { "page": "https://base" },
        "colors": { "ink": { "light": "#112233", "source": "page" } },
        "controls": {
            "button": { "source": "page", "root": { "style": { "background": "$ink" } } },
            "switch": { "source": "page", "root": {} } } });
    let own = json!({ "schemaVersion": 1, "look": "own", "extends": "base",
        "sources": { "measured": "https://own" },
        "controls": { "switch": { "source": "measured", "root": {} } } });
    let looks = Looks::parse(&[&base.to_string(), &own.to_string()]).expect("valid tables");
    assert_eq!(looks.system("own"), None);
    let open = |kind: &str| {
        let mut model = model(json!({ "kind": kind, "look": "own" }), &[], json!([]));
        expand_with(&mut model, &looks, ColorScheme::Light).expect("drawn");
        root(&model)
            .control
            .as_ref()
            .and_then(|control| control.open.clone())
    };
    assert_eq!(open("switch"), Some(Vec::new()));
    assert_eq!(
        open("button"),
        Some(vec![
            "The color ink comes from the base look; it is not measured for own".to_owned(),
            "The control button comes from the base look; it is not measured for own".to_owned(),
        ])
    );
    let mut chained = base.clone();
    chained["look"] = json!("other");
    let mut middle = base.clone();
    middle["extends"] = json!("other");
    assert_eq!(
        Looks::parse(&[&middle.to_string(), &chained.to_string(), &own.to_string()]).err(),
        Some("own: extends base, which extends another look".to_owned())
    );
}

#[test]
fn a_dialog_shares_the_numbers_it_knows_with_the_calendar_in_it() {
    let days = |numbers: Value| {
        let model = drawn(
            json!({ "kind": "date-picker", "look": "flutter", "numbers": numbers }),
            &["month"],
        );
        let root = root(&model);
        [part(root, "day.0"), part(root, "day.4")].map(|day| {
            let number = part(day, "number");
            number
                .style
                .iter()
                .rev()
                .find(|d| d.property == P::Color)
                .map(|d| d.value.clone())
        })
    };
    let [first, fifth] = days(json!({ "days": 31, "first-enabled": 4 }));
    assert!(first.is_some());
    assert_eq!(fifth, None);
    assert_eq!(days(json!({ "days": 31 })), [None, None]);
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.to_owned(),
    }
}

#[test]
fn a_condition_counts_what_a_slot_holds() {
    let direction = |ids: &[&str]| {
        let mut model = model(
            json!({ "kind": "alert-dialog", "look": "appkit" }),
            ids,
            json!([]),
        );
        let Node::Element(element) = &mut model.components[0].root else {
            panic!("the control is an element");
        };
        let control = element.control.as_mut().expect("a control");
        let actions = ids.iter().map(|id| (*id).to_owned()).collect();
        control.slots = BTreeMap::from([("actions".to_owned(), actions)]);
        expand(&mut model, ColorScheme::Light).expect("the control is drawn");
        value(part(root(&model), "actions"), P::Direction).clone()
    };
    assert_eq!(direction(&["a", "b"]), keyword("row-reverse"));
    assert_eq!(direction(&["a", "b", "c"]), keyword("column"));
}

#[test]
fn segments_take_their_size_and_a_chosen_one_hides_the_lines_beside_it() {
    let names = ["a", "b", "c", "d"];
    let mut model = model(
        json!({ "kind": "segmented-control", "look": "appkit", "size": "mini", "state": ["disabled"] }),
        &names,
        json!([]),
    );
    let Node::Element(element) = &mut model.components[0].root else {
        panic!("the control is an element");
    };
    element.control.as_mut().expect("a control").slots = BTreeMap::new();
    element.children = names
        .iter()
        .map(|name| {
            let state = if *name == "b" {
                json!(["selected"])
            } else {
                json!([])
            };
            serde_json::from_value(
                json!({ "kind": "element", "id": name, "tag": "Segment", "location": location(),
                "control": { "kind": "segment", "look": "appkit", "state": state } }),
            )
            .expect("a segment")
        })
        .collect();
    expand(&mut model, ColorScheme::Light).expect("the control is drawn");
    let lines: Vec<_> = root(&model)
        .children
        .iter()
        .filter_map(|place| match place {
            Node::Element(place) => place.children.first(),
            _ => None,
        })
        .filter_map(|line| match line {
            Node::Element(line) if line.children.is_empty() => Some(paint(line) != "#00000000"),
            _ => None,
        })
        .collect();
    assert_eq!(lines, [false, false, true]);
    let mut sizes = Vec::new();
    for place in &root(&model).children {
        let Node::Element(place) = place else {
            continue;
        };
        let Some(Node::Element(holder)) = place.children.last() else {
            continue;
        };
        let Some(Node::Element(segment)) = holder.children.first() else {
            continue;
        };
        let control = segment.control.as_ref().expect("a segment");
        assert!(control.state.contains(&ControlState::Disabled));
        sizes.push(control.size.clone());
    }
    assert_eq!(sizes, vec![Some("mini".to_owned()); 4]);
}

#[test]
fn a_slider_marks_the_steps_the_app_gives_it_and_no_others() {
    let marks = |numbers: Value| {
        let model = drawn(
            json!({ "kind": "slider", "look": "compose", "numbers": numbers }),
            &[],
        );
        let mut found = Vec::new();
        named(root(&model), "step", &mut found);
        found.len()
    };
    let range = json!({ "value": 5, "minimum": 0, "maximum": 10 });
    assert_eq!(marks(range), 0);
    let stepped = json!({ "value": 5, "minimum": 0, "maximum": 10, "steps": 4 });
    assert_eq!(marks(stepped), 4);
}

/// A gauge drawn from a table of its own, with a picture for its places.
fn drawn_level(root: Value, numbers: Value) -> Element {
    let table = json!({ "schemaVersion": 1, "look": "a", "sources": { "page": "https://a" },
        "controls": { "gauge": { "source": "page", "root": root } } });
    let looks = Looks::parse(&[&table.to_string()]).expect("a table");
    let mut element: Element = serde_json::from_value(json!({
        "id": "level", "tag": "Level", "location": location(),
        "control": { "kind": "gauge", "look": "a", "numbers": numbers, "slots": { "icon": ["heart"] } },
        "children": [{ "kind": "text", "id": "heart", "location": location(),
            "parts": [{ "kind": "literal", "value": "♥" }] }]
    }))
    .expect("an element");
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    element
}

#[test]
fn the_bend_of_a_corner_is_a_plain_number() {
    let sheet = drawn_level(
        json!({ "style": { "borderTopLeftRadius": 48, "cornerTopLeftShape": 1.5 } }),
        json!({}),
    );
    assert_eq!(
        value(&sheet, P::CornerTopLeftShape),
        &V::Number { value: 1.5 }
    );
}

#[test]
fn a_level_counts_whole_units_from_its_minimum() {
    let level = drawn_level(
        json!({ "parts": [{ "name": "place", "repeat": "units", "when": [
            { "if": ["reaches:level=1"], "style": { "opacity": 0.5 } },
            { "if": ["reaches:level=0.5", "less:value=maximum"], "style": { "width": 10 } }
        ], "parts": [{ "name": "icon", "slot": "icon", "copies": true }] }] }),
        json!({ "value": 3.6, "minimum": 1, "maximum": 5 }),
    );
    let (mut ids, mut styled) = (Vec::new(), Vec::new());
    for child in &level.children {
        let Node::Element(place) = child else {
            panic!("only places are drawn: {child:?}");
        };
        let has = |property| place.style.iter().any(|one| one.property == property);
        styled.push((has(P::Opacity), has(P::Width)));
        let Some(Node::Element(icon)) = place.children.first() else {
            panic!("the place has a picture");
        };
        ids.extend(icon.children.iter().map(|copy| copy.id().to_owned()));
    }
    let on = [(true, true), (true, true), (false, true), (false, false)];
    assert_eq!(styled, on);
    let unique: BTreeSet<_> = ids.iter().collect();
    assert_eq!((ids.len(), unique.len()), (4, 4));
}

#[test]
fn a_repeated_part_knows_its_row_and_how_far_it_is_from_a_number() {
    let table = json!({ "schemaVersion": 1, "look": "a", "sources": { "page": "https://a" },
        "controls": { "calendar": { "source": "page", "root": { "parts": [{
            "name": "day", "repeat": "days", "text": "{n}", "when": [
                { "if": ["before:first-enabled"], "style": { "opacity": 0.25 } },
                { "if": ["after:last-enabled"], "style": { "opacity": 0.5 } },
                { "if": ["column:firstWeekday/7=0"], "style": { "width": 10 } },
                { "if": ["from:index=-2"], "style": { "height": 4 } }
            ] }] } } } });
    let looks = Looks::parse(&[&table.to_string()]).expect("a table");
    let mut element: Element = serde_json::from_value(json!({
        "id": "month", "tag": "Month", "location": location(),
        "control": { "kind": "calendar", "look": "a", "numbers":
            { "days": 9, "firstWeekday": 5, "index": 3, "first-enabled": 1, "last-enabled": 6 } }
    }))
    .expect("an element");
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let with = |property: P| -> Vec<usize> {
        let has = |node: &Node| match node {
            Node::Element(day) => day.style.iter().any(|one| one.property == property),
            _ => false,
        };
        let days = element.children.iter().enumerate();
        days.filter(|(_, node)| has(node))
            .map(|(day, _)| day)
            .collect()
    };
    assert_eq!(with(P::Opacity), [0, 7, 8]);
    assert_eq!(with(P::Width), [2]);
    assert_eq!(with(P::Height), [1]);
}
