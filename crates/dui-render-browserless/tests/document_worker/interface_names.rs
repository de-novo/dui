//! A page sees each interface under its own name, as Web IDL has it.
use super::evaluate;
use serde_json::{Value, json};

#[track_caller]
fn answer(script: &str) -> Value {
    evaluate(script, json!({}), None)
}

#[test]
fn an_object_of_the_platform_says_which_interface_it_is_of() {
    let names = [
        "ResizeObserver",
        "IntersectionObserver",
        "FontFace",
        "MessageChannel",
        "MessagePort",
        "AnimationEvent",
        "XMLHttpRequest",
        "WebSocket",
        "EventSource",
        "Worker",
    ];
    let said = answer(&format!(
        "return {}.map((name) => [
      Object.prototype.toString.call(window[name].prototype), window[name].name]);",
        json!(names)
    ));
    assert_eq!(
        said,
        json!(names.map(|name| [format!("[object {name}]"), name.to_owned()]))
    );
}

#[test]
fn a_class_of_the_page_that_extends_an_interface_keeps_its_own_name() {
    let said = answer(
        "class Watcher extends ResizeObserver {}
    const watcher = new Watcher(() => {});
    return [Watcher.name, String(watcher)];",
    );
    assert_eq!(said, json!(["Watcher", "[object ResizeObserver]"]));
}

#[test]
fn an_observer_kept_in_a_store_of_plain_objects_still_observes() {
    // Stores that watch their values wrap plain objects only, and tell them by the class string.
    let said = answer(
        "const stored = (value) =>
      Object.prototype.toString.call(value) === '[object Object]' ? new Proxy(value, {}) : value;
    const failures = [];
    for (const name of ['ResizeObserver', 'IntersectionObserver']) {
      const observer = stored(new window[name](() => {}));
      try { observer.observe(document.body); observer.disconnect(); } catch (error) { failures.push(name + ': ' + error.message); }
    }
    return failures;",
    );
    assert_eq!(said, json!([]));
}
