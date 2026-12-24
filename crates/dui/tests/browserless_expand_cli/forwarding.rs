//! Screens whose address the application only sends on to another one.

use crate::screen_openings::App;
use crate::server_rendering::{run_next_expand, write_next_shell_fixture};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// An application that goes from `/admin` to `target` and draws `page` there.
fn application(target: &str, page: &str) -> String {
    format!(
        "if (location.pathname === '/admin') history.replaceState(null, '', '{target}');
         document.body.innerHTML = '<main>{page} ' + location.pathname + '</main>';"
    )
}

fn end_of(expanded: &str) -> Value {
    let model: Value = serde_json::from_str(expanded).expect("model");
    model["screens"][0]["endsAt"].clone()
}

#[test]
fn a_screen_shows_where_the_application_goes_and_names_it() {
    // The project has a screen at the first address and none at the second.
    for target in ["/login", "/errors/404"] {
        let app = App::new(&application(target, "Drawn at"));
        let (execution, expanded) = app.show(None);
        assert_eq!(execution["status"], "executed", "{execution}");
        assert_eq!(execution["evidence"]["endsAt"], target, "{execution}");
        assert_eq!(end_of(&expanded), target);
        assert!(expanded.contains(&format!("Drawn at {target}")));
        assert_eq!(app.kept("screen-openings").len(), 1);
        // A save that moves the target, and one that draws the screen itself.
        app.save(&application("/moved", "Drawn at"));
        assert_eq!(end_of(&app.show(None).1), "/moved");
        app.save(&application("/admin", "Drawn at"));
        let (execution, expanded) = app.show(None);
        assert_eq!(execution["status"], "executed", "{execution}");
        assert_eq!(end_of(&expanded), Value::Null);
        assert!(app.kept("screen-openings").is_empty());
    }
}

#[test]
fn a_sign_in_form_there_says_that_the_screen_needs_a_session() {
    let form = "<form><input type=\"password\"><button>Sign in</button></form>";
    let app = App::new(&application("/login", form));
    let (execution, expanded) = app.show(None);
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    assert_eq!(end_of(&expanded), Value::Null);
}

#[test]
fn a_page_that_fails_on_its_way_is_no_end() {
    let broken = application("/login", "Drawn at") + "\nthrow new Error('broken');";
    let (execution, expanded) = App::new(&broken).show(None);
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    assert_eq!(end_of(&expanded), Value::Null);
}

/// Gives the built server the route `/start`, which it answers with a redirect to `target`.
fn send_on_from_start(root: &Path, target: &str) {
    let edit = |path: &str, change: &dyn Fn(&mut Value)| {
        let path = root.join(path);
        let mut value = serde_json::from_slice(&fs::read(&path).expect("file")).expect("json");
        change(&mut value);
        fs::write(&path, value.to_string()).expect("file");
    };
    fs::write(
        root.join("next-project/server-entry.cjs"),
        format!(
            "exports.handler = (req, res) => {{
               res.statusCode = 307; res.setHeader('location', '{target}'); res.end();
             }};"
        ),
    )
    .expect("server entry");
    edit("next-model/source-model.json", &|model| {
        model["screens"][1]["id"] = json!("route:/start");
        model["screens"][1]["route"] = json!("/start");
    });
    edit("next-inputs.json", &|inputs| {
        let shells = &mut inputs["states"]["default"]["execution"]["routeShells"];
        let mut start = shells["/users/[id]"].take();
        start["server"]["route"] = json!("/start");
        start["server"]["matcher"] = Value::Null;
        *shells = json!({"/": shells["/"].take(), "/start": start});
    });
}

#[test]
fn a_redirect_of_the_built_server_is_followed_like_a_browser_does() {
    let component = "src/routes/login.tsx#LoginPage";
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_next_shell_fixture(root);
    let out = root.join("out.json");
    send_on_from_start(root, "/?from=start");
    let response = run_next_expand(root, component, &out);
    let execution = &response["execution"];
    assert_eq!(execution["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Hydrated shell"), "{expanded}");
    assert_eq!(end_of(&expanded), "/");
}

#[test]
fn a_redirect_of_the_built_server_to_no_screen_says_where_it_goes() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_next_shell_fixture(root);
    let out = root.join("out.json");
    send_on_from_start(root, "/nowhere");
    let response = run_next_expand(root, "src/routes/login.tsx#LoginPage", &out);
    let execution = &response["execution"];
    assert_eq!(execution["status"], "execution-failed", "{response}");
    let reason = execution["reason"].as_str().expect("reason");
    assert!(reason.contains("sends /start to /nowhere"), "{reason}");
}
