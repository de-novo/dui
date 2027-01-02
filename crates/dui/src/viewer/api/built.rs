//! The static archive is available immediately. With an attached local Web
//! build only the selected screen is queued for bounded background execution.
//! A newer source or build keeps the existing archive age warning.
mod pictures;

pub(in crate::viewer) use pictures::Pictures;
pub(super) use pictures::model;

use super::live;
use crate::astro_map::settings_note;
use crate::viewer::{
    hot_reload::newer_than_pictures,
    http::{Request, Response},
    json_file::read_optional_json,
    live::{Frame, ScreenSource},
    run_list::{built_project, find_run, sha256_hex},
    sessions::resolve_project_path,
    state::{SharedState, lock},
};
use dui_core::source_model::Diagnostic;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

const LONG_POLL: Duration = Duration::from_secs(8);
const LOOK: Duration = Duration::from_secs(1);

#[derive(Deserialize)]
struct Model {
    screens: Vec<Screen>,
    extractor: Option<Extractor>,
    #[serde(default)]
    diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Extractor {
    name: String,
}

#[derive(Deserialize)]
struct Screen {
    id: String,
}

struct Selection {
    frame: Frame,
    screen: String,
    state: Option<String>,
}

impl Selection {
    fn poll(
        &self,
        source: &ScreenSource,
        state: &SharedState,
        pictured: u128,
    ) -> Result<Value, Response> {
        let failed =
            |reason: &str| json!({"screen":self.screen, "condition":"failed", "reason":reason});
        let mut work = match source.work(&self.screen, &self.frame) {
            Ok(work) => work,
            Err(reason) => return Ok(failed(&reason)),
        };
        work.state.clone_from(&self.state);
        let revision = work.revision;
        let result = source.session.execution_service().request_prepared(work);
        let execution = &result["execution"];
        match execution["status"].as_str() {
            Some("pending") => Ok(json!({"screen":self.screen, "condition":"loading"})),
            Some("executed")
                if execution["modelRevision"].as_u64() == Some(revision)
                    && execution["result"] == "executed"
                    && result["model"].is_object()
                    && source
                        .session
                        .execution_snapshot()
                        .is_some_and(|(current, _, _)| current == revision) =>
            {
                let (number, undrawn) = lock(state)?
                    .built_pictures
                    .publish(source, &result, pictured);
                let condition = match undrawn {
                    Some(_) => "incomplete",
                    None => "current",
                };
                Ok(
                    json!({"screen":self.screen, "condition":condition, "reason":undrawn,
                    "picture":{"number":number, "modelRevision":revision, "state":self.state}}),
                )
            }
            _ => Ok(failed(
                execution["reason"]
                    .as_str()
                    .unwrap_or("execution-unavailable"),
            )),
        }
    }
}

fn local_selection(
    request: &Request,
    state: &SharedState,
    root: &Path,
    meta: Option<&Value>,
    model: &Model,
) -> Result<Option<Selection>, Response> {
    let web = model
        .extractor
        .as_ref()
        .is_some_and(|e| matches!(e.name.as_str(), "dui-lang-html" | "dui-lang-typescript"));
    let (enabled, home) = {
        let state = lock(state)?;
        (state.execution_enabled, state.archive_home.clone())
    };
    if !web
        || !enabled
        || request.given("screen").is_none()
        || meta
            .and_then(|meta| built_project(root, meta, home.as_deref()))
            .is_none()
    {
        return Ok(None);
    }
    let (frame, screen) = live::view(request)?;
    if !model.screens.iter().any(|known| known.id == screen) {
        return Err(Response::error(404, "screen-not-found"));
    }
    Ok(Some(Selection {
        frame,
        screen,
        state: request.given("state").map(str::to_owned),
    }))
}

/// Answers when freshness changes or a queued built picture becomes available.
pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let (key, archive) = find_run(&mut *lock(state)?, request.given("run"))
        .ok_or_else(|| Response::error(404, "run-not-found"))?;
    let meta = read_optional_json(&archive.join("snapshot.json"));
    let project = resolve_project_path(meta.as_ref());
    if project.is_none() && request.given("screen").is_none() {
        return Err(Response::error(404, "project-unavailable"));
    }
    let path = archive.join("source-model.json");
    let pictured = meta
        .as_ref()
        .and_then(|m| m["timestampMs"].as_u64())
        .map(|time| u128::from(time) * 1_000_000)
        .or_else(|| {
            let written = fs::metadata(&path).ok()?.modified().ok()?;
            Some(written.duration_since(UNIX_EPOCH).ok()?.as_nanos())
        })
        .ok_or_else(|| Response::error(404, "source-model-unavailable"))?;
    let bytes = fs::read(&path).map_err(|_| Response::error(404, "source-model-unavailable"))?;
    let model: Model = serde_json::from_slice(&bytes)
        .map_err(|_| Response::error(500, "invalid-archived-source-model"))?;
    let selection = local_selection(request, state, &archive, meta.as_ref(), &model)?;
    let since = request.query.get("since").and_then(|n| n.parse().ok());
    let deadline = Instant::now() + LONG_POLL;
    let mut source = None;
    loop {
        // A disappeared checkout must retire the visible execution. An HTTP
        // retry by itself leaves its old numbered picture on both viewers.
        let reason = match &project {
            Some(project) if project.is_dir() => newer_than_pictures(project, pictured),
            _ => Some("Local project is unavailable".to_owned()),
        };
        let mut waiter = None;
        let update = if let (None, Some(view)) = (&reason, &selection) {
            let source = source.get_or_insert_with(|| live::source(&view.frame, state));
            match source {
                Ok(source) => {
                    let service = source.session.execution_service();
                    let before = service.completions();
                    let news = view.poll(source, state, pictured)?;
                    if news["condition"] == "loading" {
                        waiter = before.map(|token| (service, token));
                    }
                    Some(news)
                }
                Err(_) => Some(json!({"screen": view.screen, "condition": "failed",
                    "reason": "source-session-unavailable"})),
            }
        } else {
            None
        };
        // After a save nothing asks the session for a picture, but it still follows the routes.
        let session = lock(state)?.hot_sessions.opened(&key);
        let routes = match session {
            Some(session) => session.routes_note(),
            None => settings_note(&model.diagnostics),
        };
        let hash = sha256_hex(&json!([reason, update, routes]).to_string());
        let revision = u64::from_str_radix(&hash[..13], 16).unwrap_or_default();
        if since != Some(revision) || Instant::now() + LOOK > deadline {
            let mut screens = Vec::new();
            if since != Some(revision) {
                for screen in &model.screens {
                    if let Some(reason) = &reason {
                        screens.push(
                            json!({"screen":screen.id,"condition":"unbuilt","reason":reason}),
                        );
                    } else if let Some(update) =
                        update.as_ref().filter(|u| u["screen"] == screen.id)
                    {
                        screens.push(update.clone());
                    } else {
                        screens.push(json!({"screen":screen.id,"condition":"current"}));
                    }
                }
            }
            return Ok(Response::json(
                200,
                &json!({"status":"ok","revision":revision,"screens":screens,"routes":routes}),
            ));
        }
        if let Some((service, before)) = waiter {
            service.wait_for_result(before, LOOK);
        } else {
            thread::sleep(LOOK);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::viewer::{
        assets::ViewerAssets,
        run_list::{list_archives, sha256_hex},
        sessions::start_hot_session,
        test_support::{get, state},
    };
    use serde_json::{Value, json};
    use std::{
        fs::{self, File},
        path::Path,
        thread,
        time::{Duration, Instant, SystemTime},
    };

    fn write(path: &Path, text: &str, age: u64) {
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
        let time = SystemTime::now() - Duration::from_secs(age);
        let file = File::options().write(true).open(path).expect("open");
        file.set_modified(time).expect("time");
    }

    #[test]
    fn a_run_without_a_server_says_that_a_source_is_newer_than_its_build() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path().canonicalize().expect("root");
        let (app, run) = (root.join("app"), root.join("run"));
        write(&app.join("package.json"), "{}", 90);
        write(&app.join("src/app.tsx"), "1", 90);
        write(&app.join("dist/app.js"), "1", 80);
        let made = SystemTime::now() - Duration::from_secs(70);
        let made = made.duration_since(SystemTime::UNIX_EPOCH).expect("time");
        let meta = json!({"worktree": app, "timestampMs": made.as_millis() as u64});
        write(&run.join("snapshot.json"), &meta.to_string(), 70);
        write(&run.join("graph.json"), "{}", 70);
        let model = json!({"components": [], "screens": [{"id": "/"}, {"id": "/about"}],
            "diagnostics": [{"code": "route-settings-unread", "message": "astro.config.ts: i18n"}]});
        write(&run.join("source-model.json"), &model.to_string(), 70);

        let state = state(vec![run.clone()]);
        let assets = ViewerAssets::EmbeddedGpui;
        let key = sha256_hex(&run.to_string_lossy());
        let path = format!("/api/live?run={key}&screen=%2F&width=390&height=844");
        let ask = |path: &str| -> Value {
            let answer = get(&state, &assets, path);
            let (_, body) = answer.split_once("\r\n\r\n").expect("body");
            serde_json::from_str(body).unwrap_or_else(|_| panic!("{answer}"))
        };
        let first = ask(&path);
        assert_eq!(
            first["screens"],
            json!([{"screen": "/", "condition": "current"},
                {"screen": "/about", "condition": "current"}])
        );

        // Nothing follows the sources, so the saved map says what it leaves out.
        let note = json!({"status": "settings-unread", "reason": "astro.config.ts: i18n"});
        assert_eq!(first["routes"], note);

        write(&app.join("src/app.tsx"), "2", 60);
        let second = ask(&format!("{path}&since={}", first["revision"]));
        let reason = "src/app.tsx was saved after the last build";
        assert_eq!(
            second["screens"][1],
            json!({"screen": "/about", "condition": "unbuilt", "reason": reason})
        );
    }

    #[test]
    fn a_save_after_the_build_still_says_that_the_routes_may_be_old() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path().canonicalize().expect("root");
        let (app, run) = (root.join("app"), root.join("run"));
        let source = "export default function App() { return <p>one</p>; }";
        write(&app.join("package.json"), "{}", 90);
        write(&app.join("src/App.tsx"), source, 90);
        let made = SystemTime::now() - Duration::from_secs(70);
        let made = made.duration_since(SystemTime::UNIX_EPOCH).expect("time");
        let meta = json!({"worktree": app, "timestampMs": made.as_millis() as u64});
        write(&run.join("snapshot.json"), &meta.to_string(), 70);
        let graph = json!({"sourceEntry": "src/App.tsx",
            "screenDiscovery": {"routeExecution": {"executed": true}}});
        write(&run.join("graph.json"), &graph.to_string(), 70);
        let at = json!({"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1});
        let model = json!({
            "schemaVersion": 1,
            "extractor": {"name": "dui-lang-typescript", "version": "0"},
            "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [{"id": "/", "name": "Home", "route": "/", "component": "src/App.tsx#App",
                "origin": "syntax", "location": at}],
            "components": [{"id": "src/App.tsx#App", "name": "App", "location": at,
                "root": {"kind": "fragment", "id": "root", "location": at, "children": []}}],
        });
        write(&run.join("source-model.json"), &model.to_string(), 70);

        let state = state(vec![run.clone()]);
        let key = sha256_hex(&run.to_string_lossy());
        let session = start_hot_session(&run, false);
        assert!(session.is_ok());
        let slot = state.lock().expect("state").hot_sessions.reserve(&key);
        assert!(slot.set(session).is_ok());
        let path = format!("/api/live?run={key}&screen=%2F&width=390&height=844");
        let until = Instant::now() + Duration::from_secs(10);
        let answer_with = |status: &str| loop {
            let answer = get(&state, &ViewerAssets::EmbeddedGpui, &path);
            let (_, body) = answer.split_once("\r\n\r\n").expect("body");
            let body: Value = serde_json::from_str(body).unwrap_or_else(|_| panic!("{answer}"));
            if body["routes"]["status"] == status {
                break body;
            }
            assert!(Instant::now() < until, "{body}");
            thread::sleep(Duration::from_millis(20));
        };
        answer_with("unconfirmed");
        write(&app.join("src/App.tsx"), &source.replace("one", "two"), 60);
        let saved = answer_with("old");
        assert_eq!(saved["screens"][0]["condition"], "unbuilt");
    }

    #[test]
    fn only_a_run_that_this_can_answer_is_named_as_followed() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path().canonicalize().expect("root");
        let (app, run) = (root.join("app"), root.join("run"));
        write(&app.join("package.json"), "{}", 90);
        let meta = json!({"worktree": app, "timestampMs": 1});
        write(&run.join("snapshot.json"), &meta.to_string(), 70);
        write(&run.join("graph.json"), "{}", 70);
        let state = state(vec![run.clone()]);
        let listed = || {
            let entries = list_archives(&state.lock().expect("state"));
            entries[0].run["followsServer"] == true
        };
        // A run of captures alone has no model whose sources could be newer.
        assert!(!listed());
        write(&run.join("source-model.json"), r#"{"screens": []}"#, 70);
        assert!(listed());
    }
}
