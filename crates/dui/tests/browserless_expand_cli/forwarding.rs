//! Screens whose address the application only sends on to another one.

use crate::screen_openings::App;
use crate::server_rendering::write_next_shell_fixture;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

/// An application that goes from `/admin` to `target` and draws `page` there.
fn application(target: &str, page: &str) -> String {
    format!(
        "if (location.pathname === '/admin') history.replaceState(null, '', '{target}');
         document.body.innerHTML = '<main>{page} ' + location.pathname + '</main>';"
    )
}

/// The map of the model below `folder`: its screens, each with its route, its end and its text.
fn map(root: &Path, folder: &str) -> Vec<(String, Value, String)> {
    let out = root.join("map.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", root.join("home"))
        .args(["expand", "--all-screens"])
        .arg(root.join(folder).join("source-model.json"))
        .args(["--width", "390", "--height", "844", "--out"])
        .arg(&out)
        .arg("--execute")
        .output()
        .expect("dui expand runs");
    assert!(output.status.success(), "{output:?}");
    let map: Value = serde_json::from_slice(&fs::read(&out).expect("map")).expect("expanded model");
    let components = map["components"].as_array().expect("components");
    let text = |screen: &Value| {
        let mut found = components.iter();
        let found = found.find(|component| component["id"] == screen["component"]);
        found.expect("component")["root"].to_string()
    };
    let screens = map["screens"].as_array().expect("screens").iter();
    screens
        .map(|screen| {
            let route = screen["route"].as_str().expect("route");
            (route.to_owned(), screen["endsAt"].clone(), text(screen))
        })
        .collect()
}

/// The end and the text of `/admin` on the map of `app`.
fn admin(app: &App) -> (Value, String) {
    let mut screens = map(app.root(), "model").into_iter();
    let admin = screens.find(|(route, ..)| route == "/admin");
    let (_, end, text) = admin.expect("screen");
    (end, text)
}

#[test]
fn a_map_shows_where_the_application_goes_and_names_it() {
    // The project has a screen at the first address and none at the second.
    for target in ["/login", "/errors/404"] {
        let app = App::new(&application(target, "Drawn at"));
        let (end, text) = admin(&app);
        assert_eq!(end, target);
        assert!(text.contains(&format!("Drawn at {target}")), "{text}");
        assert_eq!(app.kept("screen-openings").len(), 1);
        // A save that moves the target, and one that draws the screen itself.
        app.save(&application("/moved", "Drawn at"));
        assert_eq!(admin(&app).0, "/moved");
        app.save(&application("/admin", "Drawn at"));
        let (end, text) = admin(&app);
        assert_eq!(end, Value::Null);
        assert!(text.contains("Drawn at /admin"), "{text}");
        assert!(app.kept("screen-openings").is_empty());
    }
}

#[test]
fn a_screen_that_is_asked_for_alone_is_not_another_page() {
    let app = App::new(&application("/errors/404", "Drawn at"));
    // Not even when the map has seen where the application goes.
    assert_eq!(admin(&app).0, "/errors/404");
    let (execution, expanded) = app.show(None);
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    assert!(!expanded.contains("endsAt"), "{expanded}");
}

#[test]
fn a_page_that_fails_on_its_way_is_no_end() {
    let broken = application("/login", "Drawn at") + "\nthrow new Error('broken');";
    assert_eq!(admin(&App::new(&broken)).0, Value::Null);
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
        start["server"]["matcher"] = json!({
            "page": "/start",
            "regex": "^/start(?:/)?$",
            "namedRegex": "^/start(?:/)?$",
            "routeKeys": {}
        });
        *shells = json!({"/": shells["/"].take(), "/start": start});
    });
    fs::rename(
        root.join("next-inputs.json"),
        root.join("next-model/source-inputs.json"),
    )
    .expect("inputs of the map");
}

#[test]
fn a_redirect_of_the_built_server_is_followed_like_a_browser_does() {
    for (target, end) in [("/?from=start", json!("/")), ("/nowhere", Value::Null)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_next_shell_fixture(root);
        send_on_from_start(root, target);
        let screens = map(root, "next-model");
        let ends: Vec<_> = screens
            .iter()
            .map(|(route, end, _)| (&route[..], end))
            .collect();
        assert_eq!(ends, [("/", &Value::Null), ("/start", &end)]);
        let is_shown = screens[1].2.contains("Hydrated shell");
        assert_eq!(is_shown, end == "/", "{}", screens[1].2);
    }
}
