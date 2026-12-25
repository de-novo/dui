//! Rows know their neighbours, and take from their table what holds for all of them.
use super::*;
use crate::source_model::{ControlState, Element, Node, StyleProperty as P, StyleValue};
use serde_json::{Value, json};

fn location() -> Value {
    json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 1 })
}

fn row(id: &str, state: Value) -> Value {
    json!({ "kind": "element", "id": id, "tag": "Row", "location": location(),
            "control": { "kind": "row", "look": "a", "state": state } })
}

fn table(rows: &[Value], root: Value, hands: Value) -> (Element, Looks) {
    let look = json!({ "schemaVersion": 1, "look": "a", "sources": { "page": "https://a" },
        "controls": { "table": { "source": "page", "hands": hands, "root": root } } });
    let looks = Looks::parse(&[&look.to_string()]).expect("a table");
    let element = serde_json::from_value(json!({
        "id": "table", "tag": "Table", "location": location(), "children": rows,
        "control": { "kind": "table", "look": "a", "numbers": { "lines": 1 } }
    }));
    (element.expect("an element"), looks)
}

fn has(node: &Node, property: P) -> bool {
    let Node::Element(place) = node else {
        return false;
    };
    place.style.iter().any(|one| one.property == property)
}

#[test]
fn a_row_knows_the_chosen_ones_beside_it_and_whether_it_is_odd() {
    let chosen = json!(["selected"]);
    let rows = [
        row("one", json!([])),
        row("two", chosen.clone()),
        row("three", chosen),
    ];
    let root = json!({ "parts": [
        { "name": "row", "repeat": "slot:content", "when": [
            { "if": ["next:selected"], "style": { "opacity": 0.5 } },
            { "if": ["odd", "item:row", "!item:other"], "style": { "width": 10 } }
        ], "parts": [{ "name": "item", "slot": "item" }] },
        { "name": "rest", "only": ["odd:content"], "style": { "height": 1 } }
    ] });
    let (mut element, looks) = table(&rows, root, json!([]));
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let found: Vec<_> = element
        .children
        .iter()
        .map(|place| (has(place, P::Opacity), has(place, P::Width)))
        .collect();
    let rest = (false, false);
    assert_eq!(found, [(true, false), (true, true), (false, false), rest]);
}

#[test]
fn a_number_reaches_a_control_inside_a_plain_view() {
    let cell = json!({ "kind": "element", "id": "cell", "tag": "Cell", "location": location(),
        "children": [row("label", json!([]))] });
    let (mut element, looks) = table(&[cell], json!({}), json!(["number:lines", "selected"]));
    super::hands::hand_down(&mut element, &looks).expect("a number to hand down");
    let Some(Node::Element(cell)) = element.children.first() else {
        panic!("the cell is an element");
    };
    let Some(Node::Element(label)) = cell.children.first() else {
        panic!("the label is an element");
    };
    let label = label.control.as_ref().expect("a control");
    assert_eq!(label.numbers.get("lines"), Some(&1.0));
    assert!(label.state.is_empty());
}

#[test]
fn a_table_hands_its_numbers_to_the_rows() {
    let rows = [row("one", json!([]))];
    let (mut element, looks) = table(
        &rows,
        json!({}),
        json!(["number:lines", "number:absent", "number:barred=1"]),
    );
    super::hands::hand_down(&mut element, &looks).expect("a number to hand down");
    let Some(Node::Element(row)) = element.children.first() else {
        panic!("the row is an element");
    };
    let numbers = &row.control.as_ref().expect("a row").numbers;
    assert_eq!(numbers.get("lines"), Some(&1.0));
    assert_eq!(numbers.get("barred"), Some(&1.0));
    assert_eq!(numbers.len(), 2);
}

#[test]
fn a_list_hands_some_numbers_down_only_in_some_of_its_variants_and_states() {
    let rows = [row("one", json!([]))];
    let handed = |hands: &str, variant: Option<&str>| {
        let (mut element, looks) = table(&rows, json!({}), json!([hands]));
        let list = element.control.as_mut().expect("a list");
        list.variant = variant.map(str::to_owned);
        list.state.insert(ControlState::Focused);
        super::hands::hand_down(&mut element, &looks).expect("a number to hand down");
        let Some(Node::Element(row)) = element.children.first() else {
            panic!("the row is an element");
        };
        let numbers = &row.control.as_ref().expect("a row").numbers;
        numbers.contains_key("tinted")
    };
    let by_variant = "number:tinted=1 if variant:inset|plain";
    let found = [Some("plain"), Some("sidebar"), None].map(|one| handed(by_variant, one));
    assert_eq!(found, [true, false, false]);
    let by_state = "number:tinted=1 if variant:inset|plain focused";
    assert!(handed(by_state, Some("plain")));
    assert!(!handed(by_state, None));
    assert!(!handed("number:tinted=1 if focused selected", None));
    assert!(handed("number:tinted=1 if !slot:title !selected", None));
    assert!(!handed("number:tinted=1 if slot:title", None));
}

