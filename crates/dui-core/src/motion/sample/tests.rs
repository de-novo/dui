use super::*;
use crate::motion::{BoxChange, LaidOutBox};
use serde_json::{Value, json};

/// Every node lies at its final place.
fn sample(model: &SourceModel, moment: &Moment) -> Sample {
    super::sample(model, moment, |_| Places::new())
}

fn location() -> Value {
    json!({ "file": "a.css", "line": 1, "column": 1, "start": 0, "end": 1 })
}

fn declaration(property: &str, value: Value) -> Value {
    json!({
        "property": property,
        "value": value,
        "from": { "syntax": "stylesheet", "text": property, "location": location() }
    })
}

fn px(value: f64) -> Value {
    json!({ "kind": "length", "value": value, "unit": "px" })
}

fn number(value: f64) -> Value {
    json!({ "kind": "number", "value": value })
}

fn moves(x: f64) -> Value {
    json!({ "kind": "transforms", "operations": [
        { "translate": { "x": { "value": x, "unit": "px" }, "y": { "value": 0, "unit": "px" } } }
    ] })
}

/// A box `card` in a box `page`.
fn screen(card: Vec<Value>, animations: Vec<Value>) -> SourceModel {
    let element = |id: &str, style: Vec<Value>, children: Vec<Value>| {
        json!({
            "kind": "element", "id": id, "tag": "div", "style": style,
            "children": children, "location": location()
        })
    };
    let page = element("page", Vec::new(), vec![element("card", card, Vec::new())]);
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a.css", "language": "css", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": location(), "root": page }],
        "animations": animations
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn animation(id: &str, rest: Value) -> Value {
    let mut item = json!({
        "id": id, "target": "card", "location": location(),
        "timing": { "durationMs": 1000, "fill": "both" }
    });
    let (Some(item_map), Value::Object(rest)) = (item.as_object_mut(), rest) else {
        panic!("objects");
    };
    item_map.extend(rest);
    item
}

fn track(property: &str, from: Value, to: Value) -> Value {
    json!({ "property": property, "keyframes": [
        { "offset": 0, "value": from }, { "offset": 1, "value": to }
    ] })
}

fn typed(value: Value) -> StyleValue {
    serde_json::from_value(value).expect("a style value")
}

fn at(time_ms: f64) -> Moment {
    Moment {
        time_ms,
        ..Moment::default()
    }
}

fn card_style(sample: &Sample, property: StyleProperty) -> Option<StyleValue> {
    let page = &sample.model.components[0].root;
    let Node::Element(card) = page.children()[0] else {
        panic!("the card");
    };
    let mut found = card.style.iter().filter(|entry| entry.property == property);
    let value = found.next().map(|entry| entry.value.clone());
    assert!(found.next().is_none(), "one declaration of a property");
    value
}

#[test]
fn values_stand_where_the_time_puts_them() {
    let model = screen(
        vec![declaration("opacity", number(0.2))],
        vec![animation(
            "fade",
            json!({ "tracks": [track("opacity", number(0.0), number(1.0))] }),
        )],
    );
    for (time, value) in [(0.0, 0.0), (250.0, 0.25), (5000.0, 1.0)] {
        let sample = sample(&model, &at(time));
        assert_eq!(sample.notes, []);
        let opacity = card_style(&sample, StyleProperty::Opacity);
        assert_eq!(opacity, Some(typed(number(value))));
        assert!(sample.model.animations.is_empty());
        crate::source_model::validate(&sample.model).expect("a valid model");
    }
}

#[test]
fn later_animations_stand_on_earlier_ones() {
    let left = |from: f64, to: f64| json!([track("left", px(from), px(to))]);
    let model = screen(
        vec![declaration("left", px(5.0))],
        vec![
            animation(
                "a",
                json!({ "order": 2, "composition": "add", "tracks": left(0.0, 10.0) }),
            ),
            animation("b", json!({ "order": 1, "tracks": left(100.0, 200.0) })),
        ],
    );
    let sample = sample(&model, &at(500.0));
    assert_eq!(
        card_style(&sample, StyleProperty::Left),
        Some(typed(px(155.0)))
    );
}

#[test]
fn a_waiting_animation_is_named_and_starts_when_told() {
    let model = screen(
        Vec::new(),
        vec![animation(
            "press",
            json!({ "trigger": { "kind": "gesture" },
                "tracks": [track("opacity", number(0.0), number(1.0))] }),
        )],
    );
    let waiting = sample(&model, &at(500.0));
    assert_eq!(waiting.notes[0].kind, MotionNoteKind::Waiting);
    assert_eq!(card_style(&waiting, StyleProperty::Opacity), None);
    let mut moment = at(500.0);
    moment.started.insert("press".into(), 250.0);
    let started = sample(&model, &moment);
    assert_eq!(started.notes, []);
    assert_eq!(
        card_style(&started, StyleProperty::Opacity),
        Some(typed(number(0.25)))
    );
}

