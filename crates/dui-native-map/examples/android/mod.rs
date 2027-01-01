//! Android and Compose conversions through the shipped converters. Rust holds
//! every input and expected value. One Node process runs the calls, since the
//! converters read the installed Wasm module and live JavaScript objects.
//! Run after npm run build:native-map.
use serde_json::{Map, Value as V, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Mutex, PoisonError},
};

/// The process ends when the test binary closes its input.
struct Host {
    _process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

static HOST: Mutex<Option<Host>> = Mutex::new(None);
static NULL: V = V::Null;

pub(crate) fn root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(crate) fn text(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub(crate) fn read(path: &str) -> V {
    serde_json::from_str(&text(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn start() -> Host {
    let mut process = Command::new("node")
        .arg("adapters/native-map/widget-proofs.mts")
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Node host");
    let input = process.stdin.take().expect("piped input");
    let output = BufReader::new(process.stdout.take().expect("piped output"));
    Host {
        _process: process,
        input,
        output,
    }
}

/// The replies of one batch, in the order of its calls.
pub(crate) fn batch(calls: Vec<V>) -> Vec<V> {
    if let Some(made) = crate::plain::steps::batch(&calls) {
        return crate::plain::steps::replies(&made);
    }
    let mut slot = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    let mut host = slot.take().unwrap_or_else(start);
    let mut line = serde_json::to_vec(&calls).expect("calls");
    line.push(b'\n');
    host.input.write_all(&line).expect("write calls");
    let mut reply = String::new();
    host.output.read_line(&mut reply).expect("read replies");
    assert!(
        !reply.is_empty(),
        "the host stopped with the error above; it needs npm run build:native-map first"
    );
    let rows: Vec<V> = serde_json::from_str(&reply).expect("replies");
    assert_eq!(rows.len(), calls.len());
    // A host that stopped is not put back, so the next call starts another.
    *slot = Some(host);
    rows
}

pub(crate) fn call(name: &str, args: V) -> V {
    batch(vec![json!([name, args])]).remove(0)
}

/// An object whose keys keep this order in the host. A JSON map here sorts them.
pub(crate) fn ordered(rows: &[(&str, V)]) -> V {
    json!({"$ordered": rows})
}

pub(crate) fn undef() -> V {
    json!({"$undefined": true})
}

/// The value of an `undefined` reply is null, like that of a missing key.
pub(crate) fn known(v: &V) -> bool {
    !v.is_null() && v.get("$undefined").is_none()
}

pub(crate) fn list(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn num(v: &V) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v} is not a number"))
}

pub(crate) fn word(v: &V) -> &str {
    v.as_str().unwrap_or_else(|| panic!("{v} is not a string"))
}

pub(crate) fn or<'a>(v: &'a V, other: &'a V) -> &'a V {
    if v.is_null() { other } else { v }
}

/// The fields of `more` replace those of `base`.
pub(crate) fn with(mut base: V, more: V) -> V {
    let (Some(to), V::Object(more)) = (base.as_object_mut(), more) else {
        panic!("two objects")
    };
    to.extend(more);
    base
}

/// JavaScript has one kind of number, so 4 and 4.0 are equal. Null stands for
/// undefined as well, and equals a missing key.
pub(crate) fn equal(a: &V, b: &V) -> bool {
    if !known(a) && !known(b) {
        return true;
    }
    match (a, b) {
        (V::Number(a), V::Number(b)) => a.as_f64() == b.as_f64(),
        (V::Array(a), V::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
        }
        (V::Object(a), V::Object(b)) => {
            let within = |a: &Map<String, V>, b: &Map<String, V>| {
                a.iter().all(|(k, v)| equal(v, b.get(k).unwrap_or(&NULL)))
            };
            // Each pair once: comparing it from both sides doubles the work at every level.
            within(a, b) && b.iter().all(|(k, v)| a.contains_key(k) || !known(v))
        }
        (a, b) => a == b,
    }
}

#[test]
fn deeply_nested_objects_compare_each_shared_field_once() {
    let nested = |leaf: V| (0..40).fold(leaf, |value, _| json!({"child": value}));
    let left = nested(json!({"n": 4}));
    assert!(equal(&left, &nested(json!({"n": 4.0}))));
    assert!(!equal(&left, &nested(json!({"n": 5}))));
    assert!(!equal(&left, &nested(json!({"n": 4, "extra": false}))));
    assert!(equal(&left, &nested(json!({"n": 4, "extra": null}))));
    assert!(equal(&left, &nested(json!({"n": 4, "extra": undef()}))));
}

#[track_caller]
pub(crate) fn check(actual: &V, expected: &V, note: &str) {
    assert!(
        equal(actual, expected),
        "{note}\n  actual: {actual}\nexpected: {expected}"
    );
}

/// `same!(actual, {json})` compares by the values of JavaScript.
macro_rules! same {
    ($actual:expr, $($expected:tt)+) => {
        crate::android_proofs::check(
            &serde_json::json!($actual),
            &serde_json::json!($($expected)+),
            stringify!($actual),
        )
    };
}

pub(crate) use same;

#[track_caller]
pub(crate) fn near(actual: f64, expected: f64, tolerance: f64, note: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{note}: {actual}, not {expected}"
    );
}

/// The parts stand in the text in this order.
#[track_caller]
pub(crate) fn says(text: &V, parts: &[&str]) {
    let mut rest = text.as_str().unwrap_or("");
    for part in parts {
        let at = rest.find(part);
        let at = at.unwrap_or_else(|| panic!("{text} does not say {parts:?}"));
        rest = &rest[at + part.len()..];
    }
}

/// The last declaration of a property, which wins.
#[track_caller]
pub(crate) fn last<'a>(node: &'a V, property: &str) -> &'a V {
    assert!(node.is_object(), "no node with {property}");
    let mut styles = list(&node["style"]).iter().rev();
    styles.find(|d| d["property"] == property).unwrap_or(&NULL)
}

#[track_caller]
pub(crate) fn first<'a>(node: &'a V, property: &str) -> &'a V {
    assert!(node.is_object(), "no node with {property}");
    let mut styles = list(&node["style"]).iter();
    styles.find(|d| d["property"] == property).unwrap_or(&NULL)
}

