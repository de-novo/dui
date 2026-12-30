//! What a page with container queries starts with after a save, and when that counts.

use crate::screen_openings::App;
use serde_json::{Value, json};
use std::fs;

const KEPT: &str = "container-sizes";

/// A page with a query container that is `width` wide, in which a query decides a color.
fn page(text: &str, width: u32) -> String {
    format!(
        "addEventListener('popstate', () => {{}});
         const sheet = document.createElement('style');
         sheet.textContent = `.outer{{container-type:inline-size;width:{width}px}}
             .inner{{color:#010203}}
             @container (min-width:250px){{.inner{{color:#ff0000}}}}`;
         document.head.append(sheet);
         const main = document.createElement('main');
         main.innerHTML = '<div class=\"outer\"><p class=\"inner\"></p></div>';
         main.querySelector('p').textContent = '{text} at ' + location.pathname;
         document.body.replaceChildren(main);"
    )
}

fn app(script: &str) -> App {
    let routes = [("/admin", "Admin"), ("/login", "Login")];
    App::with(script, &routes, json!({"default":{}}))
}

/// How many expansions the containers took, and their sizes.
fn containers(execution: &Value) -> (u64, Vec<f64>) {
    let rounds = execution["evidence"]["layoutBridge"]["rounds"].as_array();
    let round = rounds.and_then(|rounds| rounds.first()).expect("a round");
    assert_eq!(round["containerQueryFixedPoint"], true, "{round}");
    let sizes = round["containerInlineSizes"].as_object().expect("sizes");
    (
        round["containerQueryRounds"].as_u64().expect("rounds"),
        sizes.values().filter_map(Value::as_f64).collect(),
    )
}

/// The components of an expanded model, which hold all that is drawn.
fn drawn(expanded: &str) -> Value {
    let model: Value = serde_json::from_str(expanded).expect("model");
    model["components"].clone()
}

/// What a computer that never saw the page makes of `script`.
fn afresh(script: &str) -> Value {
    drawn(&app(script).show(None).1)
}

#[test]
fn a_save_that_leaves_the_containers_alone_takes_one_expansion() {
    let app = app(&page("First", 300));
    let (first, _) = app.show(None);
    assert_eq!(containers(&first), (2, vec![300.0]), "{first}");
    assert_eq!(app.kept(KEPT).len(), 1);
    app.save(&page("Second", 300));
    let (saved, expanded) = app.show(None);
    assert_eq!(containers(&saved), (1, vec![300.0]), "{saved}");
    assert!(expanded.contains("Second at /admin"));
    assert_eq!(drawn(&expanded), afresh(&page("Second", 300)));
}

#[test]
fn a_container_that_got_another_size_is_sized_again() {
    let app = app(&page("First", 300));
    let (_, before) = app.show(None);
    app.save(&page("First", 200));
    let (saved, expanded) = app.show(None);
    assert_eq!(containers(&saved), (2, vec![200.0]), "{saved}");
    assert_ne!(drawn(&expanded), drawn(&before));
    assert_eq!(drawn(&expanded), afresh(&page("First", 200)));
    app.save(&page("Second", 200));
    let (again, _) = app.show(None);
    assert_eq!(containers(&again), (1, vec![200.0]), "{again}");
}

#[test]
fn a_page_without_containers_leaves_nothing() {
    let app = app(&page("First", 300));
    app.show(None);
    assert_eq!(app.kept(KEPT).len(), 1);
    app.save(&page("Second", 300).replace("container-type:inline-size;", ""));
    let (saved, _) = app.show(None);
    assert_eq!(saved["status"], "executed", "{saved}");
    assert!(app.kept(KEPT).is_empty());
}

#[test]
fn sizes_that_cannot_be_read_are_as_good_as_none() {
    let app = app(&page("First", 300));
    app.show(None);
    let [entry] = &app.kept(KEPT)[..] else {
        panic!("one entry for one screen");
    };
    fs::write(entry, "{").expect("a broken entry");
    let (again, expanded) = app.show(None);
    assert_eq!(containers(&again), (2, vec![300.0]), "{again}");
    assert_eq!(drawn(&expanded), afresh(&page("First", 300)));
}
