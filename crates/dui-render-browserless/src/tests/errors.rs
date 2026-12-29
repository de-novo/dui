//! What is recorded about the errors of an application. The bundle is one line of 65 KB here,
//! unlike the worker's sources.

use super::*;

#[test]
fn a_recorded_error_holds_no_source_of_the_runtime() {
    let output = run_timer_fixture(
        r#"
const script = document.createElement('script');
script.textContent = `function draw() {
  document.createElement('canvas').getContext('2d').createLinearGradient(NaN);
}
draw();`;
document.body.append(script);
const runtimeFrame = {
  toString() {
    document.body.setAttribute('data-stack', new Error('seen').stack.includes('worker.js'));
    return 'x';
  },
};
document.createElement('p').setAttribute('title', runtimeFrame);
"#,
    );
    let error = &output["errors"][0];
    let stack = error["stack"].as_str().expect("stack");
    assert!(stack.starts_with("TypeError: "), "{stack}");
    assert!(stack.contains("at draw ("), "{stack}");
    assert!(
        !stack.contains("worker.js") && !stack.contains("dui-runtime"),
        "{stack}"
    );
    assert!(stack.len() < 1_000, "{} bytes: {stack}", stack.len());
    // A stack the application reads names the runtime without its temporary path.
    let html = output["html"].as_str().expect("html");
    assert!(html.contains(r#"data-stack="false""#), "{html}");
}

fn answer(script: &str) -> serde_json::Value {
    let root = tempfile::tempdir().expect("script");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        format!("<!doctype html><html><body><script>\n{script}\n</script></body></html>"),
    )
    .expect("document");
    BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            width: 390,
            height: 844,
            document_scripts: true,
            state: serde_json::json!({"environment":{}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("worker")
        .output
}

#[test]
fn a_runtime_exception_keeps_only_the_application_call_and_its_caller() {
    let output = answer(
        "function draw() { document.createElement('canvas').getContext('2d').createLinearGradient(NaN); }\ndraw();",
    );
    let stack = output["errors"][0]["stack"].as_str().expect("stack");
    let frames = stack.lines().collect::<Vec<_>>();
    let [message, first, second] = frames.as_slice() else {
        panic!("unexpected frames {stack}")
    };
    assert!(message.starts_with("TypeError: "), "{stack}");
    for (frame, prefix, line) in [
        (*first, "    at draw (", ":2:"),
        (*second, "    at ", ":3:"),
    ] {
        let place = frame.strip_prefix(prefix).expect("application frame");
        let (file, column) = place
            .strip_suffix(')')
            .unwrap_or(place)
            .rsplit_once(line)
            .expect("script line");
        assert!(file.ends_with("index.html"), "{stack}");
        assert!(column.parse::<u32>().is_ok_and(|v| v > 0), "{stack}");
    }
}

#[test]
fn a_repeated_handled_exception_is_logged_once_and_the_log_is_bounded() {
    let output = answer(
        r#"
      const item = new Error("same");
      console.error(item, item);
      window.addEventListener("error", event => event.preventDefault());
      reportError(item);
      reportError(new Error("second"));
      for (let i = 0; i < 100; ++i) console.error(new Error("log " + i));
    "#,
    );
    let logged = output["loggedErrors"].as_array().expect("handled errors");
    assert_eq!(logged.len(), 50);
    assert_eq!(logged[0]["message"], "same");
    assert_eq!(logged[1]["message"], "second");
    assert_eq!(logged[49]["message"], "log 47");
    assert_eq!(
        output["reportedErrors"].as_array().expect("reports").len(),
        2
    );
    assert_eq!(output["uncaughtErrors"], serde_json::json!([]));
}
