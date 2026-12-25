//! Pictures of other addresses after a save: the page begins with those that the last run read.

use crate::remote_fixture::seed_remote_cache;
use crate::screen_openings::App;
use serde_json::{Value, json};
use std::fs;

const FIRST: &str = "https://images.example.test/first";
const SECOND: &str = "https://images.example.test/second";

/// A page with `pictures` that writes down how many of them it has when it is drawn.
fn page(text: &str, pictures: &[&str]) -> String {
    format!(
        "addEventListener('popstate', () => {{}});
         const main = document.createElement('main');
         main.textContent = '{text} at ' + location.pathname;
         for (const address of {pictures:?}) {{
           const picture = document.createElement('img');
           picture.alt = 'loading';
           picture.onload = () => {{ picture.alt = 'loaded'; }};
           picture.src = address;
           main.append(picture);
         }}
         document.body.replaceChildren(main);"
    )
}

fn app(script: &str) -> App {
    let routes = [("/admin", "Admin"), ("/login", "Login")];
    let app = App::with(script, &routes, json!({"default":{}}));
    let cache = app.root().join("home/.dui/cache/remote-resources/v1");
    for url in [FIRST, SECOND] {
        // A 3x2 GIF header.
        let bytes = b"GIF89a\x03\x00\x02\x00\x00\x00\x00;";
        seed_remote_cache(&cache, url, "image/gif", bytes);
    }
    app
}

/// The expanded page, wherever its folder is, and how often it ran for its outside files.
fn show(app: &App) -> (String, usize) {
    let (execution, expanded) = app.show(None);
    assert_eq!(execution["status"], "executed", "{execution}");
    let report = fs::read(app.root().join("report.json")).expect("report");
    let report: Value = serde_json::from_slice(&report).expect("report");
    let rounds = &report["metrics"]["runtimeResourceRounds"];
    let folder = app.root().canonicalize().expect("folder");
    let expanded = expanded.replace(&folder.display().to_string(), "");
    (expanded, rounds.as_array().expect("rounds").len())
}

#[test]
fn a_save_of_a_page_with_outside_pictures_takes_one_run() {
    let app = app(&page("First", &[FIRST]));
    assert_eq!(show(&app).1, 2);
    assert_eq!(app.kept("screen-openings").len(), 1);

    let saved = page("Second", &[FIRST]);
    app.save(&saved);
    let (expanded, rounds) = show(&app);
    assert!(expanded.contains("Second at /admin"), "{expanded}");
    assert_eq!(rounds, 1);
    assert_eq!(expanded, show(&self::app(&saved)).0, "as on a new computer");
}

#[test]
fn a_page_with_other_pictures_is_drawn_with_those() {
    let app = app(&page("First", &[FIRST]));
    show(&app);
    let saved = page("Second", &[SECOND]);
    app.save(&saved);
    let (expanded, rounds) = show(&app);
    assert_eq!(rounds, 2);
    assert_eq!(expanded, show(&self::app(&saved)).0, "as on a new computer");
    // The run that found them out is the one that is remembered.
    app.save(&page("Third", &[SECOND]));
    assert_eq!(show(&app).1, 1);
    // Nothing is kept for a page without any.
    app.save(&page("Fourth", &[]));
    assert_eq!(show(&app).1, 1);
    assert!(app.kept("screen-openings").is_empty());
}

#[test]
fn a_picture_that_the_cache_lost_is_asked_for_again() {
    let app = app(&page("First", &[FIRST]));
    show(&app);
    fs::remove_dir_all(app.root().join("home/.dui/cache/remote-resources")).expect("cache");
    app.save(&page("Second", &[FIRST]));
    let (expanded, rounds) = show(&app);
    assert!(expanded.contains("Second at /admin"), "{expanded}");
    assert_eq!(rounds, 2);
}
