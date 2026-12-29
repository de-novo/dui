//! A title of a navigation bar on its way to the label of the back button of the next screen, as
//! `crates/dui-native-map/src/motion/native/bars.rs` writes it: its text shrinks while its place in the
//! bar stays, and the way of its own screen does not take it along.

use super::lookahead::{Part, options, screen};
use super::{boxes, sampled};
use crate::archive_text::FontSession;
use dui_core::motion::Moment;
use dui_core::source_model::{Node, StyleProperty, StyleValue, TransformOperation};
use serde_json::{Value, json};

fn bar() -> Part {
    let text = json!({ "id": "text", "style": { "width": 80, "height": 34 }, "children": [] });
    let root = json!({
        "id": "screen", "style": { "width": 300, "height": 300 },
        "children": [{
            "id": "bar", "style": { "direction": "row", "width": 300 },
            "children": [
                { "id": "title", "style": {}, "children": [text] },
                { "id": "next", "style": { "width": 50, "height": 20 }, "children": [] }
            ]
        }]
    });
    serde_json::from_value(root).expect("a screen")
}

/// One second of a straight way.
fn animation(id: &str, target: &str, tracks: Value, geometry: Option<Value>) -> Value {
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    let mut animation = json!({
        "id": id, "target": target, "location": location, "timing": { "durationMs": 1000 },
        "trigger": { "kind": "presence", "phase": "exit" }, "tracks": tracks
    });
    if let Some(geometry) = geometry {
        animation["geometry"] = geometry;
    }
    animation
}

fn track(property: &str, from: Value, to: Value) -> Value {
    json!({ "property": property, "keyframes": [{ "offset": 0, "value": from }, { "offset": 1, "value": to }] })
}

fn moved(x: f64, y: f64) -> Value {
    let px = |value| json!({ "value": value, "unit": "px" });
    json!({ "kind": "transforms", "operations": [{ "translate": { "x": px(x), "y": px(y) } }] })
}

/// The whole move of a node, without those of the nodes around it.
fn own_move(node: &Node, id: &str) -> Option<[f64; 2]> {
    let Node::Element(element) = node else {
        return None;
    };
    if node.id() != id {
        return (element.children.iter()).find_map(|child| own_move(child, id));
    }
    let style = &element.style;
    let transform = style
        .iter()
        .find(|entry| entry.property == StyleProperty::Transform)?;
    let StyleValue::Transforms { operations } = &transform.value else {
        return None;
    };
    let mut sum = [0.0, 0.0];
    for operation in operations {
        let TransformOperation::Translate(by) = operation else {
            return None;
        };
        sum[0] += by.translate.x.value;
        sum[1] += by.translate.y.value;
    }
    Some(sum)
}

#[test]
fn a_title_flies_with_a_shrinking_text_and_leaves_its_place_in_the_bar() {
    let px = |value: f64| json!({ "kind": "length", "value": value, "unit": "px" });
    let word = |value: &str| json!({ "kind": "keyword", "value": value });
    let mut flight = track("transform", moved(0.0, 0.0), moved(40.0, -20.0));
    flight["part"] = json!("translate");
    let above = track("topLayer", word("painted"), word("painted"));
    let holds = json!({ "changes": "both", "holds": true });
    let animations = json!([
        animation(
            "screen",
            "screen",
            json!([track("transform", moved(0.0, 0.0), moved(-100.0, 0.0))]),
            None
        ),
        animation(
            "text",
            "text",
            json!([track("height", px(34.0), px(17.0))]),
            None
        ),
        animation("title", "title", json!([flight, above]), Some(holds)),
    ]);
    let folder = tempfile::tempdir().expect("folder");
    let mut fonts = FontSession::new(folder.path());
    let (model, options) = (screen(&bar(), &animations), options());
    let started = ["screen", "title", "text"].map(|id| (id.to_owned(), 0.0));
    let mut moment = Moment {
        started: started.into(),
        boxes: boxes::changes(&mut fonts, None, &model, &options),
        ..Moment::default()
    };
    for share in [0.0, 0.25, 0.75] {
        moment.time_ms = share * 1000.0;
        let sample = sampled(&mut fonts, &model, &moment, &options);
        assert_eq!(sample.notes, []);
        let laid = boxes::laid_out(&mut fonts, &sample.model, &options);
        let title = &laid["title"];
        assert_eq!([title.width, title.height], [80.0, 34.0], "{share}");
        assert_eq!(laid["next"].x, 80.0, "{share}");
        assert_eq!(laid["text"].height, 34.0 - 17.0 * share, "{share}");
        let root = &sample.model.components[0].root;
        let own = own_move(root, "title").expect("a move");
        assert_eq!(own, [40.0 * share, -20.0 * share], "{share}");
    }
}
