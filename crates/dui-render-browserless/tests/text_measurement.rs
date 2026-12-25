//! A script that measures texts in one element of its own, as chart libraries do for the labels
//! of an axis: an element out of the flow gets a text, is measured, and gets the next text.

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

struct Measured {
    widths: String,
    /// What the worker said on its error channel.
    messages: String,
    reported_errors: usize,
}

/// Measures `Jan` and `December` on a page with `rows` list items after `before` ran. The host
/// answers 10px for every letter.
fn measured_texts(before: &str, rows: usize) -> Measured {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    let feedback = dir.path().join("feedback.json");
    let items = "<li class=\"entry\">One more entry of a long page</li>".repeat(rows);
    fs::write(
        &html,
        format!(
            r#"<!doctype html><body><main></main><ul>{items}</ul><script type="module">
{before}
const ruler = document.createElement('span');
ruler.style.cssText = 'position: absolute; top: 0px; left: 0px; white-space: pre';
document.body.appendChild(ruler);
const widths = ['Jan', 'December'].map(text => {{
  ruler.textContent = text;
  return ruler.getBoundingClientRect().width;
}});
document.querySelector('main').dataset.widths = widths.join(',');
</script></body>"#
        ),
    )
    .expect("html");
    let ruler = "/html[1]/body[1]/span[1]";
    fs::write(
        &feedback,
        json!({
            "round": 1,
            "lookups": [],
            "boxes": {},
            "probePaths": [ruler],
            "probeTexts": ["Jan", "December"],
        })
        .to_string(),
    )
    .expect("feedback");
    let mut measure = |document: &Value| {
        let texts = document["probeTexts"].as_array()?.iter();
        let boxes = texts.filter_map(Value::as_str).map(|text| {
            let width = 10 * text.len();
            let area = json!({"x": 0, "y": 0, "width": width, "height": 20});
            (text.to_owned(), area)
        });
        Some(Value::Object(boxes.collect()))
    };
    let output = BrowserlessRenderer::new()
        .execute_browserless_with_resize(
            &BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html,
                width: 800,
                height: 600,
                document_scripts: true,
                measurement_feedback: Some(feedback),
                state: json!({"environment": {}}),
                ..BrowserlessExecutionJob::default()
            },
            Some(&mut measure),
        )
        .expect("worker");
    let messages = output.stderr;
    let output = output.output;
    let html = output["html"].as_str().expect("html");
    let (_, rest) = html.split_once("data-widths=\"").expect("widths");
    Measured {
        widths: rest.split_once('"').expect("end").0.to_owned(),
        messages,
        reported_errors: output["reportedErrors"].as_array().map_or(0, Vec::len),
    }
}

#[test]
fn a_page_that_logs_can_still_measure_its_texts() {
    // Regression: what a page logged went into the channel of the question, so the axis of a
    // chart lost its labels on a development server, whose client says that it connects.
    assert_eq!(measured_texts("", 1).widths, "30,80");
    for log in ["log", "debug", "info", "table", "warn", "error"] {
        let before = format!("console.{log}('[client] connecting...');");
        assert_eq!(measured_texts(&before, 1).widths, "30,80", "console.{log}");
    }
}

#[test]
fn a_question_longer_than_the_pipe_arrives_whole() {
    let before = "console.log('a page that logs'); console.error('and complains');";
    assert_eq!(measured_texts(before, 1500).widths, "30,80");
}

#[test]
fn a_page_that_logs_very_much_neither_blocks_nor_speaks_for_the_worker() {
    // 10 MB, and a text in the form of our own failures.
    let before = "for (let i = 0; i < 100; i += 1) {
  console.log('x'.repeat(100_000));
  console.error('execution-crashed: worker exited: ' + 'y'.repeat(1000));
}";
    let measured = measured_texts(before, 1);
    assert_eq!(measured.widths, "30,80");
    // Node may say something of its own there.
    for said_by_page in ["xxx", "yyy", "execution-crashed"] {
        assert!(
            !measured.messages.contains(said_by_page),
            "{}",
            measured.messages
        );
    }
    assert_eq!(measured.reported_errors, 0);
}
