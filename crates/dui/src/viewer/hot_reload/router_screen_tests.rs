//! What a session has of the screens that only the router of the project knows.

use super::{
    ArchivedMap, HotSession,
    test_support::{component, location, model},
};
use dui_core::source_model::{Origin, Screen};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(10);

/// An app that registers its route through a helper, so that no analysis of the sources finds it.
fn save(project: &Path, text: &str) {
    let app = format!(
        "import {{ BrowserRouter, Route, Routes }} from 'react-router-dom';\n\
         export function Orders() {{ return <p>{text}</p>; }}\n\
         const paths = {{ orders: ['', 'orders'].join('/') }};\n\
         export default function App() {{ return <BrowserRouter><Routes>\
         {{Object.values(paths).map((path) => <Route key={{path}} path={{path}} element={{<Orders />}} />)}}\
         </Routes></BrowserRouter>; }}"
    );
    fs::write(project.join("App.tsx"), app).expect("source");
}

/// Waits until the session has read the sources with `text`, and gives its screens.
fn screens_after(session: &HotSession, text: &str) -> Vec<String> {
    let until = Instant::now() + LIMIT;
    while Instant::now() < until {
        // Someone who asks has the files looked through often.
        session.response(None, None, false);
        let known = session.sources().expect("sources");
        let model = known.model.source();
        let orders = model.component("App.tsx#Orders").map(|page| &page.root);
        if orders.is_some_and(|root| format!("{root:?}").contains(text)) {
            return model
                .screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect();
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("the sources with {text} were not read");
}

#[test]
fn a_screen_of_the_router_outlives_the_first_reading_and_a_save() {
    let folder = tempfile::tempdir().expect("project");
    save(folder.path(), "first words");
    let screen = Screen {
        id: "route:/orders".into(),
        name: "Orders".into(),
        route: Some("/orders".into()),
        route_template: None,
        component: "App.tsx#Orders".into(),
        layout_chain: Vec::new(),
        ends_at: None,
        shown_state: None,
        origin: Origin::Syntax,
        location: location("App.tsx"),
    };
    let archived = component("App.tsx#Orders", "App.tsx", "archived");
    let mut archive = model(vec![], vec![archived]);
    archive.screens = vec![screen];
    let session = HotSession::start(
        folder.path().to_owned(),
        vec![PathBuf::from("App.tsx")],
        archive,
        ArchivedMap {
            nodes: Vec::new(),
            edges: Vec::new(),
            discovery: json!({"routeExecution":{"executed":true}}),
        },
        None,
        false,
    );
    assert_eq!(screens_after(&session, "first words"), ["route:/orders"]);
    save(folder.path(), "second words");
    assert_eq!(screens_after(&session, "second words"), ["route:/orders"]);
    let until = Instant::now() + LIMIT;
    while session
        .routes_note()
        .is_none_or(|note| note["status"] != "old")
    {
        assert!(Instant::now() < until, "the save makes the routes old");
        thread::sleep(Duration::from_millis(5));
    }
}
