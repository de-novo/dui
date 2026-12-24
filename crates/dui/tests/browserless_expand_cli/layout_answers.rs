//! What a page that reads its own layout is told after a save, and when that counts.

use crate::screen_openings::App;
use serde_json::{Value, json};
use std::fs;

const KEPT: &str = "layout-answers";

/// A page that writes down how wide its box is.
fn page(text: &str, width: u32) -> String {
    format!(
        "addEventListener('popstate', () => {{}});
         const main = document.createElement('main');
         main.innerHTML = '<div style=\"height:20px\"></div><p></p>';
         const [box, label] = main.children;
         box.style.width = '{width}px';
         label.textContent = '{text} at ' + location.pathname;
         document.body.replaceChildren(main);
         label.dataset.wide = String(box.clientWidth);"
    )
}

fn app(script: &str) -> App {
    let routes = [("/admin", "Admin"), ("/login", "Login")];
    App::with(script, &routes, json!({"default":{}}))
}

fn runs(execution: &Value) -> usize {
    let rounds = &execution["evidence"]["layoutBridge"]["rounds"];
    rounds.as_array().expect("rounds").len()
}

fn started(execution: &Value) -> &Value {
    &execution["evidence"]["layoutBridge"]["startingAnswers"]
}

/// What a computer that never saw the page makes of `script`.
fn afresh(script: &str) -> String {
    app(script).show(None).1
}

/// The size that the page wrote down, and its text.
fn drawn(expanded: &str) -> (Value, bool) {
    let model: Value = serde_json::from_str(expanded).expect("model");
    let mut waiting = vec![&model];
    let mut wide = Value::Null;
    while let Some(value) = waiting.pop() {
        if let Some(found) = value.get("data-wide") {
            wide = found["value"].clone();
        }
        match value {
            Value::Array(values) => waiting.extend(values),
            Value::Object(fields) => waiting.extend(fields.values()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    (wide, expanded.contains("Second at /admin"))
}

#[test]
fn a_save_that_leaves_the_sizes_alone_takes_one_run() {
    let app = app(&page("First", 320));
    let (first, _) = app.show(None);
    assert_eq!(first["status"], "executed", "{first}");
    assert_eq!((runs(&first), started(&first)), (2, &Value::Null));
    assert_eq!(app.kept(KEPT).len(), 1);
    app.save(&page("Second", 320));
    let (saved, expanded) = app.show(None);
    assert_eq!(
        (runs(&saved), started(&saved)),
        (1, &json!("confirmed")),
        "{saved}"
    );
    assert_eq!(drawn(&expanded), (json!("320"), true));
    assert_eq!(drawn(&expanded), drawn(&afresh(&page("Second", 320))));
}

#[test]
fn an_answer_that_the_new_page_does_not_confirm_is_not_used() {
    let app = app(&page("First", 320));
    app.show(None);
    app.save(&page("Second", 200));
    let (saved, expanded) = app.show(None);
    let refuted = started(&saved).as_str().expect("why it does not count");
    assert!(refuted.contains("was told clientWidth 320"), "{refuted}");
    assert_eq!(runs(&saved), 2, "{saved}");
    assert_eq!(drawn(&expanded), (json!("200"), true));
    assert_eq!(drawn(&expanded), drawn(&afresh(&page("Second", 200))));
}

#[test]
fn a_page_that_asks_for_something_else_is_measured_again() {
    let other = page("Second", 320).replace("box.clientWidth", "main.clientWidth");
    let app = app(&page("First", 320));
    app.show(None);
    app.save(&other);
    let (saved, expanded) = app.show(None);
    assert_ne!(started(&saved), &json!("confirmed"), "{saved}");
    assert_eq!(drawn(&expanded), drawn(&afresh(&other)));
}

#[test]
fn a_page_that_stops_asking_leaves_nothing() {
    let app = app(&page("First", 320));
    app.show(None);
    app.save(&page("Second", 320).replace("box.clientWidth", "'no size'"));
    let (saved, expanded) = app.show(None);
    assert_eq!(saved["status"], "executed", "{saved}");
    assert_eq!(drawn(&expanded), (json!("no size"), true));
    assert!(app.kept(KEPT).is_empty());
}

#[test]
fn answers_that_cannot_be_read_are_as_good_as_none() {
    let app = app(&page("First", 320));
    app.show(None);
    let [kept] = &app.kept(KEPT)[..] else {
        panic!("one entry for one screen");
    };
    fs::write(kept, "{").expect("entry");
    app.save(&page("Second", 320));
    let (saved, expanded) = app.show(None);
    assert_eq!((runs(&saved), started(&saved)), (2, &Value::Null));
    assert_eq!(drawn(&expanded), (json!("320"), true));
}
