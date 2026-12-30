//! What a session has of the screens that only the router of the project knows.

use super::{
    ArchivedMap, HotSession, ScreenMap, ServedPictures,
    test_support::{component, location, model},
};
use dui_core::source_model::{Origin, Screen, SourceModel};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(10);

/// Pictures that only remember the last note about the routes.
#[derive(Default)]
struct Pictures(Mutex<Option<Value>>);

impl ServedPictures for Pictures {
    fn are_at_work(&self) -> bool {
        false
    }

    fn hear_of_saves(&self, _: &BTreeSet<String>) {}

    fn take_routes_note(&self, note: Option<&Value>) {
        *self.0.lock().expect("note") = note.cloned();
    }

    fn checking_routes(&self, _: bool) {}

    fn take_sources(&self, _: &SourceModel, _: Option<&ScreenMap>) {}
}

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
        departures: Vec::new(),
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
    let until = Instant::now() + LIMIT;
    // These come after the note was there, and nothing about it changes any more.
    let pictures = Arc::new(Pictures::default());
    let served: Weak<dyn ServedPictures> = Arc::downgrade(&pictures) as _;
    session.stand_back_for(served);
    while (pictures.0.lock().expect("note").as_ref())
        .is_none_or(|note| note["status"] != "unconfirmed")
    {
        assert!(Instant::now() < until, "the pictures hear of the routes");
        thread::sleep(Duration::from_millis(5));
    }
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

/// How often the router ran after one save, with a plugin that writes a file
/// beside the sources each time. None when Vite is not installed.
fn runs_after_one_save(text: &str) -> Option<usize> {
    let folder = tempfile::tempdir().expect("project");
    let project = folder.path().canonicalize().expect("project");
    if !crate::executed_routes::test_support::write_router_fixture(&project, true) {
        return None;
    }
    let outside = tempfile::tempdir().expect("log");
    let log = outside.path().join("builds");
    let config = format!(
        r#"import {{ appendFileSync, readFileSync, writeFileSync }} from "node:fs";
export default {{ plugins: [{{
  name: "writes-beside-the-sources",
  buildStart() {{
    appendFileSync({log:?}, `${{process.pid}}\n`);
    const builds = readFileSync({log:?}, "utf8").length;
    writeFileSync(new URL("./src/auto-imports.d.ts", import.meta.url), {text});
  }},
}}] }};
"#
    );
    fs::write(project.join("vite.config.mjs"), config).expect("config");
    // A run is one process, and builds more than once.
    let runs = || {
        let log = fs::read_to_string(&log).unwrap_or_default();
        log.lines().collect::<BTreeSet<_>>().len()
    };
    let session = HotSession::start(
        project.clone(),
        vec![PathBuf::from("src/main.tsx")],
        model(vec![], vec![]),
        ArchivedMap {
            nodes: Vec::new(),
            edges: Vec::new(),
            discovery: json!({"routeExecution":{"executed":true}}),
        },
        None,
        true,
    );
    // The routes are new, and for some seconds nothing starts another run.
    let settle = |at_least: usize| {
        let until = Instant::now() + LIMIT * 3;
        while runs() < at_least || session.routes_note().is_some() {
            let note = session.routes_note();
            assert!(Instant::now() < until, "{} runs, {note:?}", runs());
            session.response(None, None, false);
            thread::sleep(Duration::from_millis(20));
        }
        let quiet = Instant::now() + Duration::from_secs(4);
        while Instant::now() < quiet {
            session.response(None, None, false);
            thread::sleep(Duration::from_millis(20));
        }
    };
    settle(1);
    let before = runs();
    let page = project.join("src/main.tsx");
    let source = fs::read_to_string(&page).expect("page");
    fs::write(&page, format!("{source}\n// saved\n")).expect("save");
    settle(before + 1);
    Some(runs() - before)
}

/// A file that the build writes is no change of the project.
#[test]
fn one_save_runs_the_router_once_though_its_build_writes_files() {
    for text in [
        r#""declare const shared: string;\n""#,
        r#"`// ${builds}\n`"#,
    ] {
        match runs_after_one_save(text) {
            Some(runs) => assert_eq!(runs, 1, "{text}"),
            None => eprintln!("skipping: repository Vite dependency is not installed"),
        }
    }
}