#[test]
fn parts_of_a_transform_move_on_their_own() {
    let part = |part: &str, keyframes: Value, base: Value| json!({ "property": "transform", "part": part, "base": base, "keyframes": keyframes });
    let turned = |degrees: f64| json!({ "kind": "transforms", "operations": [{ "rotate": { "degrees": degrees } }] });
    let ends = |from: Value, to: Value| json!([{ "offset": 0, "value": from }, { "offset": 1, "value": to }]);
    let model = screen(
        Vec::new(),
        vec![
            animation(
                "turn",
                json!({ "tracks": [part("rotate", ends(turned(0.0), turned(360.0)), turned(0.0))] }),
            ),
            animation(
                "walk",
                json!({ "timing": { "durationMs": 2000 },
                    "tracks": [part("translate", ends(moves(0.0), moves(80.0)), moves(0.0))] }),
            ),
        ],
    );
    let sample = sample(&model, &at(500.0));
    let transform = card_style(&sample, StyleProperty::Transform).expect("a transform");
    let transform = serde_json::to_value(transform).expect("json");
    assert_eq!(
        transform["operations"][1]["translate"]["x"]["value"],
        json!(20)
    );
    assert_eq!(transform["operations"][0]["rotate"]["degrees"], json!(180));
}

#[test]
fn a_scroll_timeline_runs_by_its_progress() {
    let model = screen(
        Vec::new(),
        vec![animation(
            "bar",
            json!({ "timing": {}, "timeline": { "kind": "scroll", "axis": "block",
                "range": { "start": 0.5, "end": 1 } },
                "tracks": [track("opacity", number(0.0), number(1.0))] }),
        )],
    );
    let open = sample(&model, &at(0.0));
    assert!(matches!(open.notes[0].kind, MotionNoteKind::Open(_)));
    let along = |progress: f64| {
        let mut moment = at(0.0);
        moment.progress.insert("bar".into(), progress);
        card_style(&sample(&model, &moment), StyleProperty::Opacity)
    };
    assert_eq!(along(0.25), None);
    assert_eq!(along(0.75), Some(typed(number(0.5))));
    assert_eq!(along(1.0), Some(typed(number(1.0))));
}

#[test]
fn less_motion_shows_the_end_or_nothing() {
    let fade = |choice: &str| {
        let item = animation(
            "fade",
            json!({ "reducedMotion": choice,
                "tracks": [track("opacity", number(0.0), number(0.5))] }),
        );
        let mut moment = at(0.0);
        moment.reduced_motion = true;
        let sample = sample(&screen(Vec::new(), vec![item]), &moment);
        card_style(&sample, StyleProperty::Opacity)
    };
    assert_eq!(fade("finish"), Some(typed(number(0.5))));
    assert_eq!(fade("omit"), None);
}

#[test]
fn a_box_moves_and_grows_between_two_layouts() {
    let model = screen(
        Vec::new(),
        vec![animation(
            "place",
            json!({ "geometry": { "changes": "both", "clip": true } }),
        )],
    );
    assert!(matches!(
        sample(&model, &at(0.0)).notes[0].kind,
        MotionNoteKind::Open(_)
    ));
    let laid_out = |x: f64, width: f64| LaidOutBox {
        x,
        y: 0.0,
        width,
        height: 10.0,
    };
    let mut moment = at(250.0);
    let change = BoxChange {
        from: laid_out(0.0, 100.0),
        to: laid_out(40.0, 200.0),
    };
    moment.boxes.insert("card".into(), change);
    let sample = sample(&model, &moment);
    assert_eq!(
        card_style(&sample, StyleProperty::Width),
        Some(typed(px(125.0)))
    );
    assert_eq!(
        card_style(&sample, StyleProperty::Transform),
        Some(typed(moves(-30.0)))
    );
    let clip = json!({ "kind": "keyword", "value": "clip" });
    assert_eq!(
        card_style(&sample, StyleProperty::OverflowX),
        Some(typed(clip))
    );
}

#[test]
fn an_anchored_box_reveals_its_full_content() {
    let model = screen(
        vec![declaration("marginBottom", px(6.0))],
        vec![animation(
            "drawer",
            json!({ "geometry": {
                "changes": "size", "from": { "width": 1, "height": 0 },
                "anchor": { "x": 0, "y": 1 }, "clip": true,
            } }),
        )],
    );
    let full = LaidOutBox {
        x: 0.0,
        y: 0.0,
        width: 80.0,
        height: 40.0,
    };
    let mut moment = at(250.0);
    let change = BoxChange {
        from: full,
        to: full,
    };
    moment.boxes.insert("card".into(), change);
    let sample = sample(&model, &moment);
    // A quarter of the way, 30 of the 40 pixels are still hidden above the bottom part.
    let style = |property| card_style(&sample, property);
    assert_eq!(style(StyleProperty::Height), None);
    assert_eq!(style(StyleProperty::MarginTop), Some(typed(px(-30.0))));
    assert_eq!(style(StyleProperty::MarginBottom), Some(typed(px(6.0))));
    let clip = serde_json::to_value(style(StyleProperty::ClipShape)).expect("a clip");
    assert_eq!(clip["clips"][0]["shape"]["inset"]["top"]["value"], 30.0);
}

