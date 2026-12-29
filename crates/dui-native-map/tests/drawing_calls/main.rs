//! Recorded drawing calls as commands of the model, through the public converter.
use dui_native_map::{
    FactValue,
    drawing::calls::{Size, convert},
};
use serde_json::{Value as V, json};

mod apple;
mod context;
mod differences;
mod effects;
mod paths;
mod pictures;
mod shapes;
mod vertices;

/// JSON whose numbers compare by value, however they were written.
fn plain(v: &V) -> V {
    match v {
        V::Number(n) => json!(n.as_f64()),
        V::Array(l) => l.iter().map(plain).collect(),
        V::Object(o) => o.iter().map(|(k, v)| (k.clone(), plain(v))).collect(),
        V::Null | V::Bool(_) | V::String(_) => v.clone(),
    }
}
#[track_caller]
fn same(actual: &V, expected: V) {
    assert_eq!(plain(actual), plain(&expected))
}

fn try_drawing(facts: &[V], [width, height]: [f64; 2]) -> Result<V, String> {
    let facts: Vec<FactValue> = serde_json::from_value(json!(facts)).expect("facts");
    convert(&facts, Size { width, height }, None)
        .map(|d| serde_json::to_value(d).expect("model drawing"))
}
#[track_caller]
fn drawing(facts: &[V], size: [f64; 2]) -> V {
    try_drawing(facts, size).expect("a drawing")
}
#[track_caller]
fn draw(facts: &[V], size: [f64; 2]) -> Vec<V> {
    array(&drawing(facts, size)["commands"]).clone()
}
#[track_caller]
fn array(v: &V) -> &Vec<V> {
    v.as_array().expect("a list")
}

fn fact(platform: &str, path: &str, value: V) -> V {
    json!({"platform":platform,"path":path,"value":value})
}
fn compose(path: &str, value: V) -> V {
    fact("Compose", &format!("androidx.compose.ui.{path}"), value)
}
fn canvas(name: &str, value: V) -> V {
    compose(&format!("graphics.Canvas.{name}"), value)
}
fn scope(name: &str, value: V) -> V {
    compose(&format!("graphics.drawscope.DrawScope.{name}"), value)
}
fn swift(name: &str, value: V) -> V {
    fact(
        "macOS",
        &format!("SwiftUICore.GraphicsContext.{name}"),
        value,
    )
}

fn ops(commands: &[V]) -> Vec<&str> {
    commands.iter().filter_map(|c| c["op"].as_str()).collect()
}
fn of<'a>(commands: &'a [V], op: &str) -> Vec<&'a V> {
    commands.iter().filter(|c| c["op"] == op).collect()
}
#[track_caller]
fn near(actual: &V, expected: f64, most: f64) {
    let n = actual.as_f64().expect("a number");
    assert!((n - expected).abs() <= most, "{n}, not {expected}")
}
/// Why the first command could not be drawn.
#[track_caller]
fn reason(commands: &[V]) -> &str {
    assert_eq!(commands[0]["op"], "unsupported", "{:?}", commands[0]);
    commands[0]["reason"].as_str().expect("a reason")
}
#[track_caller]
fn says(commands: &[V], part: &str) {
    let reason = reason(commands);
    assert!(reason.contains(part), "{reason}, not {part}")
}
fn point(p: &V) -> [f64; 2] {
    ["x", "y"].map(|k| p[k].as_f64().unwrap_or(f64::NAN))
}
