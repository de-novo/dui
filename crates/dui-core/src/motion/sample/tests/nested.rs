//! Shared elements in each other and in a layout of their own, against what Compose draws
//! half of the way (`sharedNesting` in `fixtures/native-motion/samples.json`).

use super::*;
use crate::source_model::{ClipShape, ClipShapeClip};
use serde::Deserialize;

#[derive(Deserialize)]
struct Row {
    /// The radius of the cut of each element, if it has one.
    outer: Option<f64>,
    inner: Option<f64>,
    /// Where the inner element begins and ends in each of [`LINES`].
    green: Vec<Option<[usize; 2]>>,
}

const LINES: [usize; 8] = [91, 95, 100, 105, 110, 115, 119, 125];

fn square(at: f64, size: f64) -> LaidOutBox {
    LaidOutBox {
        x: at,
        y: at,
        width: size,
        height: size,
    }
}

/// `page` and the `card` in it go 40 to the right and down, both painted over the screen.
fn halfway(outer: Value, inner: Value, page: Vec<Value>, card: Vec<Value>) -> Sample {
    let painted = json!({ "kind": "keyword", "value": "painted" });
    let animations = [("a", "page", outer), ("b", "card", inner)].map(|(id, target, geometry)| {
        let tracks = json!([track("topLayer", painted.clone(), painted.clone())]);
        let mut item = animation(id, json!({ "geometry": geometry, "tracks": tracks }));
        item["target"] = json!(target);
        item
    });
    let mut model = screen(card, animations.into());
    let Node::Element(element) = &mut model.components[0].root else {
        panic!("an element");
    };
    element.style = serde_json::from_value(json!(page)).expect("a style");
    let change = |from: f64, size: f64| BoxChange {
        from: square(from, size),
        to: square(from + 40.0, size),
    };
    let mut moment = at(500.0);
    moment.boxes = [("page", change(20.0, 80.0)), ("card", change(70.0, 40.0))]
        .map(|(id, change)| (id.to_owned(), change))
        .into();
    sample(&model, &moment)
}

/// Whether a clip of a box at `at` with `size` leaves the point.
fn shows(clip: &ClipShapeClip, at: f64, size: f64, point: (f64, f64)) -> bool {
    let ClipShape::Inset(shape) = &clip.shape else {
        panic!("an inset");
    };
    let shape = serde_json::to_value(&shape.inset).expect("json");
    let px = |value: &Value| value["value"].as_f64().expect("pixels");
    let side = |name: &str| px(&shape[name]);
    let radius = shape
        .get("round")
        .map_or(0.0, |round| px(&round["topLeft"]["x"]));
    let along = |value: f64, start: f64, end: f64| {
        let (low, high) = (at + start, at + size - end);
        let inside = value >= low && value <= high;
        let past = (low + radius - value).max(value - high + radius).max(0.0);
        (inside, past)
    };
    let (across, x) = along(point.0, side("left"), side("right"));
    let (down, y) = along(point.1, side("top"), side("bottom"));
    across && down && x.hypot(y) <= radius
}

#[test]
fn an_element_in_a_moving_one_is_cut_like_it_unless_it_has_a_cut_of_its_own() {
    let samples: Value = serde_json::from_str(include_str!(
        "../../../../../../fixtures/native-motion/samples.json"
    ))
    .expect("fixture");
    let rows: Vec<Row> =
        serde_json::from_value(samples["compose"]["sharedNesting"]["elements"].clone())
            .expect("rows");
    assert_eq!(rows.len(), 4);
    for row in rows {
        let own = |radius: Option<f64>| match radius {
            Some(radius) => {
                let radii = vec![json!({ "value": radius, "unit": "px" }); 4];
                json!({ "changes": "both", "clip": true, "clipRadii": radii })
            }
            None => json!({ "changes": "both" }),
        };
        let mut inner = own(row.inner);
        if row.inner.is_none() {
            inner["clipWithin"] = json!("page");
        }
        let sample = halfway(own(row.outer), inner, Vec::new(), Vec::new());
        assert_eq!(sample.notes, []);
        let clips = match card_style(&sample, StyleProperty::ClipShape) {
            Some(StyleValue::ClipShape { clips }) => clips,
            _ => Vec::new(),
        };
        let whole = |x: usize, y: usize| {
            let corners = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            corners.iter().all(|(x, y)| {
                let point = (*x as f64, *y as f64);
                clips.iter().all(|clip| shows(clip, 90.0, 40.0, point))
            })
        };
        for (line, expected) in LINES.into_iter().zip(&row.green) {
            let green: Vec<usize> = (90..130).filter(|x| whole(*x, line)).collect();
            let ends = green
                .first()
                .zip(green.last())
                .map(|(from, to)| [*from, *to]);
            assert_eq!(
                ends, *expected,
                "{:?} in {:?}, line {line}",
                row.inner, row.outer
            );
        }
    }
}

#[test]
fn a_cut_from_outside_joins_the_clip_of_the_node_and_needs_an_unturned_one() {
    let clip = json!({ "changes": "both", "clip": true });
    let within = json!({ "changes": "both", "clipWithin": "page" });
    let circle = json!({ "kind": "clipShape", "clips": [
        { "shape": { "circle": { "radius": { "value": 5, "unit": "px" } } } }
    ] });
    let own = vec![declaration("clipShape", circle)];
    let sample = halfway(clip.clone(), within.clone(), Vec::new(), own);
    let Some(StyleValue::ClipShape { clips }) = card_style(&sample, StyleProperty::ClipShape)
    else {
        panic!("clips");
    };
    assert_eq!(clips.len(), 2);
    let turned = json!({ "kind": "transforms", "operations": [{ "rotate": { "degrees": 45 } }] });
    let sample = halfway(
        clip,
        within,
        Vec::new(),
        vec![declaration("transform", turned)],
    );
    assert_eq!(card_style(&sample, StyleProperty::ClipShape), None);
    assert!(matches!(sample.notes[0].kind, MotionNoteKind::Open(_)));
}

#[test]
fn a_painted_node_moves_with_the_box_it_is_painted_over() {
    let geometry = json!({ "changes": "both" });
    let scope = json!({ "kind": "keyword", "value": "painted" });
    for (page, expected) in [
        (Vec::new(), -20.0),
        // The layout of the overlay is itself 20 before its final place.
        (vec![declaration("topLayerScope", scope)], 0.0),
    ] {
        let sample = halfway(geometry.clone(), geometry.clone(), page, Vec::new());
        let moved = card_style(&sample, StyleProperty::Transform);
        let moved = serde_json::to_value(moved).expect("json");
        let x = moved["operations"][0]["translate"]["x"]["value"].as_f64();
        assert_eq!(x.unwrap_or(0.0), expected);
    }
}