#[test]
fn a_look_cannot_hand_down_what_is_no_number() {
    let (mut element, looks) = table(&[], json!({}), json!(["number:barred=yes"]));
    let handed = super::hands::hand_down(&mut element, &looks);
    assert_eq!(handed, Err("no number in barred=yes".to_owned()));
}

#[test]
fn a_list_hands_its_places_and_the_variant_it_assumes_to_the_rows() {
    let rows = [row("one", json!([])), row("two", json!(["selected"]))];
    let hands = json!(["variant:inset", "first", "last", "before-chosen"]);
    let (mut element, looks) = table(&rows, json!({}), hands);
    super::hands::hand_down(&mut element, &looks).expect("places to hand down");
    let found: Vec<_> = element
        .children
        .iter()
        .map(|row| {
            let Node::Element(row) = row else {
                panic!("the row is an element");
            };
            let control = row.control.as_ref().expect("a row");
            let has = |name| control.numbers.contains_key(name);
            let places = ["first", "last", "before-chosen"].map(has);
            (control.variant.as_deref(), places)
        })
        .collect();
    let inset = Some("inset");
    let places = [[true, false, true], [false, true, false]];
    assert_eq!(found, places.map(|place| (inset, place)));
}

#[test]
fn each_repetition_takes_the_slot_of_its_own_number() {
    let look = json!({ "schemaVersion": 1, "look": "a", "sources": { "page": "https://a" },
        "controls": { "month": { "source": "page", "root": { "parts": [
            { "name": "day", "repeat": "days", "parts": [{ "name": "mark", "slot": "mark-{n}" }] }
        ] } } } });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let mut element: Element = serde_json::from_value(json!({
        "id": "month", "tag": "Month", "location": location(), "children": [row("dot", json!([]))],
        "control": { "kind": "month", "look": "a", "numbers": { "days": 3 },
                     "slots": { "mark-2": ["dot"] } }
    }))
    .expect("an element");
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let holds =
        |node: &Node| serde_json::to_string(node).is_ok_and(|text| text.contains("\"dot\""));
    let found: Vec<_> = element.children.iter().map(holds).collect();
    assert_eq!(found, [false, true, false]);
}

#[test]
fn a_place_knows_the_numbers_of_the_control_in_it() {
    let mut labelled = row("one", json!([]));
    labelled["control"]["numbers"] = json!({ "labelled": 1, "depth": 2 });
    let left = json!({ "times": "item:depth", "dp": 20, "plus": 16 });
    let root = json!({ "parts": [{ "name": "row", "repeat": "slot:content",
        "style": { "left": left }, "when": [
        { "if": ["item:has:labelled"], "style": { "width": 10 } }
    ], "parts": [{ "name": "item", "slot": "item" }] }] });
    let (mut element, looks) = table(&[labelled, row("two", json!([]))], root, json!([]));
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let found: Vec<_> = element
        .children
        .iter()
        .map(|place| has(place, P::Width))
        .collect();
    assert_eq!(found, [true, false]);
    let left = |node: &Node| serde_json::to_string(node).expect("a place");
    assert!(left(&element.children[0]).contains("\"value\":56"));
    assert!(left(&element.children[1]).contains("\"value\":16"));
}

#[test]
fn a_length_grows_with_two_numbers_multiplied() {
    let left = json!({ "times": ["depth", "step"], "plus": 3 });
    let root = json!({ "style": { "left": left } });
    let (mut element, looks) = table(&[], root, json!([]));
    let control = element.control.as_mut().expect("a table");
    control.numbers.insert("depth".to_owned(), 2.0);
    control.numbers.insert("step".to_owned(), 13.0);
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let drawn = serde_json::to_string(&element).expect("a table");
    assert!(drawn.contains("\"value\":29"));
}

