//! Run after npm run build:native-map. Batch by subject so each test
//! exercises the same module instance and object boundaries as the converter.
//! A batch that only asks for what runs in Rust needs neither Node nor the build.
use crate::plain;
use serde_json::{Value as V, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub(super) fn run(requests: Vec<V>) -> Vec<V> {
    checked(requests, |_| {})
}

/// The operations on dates.
const DATES: [&str; 17] = [
    "calendarFacts",
    "calendarOf",
    "closedDays",
    "dateIn",
    "dateOf",
    "daysAround",
    "daysOf",
    "decorationsOf",
    "following",
    "isCalendarValue",
    "numbersAround",
    "secondsOf",
    "weekOf",
    "weekStartOf",
    "weekdayNames",
    "wheelsOf",
    "yearsOf",
];
/// The labels of keyboard shortcuts.
const LABELS: [&str; 3] = ["acceleratorKeys", "acceleratorOf", "keySigns"];
/// The answer to a request that needs no Node.
fn in_rust(request: &V) -> Option<plain::Value> {
    let name = request[0].as_str()?;
    let given = request[1].as_array().expect("arguments");
    let args = || given.iter().map(plain::marked).collect::<Vec<_>>();
    let made = match name {
        "contentAction" => {
            let action = given[0].as_str().filter(|action| plain::acts(action))?;
            let context = json!({"rule":given[2],"given":given[3]});
            plain::content(action, &plain::marked(&given[1]), &plain::marked(&context))
        }
        // The parts of a control that stands for two, and whether it is a plain one.
        "composed" => {
            let node = &args()[0];
            let made = plain::content_operation("device.composed", std::slice::from_ref(node));
            made.map(|made| {
                let whole = plain::same(&made, &plain::part(node, "arguments"));
                plain::pair(&made, &plain::Value::Bool(whole))
            })
        }
        "fontOf" => plain::font(&args()[0]),
        "shortcut" => {
            let speaker = plain::word("speakerAt", &args()[1..]);
            speaker.and_then(|speaker| plain::label("shortcutText", &[args()[0].clone(), speaker]))
        }
        "pictureFrame" => {
            let view = &args()[0];
            let words = ["macos", given[0]["type"].as_str()?, ""].map(|word| json!(word));
            let rule = plain::content_operation("catalog.rules", &words.map(|v| plain::marked(&v)));
            let rule = rule.map(|rules| plain::part(&rules, "exact.$frame"));
            let framed = rule
                .and_then(|rule| plain::content_operation("windows.framed", &[view.clone(), rule]));
            framed.map(|made| {
                let same = plain::Value::Bool(plain::same(&made, view));
                plain::record([("result", &made), ("same", &same)])
            })
        }
        "sheetNumbers" => plain::content_operation("windows.sheetNumbers", &args()),
        "tablePage" => {
            let context = plain::marked(&json!({"platform":"flutter","given":given[1],
                "rule":{"pagedRows":{"rows":["child"],"cells":"cells"}}}));
            let speaker = plain::word("speakerAt", &args()[2..]);
            speaker.and_then(|speaker| {
                plain::put(&context, "speaker", &speaker);
                let found = plain::marked(&json!({"numbers":{},"slots":{}}));
                let made = plain::window("pagedRows", &found, &args()[0], &context);
                made.map(|(found, made)| plain::record([("result", &made), ("found", &found)]))
            })
        }
        "windowScroll" => {
            let document = json!({"children":[{"type":"document","arguments":{}}],"style":[]});
            let context = plain::marked(&json!({"rule":given[1],"given":given[2]}));
            let made = plain::window("scrollers", &plain::marked(&document), &args()[0], &context);
            made.map(|(found, _)| found)
        }
        name if DATES.contains(&name) => plain::date(name, &args()),
        name if LABELS.contains(&name) => plain::label(name, &args()),
        _ => return None,
    };
    Some(made.unwrap_or_else(|failed| panic!("{request}: {failed}")))
}

fn checked(requests: Vec<V>, inspect: impl FnOnce(&[u8])) -> Vec<V> {
    let made: Option<Vec<_>> = requests.iter().map(in_rust).collect();
    let Some(made) = made else {
        return through_node(requests, inspect);
    };
    let facts: Vec<_> = made.iter().map(plain::ordered).collect();
    inspect(&serde_json::to_vec(&facts).expect("ordered results"));
    made.iter()
        .map(|made| match made {
            plain::Value::Missing => json!({"$undefined":true}),
            made => made.json(),
        })
        .collect()
}
fn through_node(requests: Vec<V>, inspect: impl FnOnce(&[u8])) -> Vec<V> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut host = Command::new("node")
        .arg("adapters/native-map/widget-proofs.mts")
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Node calendar host");
    let mut input = host.stdin.take().expect("piped input");
    // Node also ends a line at these two characters, which JSON allows inside a string.
    let line = serde_json::to_string(&requests)
        .expect("requests")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    input.write_all(line.as_bytes()).expect("write requests");
    drop(input);
    let output = host.wait_with_output().expect("calendar replies");
    assert!(
        output.status.success(),
        "build native-map first with npm run build:native-map"
    );
    inspect(&output.stdout);
    let rows: Vec<V> = serde_json::from_slice(&output.stdout).expect("calendar results");
    assert_eq!(rows.len(), requests.len());
    rows
}

fn date(s: &str) -> V {
    json!({"$date":s})
}
fn facts(control: &V, given: V) -> V {
    json!(["calendarFacts", [control, given]])
}
fn cells(v: &V, fields: &[&str]) -> V {
    V::Array(fields.iter().map(|&k| v[k].clone()).collect())
}
fn slice(v: &V, start: usize, end: usize) -> V {
    json!(&v.as_array().expect("array")[start..end])
}

mod controls;
mod dialogs;
mod rows;
mod weeks;
