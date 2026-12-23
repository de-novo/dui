//! Views on their way as Android moves them: laid out once, and then only their edges
//! (`changeBounds*` in `fixtures/native-motion/android.json`).

use super::lookahead::{Part, drawn, options, screen};
use super::{boxes, sampled};
use crate::archive_text::FontSession;
use dui_core::motion::{Moment, Sample};
use dui_core::source_model::{ClipShape, Node, StyleProperty, StyleValue};
use serde_json::{Value, json};

/// The host drew the first change with the frame at 40 ms, in half pixels.
const STARTED: f64 = 40.0;
const NEAR: f64 = 0.51;

/// A view with a content as wide as itself, over another view.
fn parts(width: f64, height: f64) -> Part {
    let content = json!({ "id": "content", "style": { "height": 5 }, "children": [] });
    let root = json!({
        "id": "root", "style": { "direction": "column", "width": 200 },
        "children": [
            { "id": "view", "style": { "width": width, "height": height }, "children": [content] },
            { "id": "next", "style": { "width": 50, "height": 20 }, "children": [] }
        ]
    });
    serde_json::from_value(root).expect("a screen")
}

struct Change<'a> {
    fonts: FontSession<'a>,
    sizes: [(f64, f64); 2],
    geometry: Value,
}

impl Change<'_> {
    fn at(&mut self, time: f64) -> (Sample, boxes::Boxes) {
        let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
        let animations = json!([{
            "id": "a", "target": "view", "trigger": { "kind": "change" }, "location": location,
            "timing": { "durationMs": 300, "easing": { "kind": "halfCosine" } },
            "geometry": self.geometry
        }]);
        let [before, after] =
            (self.sizes).map(|(width, height)| screen(&parts(width, height), &animations));
        let options = options();
        let moment = Moment {
            started: [("a".to_owned(), 0.0)].into(),
            boxes: boxes::changes(&mut self.fonts, Some(&before), &after, &options),
            time_ms: time,
            ..Moment::default()
        };
        let sample = sampled(&mut self.fonts, &after, &moment, &options);
        assert_eq!(sample.notes, []);
        let laid = boxes::laid_out(&mut self.fonts, &sample.model, &options);
        (sample, laid)
    }
}

/// How much of the right and the bottom of the view a clip shape value leaves out.
fn left_out(sample: &Sample, property: StyleProperty) -> [f64; 2] {
    let Node::Element(root) = &sample.model.components[0].root else {
        panic!("an element");
    };
    let Some(Node::Element(view)) = root.children.first() else {
        panic!("a view");
    };
    let clip = (view.style.iter()).find(|entry| entry.property == property);
    let Some(StyleValue::ClipShape { clips }) = clip.map(|entry| &entry.value) else {
        return [0.0; 2];
    };
    let ClipShape::Inset(shape) = &clips[0].shape else {
        panic!("an inset");
    };
    let inset = serde_json::to_value(&shape.inset).expect("json");
    ["right", "bottom"].map(|side| inset[side]["value"].as_f64().expect("pixels"))
}

fn cut(sample: &Sample) -> [f64; 2] {
    left_out(sample, StyleProperty::ClipShape)
}

/// The frames of a take on their way, as the time after the start and the named columns.
fn frames<const N: usize>(take: &str, names: [&str; N]) -> Vec<(f64, [f64; N])> {
    let takes: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/native-motion/android.json"
    ))
    .expect("fixture");
    let take = &takes["takes"][take];
    let columns: Vec<String> = serde_json::from_value(take["columns"].clone()).expect("columns");
    let rows: Vec<Vec<f64>> = serde_json::from_value(take["frames"].clone()).expect("frames");
    let at = names.map(|name| {
        columns
            .iter()
            .position(|column| column == name)
            .expect("a column")
    });
    (rows.iter())
        .filter(|row| row[0] >= STARTED)
        .map(|row| (row[0] - STARTED, at.map(|index| row[index])))
        .collect()
}

#[test]
fn a_growing_view_leaves_the_next_one_at_its_last_place() {
    let folder = tempfile::tempdir().expect("folder");
    let mut change = Change {
        fonts: FontSession::new(folder.path()),
        sizes: [(50.0, 20.0), (50.0, 60.0)],
        geometry: json!({ "changes": "both", "keepsPlace": true, "keepsContent": true }),
    };
    for (time, [bottom, next]) in frames("changeBounds-target", ["bottom", "nextTop"]) {
        let (sample, laid) = change.at(time);
        let shown = laid["view"].height - cut(&sample)[1];
        assert!(
            (shown - bottom).abs() < NEAR,
            "{time}: {shown}, not {bottom}"
        );
        // The background, the borders and the round corners of a view are at its bounds.
        let decorated = left_out(&sample, StyleProperty::DecorationArea);
        assert_eq!(decorated, cut(&sample), "{time}");
        assert_eq!(laid["next"].y, next, "{time}");
        let root = &sample.model.components[0].root;
        assert_eq!(drawn(root, "view", &laid).expect("a box")[1], 0.0);
    }
}

#[test]
fn the_content_of_a_shrinking_view_is_laid_out_once() {
    for (take, clip) in [
        ("changeBounds-text", false),
        ("changeBounds-text-resizeClip", true),
    ] {
        let mut geometry = json!({ "changes": "both", "keepsPlace": true, "keepsContent": true });
        if clip {
            geometry["clip"] = json!(true);
        }
        let folder = tempfile::tempdir().expect("folder");
        let mut change = Change {
            fonts: FontSession::new(folder.path()),
            sizes: [(100.0, 20.0), (40.0, 20.0)],
            geometry,
        };
        for (time, [width, shown, text]) in frames(take, ["width", "clip", "textWidth"]) {
            let (sample, laid) = change.at(time);
            let view = laid["view"].width;
            assert!(
                (view - width).abs() < NEAR,
                "{take} at {time}: {view}, not {width}"
            );
            let visible = view - cut(&sample)[0];
            let expected = if shown < 0.0 { width } else { shown };
            assert!(
                (visible - expected).abs() < NEAR,
                "{take} at {time}: {visible}, not {expected}"
            );
            let content = laid["content"].width;
            assert!(
                (content - text).abs() < 0.01,
                "{take} at {time}: {content}, not {text}"
            );
            assert_eq!(laid["next"].y, 20.0);
        }
    }
}