#[test]
fn a_target_that_is_not_drawn_is_named() {
    let item = animation(
        "lost",
        json!({ "tracks": [track("opacity", number(0.0), number(1.0))] }),
    );
    let mut model = screen(Vec::new(), vec![item]);
    model.animations[0].target = "gone".into();
    let notes = sample(&model, &at(0.0)).notes;
    assert!(matches!(notes[0].kind, MotionNoteKind::Open(_)));
}

#[test]
fn an_animation_starts_at_its_own_time_and_needs_its_values() {
    let mut late = animation("late", json!({ "startMs": 400 }));
    late["tracks"] = json!([track("opacity", number(0.0), number(1.0))]);
    let sheet = animation("sheet", json!({ "keyframes": "k" }));
    let model = screen(Vec::new(), vec![late, sheet]);
    let at = |time_ms: f64| {
        let sample = sample(&model, &at(time_ms));
        let kinds: Vec<MotionNoteKind> = (sample.notes.iter())
            .map(|note| note.kind.clone())
            .collect();
        (card_style(&sample, StyleProperty::Opacity), kinds)
    };
    let (before, notes) = at(300.0);
    assert_eq!(before, None);
    assert_eq!(notes[0], MotionNoteKind::Waiting);
    assert!(matches!(notes[1], MotionNoteKind::Open(_)));
    assert_eq!(at(650.0).0, Some(typed(number(0.25))));
}

#[test]
fn a_box_on_an_arc_is_drawn_beside_the_straight_line() {
    let boxed = |x: f64, y: f64, width: f64| LaidOutBox {
        x,
        y,
        width,
        height: 40.0,
    };
    let at_middle = |changes: &str| {
        let path = json!({ "curve": { "kind": "quarterEllipse", "bend": "above" } });
        let model = screen(
            Vec::new(),
            vec![animation(
                "arc",
                json!({ "geometry": { "changes": changes, "path": path } }),
            )],
        );
        let mut moment = at(500.0);
        let change = BoxChange {
            from: boxed(0.0, 0.0, 80.0),
            to: boxed(100.0, 100.0, 80.0),
        };
        moment.boxes.insert("card".into(), change);
        let sample = sample(&model, &moment);
        let moved = serde_json::to_value(card_style(&sample, StyleProperty::Transform));
        let axes = moved.expect("a transform")["operations"][0]["translate"].clone();
        let axis = |name: &str| axes[name]["value"].as_f64().expect("a number");
        let width = card_style(&sample, StyleProperty::Width);
        (axis("x"), axis("y"), width)
    };
    // Half of a quarter circle is at 45 degrees; both corners take the same way.
    let part = std::f64::consts::FRAC_1_SQRT_2 * 100.0;
    let (x, y, width) = at_middle("both");
    assert!((x - (part - 100.0)).abs() < 1e-2 && (y + part).abs() < 1e-2);
    let width = serde_json::to_value(width).expect("a width");
    assert!((width["value"].as_f64().expect("a number") - 80.0).abs() < 1e-9);
    let (x, y, width) = at_middle("position");
    assert!((x - (part - 100.0)).abs() < 1e-2 && (y + part).abs() < 1e-2);
    assert_eq!(width, None);
}

#[test]
fn a_node_painted_over_the_screen_does_not_move_with_its_parent() {
    let moving = |id: &str, target: &str, more: serde_json::Value| {
        let mut item = animation(id, json!({ "geometry": { "changes": "both" } }));
        item["target"] = json!(target);
        if let Some(tracks) = more.as_array().filter(|tracks| !tracks.is_empty()) {
            item["tracks"] = json!(tracks);
        }
        item
    };
    let painted = json!({ "kind": "keyword", "value": "painted" });
    for (tracks, expected) in [
        (json!([]), 5.0),
        (json!([track("topLayer", painted.clone(), painted)]), -15.0),
    ] {
        let animations = vec![
            moving("a-page", "page", json!([])),
            moving("b-card", "card", tracks),
        ];
        let model = screen(Vec::new(), animations);
        let mut moment = at(250.0);
        let place = |x: f64| LaidOutBox {
            x,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        let from_to = |from: f64, to: f64| BoxChange {
            from: place(from),
            to: place(to),
        };
        // A quarter of the way the parent is 20 left of its place, and the card 15.
        let boxes = [
            ("page", from_to(0.0, 80.0 / 3.0)),
            ("card", from_to(20.0, 40.0)),
        ];
        moment.boxes = boxes.map(|(id, change)| (id.to_owned(), change)).into();
        let sample = sample(&model, &moment);
        let moved = card_style(&sample, StyleProperty::Transform).expect("a transform");
        let moved = serde_json::to_value(moved).expect("json");
        let x = moved["operations"][0]["translate"]["x"]["value"].as_f64();
        assert!(x.is_some_and(|x| (x - expected).abs() < 1e-9), "{x:?}");
    }
}

mod fading;
mod nested;
