//! Ripples next to the pixels of Flutter's sparkling ink, which
//! tools/check/examples/motion/samples.rs records.

use super::*;
use dui_core::motion::{Moment, sample};
use dui_core::source_model::{Node, SourceModel, StyleProperty};
use serde_json::json;

/// The ink after some of its time.
struct Picture {
    time_ms: f64,
    /// How far the circle has grown.
    grown: f64,
    pixel_ratio: f32,
    /// Red, green and blue times alpha, and alpha.
    pixels: Vec<[u8; 4]>,
}

struct Recorded {
    size: (f32, f32),
    press: (f64, f64),
    pictures: Vec<Picture>,
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn recorded() -> Recorded {
    let text = include_str!("../../../../fixtures/native-motion/flutter-sparkle.json");
    let recorded: Value = serde_json::from_str(text).expect("samples of the Flutter host");
    let pair = |name: &str| (number(&recorded[name][0]), number(&recorded[name][1]));
    let pictures = recorded["samples"].as_array().expect("pictures").iter();
    let pictures = pictures.map(|picture| {
        let text = picture["rgba"].as_str().expect("pixels");
        let bytes = data_url::forgiving_base64::decode_to_vec(text.as_bytes()).expect("base64");
        Picture {
            time_ms: number(&picture["ms"]),
            grown: number(&picture["grown"]),
            pixel_ratio: number(&picture["pixelRatio"]) as f32,
            pixels: bytes.as_chunks().0.to_vec(),
        }
    });
    let (width, height) = pair("size");
    Recorded {
        size: (width as f32, height as f32),
        press: pair("press"),
        pictures: pictures.collect(),
    }
}

/// Two ripples one over the other, each with its opacity: the pixels that are further than
/// `tolerance` of 255 from the picture.
fn different(
    layers: [(Value, f64); 2],
    size: (f32, f32),
    picture: &Picture,
    tolerance: f64,
) -> usize {
    let (width, height) = size;
    let env = RenderEnv::default();
    let layers = layers.map(|(paint, opacity)| {
        let color = sampler(&paint, width, height, &env).expect("a readable ripple");
        (color, opacity)
    });
    let columns = (width * picture.pixel_ratio) as usize;
    let place = |index: usize| (index as f32 + 0.5) / picture.pixel_ratio;
    let is_different = |(index, theirs): &(usize, &[u8; 4])| {
        let (x, y) = (place(index % columns), place(index / columns));
        let ours = layers.iter().fold([0.0; 4], |under, (color, opacity)| {
            let [red, green, blue, alpha] = color(x, y).map(f64::from);
            let over = premultiplied([red, green, blue, alpha], *opacity);
            [0, 1, 2, 3].map(|channel| under[channel] * (1.0 - over[3]) + over[channel])
        });
        let off = |channel: usize| (255.0 * ours[channel] - f64::from(theirs[channel])).abs();
        (0..4).any(|channel| off(channel) > tolerance)
    };
    picture
        .pixels
        .iter()
        .enumerate()
        .filter(is_different)
        .count()
}

/// Comes, stays and goes in times that count by their weights.
fn shown(weights: [f64; 3], share: f64) -> f64 {
    let at = share * weights.iter().sum::<f64>();
    let going = (at - weights[0] - weights[1]) / weights[2];
    (at / weights[0]).min(1.0 - going).clamp(0.0, 1.0)
}

#[test]
fn every_pixel_is_that_of_flutters_sparkling_ink() {
    let Recorded {
        size,
        press,
        pictures,
    } = recorded();
    let full = 2.3 * f64::from(size.0.hypot(size.1)) / 2.0;
    for picture in &pictures {
        let away = 1.0 - (2.0 * picture.grown).min(1.0);
        let place = |offset: f64| {
            let offset = json!({"value": offset * away, "unit": "px"});
            json!({"alignment": 0.5, "offset": offset})
        };
        let ripple = json!({
            "kind": "ripple", "center": {"x": place(press.0), "y": place(press.1)},
            "radius": {"value": full * picture.grown, "unit": "px"}, "softness": 1,
        });
        let (mut circle, mut glitter) = (ripple.clone(), ripple);
        circle["color"] = json!("#3366cc99");
        glitter["glitter"] = json!({
            "color": "#ffffff", "strength": 0.55, "scattered": true, "density": 0.05,
            "thickness": {"value": full * 0.05, "unit": "px"},
            "grain": {"value": 2.1, "unit": "px"}, "phase": 1337.0 + picture.grown,
        });
        let share = picture.time_ms / 617.0;
        let layers = [
            (circle, shown([13.0, 27.0, 60.0], share)),
            (glitter, shown([13.0, 27.0, 50.0], share)),
        ];
        assert_eq!(
            different(layers, size, picture, 1.0),
            0,
            "{}",
            picture.time_ms
        );
    }
}

/// The control with the nodes and animations that the converter writes for the ink.
fn converted() -> SourceModel {
    let text = include_str!("../../../../fixtures/native-motion/frames.json");
    let rows: Vec<Value> = serde_json::from_str(text).expect("converted animations");
    let row = rows
        .iter()
        .find(|row| row["name"] == "the sparkling ink of Flutter")
        .expect("the ink");
    let location = json!({"file": "a", "line": 1, "column": 1, "start": 0, "end": 6});
    let from = json!({"syntax": "modifier", "text": "sample", "location": location});
    let element = |id: &Value, style: &Value, children: &[Value]| {
        let entries = style.as_array().into_iter().flatten();
        let style: Vec<_> = entries
            .map(|entry| json!({"property": entry["property"], "value": entry["value"], "from": from}))
            .collect();
        json!({"kind": "element", "id": id, "tag": "div", "style": style, "children": children, "location": location})
    };
    let parts = row["parts"].as_array().expect("parts").iter();
    let parts: Vec<_> = parts
        .map(|part| element(&part["id"], &part["style"], &[]))
        .collect();
    let model = json!({
        "schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a", "language": "css", "sha256": "0".repeat(64)}],
        "components": [{"id": "c", "name": "C", "location": location, "root": element(&json!("card"), &Value::Null, &parts)}],
        "animations": row["animations"],
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

#[test]
fn the_converted_ink_looks_like_flutters_all_the_way() {
    let Recorded { size, pictures, .. } = recorded();
    let model = converted();
    let started = model
        .animations
        .iter()
        .map(|animation| (animation.id.clone(), 0.0));
    let started: std::collections::BTreeMap<_, _> = started.collect();
    for picture in &pictures {
        let moment = Moment {
            time_ms: picture.time_ms,
            started: started.clone(),
            ..Moment::default()
        };
        let sampled = sample(&model, &moment, |_| Default::default());
        let Node::Element(card) = &sampled.model.components[0].root else {
            panic!("the control is an element");
        };
        let value = |part: usize, property: StyleProperty| {
            let Node::Element(part) = &card.children[part] else {
                panic!("a part is an element");
            };
            let entry = part.style.iter().find(|entry| entry.property == property);
            serde_json::to_value(&entry.expect("a style").value).expect("a value")
        };
        let layers = [0, 1].map(|part| {
            let fill = value(part, StyleProperty::FillLayers);
            let opacity = number(&value(part, StyleProperty::Opacity)["value"]);
            (fill["layers"][0]["paint"].clone(), opacity)
        });
        // Flutter stops looking for the point of its curve when it is a thousandth away.
        assert_eq!(
            different(layers, size, picture, 4.0),
            0,
            "{}",
            picture.time_ms
        );
    }
}

#[test]
fn a_circle_without_softness_has_a_hard_edge_and_no_glitter_of_its_own() {
    let paint = json!({
        "kind": "ripple", "softness": 0, "color": "#ff0000",
        "center": {"x": {"alignment": 0.5}, "y": {"alignment": 0.5}},
        "radius": {"value": 50, "unit": "percent"},
    });
    let color = sampler(&paint, 20.0, 20.0, &RenderEnv::default()).expect("a readable ripple");
    assert_eq!(color(1.0, 10.0), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(color(1.0, 1.0)[3], 0.0);
}

#[test]
fn a_value_that_cannot_be_read_is_named() {
    let paint = json!({"kind": "ripple", "color": "red?", "softness": 1});
    assert!(unsupported_reason(&paint, &RenderEnv::default()).is_some());
}
