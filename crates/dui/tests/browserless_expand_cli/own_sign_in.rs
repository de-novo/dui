//! Screens behind a login that open with what the application's own sign-in form stores.

use crate::screen_openings::App;
use serde_json::{Value, json};
use std::fs;

const ROUTES: [(&str, &str); 3] = [
    ("/admin", "Admin"),
    ("/orders", "Orders"),
    ("/login", "Login"),
];

/// An application that takes a user with an `id` and writes one when its filled form is submitted.
/// `sign_in` runs first. The user is called `name`.
fn application(name: &str, sign_in: &str) -> String {
    format!(
        r#"
addEventListener('popstate', () => {{}});
const main = document.createElement('main');
document.body.replaceChildren(main);
const user = () => {{ try {{ return JSON.parse(localStorage.getItem('account')); }} catch {{ return null; }} }};
function show(path) {{
  if (location.pathname !== path) history.pushState(null, '', path);
  if (path !== '/login' && !user()?.id) return show('/login');
  if (path !== '/login') {{ main.textContent = 'At ' + path + ' as ' + user().name; return; }}
  main.innerHTML = '<h1>Welcome</h1><form><input type="email" value="ada@example.com">' +
    '<input type="password" value="demo"><button>Sign in</button></form>';
  main.querySelector('form').addEventListener('submit', async (event) => {{
    event.preventDefault();
    {sign_in}
    await new Promise((done) => setTimeout(done, 400));
    localStorage.setItem('account', JSON.stringify({{ id: 1, name: '{name}' }}));
    show('/admin');
  }});
}}
show(location.pathname);
"#
    )
}

fn app(name: &str, sign_in: &str) -> App {
    App::with(&application(name, sign_in), &ROUTES, json!({"default":{}}))
}

fn assert_shows((execution, expanded): &(Value, String), text: &str) {
    assert_eq!(execution["status"], "executed", "{execution}");
    assert!(expanded.contains(text), "{text}: {expanded}");
}

#[test]
fn a_screen_opens_with_what_the_form_of_the_application_stored() {
    let app = app("Ada", "");
    let shown = app.show(None);
    assert_shows(&shown, "At /admin as Ada");
    let evidence = &shown.0["evidence"];
    assert_eq!(evidence["sessionStates"], json!(["default@session"]));
    let session = &evidence["authenticatedSession"];
    assert_eq!(session["source"], "own-form", "{session}");
    assert_eq!(session["keys"]["storage"], json!(["account"]));
    assert_eq!(session["defaultSettledRoute"], "/login");
    assert_eq!(session["redirectRecovery"], true);
    let expanded: Value = serde_json::from_str(&shown.1).expect("model");
    assert_eq!(
        expanded["mockValues"],
        json!([{
            "expression": "execution.storage.account",
            "value": "{\"id\":1,\"name\":\"Ada\"}",
            "provenance": "mock: signed in by the app's own form at /login",
        }])
    );
    assert_shows(&app.show(Some("default@session")), "At /admin as Ada");
    assert_shows(&app.show(Some("default")), "Welcome");
}

#[test]
fn one_sign_in_opens_all_screens_until_the_application_changes() {
    let app = app("Ada", "");
    assert_shows(&app.show(None), "At /admin as Ada");
    let [entry] = &app.kept("sign-ins")[..] else {
        panic!("one sign-in");
    };
    // A mark that only a screen opened with the kept sign-in can show.
    let text = fs::read_to_string(entry).expect("entry");
    fs::write(entry, text.replace("Ada", "Kept")).expect("entry");
    assert_shows(&app.show_route("/orders", None), "At /orders as Kept");
    app.save(&application("Grace", ""));
    assert_shows(&app.show_route("/orders", None), "At /orders as Grace");
    assert_shows(&app.show(None), "At /admin as Grace");
    assert_eq!(app.kept("sign-ins").len(), 1);
}

#[test]
fn a_sign_in_that_asks_a_backend_gives_no_state() {
    let app = app(
        "Ada",
        "await fetch('/api/login', { method: 'POST' }).catch(() => {});",
    );
    let (execution, _) = app.show(None);
    assert_ne!(execution["status"], "executed", "{execution}");
    let reason = execution["reason"].as_str().expect("reason");
    let asks = "the sign-in at /login asks a backend (POST /api/login)";
    assert!(reason.contains("needs a session"), "{reason}");
    assert!(reason.ends_with(asks), "{reason}");
    assert!(execution["evidence"]["sessionStates"].is_null());
}

#[test]
fn a_written_session_comes_before_the_form() {
    let user = json!({"id":7,"name":"Written"}).to_string();
    let states = json!({"default":{}, "signed-in":{"execution":{"storage":{"account":user}}}});
    let app = App::with(&application("Ada", ""), &ROUTES, states);
    let shown = app.show(Some("signed-in"));
    assert_shows(&shown, "At /admin as Written");
    let (execution, expanded) = app.show(None);
    assert!(
        execution["evidence"]["sessionStates"].is_null(),
        "{execution}"
    );
    assert!(!expanded.contains("as Ada"), "{expanded}");
    assert!(app.kept("sign-ins").is_empty());
}
