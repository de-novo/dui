//! What the native converter writes, at times whose values the platforms document or their
//! frameworks gave: `fixtures/native-motion/timings.json` has the curves with their `source`,
//! `frames.json` whole animations. `examples/platforms/motion.rs` of dui-native-map checks that
//! the converter still writes them.

use dui_core::motion::timing::progress;
use dui_core::motion::{BoxChange, LaidOutBox, Moment, MotionNote, MotionNoteKind, Places, sample};
use dui_core::source_model::animation::{AnimationFill, AnimationTiming, AnimationTrigger};
use dui_core::source_model::{Element, Node, PresencePhase, SourceModel, StyleProperty};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Row {
    name: String,
    timing: AnimationTiming,
    tolerance: f64,
    /// Milliseconds from the start, and the share of the way at that time.
    values: Vec<(f64, f64)>,
}

#[test]
fn converted_timings_have_the_values_of_the_platforms() {
    let rows: Vec<Row> =
        serde_json::from_str(include_str!("../../../fixtures/native-motion/timings.json"))
            .expect("fixture");
    let mut wrong = Vec::new();
    for row in &rows {
        let timing = AnimationTiming {
            fill: Some(AnimationFill::Both),
            ..row.timing.clone()
        };
        for (time, expected) in &row.values {
            let actual = progress(&timing, *time)
                .expect("timing")
                .map_or(f64::NAN, |progress| progress.value);
            if (actual - expected).abs() > row.tolerance || actual.is_nan() {
                wrong.push(format!(
                    "{} at {time} ms: {actual:.5}, not {expected}",
                    row.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[derive(Deserialize)]
struct Animated {
    name: String,
    /// Which half of a transition is under way.
    phase: Option<PresencePhase>,
    #[serde(default)]
    style: Vec<Value>,
    animations: Value,
    /// Nodes that the platform adds for the animations.
    #[serde(default)]
    parts: Vec<Part>,
    /// The width and the height of the container that a move may count from.
    #[serde(default)]
    container: [f64; 2],
    /// How far a value may be off: the rounding of a picture, where one was measured.
    tolerance: Option<f64>,
    at: Vec<(f64, Expected)>,
}

impl Animated {
    fn boxes(&self, own: [f64; 2]) -> Boxes {
        let container = self.container;
        Boxes { own, container }
    }
}

#[derive(Deserialize)]
struct Part {
    id: String,
    place: Place,
    style: Vec<Value>,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Place {
    Inside,
    Under,
    Before,
    After,
}

#[derive(Deserialize)]
struct Expected {
    /// `a b c d e f` of the box around its centre, in pixels.
    matrix: Option<[f64; 6]>,
    opacity: Option<f64>,
    /// How far to the right the second drawing of the content is.
    copy: Option<f64>,
    /// The share of its height that the box has.
    height: Option<f64>,
    /// How opaque the color of the added node is.
    veil: Option<f64>,
    /// The middle of the added circle from that of the box, its radius and how opaque it is.
    circle: Option<[f64; 4]>,
    /// The slice of color that the platform adds at an edge.
    part: Option<Slice>,
    /// How far the picture of the box is pulled from its edges.
    stretch: Option<[f64; 2]>,
    /// How far down the box stands, in points.
    top: Option<f64>,
}

#[derive(Deserialize)]
struct Slice {
    opacity: Option<f64>,
    /// How deep it reaches at shares of the length of the edge.
    #[serde(default)]
    depths: Vec<[f64; 2]>,
}

/// The box the shares of a translation belong to.
const SIZE: [f64; 2] = [100.0, 40.0];

fn element(id: &str, style: &[Value], children: &[Value]) -> Value {
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    let from = json!({ "syntax": "modifier", "text": "sample", "location": location });
    let style: Vec<Value> = (style.iter())
        .map(
            |entry| json!({ "property": entry["property"], "value": entry["value"], "from": from }),
        )
        .collect();
    json!({
        "kind": "element", "id": id, "tag": "div", "style": style,
        "children": children, "location": location
    })
}

/// A model of one box with this style, these animations and the nodes added for them.
fn screen(row: &Animated) -> SourceModel {
    let parts = |place: Place| {
        (row.parts.iter())
            .filter(move |part| part.place == place)
            .map(|part| element(&part.id, &part.style, &[]))
    };
    let card = element(
        "card",
        &row.style,
        &parts(Place::Under)
            .chain(parts(Place::Inside))
            .collect::<Vec<_>>(),
    );
    let children: Vec<Value> = (parts(Place::Before))
        .chain([card])
        .chain(parts(Place::After))
        .collect();
    let root = element("screen", &[], &children);
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a", "language": "css", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": root["location"], "root": root }],
        "animations": row.animations
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn found<'a>(node: &'a Node, id: &str) -> Option<&'a Element> {
    let Node::Element(element) = node else {
        return None;
    };
    if element.id == id {
        return Some(element);
    }
    element.children.iter().find_map(|child| found(child, id))
}

/// The drawn style of the node `id` after `row` began at time zero.
fn drawn(
    row: &Animated,
    model: &SourceModel,
    time_ms: f64,
    (id, property): (&str, StyleProperty),
) -> Option<Value> {
    let under_way = |trigger: &AnimationTrigger| {
        let phase = row.phase;
        !matches!(trigger, AnimationTrigger::Presence { phase: other } if Some(*other) != phase)
    };
    let started = (model.animations.iter())
        .filter(|animation| animation.trigger.as_ref().is_some_and(under_way))
        .map(|animation| (animation.id.clone(), 0.0))
        .collect();
    let [width, height] = SIZE;
    let (x, y) = (0.0, 0.0);
    let laid_out = LaidOutBox {
        x,
        y,
        width,
        height,
    };
    let at_rest = BoxChange {
        from: laid_out,
        to: laid_out,
    };
    let sample = sample(
        model,
        &Moment {
            time_ms,
            started,
            boxes: BTreeMap::from([("card".to_owned(), at_rest)]),
            ..Moment::default()
        },
        |_| Places::new(),
    );
    let open = |note: &&MotionNote| !matches!(note.kind, MotionNoteKind::Waiting);
    assert_eq!(sample.notes.iter().find(open), None, "{}", row.name);
    let node = found(&sample.model.components[0].root, id).expect("the node");
    let entry = node.style.iter().find(|entry| entry.property == property)?;
    Some(serde_json::to_value(&entry.value).expect("a value"))
}

/// `second` after `first`.
fn then([a, b, c, d, e, f]: [f64; 6], [p, q, r, s, t, u]: [f64; 6]) -> [f64; 6] {
    [
        p * a + r * b,
        q * a + s * b,
        p * c + r * d,
        q * c + s * d,
        p * e + r * f + t,
        q * e + s * f + u,
    ]
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

/// The boxes that the shares of a transform belong to, each as its width and height.
#[derive(Clone, Copy)]
struct Boxes {
    own: [f64; 2],
    container: [f64; 2],
}

fn operation(operation: &Value, boxes: Boxes) -> [f64; 6] {
    let (kind, value) = (operation.as_object())
        .and_then(|fields| fields.iter().next())
        .expect("an operation");
    let length = |axis: usize| {
        let length = &value[["x", "y"][axis]];
        match length["unit"].as_str() {
            Some("percent") => number(&length["value"]) / 100.0 * boxes.own[axis],
            Some("px" | "dp" | "pt") => number(&length["value"]),
            unit => panic!("a unit the test knows, not {unit:?}"),
        }
    };
    match kind.as_str() {
        "translate" => [1.0, 0.0, 0.0, 1.0, length(0), length(1)],
        "translateInContainer" => {
            let [x, y] = [0, 1].map(|axis: usize| {
                number(&value[["x", "y"][axis]]) / 100.0 * boxes.container[axis]
            });
            [1.0, 0.0, 0.0, 1.0, x, y]
        }
        "scale" => [number(&value["x"]), 0.0, 0.0, number(&value["y"]), 0.0, 0.0],
        "rotate" => {
            let (sin, cos) = number(&value["degrees"]).to_radians().sin_cos();
            [cos, sin, -sin, cos, 0.0, 0.0]
        }
        "rotate3d" => {
            let turn = ["x", "y", "z"].map(|axis| number(&value[axis]));
            assert_eq!(turn, [1.0, 0.0, 0.0], "the test turns around x only");
            let flat = number(&value["degrees"]).to_radians().cos();
            [1.0, 0.0, 0.0, flat, 0.0, 0.0]
        }
        other => panic!("an operation the test knows, not {other}"),
    }
}

fn matrix(transform: Option<Value>, boxes: Boxes) -> [f64; 6] {
    let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let Some(transform) = transform else {
        return identity;
    };
    let operations = transform["operations"].as_array().expect("operations");
    (operations.iter())
        .map(|one| operation(one, boxes))
        .fold(identity, then)
}

/// The share of `#rrggbbaa` that its last byte says.
fn opacity(color: &Value) -> f64 {
    let color = color["value"].as_str().expect("a color");
    color.get(7..).map_or(1.0, |alpha| {
        f64::from(u8::from_str_radix(alpha, 16).expect("hexadecimal")) / 255.0
    })
}

/// A length, or the sum of several, where a percentage is of `whole`.
fn pixels(length: &Value, whole: f64) -> f64 {
    if let Some(sum) = length["sum"].as_array() {
        return sum.iter().map(|part| pixels(part, whole)).sum();
    }
    let share = if length["unit"] == "percent" {
        whole / 100.0
    } else {
        1.0
    };
    number(&length["value"]) * share
}

/// The circle that the part `id` shows: a round node of its own, or the clip of a covering one.
fn circle(row: &Animated, model: &SourceModel, time_ms: f64, id: &str) -> [f64; 4] {
    let style = |property| drawn(row, model, time_ms, (id, property));
    let opacity = number(&style(StyleProperty::Opacity).expect("an opacity")["value"]);
    let [x, y, radius] = if let Some(clip) = style(StyleProperty::ClipShape) {
        let circle = &clip["clips"][0]["shape"]["circle"];
        let offset = |axis: &str| pixels(&circle["center"][axis]["offset"], 0.0);
        let diagonal = SIZE[0].hypot(SIZE[1]) / std::f64::consts::SQRT_2;
        [
            offset("x"),
            offset("y"),
            pixels(&circle["radius"], diagonal),
        ]
    } else {
        let width = pixels(&style(StyleProperty::Width).expect("a width"), 0.0);
        let [scale, .., x, y] = matrix(style(StyleProperty::Transform), row.boxes([width; 2]));
        // The corner stands in the middle of the box.
        [x + width / 2.0, y + width / 2.0, scale * width / 2.0]
    };
    [x, y, radius, opacity]
}

/// How deep the part `id` reaches into its container at a share of the edge it lies at: a box
/// with a ratio and a largest size, cut to an ellipse and scaled from the edge.
fn depth(row: &Animated, model: &SourceModel, time_ms: f64, (id, along): (&str, f64)) -> f64 {
    let style = |property| drawn(row, model, time_ms, (id, property));
    let ratio = number(&style(StyleProperty::AspectRatio).expect("a ratio")["value"]);
    let widest = style(StyleProperty::MaxWidth);
    // A glow at the left or right edge has a largest width, one at the top or bottom a height.
    let (ahead, ratio) = if widest.is_some() {
        (0, ratio)
    } else {
        (1, 1.0 / ratio)
    };
    let most = widest.or_else(|| style(StyleProperty::MaxHeight));
    let most = pixels(&most.expect("a largest size"), row.container[ahead]);
    let deep = (row.container[1 - ahead] * ratio).min(most);
    let clip = style(StyleProperty::ClipShape).expect("a clip");
    let ellipse = &clip["clips"][0]["shape"]["ellipse"];
    let axis = |axis: usize| ["x", "y"][axis];
    let middle = |of: usize| number(&ellipse["center"][axis(of)]["alignment"]);
    let radius = |of: usize| pixels(&ellipse[["radiusX", "radiusY"][of]], 1.0);
    let aside = (along - middle(1 - ahead)) / radius(1 - ahead);
    let half = radius(ahead) * (1.0 - aside * aside).sqrt();
    let from_edge = if middle(ahead) > 1.0 {
        1.0 - (middle(ahead) - half)
    } else {
        middle(ahead) + half
    };
    let scale = matrix(style(StyleProperty::Transform), row.boxes(SIZE));
    from_edge.clamp(0.0, 1.0) * deep * [scale[0], scale[3]][ahead]
}

#[test]
fn converted_animations_draw_what_the_platforms_draw() {
    let rows: Vec<Animated> =
        serde_json::from_str(include_str!("../../../fixtures/native-motion/frames.json"))
            .expect("fixture");
    compare(&rows);
}

/// What scripts/platforms/uikit-motion.mjs recorded.
#[derive(Deserialize)]
struct Recorded {
    rows: Vec<Animated>,
}

fn compare_recorded(fixture: &str) {
    let recorded: Recorded = serde_json::from_str(fixture).expect("fixture");
    compare(&recorded.rows);
}

#[test]
fn converted_layer_animations_draw_what_core_animation_draws() {
    compare_recorded(include_str!(
        "../../../fixtures/native-motion/uikit-layers.json"
    ));
}

#[test]
fn converted_keyframe_tracks_have_the_values_of_swiftui() {
    compare_recorded(include_str!(
        "../../../fixtures/native-motion/swiftui-tracks.json"
    ));
}

#[test]
fn sampled_animations_of_an_application_go_as_swiftui_shows_them() {
    compare_recorded(include_str!(
        "../../../fixtures/native-motion/swiftui-customs.json"
    ));
}

#[test]
fn started_values_of_compose_move_as_compose_moves_them() {
    compare_recorded(include_str!(
        "../../../fixtures/native-motion/compose-started.json"
    ));
}

#[test]
fn flings_of_flutter_go_where_its_physics_takes_them() {
    compare_recorded(include_str!(
        "../../../fixtures/native-motion/flutter-physics.json"
    ));
}

#[test]
fn pages_of_flutter_routes_move_as_flutter_moves_them() {
    compare_recorded(include_str!(
        "../../../fixtures/native-motion/flutter-routes.json"
    ));
}

fn compare(rows: &[Animated]) {
    for row in rows {
        let model = screen(row);
        let tolerance = row.tolerance.unwrap_or(1e-3);
        let near = |actual: f64, expected: f64| (actual - expected).abs() < tolerance;
        for (time, expected) in &row.at {
            let place = format!("{} at {time} ms", row.name);
            if let Some(expected) = expected.matrix {
                let actual = matrix(
                    drawn(row, &model, *time, ("card", StyleProperty::Transform)),
                    row.boxes(SIZE),
                );
                let close = actual.iter().zip(expected).all(|(a, b)| near(*a, b));
                assert!(close, "{place}: {actual:?}, not {expected:?}");
            }
            if let Some(expected) = expected.copy {
                let style = |property| drawn(row, &model, *time, ("card", property));
                let [.., x, _] = matrix(style(StyleProperty::Transform), row.boxes(SIZE));
                let copies = style(StyleProperty::RepeatedCopies).expect("copies");
                let step = style(StyleProperty::RepeatedCopyOffsetX).expect("a step");
                let actual = x + pixels(&step, 0.0);
                let two = near(number(&copies["value"]), 2.0);
                assert!(
                    two && near(actual, expected),
                    "{place}: {actual}, not {expected}"
                );
            }
            if let Some(expected) = expected.top {
                let actual = drawn(row, &model, *time, ("card", StyleProperty::Top));
                let actual = pixels(&actual.expect("a top"), 0.0);
                assert!(near(actual, expected), "{place}: {actual}, not {expected}");
            }
            if let Some(expected) = expected.opacity {
                let actual = drawn(row, &model, *time, ("card", StyleProperty::Opacity));
                let actual = actual.map_or(1.0, |actual| number(&actual["value"]));
                assert!(near(actual, expected), "{place}: {actual}, not {expected}");
            }
            if let Some(expected) = expected.height {
                // Content that is revealed is laid out in full and cut off.
                let clip = drawn(row, &model, *time, ("card", StyleProperty::ClipShape));
                let hidden = clip.map_or(0.0, |clip| {
                    let inset = &clip["clips"][0]["shape"]["inset"];
                    pixels(&inset["top"], 0.0) + pixels(&inset["bottom"], 0.0)
                });
                let actual = 1.0 - hidden / SIZE[1];
                assert!(near(actual, expected), "{place}: {actual}, not {expected}");
            }
            if let Some(slice) = &expected.part {
                let part = &row.parts.first().expect("a slice").id;
                if let Some(expected) = slice.opacity {
                    let actual = drawn(row, &model, *time, (part, StyleProperty::Opacity));
                    let actual = number(&actual.expect("an opacity")["value"]);
                    assert!(near(actual, expected), "{place}: {actual}, not {expected}");
                }
                for [along, expected] in &slice.depths {
                    let actual = depth(row, &model, *time, (part, *along));
                    assert!(near(actual, *expected), "{place}: {actual}, not {expected}");
                }
            }
            if let Some(expected) = expected.stretch {
                let filter = drawn(row, &model, *time, ("card", StyleProperty::Filter));
                let actual = filter.map_or([0.0; 2], |filter| {
                    let stretch = &filter["operations"][0];
                    ["x", "y"].map(|axis| number(&stretch[axis]))
                });
                let same = expected.iter().zip(actual).all(|(a, b)| near(*a, b));
                assert!(same, "{place}: {actual:?}, not {expected:?}");
            }
            if let Some([x, y, radius, shown]) = expected.circle {
                let part = &row.parts.first().expect("a splash").id;
                let actual = circle(row, &model, *time, part);
                let placed = [x, y, radius].iter().zip(actual).all(|(a, b)| near(*a, b));
                assert!(
                    placed && (shown - actual[3]).abs() < 0.005,
                    "{place}: {actual:?}, not {:?}",
                    [x, y, radius, shown]
                );
            }
            if let Some(expected) = expected.veil {
                let part = &row.parts.first().expect("a veil").id;
                let actual = drawn(row, &model, *time, (part, StyleProperty::Background));
                let actual = actual.map_or(0.0, |actual| opacity(&actual));
                assert!(near(actual, expected), "{place}: {actual}, not {expected}");
            }
        }
    }
}