#[test]
fn a_look_can_ask_for_a_style_that_the_app_gives_itself() {
    let root = json!({ "when": [
        { "if": ["!styled:fontSize|fontFamily"], "style": { "lineHeight": 12 } }
    ] });
    let line = |own: Value| {
        let (mut element, looks) = table(&[], root.clone(), json!([]));
        element.style = serde_json::from_value(own).expect("a style");
        let missing =
            super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
        assert_eq!(missing, Ok(None));
        has(&Node::Element(element), P::LineHeight)
    };
    let own = json!([{ "property": "fontSize",
        "value": { "kind": "length", "value": 20, "unit": "px" },
        "from": { "syntax": "inline", "text": "font", "location": location() } }]);
    assert!(line(json!([])));
    assert!(!line(own));
}

#[test]
fn a_picture_fills_the_box_of_a_part_in_its_proportions() {
    let picture = |id: &str, style: Value| json!({ "kind": "element", "id": id, "tag": "Image", "location": location(), "style": style });
    let side = |property: &str, value: f64| {
        json!({ "property": property, "value": { "kind": "length", "value": value, "unit": "px" },
                "from": { "syntax": "inline", "text": "a", "location": location() } })
    };
    let pictures = [
        picture("wide", json!([side("width", 32.0), side("height", 16.0)])),
        picture("small", json!([side("width", 8.0), side("height", 12.0)])),
        picture("unknown", json!([side("width", 8.0)])),
    ];
    let root = json!({ "parts": [{ "name": "icon", "slot": "content", "fills": [24, 24] }] });
    let (mut element, looks) = table(&pictures, root, json!([]));
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let Some(Node::Element(icon)) = element.children.first() else {
        panic!("no part");
    };
    let size = |node: &Node| {
        let Node::Element(picture) = node else {
            return Vec::new();
        };
        let length = |side: P| {
            let mut found = picture.style.iter().filter(|one| one.property == side);
            match (found.next().map(|one| &one.value), found.next()) {
                (Some(StyleValue::Length { value, .. }), None) => Some(*value),
                _ => None,
            }
        };
        vec![length(P::Width), length(P::Height)]
    };
    let found: Vec<_> = icon.children.iter().map(size).collect();
    let sizes = [[24.0, 12.0], [16.0, 24.0], [24.0, 24.0]];
    assert_eq!(found, sizes.map(|one| one.map(Some).to_vec()));
    assert!(
        icon.children
            .last()
            .is_some_and(|node| has(node, P::ReplacedContentFit))
    );
}

fn colored(mut one: Value, property: &str, color: &str) -> Value {
    let value = json!({ "kind": "color", "value": color });
    let from = json!({ "syntax": "inline", "text": "a", "location": location() });
    one["style"] = json!([{ "property": property, "value": value, "from": from }]);
    one
}

#[test]
fn a_table_hands_a_style_of_its_own_to_the_rows() {
    let rows = [
        row("one", json!([])),
        colored(row("two", json!([])), "rowDividerColor", "#00ff00"),
    ];
    let (element, looks) = table(&rows, json!({}), json!(["style:rowDividerColor"]));
    let table = serde_json::to_value(element).expect("json");
    let table = colored(table, "rowDividerColor", "#ff0000");
    let mut element = serde_json::from_value(table).expect("an element");
    super::hands::hand_down(&mut element, &looks).expect("a style to hand down");
    let colors: Vec<_> = element
        .children
        .iter()
        .map(|one| {
            let one = serde_json::to_value(one).expect("json");
            let last = one["style"].as_array().and_then(|style| style.last());
            last.map(|one| one["value"]["value"].clone())
        })
        .collect();
    assert_eq!(colors, [Some(json!("#ff0000")), Some(json!("#00ff00"))]);
}

/// The table draws the line under a row in the color that the app gives that row.
#[test]
fn a_table_follows_a_style_of_a_row() {
    let red = colored(row("one", json!([])), "rowDividerColor", "#ff0000");
    let line = json!({ "background": { "author": "item:rowDividerColor", "else": "#112233" } });
    let root = json!({ "parts": [{ "name": "line", "repeat": "slot:content", "style": line }] });
    let (mut element, looks) = table(&[red, row("two", json!([]))], root, json!([]));
    let missing = super::draw::control(&mut element, &looks, ColorScheme::Light, &mut Vec::new());
    assert_eq!(missing, Ok(None));
    let colors: Vec<_> = element
        .children
        .iter()
        .filter_map(|place| {
            let Node::Element(place) = place else {
                return None;
            };
            let mut style = place.style.iter();
            let found = style.find(|one| one.property == P::Background)?;
            serde_json::to_value(&found.value)
                .ok()?
                .get("value")
                .cloned()
        })
        .collect();
    assert_eq!(colors, [json!("#ff0000"), json!("#112233")]);
}
