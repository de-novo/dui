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