/// The plain value of a declaration: that of a length, color or word, and a
/// structured one whole.
fn plain(value: &V) -> V {
    or(&value["value"], value).clone()
}

/// The last value of each property.
#[track_caller]
fn styles(node: &V, value: impl Fn(&V) -> V) -> V {
    assert!(node.is_object(), "no node");
    let rows = list(&node["style"]).iter();
    rows.map(|d| (word(&d["property"]).to_owned(), value(&d["value"])))
        .collect::<Map<_, _>>()
        .into()
}

#[track_caller]
pub(crate) fn style_of(node: &V) -> V {
    styles(node, |value| value["value"].clone())
}

/// One field of each member.
fn each(rows: &V, path: &str) -> V {
    let rows = list(rows).iter();
    rows.map(|v| v.pointer(path).cloned().unwrap_or(V::Null))
        .collect()
}

#[track_caller]
pub(crate) fn reasons(node: &V) -> V {
    assert!(node.is_object(), "no node");
    each(&node["unresolvedStyle"], "/reason")
}

/// The words of the texts in a tree.
fn words(node: &V) -> Vec<V> {
    if node["kind"] == "text" {
        return vec![node["parts"][0]["value"].clone()];
    }
    list(&node["children"]).iter().flat_map(words).collect()
}

fn dp(value: impl Into<V>) -> V {
    json!({"value": value.into(), "unit": "dp"})
}

fn sp(value: impl Into<V>) -> V {
    json!({"value": value.into(), "unit": "sp"})
}

fn v(value: impl Into<V>) -> V {
    json!({"value": value.into()})
}

/// A Compose widget with every style fact converted.
fn compose(widget: V) -> V {
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    let base = json!({"platform": "compose", "location": location});
    call("convertedTree", json!([with(base, widget)]))
}

fn view(kind: &str, arguments: V) -> V {
    json!({"type": kind, "arguments": arguments})
}

fn label(words: &str) -> V {
    view("Text", json!({"text": words}))
}

mod compose_bars;
mod compose_items;
mod compose_overflow;
mod compose_scroll;
mod compose_texts;
mod compose_windows;
mod convert;
mod drawables;
mod layouts;
mod library;
mod members;
mod motion;
mod open;
mod registry;
mod scenes;
mod sizing;
mod transitions;
mod vectors;
mod windows;
